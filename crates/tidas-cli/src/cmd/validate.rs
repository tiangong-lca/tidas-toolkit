use std::fs;
use std::io::Read as _;
use std::path::{Path, PathBuf};

use tidas_assets::asset_fingerprint;
use tidas_contracts::{ArtifactRefV1, CommandNameV1, DiagnosticV1, ExitClass, OperationReportV1};
use tidas_release::{
    CompatibilityValidationOutput, CompatibilityValidationRequest, ReleaseError, ReleaseRuntime,
    validate_tidas_eilcd_compatibility,
};
use tidas_runtime::RuntimeError;
use tidas_validation::{
    BatchValidationOutput, BatchValidationRequest, DOCUMENT_VALIDATION_PROFILE, ValidationError,
    ValidationProgressReporter, ValidationRequest, ValidationSummaryV1,
    describe_document_validation, run_document_analysis, run_document_validation_batch,
    validate_ilcd_package, validate_tidas_package,
};

use crate::args::{CliLogLevel, ValidateArgs, ValidationInputFormat, ValidationProtocol};
use crate::cmd::convert::{classify_conversion_error, conversion_progress_reporter};
use crate::cmd::runtime_error_in_chain;
use crate::context::ExecutionContext;

pub fn validation_report(
    arguments: &ValidateArgs,
    execution: &ExecutionContext,
) -> OperationReportV1 {
    if arguments.describe {
        return validation_describe_report();
    }
    let input = arguments
        .input
        .clone()
        .expect("checked validate arguments require an input");
    if arguments.protocol == ValidationProtocol::DocumentAnalysisV1 {
        return document_analysis_report(&input, execution);
    }
    let request = ValidationRequest {
        input_dir: input,
        issue_spool: arguments.issues.clone(),
        cancellation: execution.cancellation.clone(),
        memory_budget: execution.memory_budget.clone(),
        queue_capacity: execution.invocation.queue_capacity,
        progress: execution
            .invocation
            .progress_enabled
            .then(validation_progress_reporter),
    };
    if arguments.protocol == ValidationProtocol::DocumentValidationBatchV1 {
        return batch_validation_report(arguments, request);
    }
    if arguments.input_format == ValidationInputFormat::TidasJson {
        return full_tidas_validation_report(arguments, &request, execution);
    }
    let result = match arguments.input_format {
        ValidationInputFormat::TidasJson => unreachable!("TIDAS validation is handled above"),
        ValidationInputFormat::IlcdXml => validate_ilcd_package(&request),
    };
    match result {
        Ok(output) => completed_validation_report(output.summary, output.issue_spool_path),
        Err(ValidationError::Runtime(RuntimeError::Cancelled)) => {
            OperationReportV1::cancelled(CommandNameV1::Validate)
        }
        Err(error) => failed_validation_report(&error),
    }
}

fn full_tidas_validation_report(
    arguments: &ValidateArgs,
    request: &ValidationRequest,
    execution: &ExecutionContext,
) -> OperationReportV1 {
    execution.log(CliLogLevel::Debug, "validate phase=native-tidas");
    let native = match validate_tidas_package(request) {
        Ok(output) => output,
        Err(ValidationError::Runtime(RuntimeError::Cancelled)) => {
            return OperationReportV1::cancelled(CommandNameV1::Validate);
        }
        Err(error) => return failed_validation_report(&error),
    };
    if !native.summary.ok || arguments.schema_only {
        let mut report = completed_validation_report(native.summary, native.issue_spool_path);
        if arguments.schema_only {
            report.diagnostics.push(DiagnosticV1::new(
                "schema_only_validation",
                "Native TIDAS schema and semantic checks passed; eILCD projection, target XSD, and recovery were not checked.",
            ));
            report.next_actions.push(
                "Run the same command without --schema-only for complete TIDAS-to-eILCD compatibility validation."
                    .to_owned(),
            );
        }
        return report;
    }

    execution.log(CliLogLevel::Debug, "validate phase=eilcd-compatibility");
    let projection_issues = arguments.issues.as_ref().map(|path| {
        let mut name = path.as_os_str().to_owned();
        name.push(".eilcd.jsonl");
        PathBuf::from(name)
    });
    let compat_request = CompatibilityValidationRequest {
        input_dir: request.input_dir.clone(),
        projection_issue_spool: projection_issues.clone(),
        runtime: ReleaseRuntime {
            cancellation: execution.cancellation.clone(),
            memory_budget: execution.memory_budget.clone(),
            queue_capacity: execution.invocation.queue_capacity,
        },
        conversion_progress: execution
            .invocation
            .progress_enabled
            .then(conversion_progress_reporter),
        validation_progress: execution
            .invocation
            .progress_enabled
            .then(validation_progress_reporter),
    };
    match validate_tidas_eilcd_compatibility(&compat_request) {
        Ok(compatibility) => {
            complete_tidas_validation_report(native, compatibility, projection_issues)
        }
        Err(error)
            if matches!(
                runtime_error_in_chain(&error),
                Some(RuntimeError::Cancelled)
            ) =>
        {
            OperationReportV1::cancelled(CommandNameV1::Validate)
        }
        Err(error) => failed_compatibility_report(&error),
    }
}

fn failed_compatibility_report(error: &ReleaseError) -> OperationReportV1 {
    if matches!(
        runtime_error_in_chain(error),
        Some(RuntimeError::BudgetExceeded { .. })
    ) {
        return OperationReportV1::failed(
            CommandNameV1::Validate,
            ExitClass::Internal,
            "memory_budget_exceeded",
            error.to_string(),
        );
    }
    match error {
        ReleaseError::Validation(validation_error) => failed_validation_report(validation_error),
        ReleaseError::Conversion(conversion_error) => {
            let (exit_class, code) = classify_conversion_error(
                conversion_error,
                "invalid_validation_request",
                "validation_io_failed",
                "validation_setup_failed",
                "eilcd_projection_failed",
            );
            OperationReportV1::failed(CommandNameV1::Validate, exit_class, code, error.to_string())
        }
        ReleaseError::InputNotDirectory(_)
        | ReleaseError::OutputNotDirectory(_)
        | ReleaseError::CommitRollback { .. }
        | ReleaseError::Walk(_)
        | ReleaseError::Io(_) => OperationReportV1::failed(
            CommandNameV1::Validate,
            ExitClass::Io,
            "validation_io_failed",
            error.to_string(),
        ),
        ReleaseError::ZeroQueueCapacity | ReleaseError::OutputInsideInput(_) => {
            OperationReportV1::failed(
                CommandNameV1::Validate,
                ExitClass::Usage,
                "invalid_validation_request",
                error.to_string(),
            )
        }
        ReleaseError::Runtime(_)
        | ReleaseError::InvalidGeneratedPath
        | ReleaseError::SizeOverflow
        | ReleaseError::Json(_) => OperationReportV1::failed(
            CommandNameV1::Validate,
            ExitClass::Internal,
            "validation_runtime_failed",
            error.to_string(),
        ),
        _ => OperationReportV1::failed(
            CommandNameV1::Validate,
            ExitClass::DataIssues,
            "eilcd_recovery_failed",
            error.to_string(),
        ),
    }
}

fn complete_tidas_validation_report(
    native: tidas_validation::ValidationOutput,
    compatibility: CompatibilityValidationOutput,
    projection_issue_spool: Option<PathBuf>,
) -> OperationReportV1 {
    let roundtrip_ok = compatibility
        .roundtrip
        .as_ref()
        .is_none_or(|report| report.ok);
    let projection_validation = compatibility.projection;
    let semantic_complete = native
        .summary
        .semantic_coverage
        .as_ref()
        .is_none_or(|coverage| coverage.complete)
        && projection_validation
            .summary
            .semantic_coverage
            .as_ref()
            .is_none_or(|coverage| coverage.complete);
    let complete_ok = projection_validation.summary.ok && roundtrip_ok;
    let mut report = if complete_ok {
        OperationReportV1::succeeded(CommandNameV1::Validate)
    } else {
        OperationReportV1::completed_with_issues(
            CommandNameV1::Validate,
            DiagnosticV1::new(
                "eilcd_compatibility_issues",
                "Native TIDAS checks passed, but eILCD projection, target XSD validation, or recovery found issues.",
            ),
        )
    };
    if !semantic_complete {
        report.completeness = tidas_contracts::Completeness::Partial;
    }
    report.summary.insert(
        "validation".to_owned(),
        serde_json::to_value(&native.summary).expect("validation summary is serializable"),
    );
    report.summary.insert(
        "eilcd_projection_validation".to_owned(),
        serde_json::to_value(&projection_validation.summary)
            .expect("validation summary is serializable"),
    );
    report.summary.insert(
        "eilcd_projection".to_owned(),
        serde_json::to_value(compatibility.conversion).expect("conversion report is serializable"),
    );
    if let Some(roundtrip) = compatibility.roundtrip {
        report.summary.insert(
            "semantic_roundtrip".to_owned(),
            serde_json::to_value(roundtrip).expect("roundtrip report is serializable"),
        );
    }
    if let (Some(path), Some(spool)) =
        (native.issue_spool_path, native.summary.issue_spool.as_ref())
    {
        report.artifacts.push(ArtifactRefV1 {
            path: path.to_string_lossy().into_owned(),
            media_type: "application/x-ndjson".to_owned(),
            sha256: Some(spool.sha256.clone()),
            bytes: Some(spool.bytes),
        });
    }
    if let (Some(path), Some(spool)) = (
        projection_issue_spool,
        projection_validation.summary.issue_spool.as_ref(),
    ) {
        report.artifacts.push(ArtifactRefV1 {
            path: path.to_string_lossy().into_owned(),
            media_type: "application/x-ndjson".to_owned(),
            sha256: Some(spool.sha256.clone()),
            bytes: Some(spool.bytes),
        });
    }
    report
}

fn validation_progress_reporter() -> ValidationProgressReporter {
    ValidationProgressReporter::new(|progress| {
        let total = progress
            .documents_total
            .map_or_else(|| "?".to_owned(), |value| value.to_string());
        let category = progress.category.as_deref().unwrap_or("-");
        eprintln!(
            "tidas progress: validate phase={} format={} category={} documents={}/{} issues={}",
            progress.phase,
            progress.input_format,
            category,
            progress.documents_processed,
            total,
            progress.issues_found,
        );
    })
}

fn validation_describe_report() -> OperationReportV1 {
    match asset_fingerprint() {
        Ok(fingerprint) => {
            let mut report = OperationReportV1::succeeded(CommandNameV1::Validate);
            report.summary.insert(
                "validation_describe".to_owned(),
                serde_json::to_value(match describe_document_validation(fingerprint) {
                    Ok(description) => description,
                    Err(error) => {
                        return OperationReportV1::failed(
                            CommandNameV1::Validate,
                            ExitClass::Internal,
                            "validation_describe_failed",
                            error.to_string(),
                        );
                    }
                })
                .expect("validation describe contract is serializable"),
            );
            report
        }
        Err(error) => OperationReportV1::failed(
            CommandNameV1::Validate,
            ExitClass::Internal,
            "validation_describe_failed",
            error.to_string(),
        ),
    }
}

fn document_analysis_report(input: &Path, execution: &ExecutionContext) -> OperationReportV1 {
    let max_bytes = execution.invocation.memory_budget_bytes;
    let raw_bytes = if input == Path::new("-") {
        let mut buf = Vec::new();
        let mut limited = std::io::stdin().lock().take(max_bytes.saturating_add(1));
        if let Err(error) = limited.read_to_end(&mut buf) {
            return OperationReportV1::failed(
                CommandNameV1::Validate,
                ExitClass::Io,
                "validation_io_failed",
                format!("Failed to read document-analysis.v1 request from stdin: {error}"),
            );
        }
        buf
    } else {
        match fs::metadata(input) {
            Ok(meta) if meta.len() > max_bytes => {
                return OperationReportV1::failed(
                    CommandNameV1::Validate,
                    ExitClass::Internal,
                    "memory_budget_exceeded",
                    format!(
                        "document-analysis.v1 input exceeds --memory-budget-mib limit ({} > {max_bytes} bytes)",
                        meta.len()
                    ),
                );
            }
            Ok(_) => {}
            Err(error) => {
                return OperationReportV1::failed(
                    CommandNameV1::Validate,
                    ExitClass::Io,
                    "validation_io_failed",
                    format!(
                        "Failed to inspect document-analysis.v1 input '{}': {error}",
                        input.display()
                    ),
                );
            }
        }
        match fs::read(input) {
            Ok(bytes) => bytes,
            Err(error) => {
                return OperationReportV1::failed(
                    CommandNameV1::Validate,
                    ExitClass::Io,
                    "validation_io_failed",
                    format!(
                        "Failed to read document-analysis.v1 input '{}': {error}",
                        input.display()
                    ),
                );
            }
        }
    };
    if (raw_bytes.len() as u64) > max_bytes {
        return OperationReportV1::failed(
            CommandNameV1::Validate,
            ExitClass::Internal,
            "memory_budget_exceeded",
            format!(
                "document-analysis.v1 stdin exceeds --memory-budget-mib limit ({} > {max_bytes} bytes)",
                raw_bytes.len()
            ),
        );
    }
    let request: serde_json::Value = match serde_json::from_slice(&raw_bytes) {
        Ok(value) => value,
        Err(error) => {
            return OperationReportV1::failed(
                CommandNameV1::Validate,
                ExitClass::DataIssues,
                "document_analysis_invalid_json",
                format!("document-analysis.v1 request is not valid JSON: {error}"),
            );
        }
    };
    match run_document_analysis(&request) {
        Ok(analysis) => {
            let mut report = OperationReportV1::succeeded(CommandNameV1::Validate);
            report.summary.insert("analysis".to_owned(), analysis);
            report
        }
        Err(message) => OperationReportV1::failed(
            CommandNameV1::Validate,
            ExitClass::DataIssues,
            "document_analysis_invalid_request",
            message,
        ),
    }
}

fn batch_validation_report(
    arguments: &ValidateArgs,
    validation: ValidationRequest,
) -> OperationReportV1 {
    let request = BatchValidationRequest {
        validation,
        input_manifest: arguments
            .input_manifest
            .clone()
            .expect("checked batch arguments require a manifest"),
        event_spool: arguments.events.clone(),
        profile: DOCUMENT_VALIDATION_PROFILE.to_owned(),
    };
    match run_document_validation_batch(&request) {
        Ok(output) => completed_batch_validation_report(output),
        Err(ValidationError::Runtime(RuntimeError::Cancelled)) => {
            OperationReportV1::cancelled(CommandNameV1::Validate)
        }
        Err(error) => failed_validation_report(&error),
    }
}

fn completed_batch_validation_report(output: BatchValidationOutput) -> OperationReportV1 {
    let mut report = OperationReportV1::succeeded(CommandNameV1::Validate);
    report.summary.insert(
        "validation_batch_final".to_owned(),
        serde_json::to_value(output.final_event)
            .expect("validation final event contract is serializable"),
    );
    if let (Some(path), Some(spool)) = (output.event_spool_path, output.event_spool) {
        report.artifacts.push(ArtifactRefV1 {
            path: path.to_string_lossy().into_owned(),
            media_type: "application/x-ndjson".to_owned(),
            sha256: Some(spool.sha256),
            bytes: Some(spool.bytes),
        });
    }
    report
}

fn completed_validation_report(
    summary: ValidationSummaryV1,
    issue_spool_path: Option<PathBuf>,
) -> OperationReportV1 {
    let has_issues = !summary.ok;
    let semantic_complete = summary
        .semantic_coverage
        .as_ref()
        .is_none_or(|coverage| coverage.complete);
    let issue_spool = summary.issue_spool.clone();
    let summary_value = match serde_json::to_value(summary) {
        Ok(value) => value,
        Err(error) => {
            return OperationReportV1::failed(
                CommandNameV1::Validate,
                ExitClass::Internal,
                "validation_summary_serialization_failed",
                error.to_string(),
            );
        }
    };
    let mut report = if has_issues {
        OperationReportV1::completed_with_issues(
            CommandNameV1::Validate,
            DiagnosticV1::new(
                "validation_issues",
                "Validation completed and found data issues.",
            ),
        )
    } else {
        OperationReportV1::succeeded(CommandNameV1::Validate)
    };
    if !semantic_complete {
        report.completeness = tidas_contracts::Completeness::Partial;
    }
    report
        .summary
        .insert("validation".to_owned(), summary_value);
    if let (Some(path), Some(spool)) = (issue_spool_path, issue_spool) {
        report.artifacts.push(ArtifactRefV1 {
            path: path.to_string_lossy().into_owned(),
            media_type: "application/x-ndjson".to_owned(),
            sha256: Some(spool.sha256),
            bytes: Some(spool.bytes),
        });
    }
    report
}

fn failed_validation_report(error: &ValidationError) -> OperationReportV1 {
    let (exit_class, code) = match &error {
        ValidationError::InputNotDirectory(_)
        | ValidationError::SpoolParentMissing(_)
        | ValidationError::PersistSpool { .. }
        | ValidationError::Symlink(_)
        | ValidationError::SourceChanged(_)
        | ValidationError::Io(_) => (ExitClass::Io, "validation_io_failed"),
        ValidationError::FlowEvidenceDrift(_) => (ExitClass::DataIssues, "flow_evidence_drift"),
        ValidationError::BatchProtocol(_) => (ExitClass::DataIssues, "batch_protocol_failed"),
        ValidationError::Runtime(RuntimeError::BudgetExceeded { .. }) => {
            (ExitClass::Internal, "memory_budget_exceeded")
        }
        ValidationError::Runtime(_) => (ExitClass::Internal, "validation_runtime_failed"),
        ValidationError::ZeroQueueCapacity => (ExitClass::Usage, "invalid_queue_capacity"),
        ValidationError::PathOutsideInput(_)
        | ValidationError::SizeOverflow
        | ValidationError::UnexpectedXsdAsset(_)
        | ValidationError::Walk(_)
        | ValidationError::InvalidXml(_)
        | ValidationError::Json(_)
        | ValidationError::Asset(_)
        | ValidationError::Schema(_)
        | ValidationError::Semantic(_)
        | ValidationError::Ruleset(_)
        | ValidationError::Xml(_) => (ExitClass::Internal, "validation_setup_failed"),
    };
    OperationReportV1::failed(CommandNameV1::Validate, exit_class, code, error.to_string())
}

use tidas_contracts::{ArtifactRefV1, CommandNameV1, DiagnosticV1, ExitClass, OperationReportV1};
use tidas_release::{ReleaseError, ReleaseProfile, ReleaseRequest, ReleaseRuntime, run_release};
use tidas_runtime::RuntimeError;

use crate::args::{ReleaseArgs, ReleaseBuildProfileArg, ReleaseCommand, ReleaseProfileArg};
use crate::cmd::convert::classify_conversion_error;
use crate::cmd::runtime_error_in_chain;
use crate::context::ExecutionContext;

pub fn release_report(arguments: &ReleaseArgs, execution: &ExecutionContext) -> OperationReportV1 {
    let request = match &arguments.action {
        ReleaseCommand::BuildPackages(arguments) => match arguments.profile {
            ReleaseBuildProfileArg::Full => ReleaseRequest::BuildPackages {
                tidas_dir: arguments.tidas_dir.clone(),
                dataset_index: arguments.dataset_index.clone(),
                output_dir: arguments.output_dir.clone(),
                issue_spool: arguments.issue_spool.clone(),
            },
            ReleaseBuildProfileArg::ResultProcess => ReleaseRequest::BuildResultPackages {
                tidas_dir: arguments.tidas_dir.clone(),
                dataset_index: arguments.dataset_index.clone(),
                output_dir: arguments.output_dir.clone(),
                issue_spool: arguments.issue_spool.clone(),
            },
        },
        ReleaseCommand::ConvertIlcd(arguments) => ReleaseRequest::ConvertIlcd {
            input_dir: arguments.input_dir.clone(),
            output_dir: arguments.output_dir.clone(),
        },
        ReleaseCommand::SemanticRoundtrip(arguments) => ReleaseRequest::SemanticRoundtrip {
            tidas_dir: arguments.tidas_dir.clone(),
            ilcd_dir: arguments.ilcd_dir.clone(),
        },
        ReleaseCommand::ValidateClosure(arguments) => ReleaseRequest::ValidateClosure {
            input_dir: arguments.input_dir.clone(),
            dataset_index: arguments.dataset_index.clone(),
            profile: match arguments.profile {
                ReleaseProfileArg::UnitProcess => ReleaseProfile::UnitProcess,
                ReleaseProfileArg::ResultProcess => ReleaseProfile::ResultProcess,
                ReleaseProfileArg::StandaloneResult => ReleaseProfile::StandaloneResult,
            },
        },
        ReleaseCommand::ValidateIlcd(arguments) => ReleaseRequest::ValidateIlcd {
            input_dir: arguments.input_dir.clone(),
        },
        ReleaseCommand::ValidateTidas(arguments) => ReleaseRequest::ValidateTidas {
            input_dir: arguments.input_dir.clone(),
        },
    };
    let runtime = ReleaseRuntime {
        cancellation: execution.cancellation.clone(),
        memory_budget: execution.memory_budget.clone(),
        queue_capacity: execution.invocation.queue_capacity,
    };
    match run_release(&request, &runtime) {
        Ok(release) => completed_release_report(release),
        Err(error)
            if matches!(
                runtime_error_in_chain(&error),
                Some(RuntimeError::Cancelled)
            ) =>
        {
            OperationReportV1::cancelled(CommandNameV1::Release)
        }
        Err(error) => failed_release_report(&error),
    }
}

fn completed_release_report(release: tidas_release::ReleaseReportV1) -> OperationReportV1 {
    let incomplete = release
        .closure
        .as_ref()
        .and_then(|c| c.semantic_coverage.as_ref())
        .is_some_and(|c| !c.complete)
        || release.validation.as_ref().is_some_and(|v| {
            v.summary
                .semantic_coverage
                .as_ref()
                .is_some_and(|c| !c.complete)
        })
        || release.build.as_ref().is_some_and(|b| {
            [&b.tidas_validation, &b.ilcd_validation].iter().any(|v| {
                v.summary
                    .semantic_coverage
                    .as_ref()
                    .is_some_and(|c| !c.complete)
            }) || b
                .profiles
                .iter()
                .any(|p| p.semantic_coverage.as_ref().is_some_and(|c| !c.complete))
        });
    let has_issues = !release.ok;
    let artifacts = release
        .build
        .as_ref()
        .map_or_default(|build| build.packages.clone());
    let value = match serde_json::to_value(release) {
        Ok(value) => value,
        Err(error) => {
            return OperationReportV1::failed(
                CommandNameV1::Release,
                ExitClass::Internal,
                "release_summary_serialization_failed",
                error.to_string(),
            );
        }
    };
    let mut report = if has_issues {
        OperationReportV1::completed_with_issues(
            CommandNameV1::Release,
            DiagnosticV1::new(
                "release_data_issues",
                "The native release action completed and found data issues.",
            ),
        )
    } else {
        OperationReportV1::succeeded(CommandNameV1::Release)
    };
    if incomplete {
        report.completeness = tidas_contracts::Completeness::Partial;
    }
    report.summary.insert("release".to_owned(), value);
    report
        .artifacts
        .extend(artifacts.into_iter().map(|package| ArtifactRefV1 {
            path: package.artifact.path,
            media_type: package.artifact.media_type,
            sha256: Some(package.artifact.sha256),
            bytes: Some(package.artifact.bytes),
        }));
    report
}

fn failed_release_report(error: &ReleaseError) -> OperationReportV1 {
    if matches!(
        runtime_error_in_chain(error),
        Some(RuntimeError::BudgetExceeded { .. })
    ) {
        return OperationReportV1::failed(
            CommandNameV1::Release,
            ExitClass::Internal,
            "memory_budget_exceeded",
            error.to_string(),
        );
    }
    let (exit_class, code) = match error {
        ReleaseError::ZeroQueueCapacity
        | ReleaseError::OutputInsideInput(_)
        | ReleaseError::IssueSpoolExists(_) => (ExitClass::Usage, "invalid_release_request"),
        ReleaseError::DatasetIndexInvalid(_)
        | ReleaseError::DatasetIndexSchemaUnsupported(_)
        | ReleaseError::DatasetIndexEmpty
        | ReleaseError::DuplicateDatasetIdentity(_)
        | ReleaseError::DuplicateDatasetPath(_)
        | ReleaseError::DatasetFileMissing(_)
        | ReleaseError::DatasetFileHashMismatch(_)
        | ReleaseError::ProfileRootsMissing(_)
        | ReleaseError::ReferenceVersionMissing(_)
        | ReleaseError::ReferenceClosureMissing(_)
        | ReleaseError::StandaloneMissingUnitClosure(_)
        | ReleaseError::DatasetJson { .. }
        | ReleaseError::ClosureSemanticIssues { .. }
        | ReleaseError::ValidationIssues { .. }
        | ReleaseError::SemanticRoundtripIssues { .. }
        | ReleaseError::UnsafePath(_)
        | ReleaseError::PathOutsideRoot(_)
        | ReleaseError::Symlink(_) => (ExitClass::DataIssues, "release_input_invalid"),
        ReleaseError::InputNotDirectory(_)
        | ReleaseError::OutputNotDirectory(_)
        | ReleaseError::CommitRollback { .. }
        | ReleaseError::Zip(_)
        | ReleaseError::Walk(_)
        | ReleaseError::Io(_) => (ExitClass::Io, "release_io_failed"),
        ReleaseError::Runtime(_)
        | ReleaseError::DuplicateArchiveMember(_)
        | ReleaseError::InvalidGeneratedPath
        | ReleaseError::SizeOverflow
        | ReleaseError::Validation(_)
        | ReleaseError::Json(_) => (ExitClass::Internal, "release_runtime_failed"),
        ReleaseError::Conversion(conversion_error) => classify_conversion_error(
            conversion_error,
            "invalid_release_request",
            "release_io_failed",
            "release_runtime_failed",
            "release_input_invalid",
        ),
    };
    let mut report =
        OperationReportV1::failed(CommandNameV1::Release, exit_class, code, error.to_string());
    if let ReleaseError::ClosureSemanticIssues {
        complete: false, ..
    } = error
    {
        report.completeness = tidas_contracts::Completeness::Partial;
    }
    if let ReleaseError::ValidationIssues {
        summary,
        issue_spool,
        ..
    } = error
    {
        if let Ok(value) = serde_json::to_value(summary.as_ref()) {
            report.summary.insert("validation".to_owned(), value);
        }
        if let (Some(path), Some(spool)) = (issue_spool.as_ref(), summary.issue_spool.as_ref()) {
            report.artifacts.push(ArtifactRefV1 {
                path: path.to_string_lossy().into_owned(),
                media_type: "application/x-ndjson".to_owned(),
                sha256: Some(spool.sha256.clone()),
                bytes: Some(spool.bytes),
            });
        }
    }
    report
}

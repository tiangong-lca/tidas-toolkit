use tidas_contracts::{ArtifactRefV1, CommandNameV1, ExitClass, OperationReportV1};
use tidas_conversion::{
    ConversionDirection, ConversionError, ConversionProgressReporter, ConversionRequest,
    convert_directory,
};
use tidas_runtime::RuntimeError;

use crate::args::{ConversionTarget, ConvertArgs};
use crate::context::ExecutionContext;

pub fn conversion_report(
    arguments: &ConvertArgs,
    execution: &ExecutionContext,
) -> OperationReportV1 {
    let direction = match arguments.to {
        ConversionTarget::Ilcd => ConversionDirection::TidasToIlcd,
        ConversionTarget::Tidas => ConversionDirection::IlcdToTidas,
    };
    let request = ConversionRequest {
        input_dir: arguments.input.clone(),
        output_dir: arguments.output.clone(),
        direction,
        cancellation: execution.cancellation.clone(),
        memory_budget: execution.memory_budget.clone(),
        queue_capacity: execution.invocation.queue_capacity,
        progress: execution
            .invocation
            .progress_enabled
            .then(conversion_progress_reporter),
    };
    match convert_directory(&request) {
        Ok(summary) => {
            let mut report = OperationReportV1::succeeded(CommandNameV1::Convert);
            report.summary.insert(
                "conversion".to_owned(),
                serde_json::to_value(&summary).expect("conversion report contract is serializable"),
            );
            report.artifacts.push(ArtifactRefV1 {
                path: arguments.output.to_string_lossy().into_owned(),
                media_type: "application/vnd.tidas.package-directory".to_owned(),
                sha256: Some(summary.output_tree_sha256),
                bytes: Some(summary.output_bytes),
            });
            let input_format = match arguments.to {
                ConversionTarget::Ilcd => "ilcd-xml",
                ConversionTarget::Tidas => "tidas-json",
            };
            report.next_actions.push(format!(
                "tidas validate {} --input-format {input_format}",
                arguments.output.join("data").display()
            ));
            report
        }
        Err(ConversionError::Runtime(RuntimeError::Cancelled)) => {
            OperationReportV1::cancelled(CommandNameV1::Convert)
        }
        Err(error) => failed_conversion_report(&error),
    }
}

pub(crate) fn conversion_progress_reporter() -> ConversionProgressReporter {
    ConversionProgressReporter::new(|progress| {
        eprintln!(
            "tidas progress: convert phase={} direction={} files={} converted={} copied={} assets={}",
            progress.phase,
            progress.direction.as_str(),
            progress.files_processed,
            progress.converted_file_count,
            progress.copied_file_count,
            progress.asset_file_count,
        );
    })
}

pub(crate) fn classify_conversion_error(
    error: &ConversionError,
    usage_code: &'static str,
    io_code: &'static str,
    setup_code: &'static str,
    data_code: &'static str,
) -> (ExitClass, &'static str) {
    match error {
        ConversionError::OutputInsideInput(_) | ConversionError::ZeroQueueCapacity => {
            (ExitClass::Usage, usage_code)
        }
        ConversionError::InputNotDirectory(_)
        | ConversionError::OutputNotDirectory(_)
        | ConversionError::InvalidOutput(_)
        | ConversionError::SourceChanged(_)
        | ConversionError::CommitRollback { .. }
        | ConversionError::Io(_)
        | ConversionError::Walk(_) => (ExitClass::Io, io_code),
        ConversionError::Runtime(RuntimeError::BudgetExceeded { .. }) => {
            (ExitClass::Internal, "memory_budget_exceeded")
        }
        ConversionError::Runtime(_)
        | ConversionError::PathOutsideInput(_)
        | ConversionError::NonPortablePath(_)
        | ConversionError::OrderingSchemaMissing(_)
        | ConversionError::OrderingSchemaReference(_)
        | ConversionError::OrderingSchemaCycle(_)
        | ConversionError::SizeOverflow
        | ConversionError::Asset(_) => (ExitClass::Internal, setup_code),
        _ => (ExitClass::DataIssues, data_code),
    }
}

fn failed_conversion_report(error: &ConversionError) -> OperationReportV1 {
    let (exit_class, code) = match error {
        ConversionError::Runtime(RuntimeError::BudgetExceeded { .. }) => {
            (ExitClass::Internal, "memory_budget_exceeded")
        }
        ConversionError::Runtime(_) => (ExitClass::Internal, "conversion_runtime_failed"),
        _ => classify_conversion_error(
            error,
            "invalid_conversion_request",
            "conversion_io_failed",
            "conversion_setup_failed",
            "conversion_input_invalid",
        ),
    };
    OperationReportV1::failed(CommandNameV1::Convert, exit_class, code, error.to_string())
}

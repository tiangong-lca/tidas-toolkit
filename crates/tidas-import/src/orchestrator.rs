use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use thiserror::Error;
use tidas_conversion::{
    ConversionDirection, ConversionError, ConversionReportV1, ConversionRequest, convert_directory,
};
use tidas_runtime::{
    CancellationToken, MemoryBudget, PathOverlapError, RuntimeError, StagedDirectory,
    StagedDirectoryError,
};
use tidas_validation::{
    ValidationError, ValidationRequest, validate_ilcd_package, validate_tidas_package,
};

use crate::bundles::{
    ProcessBundleError, ProcessBundleReportV1, ProcessBundleRequest, write_process_bundles,
};
use crate::detect::SourceFormat;
use crate::mapping::{
    MappingCsvError, MappingCsvReportV1, MappingCsvRequest, write_mapping_csv_gz,
};
use crate::pipeline::{ImportCoreError, ImportCoreRequest, parse_external_source};
use crate::writers::{
    PackageWriteError, PackageWriteReportV1, TidasWriteRequest, write_tidas_package,
};

pub const IMPORT_EXECUTION_REPORT_SCHEMA_V1: &str = "tidas.import-execution-report.v1";
pub const IMPORT_EXECUTION_REPORT_JSON_SCHEMA_V1: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/contracts/import-execution-report.v1.schema.json"
));

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ImportTarget {
    Tidas,
    Ilcd,
    Both,
}

impl ImportTarget {
    fn includes_ilcd(self) -> bool {
        matches!(self, Self::Ilcd | Self::Both)
    }

    fn keeps_tidas(self) -> bool {
        matches!(self, Self::Tidas | Self::Both)
    }
}

pub struct ImportRequest {
    pub source: PathBuf,
    pub requested_format: Option<SourceFormat>,
    pub output_dir: PathBuf,
    pub target: ImportTarget,
    pub write_mapping: bool,
    pub write_process_bundles: bool,
    pub cancellation: CancellationToken,
    pub memory_budget: MemoryBudget,
    pub queue_capacity: usize,
    pub max_entry_bytes: u64,
    pub max_issue_bytes: usize,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ImportExecutionReportV1 {
    pub schema_version: String,
    pub source_path: String,
    pub detected_format: SourceFormat,
    pub detection_evidence: Vec<String>,
    pub target: ImportTarget,
    pub object_counts: BTreeMap<String, u64>,
    pub warning_count: u64,
    pub error_count: u64,
    pub issues_spooled: u64,
    pub issues_file: String,
    pub tidas_package: PackageWriteReportV1,
    pub ilcd_conversion: Option<ConversionReportV1>,
    pub mapping: Option<MappingCsvReportV1>,
    pub process_bundles: Option<ProcessBundleReportV1>,
    pub tidas_validation_issue_count: u64,
    pub ilcd_validation_issue_count: Option<u64>,
    pub peak_accounted_memory_bytes: u64,
}

pub fn run_import(
    request: &ImportRequest,
) -> Result<ImportExecutionReportV1, ImportExecutionError> {
    request.cancellation.check()?;
    if request.queue_capacity == 0 {
        return Err(ImportExecutionError::ZeroQueueCapacity);
    }
    reject_nested_output(&request.source, &request.output_dir)?;
    let staging = staged_import_dir(&request.output_dir)?;
    let issue_writer = BufWriter::new(File::create(staging.path().join("issues.jsonl"))?);
    let core = parse_external_source(
        &ImportCoreRequest {
            source: &request.source,
            requested_format: request.requested_format,
            spool_parent: staging.path().parent(),
            cancellation: &request.cancellation,
            memory_budget: &request.memory_budget,
            max_entry_bytes: request.max_entry_bytes,
            max_issue_bytes: request.max_issue_bytes,
        },
        issue_writer,
    )?;
    let crate::pipeline::ImportCoreOutput {
        store,
        report: core_report,
        issue_writer,
        issue_spool,
    } = core;
    drop(issue_writer);
    if issue_spool.error_count > 0 {
        return Err(ImportExecutionError::SourceIssues {
            count: issue_spool.error_count,
        });
    }

    let tidas_dir = staging.path().join("tidas");
    let tidas_package = write_tidas_package(&TidasWriteRequest {
        store: &store,
        output_dir: &tidas_dir,
        cancellation: &request.cancellation,
        memory_budget: &request.memory_budget,
    })?;
    let tidas_issues_path = staging.path().join("tidas-validation-issues.jsonl");
    let tidas_validation = validate_tidas_package(&validation_request(
        &tidas_dir,
        tidas_issues_path.clone(),
        request,
    ))?;
    ensure_valid("tidas", &tidas_validation.summary, &tidas_issues_path)?;

    let ilcd = write_and_validate_ilcd(request, staging.path(), &tidas_dir)?;
    let mapping = request
        .write_mapping
        .then(|| {
            write_mapping_csv_gz(&MappingCsvRequest {
                store: &store,
                output_path: &staging.path().join("mapping.csv.gz"),
                source_format: core_report.detected_format.as_str(),
                cancellation: &request.cancellation,
                memory_budget: &request.memory_budget,
            })
        })
        .transpose()?;
    let process_bundles = request
        .write_process_bundles
        .then(|| {
            write_process_bundles(&ProcessBundleRequest {
                store: &store,
                tidas_dir: &tidas_dir,
                output_dir: &staging.path().join("process-bundles"),
                cancellation: &request.cancellation,
                memory_budget: &request.memory_budget,
            })
        })
        .transpose()?;
    let report = ImportExecutionReportV1 {
        schema_version: IMPORT_EXECUTION_REPORT_SCHEMA_V1.to_owned(),
        source_path: request.source.to_string_lossy().into_owned(),
        detected_format: core_report.detected_format,
        detection_evidence: core_report.detection_evidence,
        target: request.target,
        object_counts: core_report.object_counts,
        warning_count: issue_spool.warning_count,
        error_count: issue_spool.error_count,
        issues_spooled: issue_spool.issue_count,
        issues_file: "issues.jsonl".to_owned(),
        tidas_package,
        ilcd_conversion: ilcd.as_ref().map(|value| value.0.clone()),
        mapping,
        process_bundles,
        tidas_validation_issue_count: tidas_validation.summary.issue_count,
        ilcd_validation_issue_count: ilcd.as_ref().map(|value| value.1),
        peak_accounted_memory_bytes: request.memory_budget.peak(),
    };
    write_report(staging.path(), &report)?;
    if !request.target.keeps_tidas() {
        fs::remove_dir_all(tidas_dir)?;
    }
    request.cancellation.check()?;
    staging.commit().map_err(map_staged_error)?;
    Ok(report)
}

fn write_and_validate_ilcd(
    request: &ImportRequest,
    root: &Path,
    tidas_dir: &Path,
) -> Result<Option<(ConversionReportV1, u64)>, ImportExecutionError> {
    if !request.target.includes_ilcd() {
        return Ok(None);
    }
    let ilcd_dir = root.join("ilcd");
    let conversion = convert_directory(&ConversionRequest {
        input_dir: tidas_dir.to_path_buf(),
        output_dir: ilcd_dir.clone(),
        direction: ConversionDirection::TidasToIlcd,
        cancellation: request.cancellation.clone(),
        memory_budget: request.memory_budget.clone(),
        queue_capacity: request.queue_capacity,
        progress: None,
    })?;
    let ilcd_issues_path = root.join("ilcd-validation-issues.jsonl");
    let validation = validate_ilcd_package(&validation_request(
        &ilcd_dir,
        ilcd_issues_path.clone(),
        request,
    ))?;
    ensure_valid("ilcd", &validation.summary, &ilcd_issues_path)?;
    Ok(Some((conversion, validation.summary.issue_count)))
}

fn validation_request(
    input_dir: &Path,
    issue_spool: PathBuf,
    request: &ImportRequest,
) -> ValidationRequest {
    ValidationRequest {
        input_dir: input_dir.to_path_buf(),
        issue_spool: Some(issue_spool),
        cancellation: request.cancellation.clone(),
        memory_budget: request.memory_budget.clone(),
        queue_capacity: request.queue_capacity,
        progress: None,
    }
}

fn ensure_valid(
    format: &'static str,
    summary: &tidas_validation::ValidationSummaryV1,
    issue_spool: &Path,
) -> Result<(), ImportExecutionError> {
    if summary.ok {
        Ok(())
    } else {
        let sample = File::open(issue_spool).ok().map_or_default(|file| {
            use std::io::BufRead as _;
            std::io::BufReader::new(file)
                .lines()
                .take(5)
                .map_while(Result::ok)
                .collect::<Vec<_>>()
                .join(" | ")
        });
        Err(ImportExecutionError::GeneratedPackageInvalid {
            format,
            issues: summary.issue_count,
            sample,
        })
    }
}

fn write_report(root: &Path, report: &ImportExecutionReportV1) -> Result<(), ImportExecutionError> {
    let mut writer = BufWriter::new(File::create(root.join("import-report.json"))?);
    serde_json::to_writer_pretty(&mut writer, report)?;
    writer.write_all(b"\n")?;
    writer.flush()?;
    Ok(())
}

fn reject_nested_output(source: &Path, output: &Path) -> Result<(), ImportExecutionError> {
    tidas_runtime::reject_overlapping_output(source, output).map_err(|error| match error {
        PathOverlapError::InvalidOutput(path) | PathOverlapError::OverlappingOutput(path) => {
            ImportExecutionError::OutputNestedInSource(path)
        }
        PathOverlapError::Io(source) => ImportExecutionError::Io(source),
    })
}

fn staged_import_dir(target: &Path) -> Result<StagedDirectory, ImportExecutionError> {
    StagedDirectory::new(
        target,
        ".tidas-import-execution-",
        ".tidas-import-execution-backup-",
    )
    .map_err(map_staged_error)
}

fn map_staged_error(error: StagedDirectoryError) -> ImportExecutionError {
    match error {
        StagedDirectoryError::OutputNotDirectory(path) => {
            ImportExecutionError::Io(std::io::Error::new(
                std::io::ErrorKind::AlreadyExists,
                format!(
                    "output path exists and is not a directory: {}",
                    path.display()
                ),
            ))
        }
        StagedDirectoryError::CommitRollback {
            source, restore, ..
        } => ImportExecutionError::CommitRollback { source, restore },
        StagedDirectoryError::Io(source) => ImportExecutionError::Io(source),
    }
}

#[derive(Debug, Error)]
pub enum ImportExecutionError {
    #[error("queue capacity must be greater than zero")]
    ZeroQueueCapacity,
    #[error("import output cannot be nested in the source directory: {0}")]
    OutputNestedInSource(PathBuf),
    #[error("generated {format} package failed validation with {issues} issues ({sample})")]
    GeneratedPackageInvalid {
        format: &'static str,
        issues: u64,
        sample: String,
    },
    #[error("import source produced {count} error issue(s) before package generation")]
    SourceIssues { count: u64 },
    #[error(
        "failed to commit import output and restore previous output: commit={source}; restore={restore}"
    )]
    CommitRollback {
        source: std::io::Error,
        restore: std::io::Error,
    },
    #[error("import execution I/O failed: {0}")]
    Io(#[from] std::io::Error),
    #[error("import execution JSON failed: {0}")]
    Json(#[from] serde_json::Error),
    #[error("import execution runtime failed: {0}")]
    Runtime(#[from] RuntimeError),
    #[error("import core failed: {0}")]
    Core(#[from] ImportCoreError),
    #[error("TIDAS package write failed: {0}")]
    Package(#[from] PackageWriteError),
    #[error("ILCD conversion failed: {0}")]
    Conversion(#[from] ConversionError),
    #[error("package validation failed: {0}")]
    Validation(#[from] ValidationError),
    #[error("mapping CSV failed: {0}")]
    Mapping(#[from] MappingCsvError),
    #[error("process bundles failed: {0}")]
    Bundles(#[from] ProcessBundleError),
}

#[cfg(test)]
mod tests {
    use jsonschema::validator_for;
    use tempfile::tempdir;

    use super::*;

    #[test]
    fn complete_import_is_atomic_valid_and_contract_conformant() {
        let directory = tempdir().unwrap();
        let source = directory.path().join("source.csv");
        fs::write(
            &source,
            b"{SimaPro 9.5}\n\nProcess\n\nProcess name\nSteel\n\nProducts\nSteel | production route | GLO;kg;1\n\nEnd\n",
        )
        .unwrap();
        let output = directory.path().join("output");
        let report = run_import(&ImportRequest {
            source,
            requested_format: None,
            output_dir: output.clone(),
            target: ImportTarget::Both,
            write_mapping: true,
            write_process_bundles: true,
            cancellation: CancellationToken::default(),
            memory_budget: MemoryBudget::new(32 * 1024 * 1024),
            queue_capacity: 2,
            max_entry_bytes: 1024 * 1024,
            max_issue_bytes: 64 * 1024,
        })
        .unwrap();
        assert_eq!(report.detected_format, SourceFormat::SimaproCsv);
        assert!(output.join("tidas/processes").is_dir());
        assert!(output.join("ilcd/data/processes").is_dir());
        assert!(output.join("mapping.csv.gz").is_file());
        assert!(output.join("process-bundles/index.json").is_file());
        let report_value: serde_json::Value =
            serde_json::from_slice(&fs::read(output.join("import-report.json")).unwrap()).unwrap();
        let schema: serde_json::Value =
            serde_json::from_str(IMPORT_EXECUTION_REPORT_JSON_SCHEMA_V1).unwrap();
        assert!(validator_for(&schema).unwrap().is_valid(&report_value));
    }

    #[test]
    fn import_rejects_output_ancestor_or_nested_overlap_without_deleting_source() {
        let directory = tempdir().unwrap();
        let work = directory.path().join("work");
        let source_dir = work.join("in");
        fs::create_dir_all(&source_dir).unwrap();
        let source_file = source_dir.join("source.csv");
        fs::write(
            &source_file,
            b"{SimaPro 9.5}\n\nProcess\n\nProcess name\nSteel\n\nProducts\nSteel | production route | GLO;kg;1\n\nEnd\n",
        )
        .unwrap();

        let make_request = |source: PathBuf, output_dir: PathBuf| ImportRequest {
            source,
            requested_format: None,
            output_dir,
            target: ImportTarget::Tidas,
            write_mapping: false,
            write_process_bundles: false,
            cancellation: CancellationToken::default(),
            memory_budget: MemoryBudget::new(32 * 1024 * 1024),
            queue_capacity: 2,
            max_entry_bytes: 1024 * 1024,
            max_issue_bytes: 64 * 1024,
        };

        // Output ancestor of source directory
        assert!(matches!(
            run_import(&make_request(source_dir.clone(), work.clone())),
            Err(ImportExecutionError::OutputNestedInSource(_))
        ));
        // Output ancestor of source file
        assert!(matches!(
            run_import(&make_request(source_file.clone(), work.clone())),
            Err(ImportExecutionError::OutputNestedInSource(_))
        ));
        // Relative .. path pointing at source parent
        assert!(matches!(
            run_import(&make_request(source_dir.clone(), source_dir.join(".."))),
            Err(ImportExecutionError::OutputNestedInSource(_))
        ));
        // Nested non-existent child inside source directory (must not create intermediate dirs)
        assert!(matches!(
            run_import(&make_request(
                source_dir.clone(),
                source_dir.join("a/b/out")
            )),
            Err(ImportExecutionError::OutputNestedInSource(_))
        ));
        assert!(!source_dir.join("a").exists());
        assert!(source_file.is_file());
    }
}

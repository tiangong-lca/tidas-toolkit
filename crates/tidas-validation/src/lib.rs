//! Native, bounded TIDAS and ILCD validation pipelines.

mod batch;
mod contracts;
mod flow_evidence;
mod ilcd;
mod pipeline;
mod schema;
mod semantic;
mod spool_destination;

pub use batch::{
    BatchDocumentIdentityV1, BatchValidationIssueEventV1, BatchValidationOutput,
    BatchValidationRequest, DOCUMENT_VALIDATION_BATCH_PROTOCOL,
    DOCUMENT_VALIDATION_MANIFEST_ITEM_JSON_SCHEMA_V1, DOCUMENT_VALIDATION_PROFILE,
    EngineFingerprintV1, PackageFingerprintV1, VALIDATION_DESCRIBE_JSON_SCHEMA_V1,
    VALIDATION_DESCRIBE_SCHEMA_V1, VALIDATION_FINAL_EVENT_JSON_SCHEMA_V1,
    VALIDATION_FINAL_EVENT_SCHEMA_V1, VALIDATION_REPORT_SCHEMA_V1, ValidationDescribeV1,
    ValidationFinalEventV1, ValidationFinalSummaryV1, describe_document_validation,
    run_document_validation_batch,
};
pub use contracts::{
    CategorySummaryV1, SemanticCheckCoverageV1, SemanticCoverageV1, SeverityV1,
    VALIDATION_ISSUE_EVENT_JSON_SCHEMA_V1, VALIDATION_ISSUE_EVENT_SCHEMA_V1,
    VALIDATION_SUMMARY_JSON_SCHEMA_V1, VALIDATION_SUMMARY_SCHEMA_V1, ValidationIssueEventV1,
    ValidationIssueV1, ValidationSummaryV1,
};
pub use ilcd::validate_ilcd_package;
pub use pipeline::{
    ValidationError, ValidationOutput, ValidationProgressReporter, ValidationProgressV1,
    ValidationRequest, validate_tidas_package,
};
pub use schema::{SUPPORTED_TIDAS_CATEGORIES, SchemaError, TidasCategory, is_valid_cas_number};
pub use semantic::SemanticError;

pub mod analysis;
pub mod flow_reference_name;
pub mod inventory_triage;
pub mod process_semantics;
pub use analysis::{DOCUMENT_ANALYSIS_PROTOCOL, run_document_analysis};
pub use flow_reference_name::{
    ComposedFlowName, DuplicateLanguageOccurrence, ExactFlowNameEvidence, FlowNameText,
    FlowReferenceNameIssue, PROCESS_FLOW_REFERENCE_NAME_PROFILE, ProcessExchangeAmountConflict,
    ProcessFlowReference, ProcessFlowReferenceNameAnalysis, ProcessFlowReferenceNameCheck,
    analyze_process_flow_references, collect_process_flow_references, compose_flow_name,
    duplicate_localized_languages, find_process_exchange_amount_conflict, json_values_equal,
    tidas_language_set,
};
pub use inventory_triage::{
    INVENTORY_TRIAGE_CONTRACT, analyze_inventory_triage, analyze_tidas_inventory_triage,
    apply_inventory_triage_operations,
};
pub use process_semantics::{
    ALLOCATION_SUM_TOLERANCE, ExactFlowEvidence, ExactFlowIndex, PROCESS_SEMANTIC_PROFILE,
    ProcessSemanticAnalysis, analyze_process_semantics, analyze_process_semantics_indexed,
    process_semantic_projection_memory_bytes,
};

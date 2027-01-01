use tidas_assets::{asset_fingerprint, bundled_assets};
use tidas_contracts::{
    CommandNameV1, ExitClass, INVOCATION_CONTEXT_SCHEMA_V1, OPERATION_REPORT_SCHEMA_V1,
    OperationReportV1,
};
use tidas_release::RELEASE_REPORT_SCHEMA_V1;
use tidas_rulesets::RulesetCatalog;
use tidas_xml::engine_decision;

use crate::context::ExecutionContext;

pub fn version_report(execution: &ExecutionContext) -> OperationReportV1 {
    let mut report = OperationReportV1::succeeded(CommandNameV1::Version);
    report.summary.insert(
        "binary_version".to_owned(),
        serde_json::json!(env!("CARGO_PKG_VERSION")),
    );
    report.summary.insert(
        "operation_report_schema".to_owned(),
        serde_json::json!(OPERATION_REPORT_SCHEMA_V1),
    );
    report.summary.insert(
        "invocation_context_schema".to_owned(),
        serde_json::json!(INVOCATION_CONTEXT_SCHEMA_V1),
    );
    report.summary.insert(
        "release_report_schema".to_owned(),
        serde_json::json!(RELEASE_REPORT_SCHEMA_V1),
    );
    report.summary.insert(
        "release_report_schemas".to_owned(),
        serde_json::json!([
            RELEASE_REPORT_SCHEMA_V1,
            tidas_release::RELEASE_REPORT_SCHEMA_V2
        ]),
    );
    report.summary.insert(
        "release_build_profiles".to_owned(),
        serde_json::json!([
            tidas_release::RESULT_PROFILE,
            tidas_release::RESULT_ONLY_PROFILE
        ]),
    );
    report
        .summary
        .insert("command_count".to_owned(), serde_json::json!(7));
    report.summary.insert(
        "memory_budget_bytes".to_owned(),
        serde_json::json!(execution.memory_budget.limit()),
    );
    report.summary.insert(
        "asset_count".to_owned(),
        serde_json::json!(bundled_assets().len()),
    );
    match asset_fingerprint() {
        Ok(fingerprint) => {
            report.summary.insert(
                "asset_fingerprint".to_owned(),
                serde_json::json!(fingerprint),
            );
        }
        Err(error) => {
            return OperationReportV1::failed(
                CommandNameV1::Version,
                ExitClass::Internal,
                "asset_fingerprint_failed",
                error.to_string(),
            );
        }
    }
    match serde_json::to_value(engine_decision()) {
        Ok(decision) => {
            report.summary.insert("xml_engine".to_owned(), decision);
        }
        Err(error) => {
            return OperationReportV1::failed(
                CommandNameV1::Version,
                ExitClass::Internal,
                "xml_engine_contract_failed",
                error.to_string(),
            );
        }
    }
    match RulesetCatalog::cached() {
        Ok(catalog) => {
            report.summary.insert(
                "ruleset_catalog".to_owned(),
                serde_json::to_value(catalog.description())
                    .expect("ruleset description contract is serializable"),
            );
        }
        Err(error) => {
            return OperationReportV1::failed(
                CommandNameV1::Version,
                ExitClass::Internal,
                "ruleset_fingerprint_failed",
                error.to_string(),
            );
        }
    }
    report
        .next_actions
        .push("Run `tidas --help` to inspect the stable command tree.".to_owned());
    report
}

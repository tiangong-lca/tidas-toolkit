use tidas_contracts::{CommandNameV1, ExitClass, OperationReportV1};
use tidas_rulesets::{RulesetCatalog, RulesetError};

use crate::args::RulesetArgs;

pub fn ruleset_report(arguments: &RulesetArgs) -> OperationReportV1 {
    let catalog = match RulesetCatalog::cached() {
        Ok(catalog) => catalog,
        Err(error) => {
            return OperationReportV1::failed(
                CommandNameV1::Ruleset,
                ExitClass::Internal,
                "ruleset_catalog_invalid",
                error.to_string(),
            );
        }
    };
    let mut report = OperationReportV1::succeeded(CommandNameV1::Ruleset);
    report.summary.insert(
        "ruleset_description".to_owned(),
        serde_json::to_value(catalog.description())
            .expect("ruleset description contract is serializable"),
    );
    report.summary.insert(
        "methodology_validation".to_owned(),
        serde_json::to_value(catalog.methodology_report())
            .expect("methodology validation contract is serializable"),
    );
    if let Some(id) = &arguments.id {
        match catalog.rules_for(id) {
            Ok(rules) => {
                report
                    .summary
                    .insert("ruleset_id".to_owned(), serde_json::json!(id));
                report.summary.insert(
                    "rules".to_owned(),
                    serde_json::to_value(rules).expect("packaged rules are serializable"),
                );
            }
            Err(RulesetError::UnknownRuleset(_)) => {
                return OperationReportV1::failed(
                    CommandNameV1::Ruleset,
                    ExitClass::Usage,
                    "unknown_ruleset",
                    error_message_for_unknown_ruleset(
                        id,
                        catalog.description().ruleset_ids.as_slice(),
                    ),
                );
            }
            Err(error) => {
                return OperationReportV1::failed(
                    CommandNameV1::Ruleset,
                    ExitClass::Internal,
                    "ruleset_resolution_failed",
                    error.to_string(),
                );
            }
        }
    } else {
        report
            .summary
            .insert("catalog".to_owned(), catalog.metadata().clone());
    }
    report
}

fn error_message_for_unknown_ruleset(id: &str, available: &[String]) -> String {
    format!(
        "Unknown ruleset id '{id}'. Available ids: {}",
        available.join(", ")
    )
}

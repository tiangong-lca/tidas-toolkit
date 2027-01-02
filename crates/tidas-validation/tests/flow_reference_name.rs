use serde_json::Value;
use tidas_validation::{
    ExactFlowNameEvidence, PROCESS_FLOW_REFERENCE_NAME_PROFILE, analyze_process_flow_references,
    collect_process_flow_references, compose_flow_name, find_process_exchange_amount_conflict,
};

#[test]
fn shared_sdk_process_flow_reference_name_conformance() {
    let fixture: Value =
        serde_json::from_str(include_str!("fixtures/process-flow-reference-name.v1.json")).unwrap();
    assert_eq!(fixture["profile"], PROCESS_FLOW_REFERENCE_NAME_PROFILE);

    for example in fixture["composition"].as_array().unwrap() {
        let name = example["name"].as_str().unwrap();
        let before = example["fields"].clone();
        let result = compose_flow_name(&example["fields"]);
        assert_eq!(
            serde_json::to_value(&result.description).unwrap(),
            example["description"],
            "composition description mismatch: {name}"
        );
        let actual_codes: Vec<&str> = result.issues.iter().map(|i| i.code.as_str()).collect();
        assert_eq!(
            serde_json::to_value(&actual_codes).unwrap(),
            example["codes"],
            "composition codes mismatch: {name}"
        );
        assert_eq!(example["fields"], before, "input mutated: {name}");
    }

    for example in fixture["checks"].as_array().unwrap() {
        let name = example["name"].as_str().unwrap();
        let flows: Vec<ExactFlowNameEvidence> = example["evidence"]
            .as_array()
            .unwrap()
            .iter()
            .map(|key| {
                let flow_val = &fixture["flows"][key.as_str().unwrap()];
                serde_json::from_value(flow_val.clone()).unwrap()
            })
            .collect();
        let result = analyze_process_flow_references(&example["process"], &flows);
        assert_eq!(result.profile, PROCESS_FLOW_REFERENCE_NAME_PROFILE);
        let expected_statuses: Vec<&str> = example["statuses"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| s.as_str().unwrap())
            .collect();
        assert_eq!(
            result.complete,
            !expected_statuses.contains(&"unresolved"),
            "complete mismatch: {name}"
        );
        let expected_codes = example["codes"].as_array().unwrap();
        assert_eq!(
            result.valid,
            expected_codes.is_empty(),
            "valid mismatch: {name}"
        );
        let actual_statuses: Vec<&str> =
            result.coverage.iter().map(|c| c.status.as_str()).collect();
        assert_eq!(
            actual_statuses, expected_statuses,
            "statuses mismatch: {name}"
        );
        let actual_codes: Vec<&str> = result
            .validation_issues
            .iter()
            .map(|i| i.code.as_str())
            .collect();
        assert_eq!(
            serde_json::to_value(&actual_codes).unwrap(),
            example["codes"],
            "codes mismatch: {name}"
        );
        if let Some(paths) = example.get("paths") {
            let actual_paths: Vec<&Vec<Value>> =
                result.validation_issues.iter().map(|i| &i.path).collect();
            assert_eq!(
                serde_json::to_value(&actual_paths).unwrap(),
                *paths,
                "paths mismatch: {name}"
            );
        }
        let refs = collect_process_flow_references(&example["process"]);
        let ref_paths: Vec<&Vec<Value>> = refs.iter().map(|r| &r.path).collect();
        let cov_paths: Vec<&Vec<Value>> = result
            .coverage
            .iter()
            .filter(|c| c.status != "not-applicable")
            .map(|c| &c.path)
            .collect();
        assert_eq!(ref_paths, cov_paths, "ref/coverage paths mismatch: {name}");
    }
}

#[test]
fn exchange_amount_conflict_matches_exact_decimal_semantics() {
    use serde_json::json;
    assert!(
        find_process_exchange_amount_conflict(Some(&json!("1.00")), Some(&json!(1)), None)
            .is_none()
    );
    assert!(
        find_process_exchange_amount_conflict(Some(&json!("1e2")), Some(&json!("100.0")), None)
            .is_none()
    );
    assert!(
        find_process_exchange_amount_conflict(
            Some(&json!("1")),
            Some(&json!("2")),
            Some(&json!("var_x"))
        )
        .is_none()
    );
    let conflict = find_process_exchange_amount_conflict(
        Some(&json!("1.5")),
        Some(&json!("2.5")),
        Some(&json!("  ")),
    )
    .unwrap();
    assert_eq!(conflict.code, "process_exchange_amount_conflict");
    assert!(conflict.message.contains("2.5") && conflict.message.contains("1.5"));
}

use std::io::Write as _;
use std::process::{Command, Stdio};

use serde_json::{Value, json};
use tempfile::NamedTempFile;

fn tidas_bin() -> &'static str {
    env!("CARGO_BIN_EXE_tidas")
}

fn run_stdin(payload: &Value) -> (i32, Value) {
    let mut child = Command::new(tidas_bin())
        .args([
            "validate",
            "--protocol",
            "document-analysis.v1",
            "-",
            "--format",
            "json",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn tidas");
    child
        .stdin
        .as_mut()
        .unwrap()
        .write_all(serde_json::to_string(payload).unwrap().as_bytes())
        .unwrap();
    let output = child.wait_with_output().expect("wait tidas");
    let code = output.status.code().unwrap_or(-1);
    let report: Value = serde_json::from_slice(&output.stdout).unwrap_or_else(|err| {
        panic!(
            "invalid stdout JSON (exit={code}): {err}\nstdout={}\nstderr={}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        )
    });
    (code, report)
}

#[test]
fn contract_pack_and_schema_validation_work_over_stdin() {
    let (code, proc_pack) = run_stdin(&json!({
        "operation": "contract_pack",
        "category": "processes",
        "include": ["schema", "methodology"],
    }));
    assert_eq!(code, 0);
    assert_eq!(
        proc_pack["summary"]["analysis"]["protocol"],
        "document-analysis.v1"
    );
    let res = &proc_pack["summary"]["analysis"]["result"];
    assert!(
        res["schemaText"]
            .as_str()
            .unwrap()
            .contains("processDataSet")
    );
    assert!(res["methodologyText"].as_str().unwrap().len() > 100);
    assert_eq!(res["assetFingerprint"].as_str().unwrap().len(), 64);

    let (code, contact_pack) = run_stdin(&json!({
        "operation": "contract_pack",
        "category": "contacts",
    }));
    assert_eq!(code, 0);
    assert!(contact_pack["summary"]["analysis"]["result"]["schemaText"].is_string());
    assert!(contact_pack["summary"]["analysis"]["result"]["methodologyText"].is_null());

    let bad_proc = json!({
        "processDataSet": {
            "processInformation": {
                "dataSetInformation": {
                    "name": {
                        "baseName": [
                            {"@xml:lang": "en", "#text": "A"},
                            {"@xml:lang": "en", "#text": "B"}
                        ]
                    }
                },
                "quantitativeReference": {
                    "functionalUnitOrOther": [
                        {"@xml:lang": "en", "#text": "1 kg"},
                        {"@xml:lang": "en", "#text": "alt"}
                    ]
                }
            },
            "exchanges": {
                "exchange": {
                    "@dataSetInternalID": "0",
                    "meanAmount": "1.0",
                    "resultingAmount": "2.0"
                }
            }
        }
    });
    let (code, val_rep) = run_stdin(&json!({
        "operation": "validate_schema",
        "items": [{"category": "processes", "document": bad_proc}],
    }));
    assert_eq!(code, 0);
    let item = &val_rep["summary"]["analysis"]["results"][0];
    assert_eq!(item["ok"], false);
    let issues = item["issues"].as_array().unwrap();
    assert!(issues.iter().any(|i| {
        i["code"] == "duplicate_language_entry"
            && i["path"]
                == json!([
                    "processDataSet",
                    "processInformation",
                    "dataSetInformation",
                    "name",
                    "baseName",
                    1,
                    "@xml:lang"
                ])
    }));
    assert!(issues.iter().any(|i| {
        i["code"] == "duplicate_language_entry"
            && i["path"]
                == json!([
                    "processDataSet",
                    "processInformation",
                    "quantitativeReference",
                    "functionalUnitOrOther",
                    1,
                    "@xml:lang"
                ])
    }));
    assert!(
        issues
            .iter()
            .any(|i| i["code"] == "process_exchange_amount_conflict")
    );
}

#[test]
fn schema_type_error_and_mistyped_bundle_options_are_handled() {
    // Schema type error emits Zod-compatible `invalid_type` with `expected`.
    let bad_type = json!({
        "processDataSet": {
            "exchanges": {
                "exchange": [{
                    "@dataSetInternalID": "0",
                    "meanAmount": 2
                }]
            }
        }
    });
    let (code, type_rep) = run_stdin(&json!({
        "operation": "validate_schema",
        "items": [{"category": "processes", "document": bad_type}],
    }));
    assert_eq!(code, 0);
    let type_issues = type_rep["summary"]["analysis"]["results"][0]["issues"]
        .as_array()
        .unwrap();
    assert!(type_issues.iter().any(|i| {
        i["code"] == "invalid_type"
            && i["expected"] == "string"
            && i["path"] == json!(["processDataSet", "exchanges", "exchange", 0, "meanAmount"])
    }));

    // Mistyped bundle options are rejected instead of silently ignored.
    let (code, err_rep) = run_stdin(&json!({
        "operation": "validate_document_bundle",
        "items": [{"category": "processes", "document": {}, "runProcessSemantics": "true"}],
    }));
    assert_eq!(code, 2);
    assert_eq!(err_rep["status"], "failed");
    let (code, err_rep) = run_stdin(&json!({
        "operation": "validate_document_bundle",
        "items": [{"category": "processes", "document": {}, "inventoryTriage": true}],
    }));
    assert_eq!(code, 2);
    assert_eq!(err_rep["status"], "failed");
}

fn sample_process_and_flow() -> (Value, Value) {
    let flow_uuid = "11111111-1111-4111-8111-111111111111";
    let flow_doc = json!({
        "flowDataSet": {
            "flowInformation": {
                "dataSetInformation": {
                    "common:UUID": flow_uuid,
                    "name": { "baseName": {"@xml:lang": "en", "#text": "Electricity"} }
                }
            },
            "modellingAndValidation": {
                "LCIMethod": { "typeOfDataSet": "Product flow" }
            },
            "administrativeInformation": {
                "publicationAndOwnership": { "common:dataSetVersion": "01.00.000" }
            }
        }
    });
    let proc_doc = json!({
        "processDataSet": {
            "processInformation": {
                "dataSetInformation": { "common:UUID": "22222222-2222-4222-8222-222222222222" },
                "quantitativeReference": {
                    "@type": "Reference flow(s)",
                    "referenceToReferenceFlow": "0"
                }
            },
            "exchanges": {
                "exchange": [{
                    "@dataSetInternalID": "0",
                    "exchangeDirection": "Output",
                    "meanAmount": "1",
                    "resultingAmount": "1",
                    "referenceToFlowDataSet": {
                        "@type": "flow data set",
                        "@refObjectId": flow_uuid,
                        "@version": "01.00.000",
                        "common:shortDescription": [{"@xml:lang": "en", "#text": "Electricity"}]
                    }
                }]
            }
        }
    });
    (proc_doc, flow_doc)
}

#[test]
fn process_analysis_triage_and_bundle_work_via_file_and_stdin() {
    let (proc_doc, flow_doc) = sample_process_and_flow();

    let mut file = NamedTempFile::new().unwrap();
    serde_json::to_writer(
        &mut file,
        &json!({
            "operation": "process_semantics",
            "document": proc_doc,
            "flowDocuments": [flow_doc],
        }),
    )
    .unwrap();
    let out = Command::new(tidas_bin())
        .args([
            "validate",
            "--protocol",
            "document-analysis.v1",
            file.path().to_str().unwrap(),
            "--format",
            "json",
        ])
        .output()
        .unwrap();
    assert!(out.status.success());
    let sem_rep: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(sem_rep["summary"]["analysis"]["result"]["valid"], true);

    let (code, ref_rep) = run_stdin(&json!({
        "operation": "process_flow_references",
        "document": proc_doc,
        "flowDocuments": [flow_doc],
    }));
    assert_eq!(code, 0);
    assert_eq!(ref_rep["summary"]["analysis"]["result"]["valid"], true);
    assert_eq!(ref_rep["summary"]["analysis"]["result"]["complete"], true);

    let (code, tri_rep) = run_stdin(&json!({
        "operation": "inventory_triage",
        "mode": "tidas",
        "options": { "document": proc_doc, "referenceDocuments": [flow_doc] },
    }));
    assert_eq!(code, 0);
    assert_eq!(
        tri_rep["summary"]["analysis"]["result"]["contract"],
        "inventory_triage.v1"
    );

    let (code, app_rep) = run_stdin(&json!({
        "operation": "inventory_triage",
        "mode": "apply",
        "document": { "a": 1 },
        "operations": [
            { "op": "test", "path": "/a", "value": 1 },
            { "op": "replace", "path": "/a", "value": 2 }
        ],
    }));
    assert_eq!(code, 0);
    assert_eq!(app_rep["summary"]["analysis"]["result"]["applied"], true);
    assert_eq!(app_rep["summary"]["analysis"]["result"]["document"]["a"], 2);

    let (code, bundle_rep) = run_stdin(&json!({
        "operation": "validate_document_bundle",
        "items": [{
            "category": "processes",
            "document": proc_doc,
            "runProcessSemantics": true,
            "runProcessFlowReferences": true,
            "inventoryTriage": { "mode": "tidas" }
        }],
        "flowDocuments": [flow_doc],
        "referenceDocuments": [flow_doc],
    }));
    assert_eq!(code, 0);
    let b0 = &bundle_rep["summary"]["analysis"]["results"][0];
    assert!(b0["schema"]["issues"].is_array());
    assert_eq!(b0["processSemantics"]["valid"], true);
    assert_eq!(b0["processFlowReferences"]["valid"], true);
    assert_eq!(b0["inventoryTriage"]["contract"], "inventory_triage.v1");
}

#[test]
fn document_analysis_rejects_malformed_requests_and_conflicting_flags() {
    let (code, bad_op) = run_stdin(&json!({ "operation": "nope" }));
    assert_eq!(code, 2);
    assert_eq!(bad_op["exit_class"], "data-issues");

    let conflict = Command::new(tidas_bin())
        .args([
            "validate",
            "--protocol",
            "document-analysis.v1",
            "-",
            "--schema-only",
        ])
        .output()
        .unwrap();
    assert_eq!(conflict.status.code(), Some(64));

    let missing = Command::new(tidas_bin())
        .args([
            "validate",
            "--protocol",
            "document-analysis.v1",
            "/nonexistent/tidas-analysis-request.json",
            "--format",
            "json",
        ])
        .output()
        .unwrap();
    assert_eq!(missing.status.code(), Some(74));
}

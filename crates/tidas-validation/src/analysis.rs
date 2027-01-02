//! Bounded, single-spawn document analysis protocol (`document-analysis.v1`) for
//! schema validation, Process semantics, Flow reference name checks, inventory triage,
//! and bundled contract assets.

use std::collections::BTreeSet;

use serde_json::{Map, Value, json};
use tidas_assets::{asset_fingerprint, bundled_asset};

use crate::flow_reference_name::{
    ExactFlowNameEvidence, analyze_process_flow_references, duplicate_localized_languages,
    find_process_exchange_amount_conflict,
};
use crate::inventory_triage::{
    analyze_inventory_triage, analyze_tidas_inventory_triage, apply_inventory_triage_operations,
};
use crate::process_semantics::{
    ExactFlowEvidence, ExactFlowIndex, analyze_process_semantics, analyze_process_semantics_indexed,
};
use crate::schema::{SchemaCatalog, TidasCategory};

/// Protocol identifier accepted by `tidas validate --protocol document-analysis.v1`.
pub const DOCUMENT_ANALYSIS_PROTOCOL: &str = "document-analysis.v1";

fn parse_category(value: Option<&Value>) -> Result<TidasCategory, String> {
    let raw = value
        .and_then(Value::as_str)
        .ok_or_else(|| "missing or invalid 'category' string".to_owned())?;
    TidasCategory::parse(raw).ok_or_else(|| format!("unsupported TIDAS category '{raw}'"))
}

fn pointer_segments_to_path(location: &str) -> Vec<Value> {
    if location.is_empty() || location == "<root>" {
        return Vec::new();
    }
    location
        .split('/')
        .map(|segment| {
            let decoded = segment.replace("~1", "/").replace("~0", "~");
            if !decoded.is_empty()
                && decoded.bytes().all(|b| b.is_ascii_digit())
                && (decoded == "0" || !decoded.starts_with('0'))
                && let Ok(index) = decoded.parse::<u64>()
            {
                Value::from(index)
            } else {
                Value::String(decoded)
            }
        })
        .collect()
}

fn collect_duplicate_language_issues(
    value: &Value,
    path: &mut Vec<Value>,
    issues: &mut Vec<Value>,
    duplicate_array_paths: &mut BTreeSet<String>,
) {
    match value {
        Value::Object(map) => {
            for (key, child) in map {
                path.push(Value::String(key.clone()));
                collect_duplicate_language_issues(child, path, issues, duplicate_array_paths);
                path.pop();
            }
        }
        Value::Array(items) => {
            let dups = duplicate_localized_languages(items);
            if !dups.is_empty() {
                if let Ok(key) = serde_json::to_string(path) {
                    duplicate_array_paths.insert(key);
                }
                for occ in dups {
                    let mut issue_path = path.clone();
                    issue_path.push(Value::from(occ.index as u64));
                    issue_path.push(Value::String("@xml:lang".to_owned()));
                    issues.push(json!({
                        "code": "duplicate_language_entry",
                        "path": issue_path,
                        "message": format!("Duplicate language entry for \"{}\".", occ.language),
                        "params": {
                            "validationCode": "duplicate_language_entry",
                            "language": occ.language,
                            "firstIndex": occ.first_index,
                        },
                    }));
                }
            }
            for (idx, item) in items.iter().enumerate() {
                path.push(Value::from(idx as u64));
                collect_duplicate_language_issues(item, path, issues, duplicate_array_paths);
                path.pop();
            }
        }
        _ => {}
    }
}

fn collect_exchange_amount_conflicts(document: &Value, issues: &mut Vec<Value>) {
    let Some(raw) = document
        .get("processDataSet")
        .and_then(|p| p.get("exchanges"))
        .and_then(|e| e.get("exchange"))
    else {
        return;
    };
    let check_one = |exchange: &Value, base_path: Vec<Value>, out: &mut Vec<Value>| {
        let Some(obj) = exchange.as_object() else {
            return;
        };
        if let Some(conflict) = find_process_exchange_amount_conflict(
            obj.get("meanAmount"),
            obj.get("resultingAmount"),
            obj.get("referenceToVariable"),
        ) {
            let mut path = base_path;
            path.push(Value::String("resultingAmount".to_owned()));
            out.push(json!({
                "code": conflict.code,
                "path": path,
                "message": conflict.message,
                "params": {
                    "validationCode": conflict.code,
                    "meanAmount": conflict.mean_amount,
                    "resultingAmount": conflict.resulting_amount,
                },
            }));
        }
    };
    let base = vec![
        Value::String("processDataSet".to_owned()),
        Value::String("exchanges".to_owned()),
        Value::String("exchange".to_owned()),
    ];
    match raw {
        Value::Array(items) => {
            for (idx, item) in items.iter().enumerate() {
                let mut item_path = base.clone();
                item_path.push(Value::from(idx as u64));
                check_one(item, item_path, issues);
            }
        }
        Value::Object(_) => check_one(raw, base, issues),
        _ => {}
    }
}

fn validate_single_schema(category: TidasCategory, document: &Value) -> Result<Value, String> {
    let catalog = SchemaCatalog::bundled().map_err(|err| err.to_string())?;
    let validator = catalog
        .cached_validator(category)
        .map_err(|err| err.to_string())?;

    let mut dup_issues = Vec::new();
    let mut dup_array_paths = BTreeSet::new();
    let mut walk_path = Vec::new();
    collect_duplicate_language_issues(
        document,
        &mut walk_path,
        &mut dup_issues,
        &mut dup_array_paths,
    );

    let mut issues = Vec::new();
    for raw_issue in validator.issues(document, "<document>") {
        let path = pointer_segments_to_path(&raw_issue.location);
        let keyword = raw_issue
            .context
            .get("schema_keyword")
            .and_then(Value::as_str)
            .unwrap_or("schema");
        if keyword == "uniqueItems"
            && serde_json::to_string(&path).is_ok_and(|k| dup_array_paths.contains(&k))
        {
            continue;
        }
        let mut params = Map::new();
        params.insert(
            "jsonSchemaKeyword".to_owned(),
            Value::String(keyword.to_owned()),
        );
        if let Some(sp) = raw_issue.context.get("schema_path") {
            params.insert("schemaPath".to_owned(), sp.clone());
        }
        if let Some(req) = raw_issue.context.get("required_property") {
            params.insert("requiredProperty".to_owned(), req.clone());
        }
        let mut issue_obj = Map::new();
        match keyword {
            "type" => {
                issue_obj.insert("code".to_owned(), Value::String("invalid_type".to_owned()));
                let expected = raw_issue
                    .context
                    .get("expected_type")
                    .and_then(Value::as_str);
                let received = raw_issue
                    .context
                    .get("instance_type")
                    .and_then(Value::as_str);
                if let Some(exp) = expected {
                    issue_obj.insert("expected".to_owned(), Value::String(exp.to_owned()));
                }
                let message = match (expected, received) {
                    (Some(exp), Some(rec)) => {
                        format!("Invalid input: expected {exp}, received {rec}")
                    }
                    _ => raw_issue.message.clone(),
                };
                issue_obj.insert("message".to_owned(), Value::String(message));
            }
            "enum" => {
                issue_obj.insert("code".to_owned(), Value::String("invalid_value".to_owned()));
                issue_obj.insert("message".to_owned(), Value::String(raw_issue.message));
            }
            _ => {
                issue_obj.insert("code".to_owned(), Value::String(raw_issue.issue_code));
                issue_obj.insert("message".to_owned(), Value::String(raw_issue.message));
            }
        }
        issue_obj.insert("path".to_owned(), Value::Array(path));
        issue_obj.insert("params".to_owned(), Value::Object(params));
        issues.push(Value::Object(issue_obj));
    }

    if category == TidasCategory::Processes {
        collect_exchange_amount_conflicts(document, &mut issues);
    }
    issues.extend(dup_issues);
    Ok(json!({
        "ok": issues.is_empty(),
        "issues": issues,
    }))
}

fn extract_flow_evidence(raw_docs: &[Value]) -> Vec<ExactFlowEvidence> {
    let mut out = Vec::new();
    for item in raw_docs {
        if let Ok(parsed) = serde_json::from_value::<ExactFlowEvidence>(item.clone())
            && !parsed.uuid.trim().is_empty()
            && !parsed.version.trim().is_empty()
        {
            out.push(parsed);
            continue;
        }
        let Some(root) = item.get("flowDataSet").and_then(Value::as_object) else {
            continue;
        };
        let uuid = root
            .get("flowInformation")
            .and_then(|i| i.get("dataSetInformation"))
            .and_then(|d| d.get("common:UUID"))
            .and_then(Value::as_str)
            .map_or_default(str::trim);
        let version = root
            .get("administrativeInformation")
            .and_then(|a| a.get("publicationAndOwnership"))
            .and_then(|p| p.get("common:dataSetVersion"))
            .and_then(Value::as_str)
            .map_or_default(str::trim);
        let flow_type = root
            .get("modellingAndValidation")
            .and_then(|m| m.get("LCIMethod"))
            .and_then(|l| l.get("typeOfDataSet"))
            .and_then(Value::as_str)
            .map_or_default(str::trim);
        if !uuid.is_empty() && !version.is_empty() {
            out.push(ExactFlowEvidence {
                uuid: uuid.to_owned(),
                version: version.to_owned(),
                r#type: flow_type.to_owned(),
                content_hash: None,
            });
        }
    }
    out
}

fn extract_flow_name_evidence(raw_docs: &[Value]) -> Vec<ExactFlowNameEvidence> {
    let mut out = Vec::new();
    for item in raw_docs {
        if item.get("document").is_some_and(Value::is_object)
            && let Ok(parsed) = serde_json::from_value::<ExactFlowNameEvidence>(item.clone())
            && !parsed.uuid.trim().is_empty()
            && !parsed.version.trim().is_empty()
        {
            out.push(parsed);
            continue;
        }
        let Some(root) = item.get("flowDataSet").and_then(Value::as_object) else {
            continue;
        };
        let uuid = root
            .get("flowInformation")
            .and_then(|i| i.get("dataSetInformation"))
            .and_then(|d| d.get("common:UUID"))
            .and_then(Value::as_str)
            .map_or_default(str::trim);
        let version = root
            .get("administrativeInformation")
            .and_then(|a| a.get("publicationAndOwnership"))
            .and_then(|p| p.get("common:dataSetVersion"))
            .and_then(Value::as_str)
            .map_or_default(str::trim);
        if !uuid.is_empty() && !version.is_empty() {
            out.push(ExactFlowNameEvidence {
                uuid: uuid.to_owned(),
                version: version.to_owned(),
                document: item.clone(),
            });
        }
    }
    out
}

fn run_validate_schema_op(request: &Map<String, Value>) -> Result<Value, String> {
    let items = request
        .get("items")
        .and_then(Value::as_array)
        .ok_or_else(|| "validate_schema requires an 'items' array".to_owned())?;
    let mut results = Vec::with_capacity(items.len());
    for (idx, item) in items.iter().enumerate() {
        let obj = item
            .as_object()
            .ok_or_else(|| format!("items[{idx}] must be an object"))?;
        let category = parse_category(obj.get("category"))?;
        let document = obj
            .get("document")
            .ok_or_else(|| format!("items[{idx}] is missing 'document'"))?;
        results.push(validate_single_schema(category, document)?);
    }
    Ok(json!({
        "protocol": DOCUMENT_ANALYSIS_PROTOCOL,
        "operation": "validate_schema",
        "results": results,
    }))
}

fn run_process_semantics_op(request: &Map<String, Value>) -> Result<Value, String> {
    let document = request
        .get("document")
        .ok_or_else(|| "process_semantics requires 'document'".to_owned())?;
    let raw_flows = request
        .get("flowDocuments")
        .and_then(Value::as_array)
        .map_or(&[][..], Vec::as_slice);
    let evidence = extract_flow_evidence(raw_flows);
    let result = analyze_process_semantics(document, &evidence);
    Ok(json!({
        "protocol": DOCUMENT_ANALYSIS_PROTOCOL,
        "operation": "process_semantics",
        "result": result,
    }))
}

fn run_process_flow_references_op(request: &Map<String, Value>) -> Result<Value, String> {
    let document = request
        .get("document")
        .ok_or_else(|| "process_flow_references requires 'document'".to_owned())?;
    let raw_flows = request
        .get("flowDocuments")
        .and_then(Value::as_array)
        .map_or(&[][..], Vec::as_slice);
    let evidence = extract_flow_name_evidence(raw_flows);
    let result = analyze_process_flow_references(document, &evidence);
    Ok(json!({
        "protocol": DOCUMENT_ANALYSIS_PROTOCOL,
        "operation": "process_flow_references",
        "result": result,
    }))
}

fn run_inventory_triage_op(request: &Map<String, Value>) -> Result<Value, String> {
    let mode = request.get("mode").and_then(Value::as_str).ok_or_else(|| {
        "inventory_triage requires 'mode' (normalized | tidas | apply)".to_owned()
    })?;
    let result = match mode {
        "normalized" => {
            let input = request
                .get("input")
                .ok_or_else(|| "inventory_triage normalized mode requires 'input'".to_owned())?;
            analyze_inventory_triage(input)?
        }
        "tidas" => {
            let options = request
                .get("options")
                .ok_or_else(|| "inventory_triage tidas mode requires 'options'".to_owned())?;
            analyze_tidas_inventory_triage(options)?
        }
        "apply" => {
            let document = request
                .get("document")
                .ok_or_else(|| "inventory_triage apply mode requires 'document'".to_owned())?;
            let operations = request
                .get("operations")
                .and_then(Value::as_array)
                .ok_or_else(|| {
                    "inventory_triage apply mode requires an 'operations' array".to_owned()
                })?;
            apply_inventory_triage_operations(document, operations)
        }
        _ => return Err(format!("unsupported inventory_triage mode '{mode}'")),
    };
    Ok(json!({
        "protocol": DOCUMENT_ANALYSIS_PROTOCOL,
        "operation": "inventory_triage",
        "mode": mode,
        "result": result,
    }))
}

fn run_contract_pack_op(request: &Map<String, Value>) -> Result<Value, String> {
    let category = parse_category(request.get("category"))?;
    let include: BTreeSet<&str> = match request.get("include") {
        None => BTreeSet::from(["schema", "methodology"]),
        Some(Value::Array(items)) => {
            let mut set = BTreeSet::new();
            for item in items {
                let name = item
                    .as_str()
                    .ok_or_else(|| "contract_pack 'include' entries must be strings".to_owned())?;
                if !matches!(name, "schema" | "methodology") {
                    return Err(format!("unsupported contract_pack component '{name}'"));
                }
                set.insert(name);
            }
            set
        }
        Some(_) => return Err("contract_pack 'include' must be an array".to_owned()),
    };
    let schema_path = format!("assets/tidas/schemas/tidas_{}.json", category.as_str());
    let methodology_path = format!(
        "assets/tidas/methodologies/tidas_{}.yaml",
        category.as_str()
    );
    let schema_text = if include.contains("schema") {
        let asset = bundled_asset(&schema_path)
            .ok_or_else(|| format!("missing bundled schema asset {schema_path}"))?;
        Some(
            std::str::from_utf8(asset.bytes)
                .map_err(|err| format!("invalid UTF-8 in {schema_path}: {err}"))?
                .to_owned(),
        )
    } else {
        None
    };
    let methodology_text = if include.contains("methodology") {
        match bundled_asset(&methodology_path) {
            Some(asset) => Some(
                std::str::from_utf8(asset.bytes)
                    .map_err(|err| format!("invalid UTF-8 in {methodology_path}: {err}"))?
                    .to_owned(),
            ),
            None => None,
        }
    } else {
        None
    };
    let fingerprint = asset_fingerprint().map_err(|err| err.to_string())?;
    Ok(json!({
        "protocol": DOCUMENT_ANALYSIS_PROTOCOL,
        "operation": "contract_pack",
        "result": {
            "category": category.as_str(),
            "assetFingerprint": fingerprint,
            "schemaPath": schema_text.as_ref().map(|_| schema_path.as_str()),
            "schemaText": schema_text,
            "methodologyPath": methodology_text.as_ref().map(|_| methodology_path.as_str()),
            "methodologyText": methodology_text,
        },
    }))
}

fn run_bundle_triage(
    idx: usize,
    triage_spec: &Map<String, Value>,
    document: &Value,
    shared_refs: &[Value],
) -> Result<Value, String> {
    let mode = triage_spec
        .get("mode")
        .and_then(Value::as_str)
        .ok_or_else(|| format!("items[{idx}].inventoryTriage requires 'mode'"))?;
    match mode {
        "normalized" => {
            let payload = triage_spec.get("payload").ok_or_else(|| {
                format!("items[{idx}].inventoryTriage normalized mode requires 'payload'")
            })?;
            analyze_inventory_triage(payload)
        }
        "tidas" => {
            let mut opts = triage_spec
                .get("payload")
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default();
            opts.entry("document".to_owned())
                .or_insert_with(|| document.clone());
            if !opts.contains_key("referenceDocuments") && !shared_refs.is_empty() {
                opts.insert(
                    "referenceDocuments".to_owned(),
                    Value::Array(shared_refs.to_vec()),
                );
            }
            analyze_tidas_inventory_triage(&Value::Object(opts))
        }
        _ => Err(format!(
            "items[{idx}].inventoryTriage unsupported mode '{mode}'"
        )),
    }
}

fn run_validate_document_bundle_op(request: &Map<String, Value>) -> Result<Value, String> {
    let items = request
        .get("items")
        .and_then(Value::as_array)
        .ok_or_else(|| "validate_document_bundle requires an 'items' array".to_owned())?;
    let shared_flows = request
        .get("flowDocuments")
        .and_then(Value::as_array)
        .map_or(&[][..], Vec::as_slice);
    let shared_refs = request
        .get("referenceDocuments")
        .and_then(Value::as_array)
        .map_or(&[][..], Vec::as_slice);

    let flow_source: Vec<Value> = if shared_flows.is_empty() {
        shared_refs.to_vec()
    } else {
        shared_flows.to_vec()
    };
    let flow_evidence = extract_flow_evidence(&flow_source);
    let flow_index = ExactFlowIndex::new(&flow_evidence);
    let flow_name_evidence = extract_flow_name_evidence(&flow_source);

    let mut results = Vec::with_capacity(items.len());
    for (idx, item) in items.iter().enumerate() {
        let obj = item
            .as_object()
            .ok_or_else(|| format!("items[{idx}] must be an object"))?;
        let category = parse_category(obj.get("category"))?;
        let document = obj
            .get("document")
            .ok_or_else(|| format!("items[{idx}] is missing 'document'"))?;
        let mut entry = Map::new();
        entry.insert(
            "schema".to_owned(),
            validate_single_schema(category, document)?,
        );
        let run_semantics = match obj.get("runProcessSemantics") {
            None => false,
            Some(Value::Bool(b)) => *b,
            Some(_) => {
                return Err(format!(
                    "items[{idx}].runProcessSemantics must be a boolean"
                ));
            }
        };
        if run_semantics && category == TidasCategory::Processes {
            let sem = analyze_process_semantics_indexed(document, &flow_index);
            entry.insert(
                "processSemantics".to_owned(),
                serde_json::to_value(sem).map_err(|err| err.to_string())?,
            );
        }
        let run_flow_refs = match obj.get("runProcessFlowReferences") {
            None => false,
            Some(Value::Bool(b)) => *b,
            Some(_) => {
                return Err(format!(
                    "items[{idx}].runProcessFlowReferences must be a boolean"
                ));
            }
        };
        if run_flow_refs && category == TidasCategory::Processes {
            let refs = analyze_process_flow_references(document, &flow_name_evidence);
            entry.insert(
                "processFlowReferences".to_owned(),
                serde_json::to_value(refs).map_err(|err| err.to_string())?,
            );
        }
        match obj.get("inventoryTriage") {
            None | Some(Value::Null) => {}
            Some(Value::Object(triage_spec)) => {
                let triage_val = run_bundle_triage(idx, triage_spec, document, shared_refs)?;
                entry.insert("inventoryTriage".to_owned(), triage_val);
            }
            Some(_) => {
                return Err(format!(
                    "items[{idx}].inventoryTriage must be a JSON object"
                ));
            }
        }
        results.push(Value::Object(entry));
    }

    Ok(json!({
        "protocol": DOCUMENT_ANALYSIS_PROTOCOL,
        "operation": "validate_document_bundle",
        "results": results,
    }))
}

/// Dispatch one `document-analysis.v1` JSON request and return the structured JSON response.
///
/// # Errors
///
/// Returns an error message when the request envelope is malformed, selects an unsupported
/// operation or category, or fails a contract-level precondition.
pub fn run_document_analysis(request: &Value) -> Result<Value, String> {
    let obj = request
        .as_object()
        .ok_or_else(|| "document-analysis.v1 request must be a JSON object".to_owned())?;
    let operation = obj
        .get("operation")
        .and_then(Value::as_str)
        .ok_or_else(|| "document-analysis.v1 request requires an 'operation' string".to_owned())?;
    match operation {
        "validate_schema" => run_validate_schema_op(obj),
        "process_semantics" => run_process_semantics_op(obj),
        "process_flow_references" => run_process_flow_references_op(obj),
        "inventory_triage" => run_inventory_triage_op(obj),
        "contract_pack" => run_contract_pack_op(obj),
        "validate_document_bundle" => run_validate_document_bundle_op(obj),
        _ => Err(format!(
            "unsupported document-analysis.v1 operation '{operation}'"
        )),
    }
}

//! Operation construction and atomic, two-pass application.

use std::collections::HashMap;

use serde_json::{Value, json};

use super::{rows, string};
use crate::flow_reference_name::json_values_equal;

pub(super) fn ancestor(parent: &str, path: &str) -> bool {
    path.strip_prefix(parent)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

pub(super) fn test(path: &str, value: &Value) -> Value {
    json!({"op":"test", "path":path, "value":value})
}

// Only equal tests can be collapsed. Distinct preimages on the same path
// must both survive so that contradictory evidence fails closed.
pub(super) fn dedupe(ops: Vec<Value>) -> Vec<Value> {
    let mut seen = HashMap::<String, Vec<usize>>::new();
    let mut result: Vec<Value> = Vec::with_capacity(ops.len());
    for mut op in ops {
        if op["op"] == "test" {
            let indices = seen.entry(string(&op["path"]).to_owned()).or_default();
            if indices
                .iter()
                .any(|&i| json_values_equal(&result[i]["value"], &op["value"]))
            {
                continue;
            }
            indices.push(result.len());
        }
        if let Some(fields) = op.as_object_mut() {
            fields.retain(|k, _| matches!(k.as_str(), "op" | "path" | "value"));
        }
        result.push(op);
    }
    result
}

pub(super) fn reference_path(row: &Value) -> String {
    row["flowReferencePointer"].as_str().map_or_else(
        || format!("{}/referenceToFlowDataSet", string(&row["pointer"])),
        str::to_owned,
    )
}

pub(super) fn exchange_preimages(row: &Value) -> Vec<Value> {
    let mut ops = rows(&row["contextPreimages"]).to_vec();
    let path = string(&row["pointer"]);
    ops.extend([
        test(
            &format!("{path}/@dataSetInternalID"),
            row.get("rawId").unwrap_or(&row["id"]),
        ),
        test(&reference_path(row), &row["flowReference"]),
        test(&format!("{path}/exchangeDirection"), &row["direction"]),
    ]);
    for key in ["meanAmount", "resultingAmount"] {
        if let Some(value) = row.get(key) {
            ops.push(test(&format!("{path}/{key}"), value));
        }
    }
    dedupe(ops)
}

// serde_json resolves array indices and decodes ~0 and ~1, but accepts
// unknown escapes and the empty root pointer. Neither is valid here.
// No escaped slash or tilde can decode to one of the forbidden names.
fn valid_pointer(path: &str) -> bool {
    path.starts_with('/')
        && path.split('/').all(|part| {
            !matches!(part, "__proto__" | "constructor" | "prototype")
                && part
                    .split('~')
                    .skip(1)
                    .all(|suffix| suffix.starts_with(['0', '1']))
        })
}

fn failure(reason: &str, index: usize, path: &str) -> Value {
    json!({"applied":false,"reason":reason,"failedOperationIndex":index,"path":path})
}

/// Validate all operations against the original document, then recheck tests
/// in sequence on a private copy. A failure never exposes intermediate writes.
#[must_use]
pub fn apply_inventory_triage_operations(document: &Value, operations: &[Value]) -> Value {
    if operations.is_empty() {
        return json!({"applied":false,"reason":"empty_operations","failedOperationIndex":-1,"path":""});
    }
    let mut tested = Vec::new();
    for (i, op) in operations.iter().enumerate() {
        let path = string(&op["path"]);
        if !matches!(op["op"].as_str(), Some("test" | "replace")) {
            return failure("unsupported_operation", i, path);
        }
        if !valid_pointer(path) {
            return failure("invalid_pointer", i, path);
        }
        let Some(target) = document.pointer(path) else {
            return failure("path_missing", i, path);
        };
        if op["op"] == "test" {
            if op
                .get("value")
                .is_none_or(|value| !json_values_equal(target, value))
            {
                return failure("preimage_mismatch", i, path);
            }
            tested.push(path);
        } else if !tested.iter().any(|&parent| ancestor(parent, path)) {
            return failure("missing_preimage", i, path);
        } else if op.get("value").is_none() {
            return failure("unsupported_operation", i, path);
        }
    }
    let mut copy = document.clone();
    let mut count = 0;
    for (i, op) in operations.iter().enumerate() {
        let path = string(&op["path"]);
        let target = copy.pointer_mut(path);
        if op["op"] == "test" {
            if target.is_none_or(|value| !json_values_equal(value, &op["value"])) {
                return failure("preimage_mismatch", i, path);
            }
        } else if let Some(slot) = target {
            slot.clone_from(&op["value"]);
            count += 1;
        } else {
            return failure("path_missing", i, path);
        }
    }
    let mut success = json!({"applied":true,"appliedOperations":count});
    success["document"] = copy;
    success
}

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use tidas_runtime::sha256_hex;

use crate::ConversionError;

pub const EILCD_PROJECTION_RECOVERY_SCHEMA_V1: &str = "tidas.eilcd-projection-recovery.v1";

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ProjectionRestorationV1 {
    pub path: String,
    pub original: Value,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct EilcdProjectionRecoveryV1 {
    pub schema_version: String,
    pub source_semantic_sha256: String,
    pub adaptations: BTreeMap<String, u64>,
    pub restorations: Vec<ProjectionRestorationV1>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EilcdProjectionV1 {
    pub document: Value,
    pub recovery: Option<EilcdProjectionRecoveryV1>,
}

/// Projects the TIDAS representation onto the stricter eILCD XML surface.
///
/// TIDAS remains the source representation. Every changed fragment is retained in a
/// deterministic recovery contract instead of being silently discarded.
pub fn project_tidas_to_eilcd(
    document: &Value,
    category: &str,
) -> Result<EilcdProjectionV1, ConversionError> {
    let mut projected = document.clone();
    let source_semantic_sha256 = semantic_sha256(document)?;
    let mut builder = RecoveryBuilder::default();
    adapt_value(&mut projected, "", category, &mut builder);
    let recovery = (!builder.restorations.is_empty()).then(|| EilcdProjectionRecoveryV1 {
        schema_version: EILCD_PROJECTION_RECOVERY_SCHEMA_V1.to_owned(),
        source_semantic_sha256,
        adaptations: builder.adaptations,
        restorations: builder
            .restorations
            .into_iter()
            .map(|(path, original)| ProjectionRestorationV1 { path, original })
            .collect(),
    });
    Ok(EilcdProjectionV1 {
        document: projected,
        recovery,
    })
}

pub fn restore_tidas_projection(
    document: &mut Value,
    recovery: &EilcdProjectionRecoveryV1,
) -> Result<(), ConversionError> {
    if recovery.schema_version != EILCD_PROJECTION_RECOVERY_SCHEMA_V1 {
        return Err(ConversionError::UnsupportedProjectionRecovery(
            recovery.schema_version.clone(),
        ));
    }
    let restored_paths: BTreeSet<&str> = recovery
        .restorations
        .iter()
        .map(|item| item.path.as_str())
        .collect();
    for restoration in &recovery.restorations {
        set_pointer(document, &restoration.path, restoration.original.clone())?;
        cleanup_synthesized_rename_target(document, &restoration.path, recovery, &restored_paths);
    }
    let actual = semantic_sha256(document)?;
    if actual != recovery.source_semantic_sha256 {
        return Err(ConversionError::ProjectionRecoveryMismatch {
            expected: recovery.source_semantic_sha256.clone(),
            actual,
        });
    }
    Ok(())
}

fn cleanup_synthesized_rename_target(
    document: &mut Value,
    restored_path: &str,
    recovery: &EilcdProjectionRecoveryV1,
    restored_paths: &BTreeSet<&str>,
) {
    const RENAMES: [(&str, &str, &str); 3] = [
        (
            "map-process-exchange-data-source",
            "/referenceToDataSource",
            "referencesToDataSource",
        ),
        (
            "map-process-time-description",
            "/timeRepresentativenessDescription",
            "common:timeRepresentativenessDescription",
        ),
        (
            "map-lifecycle-model-flow-properties",
            "/flowProperties",
            "functionalUnitFlowProperties",
        ),
    ];
    for (rule, suffix, synthesized_key) in RENAMES {
        if !recovery.adaptations.contains_key(rule) {
            continue;
        }
        let Some(parent_path) = restored_path.strip_suffix(suffix) else {
            continue;
        };
        let target_path = join_pointer(parent_path, &escape_pointer(synthesized_key));
        if !restored_paths.contains(target_path.as_str()) {
            remove_pointer_key(document, parent_path, synthesized_key);
        }
    }
}

/// XML has no JSON scalar/object type tags. Apply only the Process shapes that
/// the TIDAS schema requires, with or without a recovery sidecar. Call this
/// after verifying any sidecar hash so a type repair cannot hide an XML edit.
pub(crate) fn restore_process_schema_types(document: &mut Value) {
    if let Some(time) = document
        .pointer_mut("/processDataSet/processInformation/time")
        .and_then(Value::as_object_mut)
    {
        for field in ["common:referenceYear", "common:dataSetValidUntil"] {
            if let Some(year) = time.get_mut(field) {
                let parsed = year.as_str().and_then(|text| text.parse::<i64>().ok());
                if let Some(parsed) = parsed {
                    *year = Value::Number(parsed.into());
                }
            }
        }
    }
    if let Some(method @ Value::Null) =
        document.pointer_mut("/processDataSet/modellingAndValidation/LCIMethodAndAllocation")
    {
        *method = Value::Object(Map::new());
    }
    if let Some(exchange) = document.pointer_mut("/processDataSet/exchanges/exchange")
        && exchange.is_object()
    {
        let single = std::mem::replace(exchange, Value::Null);
        *exchange = Value::Array(vec![single]);
    }
    restore_classification_class_arrays(
        document,
        "/processDataSet/processInformation/dataSetInformation/classificationInformation/common:classification",
    );
}

/// Apply schema-required `LifeCycleModel` JSON types lost by XML parsing
/// (integer `referenceToReferenceProcess` and array `common:class`), always
/// after verifying any recovery sidecar hash.
pub(crate) fn restore_lifecycle_model_schema_types(document: &mut Value) {
    if let Some(reference) = document.pointer_mut(
        "/lifeCycleModelDataSet/lifeCycleModelInformation/quantitativeReference/referenceToReferenceProcess",
    ) && let Some(parsed) = reference.as_str().and_then(|text| text.parse::<i64>().ok())
    {
        *reference = Value::Number(parsed.into());
    }
    restore_classification_class_arrays(
        document,
        "/lifeCycleModelDataSet/lifeCycleModelInformation/dataSetInformation/classificationInformation/common:classification",
    );
}

/// A single eILCD child loses its array container. Only wrap the two
/// required Flow member lists, after verifying any recovery sidecar.
pub(crate) fn restore_flow_schema_types(document: &mut Value) {
    let Some(info) = document
        .pointer_mut("/flowDataSet/flowInformation/dataSetInformation/classificationInformation")
    else {
        return;
    };
    wrap_singleton_object(info.pointer_mut("/common:elementaryFlowCategorization/common:category"));
    restore_classification_class_arrays(info, "/common:classification");
}

fn wrap_singleton_object(member: Option<&mut Value>) {
    if let Some(value @ Value::Object(_)) = member {
        let single = value.take();
        *value = Value::Array(vec![single]);
    }
}

fn restore_classification_class_arrays(document: &mut Value, pointer: &str) {
    let Some(classifications) = document.pointer_mut(pointer) else {
        return;
    };
    let wrap = |object: &mut Map<String, Value>| {
        wrap_singleton_object(object.get_mut("common:class"));
    };
    match classifications {
        Value::Object(object) => wrap(object),
        Value::Array(items) => {
            for item in items.iter_mut().filter_map(Value::as_object_mut) {
                wrap(item);
            }
        }
        _ => {}
    }
}

/// Normalizes a TIDAS/eILCD JSON document for cross-format semantic comparison:
/// sorts object keys, maps empty objects to `null`, unwraps singleton arrays,
/// stringifies booleans and numbers, and canonicalizes `.xml` `@uri` suffixes
/// to `.json`.
#[must_use]
pub fn normalize_semantic_value(value: Value) -> Value {
    normalize(value, None)
}

pub(crate) fn semantic_sha256(document: &Value) -> Result<String, ConversionError> {
    let normalized = normalize_semantic_value(document.clone());
    let bytes = serde_json::to_vec(&normalized)?;
    Ok(sha256_hex(bytes))
}

#[derive(Default)]
struct RecoveryBuilder {
    restorations: BTreeMap<String, Value>,
    adaptations: BTreeMap<String, u64>,
    suppressed_prefixes: Vec<String>,
}

impl RecoveryBuilder {
    fn record(&mut self, path: &str, original: &Value, rule: &str) {
        self.record_entry(path, original);
        self.increment(rule);
    }

    fn record_entry(&mut self, path: &str, original: &Value) {
        if self
            .suppressed_prefixes
            .iter()
            .any(|prefix| is_same_or_ancestor(prefix, path))
            || self
                .restorations
                .keys()
                .any(|existing| is_same_or_ancestor(existing, path))
        {
            return;
        }
        let descendants: Vec<String> = self
            .restorations
            .keys()
            .filter(|existing| is_same_or_ancestor(path, existing))
            .cloned()
            .collect();
        let mut reconstructed = original.clone();
        for descendant_path in descendants {
            if let Some(descendant_original) = self.restorations.remove(&descendant_path) {
                let relative = descendant_path.strip_prefix(path).unwrap_or_default();
                set_pointer(&mut reconstructed, relative, descendant_original)
                    .expect("a descendant recovery path must fit its recorded ancestor");
            }
        }
        self.restorations.insert(path.to_owned(), reconstructed);
    }

    fn suppress(&mut self, path: String) {
        self.suppressed_prefixes.push(path);
    }

    fn increment(&mut self, rule: &str) {
        *self.adaptations.entry(rule.to_owned()).or_default() += 1;
    }
}

fn adapt_value(value: &mut Value, path: &str, category: &str, recovery: &mut RecoveryBuilder) {
    match value {
        Value::Object(object) => adapt_object(object, path, category, recovery),
        Value::Array(items) => {
            if items.len() == 1
                && let Some(text) = items[0].as_str()
            {
                let projected = project_xml_text(text);
                if projected.is_empty() || projected != text {
                    recovery.record(
                        path,
                        &Value::Array(items.clone()),
                        "normalize-xml-character-data",
                    );
                    items[0] = if projected.is_empty() {
                        Value::Null
                    } else {
                        Value::String(projected)
                    };
                }
                return;
            }
            for (index, child) in items.iter_mut().enumerate() {
                let child_path = join_pointer(path, &index.to_string());
                if let Some(text) = child.as_str() {
                    let projected = project_xml_text(text);
                    if projected.is_empty() || projected != text {
                        recovery.record(&child_path, child, "normalize-xml-character-data");
                        *child = if projected.is_empty() {
                            Value::Null
                        } else {
                            Value::String(projected)
                        };
                    }
                } else {
                    adapt_value(child, &child_path, category, recovery);
                }
            }
        }
        _ => {}
    }
}

fn adapt_object(
    object: &mut Map<String, Value>,
    path: &str,
    category: &str,
    recovery: &mut RecoveryBuilder,
) {
    if category == "processes"
        && is_process_exchange_object(path)
        && object.contains_key("referenceToDataSource")
    {
        let source_path = join_pointer(path, "referenceToDataSource");
        let original = object
            .get("referenceToDataSource")
            .expect("key exists")
            .clone();
        recovery.record(&source_path, &original, "map-process-exchange-data-source");
        let target_path = join_pointer(path, "referencesToDataSource");
        if let Some(existing_target) = object.get("referencesToDataSource").cloned() {
            recovery.record_entry(&target_path, &existing_target);
        } else {
            recovery.suppress(target_path);
        }
        if let Some(value) = object.remove("referenceToDataSource") {
            let mut wrapper = Map::new();
            wrapper.insert("referenceToDataSource".to_owned(), value);
            object.insert("referencesToDataSource".to_owned(), Value::Object(wrapper));
        }
    }
    adapt_reference_uri(object, path, recovery);
    merge_duplicate_languages(object, path, recovery);

    match category {
        "processes" => adapt_process_object(object, path, recovery),
        "flows" => adapt_flow_object(object, path, recovery),
        "lciamethods" => adapt_lcia_method_object(object, path, recovery),
        "lifecyclemodels" => adapt_lifecycle_model_object(object, path, recovery),
        "sources" => adapt_source_object(object, path, recovery),
        _ => {}
    }

    let extension_keys: Vec<String> = object
        .keys()
        .filter(|key| key.starts_with("tidasimport:") || key.starts_with("unmatched:"))
        .cloned()
        .collect();
    for key in extension_keys {
        remove_key(
            object,
            path,
            &key,
            "omit-unbound-extension-element",
            recovery,
        );
    }

    let empty_array_keys: Vec<String> = object
        .iter()
        .filter(|(_, value)| value.as_array().is_some_and(Vec::is_empty))
        .map(|(key, _)| key.clone())
        .collect();
    for key in empty_array_keys {
        remove_key(object, path, &key, "omit-empty-array", recovery);
    }
    adapt_object_strings(object, path, recovery);

    remove_empty_optional_children(object, path, recovery);
    let keys: Vec<String> = object.keys().cloned().collect();
    for key in keys {
        if let Some(child) = object.get_mut(&key) {
            adapt_value(
                child,
                &join_pointer(path, &escape_pointer(&key)),
                category,
                recovery,
            );
        }
    }
    remove_empty_optional_children(object, path, recovery);
}

fn adapt_object_strings(
    object: &mut Map<String, Value>,
    path: &str,
    recovery: &mut RecoveryBuilder,
) {
    let normalized_attr_keys: Vec<String> = object
        .iter()
        .filter_map(|(key, value)| {
            let text = value.as_str()?;
            (key.starts_with('@') && text != normalize_xml_attr(text)).then(|| key.clone())
        })
        .collect();
    for key in normalized_attr_keys {
        let field_path = join_pointer(path, &escape_pointer(&key));
        let original = object.get(&key).expect("key exists").clone();
        recovery.record(&field_path, &original, "normalize-xml-attribute-whitespace");
        if let Some(text) = original.as_str() {
            object.insert(key, Value::String(normalize_xml_attr(text)));
        }
    }
    if object.get("#text").is_some_and(is_empty_scalar) {
        remove_key(object, path, "#text", "omit-empty-text", recovery);
    }
    let normalized_text_keys: Vec<String> = object
        .iter()
        .filter_map(|(key, value)| {
            let text = value.as_str()?;
            if key.starts_with('@') {
                return None;
            }
            let projected = project_xml_text(text);
            (projected.is_empty() || text != projected).then(|| key.clone())
        })
        .collect();
    for key in normalized_text_keys {
        let field_path = join_pointer(path, &escape_pointer(&key));
        let original = object.get(&key).expect("key exists").clone();
        recovery.record(&field_path, &original, "normalize-xml-character-data");
        if let Some(text) = original.as_str() {
            let projected = project_xml_text(text);
            object.insert(
                key,
                if projected.is_empty() {
                    Value::Null
                } else {
                    Value::String(projected)
                },
            );
        }
    }
}

fn adapt_reference_uri(
    object: &mut Map<String, Value>,
    path: &str,
    recovery: &mut RecoveryBuilder,
) {
    let Some(uri) = object.get("@uri").and_then(Value::as_str) else {
        return;
    };
    let Some(prefix) = uri.strip_suffix(".json") else {
        return;
    };
    let field_path = join_pointer(path, "@uri");
    recovery.record(
        &field_path,
        object.get("@uri").expect("URI exists"),
        "map-tidas-reference-uri",
    );
    object.insert("@uri".to_owned(), Value::String(format!("{prefix}.xml")));
}

fn merge_duplicate_languages(
    object: &mut Map<String, Value>,
    path: &str,
    recovery: &mut RecoveryBuilder,
) {
    let keys: Vec<String> = object.keys().cloned().collect();
    for key in keys {
        // Process XSD permits repeated functionalUnitOrOther elements without
        // language uniqueness. Each fragment has its own 500-character limit;
        // joining them can invalidate valid input and erase fragment metadata.
        if path == "/processDataSet/processInformation/quantitativeReference"
            && key == "functionalUnitOrOther"
        {
            continue;
        }
        let Some(Value::Array(items)) = object.get(&key) else {
            continue;
        };
        let mut counts = BTreeMap::<String, usize>::new();
        for item in items {
            if let Some(language) = item.get("@xml:lang").and_then(Value::as_str) {
                *counts.entry(language.to_owned()).or_default() += 1;
            }
        }
        if !counts.values().any(|count| *count > 1) {
            continue;
        }
        let field_path = join_pointer(path, &escape_pointer(&key));
        recovery.record(
            &field_path,
            object.get(&key).expect("key exists"),
            "merge-localized-language",
        );
        let mut merged = Vec::<Value>::new();
        let mut positions = BTreeMap::<String, usize>::new();
        for item in items {
            let Some(language) = item.get("@xml:lang").and_then(Value::as_str) else {
                merged.push(item.clone());
                continue;
            };
            if let Some(position) = positions.get(language).copied() {
                let existing = &mut merged[position];
                let left = existing
                    .get("#text")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_owned();
                let right = item
                    .get("#text")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_owned();
                if let Some(existing_object) = existing.as_object_mut() {
                    existing_object.insert(
                        "#text".to_owned(),
                        Value::String(match (left.is_empty(), right.is_empty()) {
                            (true, _) => right,
                            (_, true) => left,
                            _ => format!("{left}\n\n{right}"),
                        }),
                    );
                }
            } else {
                positions.insert(language.to_owned(), merged.len());
                merged.push(item.clone());
            }
        }
        object.insert(key, Value::Array(merged));
    }
}

fn adapt_process_object(
    object: &mut Map<String, Value>,
    path: &str,
    recovery: &mut RecoveryBuilder,
) {
    // eILCD ExchangesType has no count attribute. Keep only the legacy
    // attribute in recovery so the hash still checks the exchange list.
    if path == "/processDataSet/exchanges" {
        remove_key(
            object,
            path,
            "@numberOfExchanges",
            "omit-process-exchange-count",
            recovery,
        );
    }
    // XML text and empty elements do not retain JSON number/object types.
    // Restore those types only after checking the projected XML against the
    // source semantic hash. A type-only recovery entry here would overwrite
    // an edited year or recreate a deleted method before that integrity check.
    if path.ends_with("/processInformation/time")
        && object.contains_key("timeRepresentativenessDescription")
    {
        let source_path = join_pointer(path, "timeRepresentativenessDescription");
        let original = object
            .get("timeRepresentativenessDescription")
            .expect("key exists")
            .clone();
        recovery.record(&source_path, &original, "map-process-time-description");
        let target_path = join_pointer(path, "common:timeRepresentativenessDescription");
        if let Some(existing_target) = object
            .get("common:timeRepresentativenessDescription")
            .cloned()
        {
            recovery.record_entry(&target_path, &existing_target);
        } else {
            recovery.suppress(target_path);
        }
        if let Some(value) = object.remove("timeRepresentativenessDescription") {
            object.insert("common:timeRepresentativenessDescription".to_owned(), value);
        }
    }
    if is_process_exchange_object(path) {
        remove_key(
            object,
            path,
            "quantitativeReference",
            "omit-tidas-process-extension",
            recovery,
        );
    }
    for key in [
        "LCIAResult",
        "generatedFromLifecycleModel",
        "flowProperties",
        "common:reviewDetails",
        "reviewDetails",
    ] {
        remove_key(object, path, key, "omit-tidas-process-extension", recovery);
    }
    if object.contains_key("variableParameter")
        && object
            .get("variableParameter")
            .is_some_and(|value| value.get("@name").is_none() && value.get("name").is_none())
    {
        remove_key(
            object,
            path,
            "variableParameter",
            "omit-incomplete-variable-parameter",
            recovery,
        );
    }
    for key in ["common:dataQualityIndicators", "dataQualityIndicators"] {
        if object.contains_key(key)
            && object.get(key).is_some_and(|value| {
                !has_nonempty_child(value, "common:dataQualityIndicator")
                    && !has_nonempty_child(value, "dataQualityIndicator")
            })
        {
            remove_key(
                object,
                path,
                key,
                "omit-empty-data-quality-indicators",
                recovery,
            );
        }
    }
    truncate_text(object, path, 500, recovery);
    if object.contains_key("unmatched:placeholder") {
        remove_key(
            object,
            path,
            "unmatched:placeholder",
            "omit-import-placeholder",
            recovery,
        );
    }
}

fn is_process_exchange_object(path: &str) -> bool {
    const EXCHANGE_PATH: &str = "/processDataSet/exchanges/exchange";
    path == EXCHANGE_PATH
        || path
            .strip_prefix("/processDataSet/exchanges/exchange/")
            .is_some_and(|index| index.parse::<usize>().is_ok())
}

fn adapt_flow_object(object: &mut Map<String, Value>, path: &str, recovery: &mut RecoveryBuilder) {
    for key in [
        "common:dateOfLastRevision",
        "common:documentationCompliance",
        "common:methodologicalCompliance",
        "common:nomenclatureCompliance",
        "common:qualityCompliance",
        "common:reviewCompliance",
        "functionalUnitFlowProperties",
    ] {
        remove_key(
            object,
            path,
            key,
            "omit-unsupported-flow-extension",
            recovery,
        );
    }
    if object.get("@classId").is_some_and(is_empty_scalar) && object.contains_key("@catId") {
        remove_key(
            object,
            path,
            "@classId",
            "omit-empty-elementary-class-id",
            recovery,
        );
    }
    if path.ends_with("/modellingAndValidation") {
        remove_key(
            object,
            path,
            "validation",
            "omit-unsupported-flow-validation",
            recovery,
        );
    }
    if path.ends_with("/publicationAndOwnership") {
        for key in [
            "common:accessRestrictions",
            "common:copyright",
            "common:licenseType",
        ] {
            remove_key(
                object,
                path,
                key,
                "omit-unsupported-flow-publication-metadata",
                recovery,
            );
        }
    }
    if path.ends_with("/dataSetInformation") {
        remove_key(
            object,
            path,
            "common:shortName",
            "omit-unsupported-flow-short-name",
            recovery,
        );
    }
    truncate_text(object, path, 500, recovery);
}

fn adapt_lifecycle_model_object(
    object: &mut Map<String, Value>,
    path: &str,
    recovery: &mut RecoveryBuilder,
) {
    if path == "/lifeCycleModelDataSet/lifeCycleModelInformation/dataSetInformation" {
        project_model_comment(object, path, recovery);
    }
    for key in [
        "common:workflowAndPublicationStatus",
        "common:dateOfLastRevision",
    ] {
        remove_key(
            object,
            path,
            key,
            "omit-unsupported-lifecycle-model-metadata",
            recovery,
        );
    }
    if path.ends_with("/dataEntryBy") {
        for key in [
            "common:referenceToConvertedOriginalDataSetFrom",
            "common:referenceToDataSetUseApproval",
        ] {
            remove_key(
                object,
                path,
                key,
                "omit-unsupported-lifecycle-model-source-reference",
                recovery,
            );
        }
    }
    if path.ends_with("/publicationAndOwnership") {
        for key in [
            "common:referenceToRegistrationAuthority",
            "referenceToRegistrationAuthority",
        ] {
            remove_key(
                object,
                path,
                key,
                "omit-unsupported-lifecycle-model-registration-authority",
                recovery,
            );
        }
    }
    if path.ends_with("/name") && object.contains_key("flowProperties") {
        let source_path = join_pointer(path, "flowProperties");
        let original = object.get("flowProperties").expect("key exists").clone();
        recovery.record(
            &source_path,
            &original,
            "map-lifecycle-model-flow-properties",
        );
        let target_path = join_pointer(path, "functionalUnitFlowProperties");
        if let Some(existing_target) = object.get("functionalUnitFlowProperties").cloned() {
            recovery.record_entry(&target_path, &existing_target);
        } else {
            recovery.suppress(target_path);
        }
        if let Some(value) = object.remove("flowProperties") {
            let mut combined = as_repeated_items(
                object
                    .remove("functionalUnitFlowProperties")
                    .unwrap_or(Value::Array(Vec::new())),
            );
            combined.extend(as_repeated_items(value));
            object.insert(
                "functionalUnitFlowProperties".to_owned(),
                Value::Array(combined),
            );
            merge_duplicate_languages(object, path, recovery);
        }
    }
    if object.contains_key("@type") && is_lifecycle_review_record(path) {
        remove_key(
            object,
            path,
            "@type",
            "omit-unsupported-lifecycle-model-review-type",
            recovery,
        );
    }
    if let Some(Value::Array(items)) = object.get("compliance")
        && items.len() > 1
    {
        let field_path = join_pointer(path, "compliance");
        recovery.record(
            &field_path,
            object.get("compliance").expect("key exists"),
            "select-primary-lifecycle-model-compliance",
        );
        object.insert("compliance".to_owned(), items[0].clone());
    }
}

/// The official eILCD SDK 2.1.1 permits only one Model generalComment.
/// Same-language fragments have already been merged; keep every remaining
/// language visible in one mixed-language text and recover the original field.
fn project_model_comment(
    object: &mut Map<String, Value>,
    path: &str,
    recovery: &mut RecoveryBuilder,
) {
    const FIELD: &str = "common:generalComment";
    let Some(Value::Array(items)) = object.get(FIELD) else {
        return;
    };
    if items.len() < 2 {
        return;
    }
    let fragments = items
        .iter()
        .map(|item| {
            let item = item.as_object()?;
            if item.keys().any(|key| key != "@xml:lang" && key != "#text") {
                return None;
            }
            Some((
                item.get("@xml:lang")?.as_str()?,
                item.get("#text")?.as_str()?,
            ))
        })
        .collect::<Option<Vec<_>>>();
    let Some(fragments) = fragments else {
        // Do not turn malformed source content into apparently valid XML.
        return;
    };
    let text = fragments
        .iter()
        .map(|(language, text)| format!("[{language}]\n{text}"))
        .collect::<Vec<_>>()
        .join("\n\n");
    recovery.record(
        &join_pointer(path, FIELD),
        &object[FIELD],
        "project-singleton-lifecycle-model-comment",
    );
    object.insert(
        FIELD.to_owned(),
        serde_json::json!({"@xml:lang": "mul", "#text": text}),
    );
}

fn adapt_lcia_method_object(
    object: &mut Map<String, Value>,
    path: &str,
    recovery: &mut RecoveryBuilder,
) {
    for key in ["common:scope", "common:dateOfLastRevision"] {
        remove_key(
            object,
            path,
            key,
            "omit-unsupported-lcia-method-metadata",
            recovery,
        );
    }
}

fn adapt_source_object(
    object: &mut Map<String, Value>,
    path: &str,
    recovery: &mut RecoveryBuilder,
) {
    for key in [
        "common:dateOfLastRevision",
        "common:copyright",
        "common:accessRestrictions",
        "common:licenseType",
        "common:referenceToPersonOrEntityEnteringTheData",
    ] {
        remove_key(
            object,
            path,
            key,
            "omit-unsupported-source-metadata",
            recovery,
        );
    }
    if let Some(Value::String(citation)) = object.get("sourceCitation")
        && citation.chars().count() > 1_000
    {
        let field_path = join_pointer(path, "sourceCitation");
        recovery.record(
            &field_path,
            object.get("sourceCitation").expect("key exists"),
            "truncate-ilcd-source-citation",
        );
        object.insert(
            "sourceCitation".to_owned(),
            Value::String(citation.chars().take(1_000).collect()),
        );
    }
}

fn as_repeated_items(value: Value) -> Vec<Value> {
    match value {
        Value::Array(items) => items,
        Value::Null => Vec::new(),
        item => vec![item],
    }
}

fn has_nonempty_child(value: &Value, key: &str) -> bool {
    value.get(key).is_some_and(|child| match child {
        Value::Array(items) => !items.is_empty(),
        Value::Null => false,
        _ => true,
    })
}

fn truncate_text(
    object: &mut Map<String, Value>,
    path: &str,
    maximum: usize,
    recovery: &mut RecoveryBuilder,
) {
    if !(path.contains("/generalComment")
        || path.contains("/comment")
        || path.contains("/baseName"))
    {
        return;
    }
    let Some(Value::String(text)) = object.get("#text") else {
        return;
    };
    if text.chars().count() <= maximum {
        return;
    }
    let text_path = join_pointer(path, "#text");
    recovery.record(
        &text_path,
        object.get("#text").expect("key exists"),
        "truncate-ilcd-multilang-text",
    );
    object.insert(
        "#text".to_owned(),
        Value::String(text.chars().take(maximum).collect()),
    );
}

fn is_lifecycle_review_record(path: &str) -> bool {
    let mut segments = path.rsplit('/');
    let last = segments.next().unwrap_or_default();
    last == "review"
        || (last.parse::<usize>().is_ok() && segments.next().is_some_and(|part| part == "review"))
}

fn remove_empty_optional_children(
    object: &mut Map<String, Value>,
    path: &str,
    recovery: &mut RecoveryBuilder,
) {
    let keys: Vec<String> = object
        .iter()
        .filter_map(|(key, value)| {
            let empty = value.as_object().is_some_and(|child| {
                child.is_empty()
                    || (key == "common:other" && child.keys().all(|name| name.starts_with('@')))
            });
            (empty
                && matches!(
                    key.as_str(),
                    "geography" | "variableParameter" | "common:other"
                ))
            .then(|| key.clone())
        })
        .collect();
    for key in keys {
        remove_key(object, path, &key, "omit-empty-optional-element", recovery);
    }
}

fn remove_key(
    object: &mut Map<String, Value>,
    path: &str,
    key: &str,
    rule: &str,
    recovery: &mut RecoveryBuilder,
) {
    let Some(original) = object.get(key).cloned() else {
        return;
    };
    recovery.record(&join_pointer(path, &escape_pointer(key)), &original, rule);
    object.remove(key);
}

fn set_pointer(root: &mut Value, pointer: &str, value: Value) -> Result<(), ConversionError> {
    if pointer.is_empty() {
        *root = value;
        return Ok(());
    }
    let parts: Vec<String> = pointer
        .split('/')
        .skip(1)
        .map(|part| part.replace("~1", "/").replace("~0", "~"))
        .collect();
    set_pointer_parts(root, &parts, value, pointer)
}

fn set_pointer_parts(
    current: &mut Value,
    parts: &[String],
    value: Value,
    pointer: &str,
) -> Result<(), ConversionError> {
    let Some((part, remaining)) = parts.split_first() else {
        *current = value;
        return Ok(());
    };
    if current.is_null() {
        *current = Value::Object(Map::new());
    }
    if let Value::Object(object) = current {
        if part == "0" && !object.contains_key(part) {
            return set_pointer_parts(current, remaining, value, pointer);
        }
        if remaining.is_empty() {
            object.insert(part.clone(), value);
            return Ok(());
        }
        let child = object
            .entry(part.clone())
            .or_insert_with(|| Value::Object(Map::new()));
        return set_pointer_parts(child, remaining, value, pointer);
    }
    if let Value::Array(items) = current {
        let index = part
            .parse::<usize>()
            .map_err(|_| ConversionError::InvalidProjectionRecoveryPath(pointer.to_owned()))?;
        let child = items
            .get_mut(index)
            .ok_or_else(|| ConversionError::InvalidProjectionRecoveryPath(pointer.to_owned()))?;
        return set_pointer_parts(child, remaining, value, pointer);
    }
    Err(ConversionError::InvalidProjectionRecoveryPath(
        pointer.to_owned(),
    ))
}

fn remove_pointer_key(root: &mut Value, parent_pointer: &str, key: &str) {
    let parts: Vec<String> = if parent_pointer.is_empty() {
        Vec::new()
    } else {
        parent_pointer
            .split('/')
            .skip(1)
            .map(|part| part.replace("~1", "/").replace("~0", "~"))
            .collect()
    };
    remove_pointer_key_parts(root, &parts, key);
}

fn remove_pointer_key_parts(current: &mut Value, parts: &[String], key: &str) {
    let Some((part, remaining)) = parts.split_first() else {
        if let Value::Object(object) = current {
            object.remove(key);
        }
        return;
    };
    match current {
        Value::Object(object) => {
            if part == "0" && !object.contains_key(part) {
                remove_pointer_key_parts(current, remaining, key);
            } else if let Some(child) = object.get_mut(part) {
                remove_pointer_key_parts(child, remaining, key);
            }
        }
        Value::Array(items) => {
            if let Ok(index) = part.parse::<usize>()
                && let Some(child) = items.get_mut(index)
            {
                remove_pointer_key_parts(child, remaining, key);
            }
        }
        _ => {}
    }
}

fn normalize(value: Value, field_name: Option<&str>) -> Value {
    match value {
        Value::Object(object) => {
            if object.is_empty() {
                return Value::Null;
            }
            let mut entries: Vec<(String, Value)> = object.into_iter().collect();
            entries.sort_by(|left, right| left.0.cmp(&right.0));
            Value::Object(
                entries
                    .into_iter()
                    .map(|(key, child)| {
                        let child = normalize(child, Some(&key));
                        (key, child)
                    })
                    .collect(),
            )
        }
        Value::Array(items) => {
            let mut normalized: Vec<Value> = items
                .into_iter()
                .map(|item| normalize(item, field_name))
                .collect();
            if normalized.len() == 1 {
                normalized.remove(0)
            } else {
                Value::Array(normalized)
            }
        }
        Value::Bool(value) => Value::String(if value { "true" } else { "false" }.to_owned()),
        Value::Number(value) => Value::String(value.to_string()),
        Value::String(value) if field_name == Some("@uri") => {
            value.strip_suffix(".xml").map_or_else(
                || Value::String(value.clone()),
                |prefix| Value::String(format!("{prefix}.json")),
            )
        }
        other => other,
    }
}

fn is_empty_scalar(value: &Value) -> bool {
    value.is_null() || value.as_str().is_some_and(|text| text.trim().is_empty())
}

fn project_xml_text(text: &str) -> String {
    text.replace("\r\n", "\n")
        .replace('\r', "\n")
        .trim()
        .to_owned()
}

fn normalize_xml_attr(text: &str) -> String {
    text.replace("\r\n", " ").replace(['\r', '\n', '\t'], " ")
}

fn is_same_or_ancestor(ancestor: &str, path: &str) -> bool {
    ancestor == path
        || (path.starts_with(ancestor)
            && path
                .as_bytes()
                .get(ancestor.len())
                .is_some_and(|byte| *byte == b'/'))
}

fn join_pointer(base: &str, segment: &str) -> String {
    format!("{base}/{segment}")
}

fn escape_pointer(value: &str) -> String {
    value.replace('~', "~0").replace('/', "~1")
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn flow_member_lists_preserve_order_and_unrelated_shapes() {
        let first = json!({"@level": "0", "#text": "First"});
        let second = json!({"@level": "1", "#text": "Second"});
        let mut doc = json!({
            "flowDataSet": {"flowInformation": {"dataSetInformation": {
                "classificationInformation": {
                    "common:classification": [
                        {"@name": "CPC", "common:class": first},
                        {"@name": "HS", "common:class": [first, second]}
                    ],
                    "common:elementaryFlowCategorization": {"common:category": [first, second]}
                },
                "other": {"common:class": first, "common:category": first}
            }}}
        });
        let mut expected = doc.clone();
        expected["flowDataSet"]["flowInformation"]["dataSetInformation"]["classificationInformation"]
            ["common:classification"][0]["common:class"] = json!([first]);
        restore_flow_schema_types(&mut doc);
        assert_eq!(doc, expected);
        restore_flow_schema_types(&mut doc);
        assert_eq!(doc, expected);
    }

    #[test]
    fn flow_member_lists_leave_absent_or_invalid_members_for_validation() {
        for member in [Value::Null, json!("invalid"), json!(17), json!([])] {
            let mut doc = json!({"flowDataSet":{"flowInformation":{"dataSetInformation":{
                "classificationInformation":{
                    "common:classification":[{}, {"common:class":member}],
                    "common:elementaryFlowCategorization":{"common:category":member}
                }
            }}}});
            let before = doc.clone();
            restore_flow_schema_types(&mut doc);
            assert_eq!(doc, before);
        }
    }

    #[test]
    fn legacy_count_is_specific_to_the_process_exchanges_container() {
        let input = json!({"processDataSet": {
            "exchanges": {"@numberOfExchanges": "007", "exchange": {"@numberOfExchanges": "nested"}},
            "other": {"@numberOfExchanges": "other"}
        }});
        let mut output = project_tidas_to_eilcd(&input, "processes").unwrap();
        let recovery = output.recovery.unwrap();
        assert_eq!(recovery.restorations.len(), 1);
        assert_eq!(recovery.restorations[0].original, "007");
        assert_eq!(recovery.adaptations["omit-process-exchange-count"], 1);
        assert_eq!(
            output.document["processDataSet"]["other"],
            input["processDataSet"]["other"]
        );
        assert_eq!(
            output.document["processDataSet"]["exchanges"]["exchange"],
            input["processDataSet"]["exchanges"]["exchange"]
        );
        restore_tidas_projection(&mut output.document, &recovery).unwrap();
        assert_eq!(output.document, input);
        let other = project_tidas_to_eilcd(&input, "flows").unwrap();
        assert_eq!(other.document, input);
        assert!(other.recovery.is_none());
    }

    #[test]
    fn process_exchange_data_source_is_projected_into_the_eilcd_collection() {
        let source = json!({
            "processDataSet": {
                "exchanges": {
                    "exchange": {
                        "@dataSetInternalID": "1",
                        "generalComment": {"@xml:lang": "en", "#text": "comment"},
                        "referenceToDataSource": {
                            "@refObjectId": "acf91156-39fd-4b1f-9a95-915e12a8008e",
                            "@version": "01.01.000"
                        }
                    }
                }
            }
        });
        let projection = project_tidas_to_eilcd(&source, "processes").unwrap();
        assert_eq!(
            projection
                .document
                .pointer("/processDataSet/exchanges/exchange/referencesToDataSource/referenceToDataSource/@refObjectId"),
            Some(&Value::String(
                "acf91156-39fd-4b1f-9a95-915e12a8008e".to_owned()
            ))
        );
        assert!(
            projection
                .document
                .pointer("/processDataSet/exchanges/exchange/referenceToDataSource")
                .is_none()
        );
        let mut restored = projection.document;
        restore_tidas_projection(&mut restored, projection.recovery.as_ref().unwrap()).unwrap();
        assert_eq!(restored, source);
    }

    #[test]
    fn field_level_rename_recovery_detects_sibling_xml_edits() {
        let source = json!({
            "processDataSet": {
                "processInformation": {
                    "time": {
                        "common:referenceYear": "2024",
                        "timeRepresentativenessDescription": {"#text": "reference year"}
                    }
                },
                "exchanges": {
                    "exchange": {
                        "@dataSetInternalID": "1",
                        "meanAmount": "10",
                        "referenceToDataSource": {
                            "@refObjectId": "acf91156-39fd-4b1f-9a95-915e12a8008e",
                            "@uri": "../sources/src.json"
                        }
                    }
                }
            }
        });
        let projection = project_tidas_to_eilcd(&source, "processes").unwrap();
        let recovery = projection.recovery.as_ref().unwrap();

        let mut edited = projection.document.clone();
        edited["processDataSet"]["exchanges"]["exchange"]["meanAmount"] = json!("99");
        assert!(matches!(
            restore_tidas_projection(&mut edited, recovery),
            Err(ConversionError::ProjectionRecoveryMismatch { .. })
        ));

        let mut edited_year = projection.document.clone();
        edited_year["processDataSet"]["processInformation"]["time"]["common:referenceYear"] =
            json!("2025");
        assert!(matches!(
            restore_tidas_projection(&mut edited_year, recovery),
            Err(ConversionError::ProjectionRecoveryMismatch { .. })
        ));

        let mut clean = projection.document;
        restore_tidas_projection(&mut clean, recovery).unwrap();
        assert_eq!(clean, source);
    }

    #[test]
    fn empty_strings_array_whitespace_and_attribute_whitespace_roundtrip_via_xml() {
        let source = json!({
            "processDataSet": {
                "@note": "line1\tline2\nline3",
                "emptyField": "",
                "blankField": "   ",
                "singleTag": ["  padded  "],
                "multiTags": ["", "  mid  ", "ok"]
            }
        });
        let projection = project_tidas_to_eilcd(&source, "processes").unwrap();
        let xml = crate::format::json_value_to_xml(
            &projection.document,
            &tidas_runtime::CancellationToken::default(),
        )
        .unwrap();
        let mut reparsed =
            crate::format::xml_to_value(&xml, &tidas_runtime::CancellationToken::default())
                .unwrap();
        restore_tidas_projection(&mut reparsed, projection.recovery.as_ref().unwrap()).unwrap();
        assert_eq!(reparsed, source);
    }

    #[test]
    fn lifecycle_model_registration_authority_is_omitted_and_recoverable() {
        let source = json!({
            "lifeCycleModelDataSet": {
                "administrativeInformation": {
                    "publicationAndOwnership": {
                        "common:dataSetVersion": "01.00.000",
                        "common:referenceToRegistrationAuthority": {
                            "@refObjectId": "e06b9dd3-6c61-4b0d-9b79-701b97351d60"
                        }
                    }
                }
            }
        });
        let projection = project_tidas_to_eilcd(&source, "lifecyclemodels").unwrap();
        assert!(
            projection
                .document
                .pointer("/lifeCycleModelDataSet/administrativeInformation/publicationAndOwnership/common:referenceToRegistrationAuthority")
                .is_none()
        );
        let recovery = projection.recovery.as_ref().unwrap();
        assert_eq!(
            recovery.adaptations["omit-unsupported-lifecycle-model-registration-authority"],
            1
        );
        let mut restored = projection.document;
        restore_tidas_projection(&mut restored, recovery).unwrap();
        assert_eq!(restored, source);
    }

    #[test]
    fn duplicate_languages_are_projected_and_exact_fragments_are_recoverable() {
        let source = json!({
            "processDataSet": {
                "generalComment": [
                    {"@xml:lang": "en", "#text": "part 1"},
                    {"@xml:lang": "en", "#text": "part 2"},
                    {"@xml:lang": "zh", "#text": "部分"}
                ]
            }
        });
        let projection = project_tidas_to_eilcd(&source, "processes").unwrap();
        assert_eq!(
            projection
                .document
                .pointer("/processDataSet/generalComment/0/#text"),
            Some(&Value::String("part 1\n\npart 2".to_owned()))
        );
        let mut restored = projection.document;
        restore_tidas_projection(&mut restored, projection.recovery.as_ref().unwrap()).unwrap();
        assert_eq!(restored, source);
    }

    #[test]
    fn unsupported_process_fields_are_recovered_after_projection() {
        let source = json!({
            "processDataSet": {
                "exchanges": {"exchange": {"quantitativeReference": true}},
                "LCIAResult": {"key": "method"}
            }
        });
        let projection = project_tidas_to_eilcd(&source, "processes").unwrap();
        assert!(
            projection
                .document
                .pointer("/processDataSet/exchanges/exchange/quantitativeReference")
                .is_none()
        );
        let mut restored = projection.document;
        restore_tidas_projection(&mut restored, projection.recovery.as_ref().unwrap()).unwrap();
        assert_eq!(restored, source);
    }

    #[test]
    fn process_accounting_reference_survives_eilcd_projection() {
        let reference = json!({
            "@type": "Other parameter",
            "functionalUnitOrOther": [
                {"@xml:lang": "en", "#text": "1 tonne unwashed raw coal"},
                {"@xml:lang": "zh", "#text": "1 吨未经洗选的原煤"}
            ]
        });
        let source = json!({
            "processDataSet": {
                "processInformation": {"quantitativeReference": reference},
                "exchanges": {"exchange": {"quantitativeReference": true}}
            }
        });
        let projection = project_tidas_to_eilcd(&source, "processes").unwrap();
        assert_eq!(
            projection
                .document
                .pointer("/processDataSet/processInformation/quantitativeReference"),
            source.pointer("/processDataSet/processInformation/quantitativeReference"),
        );
        assert!(
            projection
                .document
                .pointer("/processDataSet/exchanges/exchange/quantitativeReference")
                .is_none()
        );
        let mut restored = projection.document;
        restore_tidas_projection(&mut restored, projection.recovery.as_ref().unwrap()).unwrap();
        assert_eq!(restored, source);
    }

    #[test]
    fn target_specific_field_adaptations_are_recoverable() {
        let cases = [
            (
                "processes",
                json!({
                    "processDataSet": {
                        "processInformation": {"time": {
                            "timeRepresentativenessDescription": {"#text": "reference year"}
                        }},
                        "reference": {"@uri": "../flows/example.json"}
                    }
                }),
                "/processDataSet/processInformation/time/common:timeRepresentativenessDescription",
            ),
            (
                "flows",
                json!({
                    "flowDataSet": {
                        "flowInformation": {"dataSetInformation": {
                            "common:shortName": {"#text": "extension"}
                        }},
                        "modellingAndValidation": {"validation": {"review": {}}}
                    }
                }),
                "/flowDataSet/modellingAndValidation/validation",
            ),
            (
                "lifecyclemodels",
                json!({
                    "lifeCycleModelDataSet": {"administrativeInformation": {"dataEntryBy": {
                        "common:referenceToConvertedOriginalDataSetFrom": {"@refObjectId": "source"},
                        "common:referenceToDataSetUseApproval": {"@refObjectId": "approval"}
                    }}}
                }),
                "/lifeCycleModelDataSet/administrativeInformation/dataEntryBy/common:referenceToDataSetUseApproval",
            ),
        ];
        for (category, source, adapted_pointer) in cases {
            let projection = project_tidas_to_eilcd(&source, category).unwrap();
            if category == "processes" {
                assert!(projection.document.pointer(adapted_pointer).is_some());
            } else {
                assert!(projection.document.pointer(adapted_pointer).is_none());
            }
            let mut restored = projection.document;
            restore_tidas_projection(&mut restored, projection.recovery.as_ref().unwrap()).unwrap();
            assert_eq!(restored, source);
        }
    }
}

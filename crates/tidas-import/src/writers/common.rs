use serde_json::{Value, json};
use uuid::Uuid;

use crate::model::CanonicalEntity;

pub const DEFAULT_VERSION: &str = "00.00.001";
pub const PLACEHOLDER_TIMESTAMP: &str = "1900-01-01T00:00:00Z";
pub const CONTACT_NAME: &str = "TianGong LCA import tooling";
pub const FORMAT_SOURCE_NAME: &str = "ILCD format";
pub const COMPLIANCE_SOURCE_NAME: &str = "External LCA source compliance context";

pub fn stable_id(seed: &str) -> String {
    Uuid::new_v5(&Uuid::NAMESPACE_URL, seed.as_bytes()).to_string()
}

pub fn contact_id() -> String {
    stable_id("tidas-tools/import/contact")
}

pub fn format_source_id() -> String {
    stable_id("tidas-tools/import/ilcd-format")
}

pub fn compliance_source_id() -> String {
    stable_id("tidas-tools/import/not-defined-compliance")
}

pub fn localized(text: impl Into<String>) -> Value {
    let text = text.into();
    let lang = if contains_cjk(&text) { "zh" } else { "en" };
    json!({"@xml:lang": lang, "#text": text})
}

fn contains_cjk(text: &str) -> bool {
    text.chars().any(|character| {
        matches!(
            character as u32,
            0x3400..=0x4DBF | 0x4E00..=0x9FFF | 0xF900..=0xFAFF | 0x20000..=0x2EBEF
        )
    })
}

pub fn normalize_version(raw: Option<&str>) -> Option<String> {
    let trimmed = raw?.trim();
    if trimmed.is_empty() {
        return None;
    }
    let parts = trimmed.split('.').collect::<Vec<_>>();
    if parts.len() == 3
        && parts[0].len() == 2
        && parts[1].len() == 2
        && parts[2].len() == 3
        && parts
            .iter()
            .all(|part| part.bytes().all(|byte| byte.is_ascii_digit()))
    {
        return Some(trimmed.to_owned());
    }
    if !(1..=3).contains(&parts.len())
        || !parts
            .iter()
            .all(|part| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit()))
    {
        return None;
    }
    let major = parts[0].parse::<u16>().ok()?;
    let minor = parts
        .get(1)
        .map_or(Ok(0), |part| part.parse::<u16>())
        .ok()?;
    let patch = parts
        .get(2)
        .map_or(Ok(0), |part| part.parse::<u16>())
        .ok()?;
    if major > 99 || minor > 99 || patch > 999 {
        return None;
    }
    Some(format!("{major:02}.{minor:02}.{patch:03}"))
}

/// Keep the language tags and text of an ILCD field instead of flattening it to
/// the first language. XML scalar text has no language tag, so it receives the
/// same English default used by the other native import writers.
pub fn localized_from_source(value: &Value) -> Value {
    match value {
        Value::String(text) => localized(text),
        Value::Array(items) => Value::Array(items.iter().map(localized_from_source).collect()),
        _ => value.clone(),
    }
}

pub fn dataset_ref(ref_type: &str, id: &str, description: &str, category: &str) -> Value {
    dataset_ref_version(ref_type, id, description, category, None)
}

pub fn dataset_ref_version(
    ref_type: &str,
    id: &str,
    description: &str,
    category: &str,
    version: Option<&str>,
) -> Value {
    let normalized = normalize_version(version);
    json!({
        "@type": ref_type,
        "@refObjectId": id,
        "@version": normalized.as_deref().unwrap_or(DEFAULT_VERSION),
        "@uri": format!("../{category}/{id}.json"),
        "common:shortDescription": localized(description),
    })
}

pub fn compliance_declarations(process: bool) -> Value {
    let mut compliance = serde_json::Map::from_iter([
        (
            "common:referenceToComplianceSystem".to_owned(),
            dataset_ref(
                "source data set",
                &compliance_source_id(),
                COMPLIANCE_SOURCE_NAME,
                "sources",
            ),
        ),
        (
            "common:approvalOfOverallCompliance".to_owned(),
            Value::String("Not defined".to_owned()),
        ),
    ]);
    if process {
        for field in [
            "common:nomenclatureCompliance",
            "common:methodologicalCompliance",
            "common:reviewCompliance",
            "common:documentationCompliance",
            "common:qualityCompliance",
        ] {
            compliance.insert(field.to_owned(), Value::String("Not defined".to_owned()));
        }
    }
    json!({"compliance": compliance})
}

pub fn administrative(category: &str, id: &str, process: bool) -> Value {
    administrative_version(category, id, process, DEFAULT_VERSION)
}

pub fn administrative_for_entity(category: &str, entity: &CanonicalEntity, process: bool) -> Value {
    let version = normalize_version(entity.raw.get("version").and_then(Value::as_str));
    administrative_version(
        category,
        &entity.internal_id,
        process,
        version.as_deref().unwrap_or(DEFAULT_VERSION),
    )
}

pub(super) fn administrative_version(
    category: &str,
    id: &str,
    process: bool,
    version: &str,
) -> Value {
    let owner = dataset_ref("contact data set", &contact_id(), CONTACT_NAME, "contacts");
    let mut data_entry = serde_json::Map::from_iter([
        (
            "common:timeStamp".to_owned(),
            Value::String(PLACEHOLDER_TIMESTAMP.to_owned()),
        ),
        (
            "common:referenceToDataSetFormat".to_owned(),
            dataset_ref(
                "source data set",
                &format_source_id(),
                FORMAT_SOURCE_NAME,
                "sources",
            ),
        ),
    ]);
    if process {
        data_entry.insert(
            "common:referenceToPersonOrEntityEnteringTheData".to_owned(),
            owner.clone(),
        );
    }
    let page = match category {
        "unitgroups" => "unitgroups",
        "flowproperties" => "flowproperty",
        "flows" => "productFlow",
        "processes" => "process",
        "lifecyclemodels" => "lifecyclemodel",
        "contacts" => "contact",
        _ => "source",
    };
    let uri = if category == "unitgroups" {
        format!("https://lcdn.tiangong.earth/unitgroups/{id}?version={version}")
    } else {
        format!(
            "https://lcdn.tiangong.earth/datasetdetail/{page}.xhtml?uuid={id}&version={version}"
        )
    };
    let mut publication = serde_json::Map::from_iter([
        (
            "common:dataSetVersion".to_owned(),
            Value::String(version.to_owned()),
        ),
        ("common:permanentDataSetURI".to_owned(), Value::String(uri)),
        ("common:referenceToOwnershipOfDataSet".to_owned(), owner),
    ]);
    if process {
        publication.insert(
            "common:copyright".to_owned(),
            Value::String("false".to_owned()),
        );
        publication.insert(
            "common:licenseType".to_owned(),
            Value::String("Free of charge for all users and uses".to_owned()),
        );
    }
    json!({
        "dataEntryBy": data_entry,
        "publicationAndOwnership": publication,
    })
}

pub fn name_parts(name: &str, location: &str) -> Value {
    json!({
        "baseName": localized(name),
        "treatmentStandardsRoutes": localized("source-described route"),
        "mixAndLocationTypes": localized(location),
    })
}

pub fn import_trace(payload: &Value) -> Value {
    let mut payload = payload.clone();
    prune_empty(&mut payload);
    json!({
        "@xmlns:tidasimport": "https://tiangong.earth/tidas/import-trace/1.0",
        "tidasimport:sourceTrace": {
            "@marker": "TIDAS_IMPORT_TRACE_V1",
            "payload": payload,
        }
    })
}

fn prune_empty(value: &mut Value) -> bool {
    match value {
        Value::Object(object) => {
            object.retain(|_, value| !prune_empty(value));
            object.is_empty()
        }
        Value::Array(items) => {
            items.retain_mut(|value| !prune_empty(value));
            items.is_empty()
        }
        Value::Null => true,
        _ => false,
    }
}

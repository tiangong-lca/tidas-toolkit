use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tidas_runtime::CancellationToken;

use crate::ExportError;

const CATEGORIES: &[&str] = &[
    "contacts",
    "flowproperties",
    "flows",
    "lciamethods",
    "lifecyclemodels",
    "processes",
    "sources",
    "unitgroups",
];
const PRECEDING_KEYS: &[&str] = &[
    "common:referenceToPrecedingDataSetVersion",
    "referenceToPrecedingDataSetVersion",
];

fn is_ascii_uuid(value: &str) -> bool {
    value.len() == 36
        && value.bytes().enumerate().all(|(index, byte)| {
            if matches!(index, 8 | 13 | 18 | 23) {
                byte == b'-'
            } else {
                byte.is_ascii_hexdigit()
            }
        })
}

fn is_fixed_version(value: &str) -> bool {
    let bytes = value.as_bytes();
    bytes.len() == 9
        && bytes[2] == b'.'
        && bytes[5] == b'.'
        && bytes[..2].iter().all(u8::is_ascii_digit)
        && bytes[3..5].iter().all(u8::is_ascii_digit)
        && bytes[6..9].iter().all(u8::is_ascii_digit)
}

fn parse_versioned_file_name(name: &str) -> Option<(&str, &str)> {
    let stem = name.strip_suffix(".json")?;
    if stem.len() != 36 + 1 + 9 {
        return None;
    }
    let (uuid, rest) = stem.split_at(36);
    let version = rest.strip_prefix('_')?;
    (is_ascii_uuid(uuid) && is_fixed_version(version)).then_some((uuid, version))
}

fn parse_versioned_uri(uri: &str) -> Option<(usize, &str, &str, &str)> {
    let (stem, suffix) = uri
        .strip_suffix(".xml")
        .map(|s| (s, ".xml"))
        .or_else(|| uri.strip_suffix(".json").map(|s| (s, ".json")))?;
    let total = 36 + 1 + 9;
    if stem.len() < total || !stem.is_char_boundary(stem.len() - total) {
        return None;
    }
    let start = stem.len() - total;
    let tail = &stem[start..];
    let (uuid, rest) = tail.split_at(36);
    let version = rest.strip_prefix('_')?;
    (is_ascii_uuid(uuid) && is_fixed_version(version)).then_some((start, uuid, version, suffix))
}

fn parse_unversioned_uri(uri: &str) -> Option<&str> {
    let stem = uri
        .strip_suffix(".xml")
        .or_else(|| uri.strip_suffix(".json"))?;
    if stem.len() < 36 || !stem.is_char_boundary(stem.len() - 36) {
        return None;
    }
    let uuid = &stem[stem.len() - 36..];
    is_ascii_uuid(uuid).then_some(uuid)
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct VersionNormalizationV1 {
    pub scanned_records: u64,
    pub dataset_count: u64,
    pub duplicate_dataset_count: u64,
    pub kept_records: u64,
    pub removed_records: u64,
    pub rewritten_files: u64,
    pub updated_references: u64,
    pub removed_preceding_references: u64,
}

struct Record {
    category: String,
    uuid: String,
    version: String,
    path: PathBuf,
}

pub fn normalize_package_versions(
    package_dir: &Path,
    cancellation: &CancellationToken,
) -> Result<VersionNormalizationV1, ExportError> {
    cancellation.check()?;
    let records = load_records(package_dir, cancellation)?;
    let mut versions = BTreeMap::<(String, String), BTreeSet<String>>::new();
    for record in &records {
        versions
            .entry((record.category.clone(), record.uuid.clone()))
            .or_default()
            .insert(record.version.clone());
    }
    let latest = versions
        .iter()
        .filter_map(|(key, values)| values.last().map(|value| (key.clone(), value.clone())))
        .collect::<BTreeMap<_, _>>();
    let mut summary = VersionNormalizationV1 {
        scanned_records: u64::try_from(records.len())
            .map_err(|_| tidas_runtime::RuntimeError::SizeOverflow)?,
        dataset_count: u64::try_from(versions.len())
            .map_err(|_| tidas_runtime::RuntimeError::SizeOverflow)?,
        duplicate_dataset_count: u64::try_from(
            versions.values().filter(|values| values.len() > 1).count(),
        )
        .map_err(|_| tidas_runtime::RuntimeError::SizeOverflow)?,
        kept_records: 0,
        removed_records: 0,
        rewritten_files: 0,
        updated_references: 0,
        removed_preceding_references: 0,
    };

    for record in &records {
        cancellation.check()?;
        let key = (record.category.clone(), record.uuid.clone());
        if latest.get(&key) != Some(&record.version) {
            continue;
        }
        summary.kept_records += 1;
        let bytes = fs::read(&record.path)?;
        let mut payload: Value = serde_json::from_slice(&bytes)?;
        if normalize_value(
            &mut payload,
            None,
            &latest,
            &versions,
            &mut summary,
            cancellation,
        )? {
            let mut output = serde_json::to_vec_pretty(&payload)?;
            output.push(b'\n');
            fs::write(&record.path, output)?;
            summary.rewritten_files += 1;
        }
    }
    for record in &records {
        cancellation.check()?;
        let key = (record.category.clone(), record.uuid.clone());
        if latest.get(&key) != Some(&record.version) {
            fs::remove_file(&record.path)?;
            summary.removed_records += 1;
        }
    }
    Ok(summary)
}

fn load_records(
    package_dir: &Path,
    cancellation: &CancellationToken,
) -> Result<Vec<Record>, ExportError> {
    let mut records = Vec::new();
    for category in CATEGORIES {
        let directory = package_dir.join(category);
        if !directory.is_dir() {
            continue;
        }
        let mut paths = fs::read_dir(directory)?
            .map(|entry| entry.map(|item| item.path()))
            .collect::<Result<Vec<_>, _>>()?;
        paths.sort();
        for path in paths {
            cancellation.check()?;
            let Some(name) = path.file_name().and_then(|value| value.to_str()) else {
                continue;
            };
            let Some((uuid, version)) = parse_versioned_file_name(name) else {
                continue;
            };
            records.push(Record {
                category: (*category).to_owned(),
                uuid: uuid.to_ascii_lowercase(),
                version: version.to_owned(),
                path,
            });
        }
    }
    Ok(records)
}

fn normalize_reference_object(
    reference: &mut serde_json::Map<String, Value>,
    parent_key: Option<&str>,
    latest: &BTreeMap<(String, String), String>,
    versions: &BTreeMap<(String, String), BTreeSet<String>>,
    summary: &mut VersionNormalizationV1,
) -> (bool, bool) {
    if !reference.contains_key("@refObjectId") {
        return (false, false);
    }
    let Some((category, uuid, version)) = infer_target(reference) else {
        return (false, false);
    };
    let dataset = (category, uuid.to_ascii_lowercase());
    if parent_key.is_some_and(|key| PRECEDING_KEYS.contains(&key))
        && versions.get(&dataset).is_some_and(|items| items.len() > 1)
    {
        return (true, true);
    }
    if let (Some(current), Some(reference_version)) = (latest.get(&dataset), version)
        && reference_version != *current
    {
        reference.insert("@version".to_owned(), Value::String(current.clone()));
        if let Some(Value::String(uri)) = reference.get_mut("@uri") {
            *uri = rewrite_uri(uri, &uuid, current);
        }
        summary.updated_references += 1;
        return (false, true);
    }
    (false, false)
}

fn normalize_value(
    node: &mut Value,
    parent_key: Option<&str>,
    latest: &BTreeMap<(String, String), String>,
    versions: &BTreeMap<(String, String), BTreeSet<String>>,
    summary: &mut VersionNormalizationV1,
    cancellation: &CancellationToken,
) -> Result<bool, ExportError> {
    cancellation.check()?;
    let mut changed = false;
    match node {
        Value::Object(object) => {
            let keys = object.keys().cloned().collect::<Vec<_>>();
            for key in keys {
                let mut remove = false;
                if let Some(Value::Object(reference)) = object.get_mut(&key) {
                    let (should_remove, updated) = normalize_reference_object(
                        reference,
                        Some(key.as_str()),
                        latest,
                        versions,
                        summary,
                    );
                    if should_remove {
                        remove = true;
                    } else {
                        changed |= updated;
                    }
                }
                if remove {
                    object.remove(&key);
                    summary.removed_preceding_references += 1;
                    changed = true;
                    continue;
                }
                if let Some(child) = object.get_mut(&key) {
                    changed |= normalize_value(
                        child,
                        Some(key.as_str()),
                        latest,
                        versions,
                        summary,
                        cancellation,
                    )?;
                    if PRECEDING_KEYS.contains(&key.as_str())
                        && child.as_array().is_some_and(Vec::is_empty)
                    {
                        object.remove(&key);
                        changed = true;
                    }
                }
            }
        }
        Value::Array(values) => {
            let mut retained = Vec::with_capacity(values.len());
            for mut value in std::mem::take(values) {
                if let Value::Object(reference) = &mut value {
                    let (should_remove, updated) = normalize_reference_object(
                        reference, parent_key, latest, versions, summary,
                    );
                    if should_remove {
                        summary.removed_preceding_references += 1;
                        changed = true;
                        continue;
                    }
                    changed |= updated;
                }
                changed |= normalize_value(
                    &mut value,
                    parent_key,
                    latest,
                    versions,
                    summary,
                    cancellation,
                )?;
                retained.push(value);
            }
            *values = retained;
        }
        _ => {}
    }
    Ok(changed)
}

fn infer_target(
    reference: &serde_json::Map<String, Value>,
) -> Option<(String, String, Option<String>)> {
    let uri = reference
        .get("@uri")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let category = CATEGORIES
        .iter()
        .find(|category| {
            uri.contains(&format!("/{category}/")) || uri.contains(&format!("../{category}/"))
        })
        .map(|value| (*value).to_owned())
        .or_else(|| {
            reference
                .get("@type")
                .and_then(Value::as_str)
                .and_then(category_from_type)
                .map(str::to_owned)
        })?;
    let mut uuid = reference
        .get("@refObjectId")
        .and_then(Value::as_str)
        .map(str::to_owned);
    let mut version = reference
        .get("@version")
        .and_then(Value::as_str)
        .map(str::to_owned);
    if let Some((_, uri_uuid, uri_version, _)) = parse_versioned_uri(uri) {
        uuid.get_or_insert_with(|| uri_uuid.to_owned());
        version.get_or_insert_with(|| uri_version.to_owned());
    } else if let Some(uri_uuid) = parse_unversioned_uri(uri) {
        uuid.get_or_insert_with(|| uri_uuid.to_owned());
    }
    Some((category, uuid?, version))
}

fn category_from_type(value: &str) -> Option<&'static str> {
    tidas_references::category_from_reference_type(value).or_else(|| {
        match value.trim().to_ascii_lowercase().as_str() {
            "compliance system"
            | "ilcddataformatreference"
            | "datasetformat"
            | "ilcdformatglobalreference" => Some("sources"),
            _ => None,
        }
    })
}

fn rewrite_uri(uri: &str, uuid: &str, latest: &str) -> String {
    let Some((start, uri_uuid, _, suffix)) = parse_versioned_uri(uri) else {
        return uri.to_owned();
    };
    if !uri_uuid.eq_ignore_ascii_case(uuid) {
        return uri.to_owned();
    }
    format!("{}{uri_uuid}_{latest}{suffix}", &uri[..start])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write_json(path: &Path, payload: &Value) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let mut bytes = serde_json::to_vec_pretty(payload).unwrap();
        bytes.push(b'\n');
        fs::write(path, bytes).unwrap();
    }

    #[test]
    fn matches_python_golden_version_selection_and_reference_rewrite() {
        let temporary = tempfile::tempdir().unwrap();
        let package = temporary.path();
        let contact = "11111111-1111-1111-1111-111111111111";
        let flow = "22222222-2222-2222-2222-222222222222";
        let process = "33333333-3333-3333-3333-333333333333";
        write_json(
            &package.join(format!("contacts/{contact}_01.00.005.json")),
            &serde_json::json!({"contactDataSet":{"common:UUID":contact}}),
        );
        write_json(
            &package.join(format!("contacts/{contact}_01.00.006.json")),
            &serde_json::json!({"contactDataSet":{"common:UUID":contact}}),
        );
        write_json(
            &package.join(format!("flows/{flow}_01.01.000.json")),
            &serde_json::json!({"flowDataSet":{"common:UUID":flow}}),
        );
        write_json(
            &package.join(format!("flows/{flow}_01.01.001.json")),
            &serde_json::json!({"flowDataSet":{"administrativeInformation":{"publicationAndOwnership":{
                "common:referenceToOwnershipOfDataSet":{
                    "@refObjectId":contact,"@type":"contact data set","@version":"01.00.005",
                    "@uri":format!("../contacts/{contact}_01.00.005.xml")
                },
                "common:referenceToPrecedingDataSetVersion":{
                    "@refObjectId":flow,"@type":"flow data set","@version":"01.01.000",
                    "@uri":format!("../flows/{flow}_01.01.000.xml")
                }
            }}}}),
        );
        write_json(
            &package.join(format!("processes/{process}_01.01.000.json")),
            &serde_json::json!({"processDataSet":{"exchanges":{"exchange":[{
                "referenceToFlowDataSet":{
                    "@refObjectId":flow,"@type":"flow data set","@version":"01.01.000",
                    "@uri":format!("../flows/{flow}_01.01.000.xml")
                }
            }]}}}),
        );

        let summary = normalize_package_versions(package, &CancellationToken::default()).unwrap();
        assert_eq!(summary.duplicate_dataset_count, 2);
        assert_eq!(summary.removed_records, 2);
        assert_eq!(summary.updated_references, 2);
        assert_eq!(summary.removed_preceding_references, 1);
        assert!(
            !package
                .join(format!("contacts/{contact}_01.00.005.json"))
                .exists()
        );
        let flow_payload: Value = serde_json::from_slice(
            &fs::read(package.join(format!("flows/{flow}_01.01.001.json"))).unwrap(),
        )
        .unwrap();
        let publication =
            &flow_payload["flowDataSet"]["administrativeInformation"]["publicationAndOwnership"];
        assert_eq!(
            publication["common:referenceToOwnershipOfDataSet"]["@version"],
            "01.00.006"
        );
        assert!(
            publication
                .get("common:referenceToPrecedingDataSetVersion")
                .is_none()
        );
    }

    #[test]
    fn array_valued_references_and_uppercase_uuids_are_normalized_and_pruned() {
        let temporary = tempfile::tempdir().unwrap();
        let package = temporary.path();
        let source_a = "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa";
        let source_b = "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb";
        let process = "cccccccc-cccc-4ccc-8ccc-cccccccccccc";
        write_json(
            &package.join(format!("sources/{source_a}_01.00.001.json")),
            &serde_json::json!({"sourceDataSet":{"common:UUID":source_a}}),
        );
        write_json(
            &package.join(format!("sources/{source_a}_01.00.002.json")),
            &serde_json::json!({"sourceDataSet":{"common:UUID":source_a}}),
        );
        write_json(
            &package.join(format!("sources/{source_b}_02.00.000.json")),
            &serde_json::json!({"sourceDataSet":{"common:UUID":source_b}}),
        );
        write_json(
            &package.join(format!("sources/{source_b}_02.00.001.json")),
            &serde_json::json!({"sourceDataSet":{"common:UUID":source_b}}),
        );
        write_json(
            &package.join(format!("processes/{process}_01.00.000.json")),
            &serde_json::json!({"processDataSet":{"common:UUID":process}}),
        );
        write_json(
            &package.join(format!("processes/{process}_01.00.001.json")),
            &serde_json::json!({
                "processDataSet": {
                    "modellingAndValidation": {
                        "dataSourcesTreatmentAndRepresentativeness": {
                            "referenceToDataSource": [
                                {
                                    "@refObjectId": source_a.to_ascii_uppercase(),
                                    "@type": "source data set",
                                    "@version": "01.00.001",
                                    "@uri": format!("../sources/{}_01.00.001.xml", source_a.to_ascii_uppercase())
                                },
                                {
                                    "@refObjectId": source_b,
                                    "@type": "source data set",
                                    "@version": "02.00.000",
                                    "@uri": format!("../sources/{source_b}_02.00.000.json")
                                }
                            ]
                        }
                    },
                    "administrativeInformation": {
                        "publicationAndOwnership": {
                            "common:referenceToPrecedingDataSetVersion": [
                                {
                                    "@refObjectId": process.to_ascii_uppercase(),
                                    "@type": "process data set",
                                    "@version": "01.00.000",
                                    "@uri": format!("../processes/{process}_01.00.000.xml")
                                }
                            ]
                        }
                    }
                }
            }),
        );

        let summary = normalize_package_versions(package, &CancellationToken::default()).unwrap();
        assert_eq!(summary.removed_records, 3);
        assert_eq!(summary.updated_references, 2);
        assert_eq!(summary.removed_preceding_references, 1);

        let updated: Value = serde_json::from_slice(
            &fs::read(package.join(format!("processes/{process}_01.00.001.json"))).unwrap(),
        )
        .unwrap();
        let refs = updated
            .pointer("/processDataSet/modellingAndValidation/dataSourcesTreatmentAndRepresentativeness/referenceToDataSource")
            .and_then(Value::as_array)
            .unwrap();
        assert_eq!(refs[0]["@version"], "01.00.002");
        assert!(
            refs[0]["@uri"]
                .as_str()
                .unwrap()
                .ends_with("_01.00.002.xml")
        );
        assert_eq!(refs[1]["@version"], "02.00.001");
        assert!(
            refs[1]["@uri"]
                .as_str()
                .unwrap()
                .ends_with("_02.00.001.json")
        );
        assert!(
            updated
                .pointer("/processDataSet/administrativeInformation/publicationAndOwnership/common:referenceToPrecedingDataSetVersion")
                .is_none()
        );
    }

    #[test]
    fn ascii_uuid_rejects_all_hyphens() {
        assert!(!is_ascii_uuid(&"-".repeat(36)));
        assert!(is_ascii_uuid("11111111-1111-4111-8111-111111111111"));
        assert!(is_ascii_uuid("AAAAAAAA-BBBB-4CCC-8DDD-EEEEEEEEEEEE"));
    }
}

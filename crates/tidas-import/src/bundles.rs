use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{BufRead, BufReader, BufWriter, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use thiserror::Error;
use tidas_runtime::{
    CancellationToken, MemoryBudget, RuntimeError, StagedDirectory, StagedDirectoryError,
    is_portable_component,
};
use walkdir::WalkDir;

use crate::model::CanonicalEntity;
use crate::normalization::normalize_flow;
use crate::store::{CanonicalStore, StoreError};

const BUNDLE_CATEGORIES: [&str; 6] = [
    "contacts",
    "sources",
    "unitgroups",
    "flowproperties",
    "flows",
    "processes",
];

pub struct ProcessBundleRequest<'a> {
    pub store: &'a CanonicalStore,
    pub tidas_dir: &'a Path,
    pub output_dir: &'a Path,
    pub cancellation: &'a CancellationToken,
    pub memory_budget: &'a MemoryBudget,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ProcessBundleReportV1 {
    pub process_count: u64,
    pub unresolved_reference_count: u64,
    pub peak_accounted_memory_bytes: u64,
}

pub fn write_process_bundles(
    request: &ProcessBundleRequest<'_>,
) -> Result<ProcessBundleReportV1, ProcessBundleError> {
    request.cancellation.check()?;
    if !request.tidas_dir.is_dir() {
        return Err(ProcessBundleError::InputNotDirectory(
            request.tidas_dir.to_path_buf(),
        ));
    }
    let staging = StagedDirectory::new(
        request.output_dir,
        ".tidas-process-bundles-",
        ".tidas-process-bundles-backup-",
    )
    .map_err(map_staged_error)?;
    let aggregate_unresolved = staging.path().join(".unresolved.jsonl");
    let mut aggregate_writer = BufWriter::new(File::create(&aggregate_unresolved)?);
    let index_path = staging.path().join("index.json");
    let mut index = BufWriter::new(File::create(&index_path)?);
    index.write_all(br#"{"schema_version":1,"bundles":["#)?;
    let mut process_count = 0_u64;
    let mut unresolved_count = 0_u64;
    for process in request.store.iter_type("processes")? {
        request.cancellation.check()?;
        let process = process?;
        let bundle_dir = staging.path().join(&process.internal_id);
        let tidas_bundle = bundle_dir.join("tidas");
        create_category_dirs(&tidas_bundle)?;
        let unresolved_path = bundle_dir.join(".unresolved.jsonl");
        let mut unresolved = BufWriter::new(File::create(&unresolved_path)?);
        let (counts, process_unresolved) = materialize_process_bundle(
            request,
            &process,
            &tidas_bundle,
            &mut unresolved,
            &mut aggregate_writer,
        )?;
        unresolved.flush()?;
        drop(unresolved);
        unresolved_count = unresolved_count
            .checked_add(process_unresolved)
            .ok_or(ProcessBundleError::SizeOverflow)?;
        write_manifest(
            &bundle_dir,
            &process.internal_id,
            &counts,
            &unresolved_path,
            process_unresolved,
            request,
        )?;
        fs::remove_file(unresolved_path)?;
        if process_count > 0 {
            index.write_all(b",")?;
        }
        serde_json::to_writer(
            &mut index,
            &json!({
                "process_id": process.internal_id,
                "manifest": format!("{}/manifest.json", process.internal_id),
                "tidas_dir": format!("{}/tidas", process.internal_id),
                "dependency_counts": counts,
            }),
        )?;
        process_count = process_count
            .checked_add(1)
            .ok_or(ProcessBundleError::SizeOverflow)?;
    }
    aggregate_writer.flush()?;
    drop(aggregate_writer);
    index.write_all(br#"],"unresolved_references":["#)?;
    stream_jsonl_array(&mut index, &aggregate_unresolved)?;
    index.write_all(b"]}\n")?;
    index.flush()?;
    drop(index);
    fs::remove_file(aggregate_unresolved)?;
    request.cancellation.check()?;
    staging.commit().map_err(map_staged_error)?;
    Ok(ProcessBundleReportV1 {
        process_count,
        unresolved_reference_count: unresolved_count,
        peak_accounted_memory_bytes: request.memory_budget.peak(),
    })
}

fn materialize_process_bundle(
    request: &ProcessBundleRequest<'_>,
    process: &CanonicalEntity,
    bundle: &Path,
    unresolved: &mut impl Write,
    aggregate_unresolved: &mut impl Write,
) -> Result<(BTreeMap<String, u64>, u64), ProcessBundleError> {
    let process_id = process.internal_id.as_str();
    let mut counts = BTreeMap::new();
    let mut unresolved_count = 0_u64;
    if !copy_dependency(
        request,
        bundle,
        process_id,
        "processes",
        process_id,
        &mut counts,
        unresolved,
        aggregate_unresolved,
    )? {
        unresolved_count = unresolved_count.saturating_add(1);
    }
    for (category, id) in [
        ("contacts", crate::writers::contact_id_for_import()),
        ("sources", crate::writers::format_source_id_for_import()),
        ("sources", crate::writers::compliance_source_id_for_import()),
    ] {
        if !copy_dependency(
            request,
            bundle,
            process_id,
            category,
            &id,
            &mut counts,
            unresolved,
            aggregate_unresolved,
        )? {
            unresolved_count = unresolved_count.saturating_add(1);
        }
    }
    for source_id in referenced_ilcd_source_ids(process) {
        if !copy_dependency(
            request,
            bundle,
            process_id,
            "sources",
            &source_id,
            &mut counts,
            unresolved,
            aggregate_unresolved,
        )? {
            unresolved_count = unresolved_count.saturating_add(1);
        }
    }
    for exchange in request.store.iter_process_exchanges(process_id)? {
        request.cancellation.check()?;
        let exchange = exchange?;
        let Some(flow_id) = exchange.get("flowRefId").and_then(Value::as_str) else {
            unresolved_count = unresolved_count.saturating_add(1);
            write_unresolved(
                unresolved,
                aggregate_unresolved,
                process_id,
                "flows",
                "",
                "exchange.flowRefId",
            )?;
            continue;
        };
        if !copy_dependency(
            request,
            bundle,
            process_id,
            "flows",
            flow_id,
            &mut counts,
            unresolved,
            aggregate_unresolved,
        )? {
            unresolved_count = unresolved_count.saturating_add(1);
            continue;
        }
        let Some(flow) = request.store.get("flows", flow_id)? else {
            continue;
        };
        unresolved_count = unresolved_count.saturating_add(copy_flow_property_dependencies(
            request,
            bundle,
            process_id,
            &flow,
            &mut counts,
            unresolved,
            aggregate_unresolved,
        )?);
    }
    Ok((counts, unresolved_count))
}

fn copy_flow_property_dependencies(
    request: &ProcessBundleRequest<'_>,
    bundle: &Path,
    process_id: &str,
    flow: &CanonicalEntity,
    counts: &mut BTreeMap<String, u64>,
    unresolved: &mut impl Write,
    aggregate_unresolved: &mut impl Write,
) -> Result<u64, ProcessBundleError> {
    let mut unresolved_count = 0_u64;
    for property_id in flow_property_ids(flow) {
        if !copy_dependency(
            request,
            bundle,
            process_id,
            "flowproperties",
            &property_id,
            counts,
            unresolved,
            aggregate_unresolved,
        )? {
            unresolved_count = unresolved_count.saturating_add(1);
            continue;
        }
        if let Some(property) = request.store.get("flowproperties", &property_id)?
            && let Some(unit_group_id) = property.raw.get("unitGroupRefId").and_then(Value::as_str)
            && !copy_dependency(
                request,
                bundle,
                process_id,
                "unitgroups",
                unit_group_id,
                counts,
                unresolved,
                aggregate_unresolved,
            )?
        {
            unresolved_count = unresolved_count.saturating_add(1);
        }
    }
    Ok(unresolved_count)
}

fn referenced_ilcd_source_ids(process: &CanonicalEntity) -> Vec<String> {
    let Some(original) = process.raw.get("ilcdReferenceToDataSource") else {
        return Vec::new();
    };
    let items = original
        .as_array()
        .map_or_else(|| vec![original], |items| items.iter().collect());
    let mut ids = Vec::new();
    for item in items {
        if let Some(id) = item
            .get("@refObjectId")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|value| !value.is_empty())
            && !ids.iter().any(|existing| existing == id)
        {
            ids.push(id.to_owned());
        }
    }
    ids
}

fn flow_property_ids(flow: &CanonicalEntity) -> Vec<String> {
    if let Ok(normalized) = normalize_flow(flow) {
        let mut ids = Vec::new();
        for property in normalized.flow_properties {
            if !ids.contains(&property.flow_property_uuid) {
                ids.push(property.flow_property_uuid);
            }
        }
        return ids;
    }
    flow.raw
        .get("flowPropertyRefId")
        .and_then(Value::as_str)
        .map_or_default(|id| vec![id.to_owned()])
}

#[allow(clippy::too_many_arguments)]
fn copy_dependency(
    request: &ProcessBundleRequest<'_>,
    bundle: &Path,
    process_id: &str,
    category: &str,
    id: &str,
    counts: &mut BTreeMap<String, u64>,
    unresolved: &mut impl Write,
    aggregate_unresolved: &mut impl Write,
) -> Result<bool, ProcessBundleError> {
    request.cancellation.check()?;
    if !is_portable_component(category) || !is_portable_component(id) {
        write_unresolved(
            unresolved,
            aggregate_unresolved,
            process_id,
            category,
            id,
            "invalid_dependency_id",
        )?;
        return Ok(false);
    }
    let source = request.tidas_dir.join(category).join(format!("{id}.json"));
    if !source.is_file() {
        write_unresolved(
            unresolved,
            aggregate_unresolved,
            process_id,
            category,
            id,
            "dependency",
        )?;
        return Ok(false);
    }
    let target = bundle.join(category).join(format!("{id}.json"));
    if !target.exists() {
        fs::copy(source, target)?;
        *counts.entry(category.to_owned()).or_default() += 1;
    }
    Ok(true)
}

fn write_unresolved(
    local: &mut impl Write,
    aggregate: &mut impl Write,
    process_id: &str,
    category: &str,
    id: &str,
    path: &str,
) -> Result<(), ProcessBundleError> {
    let value = json!({
        "process_id": process_id,
        "category": category,
        "ref_id": id,
        "path": path,
    });
    serde_json::to_writer(&mut *local, &value)?;
    local.write_all(b"\n")?;
    serde_json::to_writer(&mut *aggregate, &value)?;
    aggregate.write_all(b"\n")?;
    Ok(())
}

fn write_manifest(
    bundle_dir: &Path,
    process_id: &str,
    counts: &BTreeMap<String, u64>,
    unresolved_path: &Path,
    unresolved_count: u64,
    request: &ProcessBundleRequest<'_>,
) -> Result<(), ProcessBundleError> {
    let mut writer = BufWriter::new(File::create(bundle_dir.join("manifest.json"))?);
    writer.write_all(b"{")?;
    serde_json::to_writer(&mut writer, "schema_version")?;
    writer.write_all(b":1,")?;
    serde_json::to_writer(&mut writer, "process_id")?;
    writer.write_all(b":")?;
    serde_json::to_writer(&mut writer, process_id)?;
    writer.write_all(b",\"bundle_tidas_dir\":\"tidas\",\"dependency_counts\":")?;
    serde_json::to_writer(&mut writer, counts)?;
    writer.write_all(b",\"files\":{")?;
    for (category_index, category) in BUNDLE_CATEGORIES.iter().enumerate() {
        request.cancellation.check()?;
        if category_index > 0 {
            writer.write_all(b",")?;
        }
        serde_json::to_writer(&mut writer, category)?;
        writer.write_all(b":[")?;
        let category_dir = bundle_dir.join("tidas").join(category);
        let mut first = true;
        for entry in WalkDir::new(&category_dir).max_depth(1).sort_by_file_name() {
            let entry = entry?;
            if !entry.file_type().is_file() {
                continue;
            }
            if !first {
                writer.write_all(b",")?;
            }
            let file_name = entry.file_name().to_string_lossy();
            serde_json::to_writer(&mut writer, &format!("tidas/{category}/{file_name}"))?;
            first = false;
        }
        writer.write_all(b"]")?;
    }
    writer.write_all(b"},\"unresolved_reference_count\":")?;
    serde_json::to_writer(&mut writer, &unresolved_count)?;
    writer.write_all(b",\"unresolved_references\":[")?;
    stream_jsonl_array(&mut writer, unresolved_path)?;
    writer.write_all(b"]}\n")?;
    writer.flush()?;
    Ok(())
}

fn stream_jsonl_array(writer: &mut impl Write, path: &Path) -> Result<(), ProcessBundleError> {
    let mut first = true;
    for line in BufReader::new(File::open(path)?).lines() {
        let line = line?;
        if line.is_empty() {
            continue;
        }
        if !first {
            writer.write_all(b",")?;
        }
        writer.write_all(line.as_bytes())?;
        first = false;
    }
    Ok(())
}

fn create_category_dirs(root: &Path) -> Result<(), ProcessBundleError> {
    for category in [
        "contacts",
        "sources",
        "unitgroups",
        "flowproperties",
        "flows",
        "processes",
        "lciamethods",
        "lifecyclemodels",
    ] {
        fs::create_dir_all(root.join(category))?;
    }
    Ok(())
}

fn map_staged_error(error: StagedDirectoryError) -> ProcessBundleError {
    match error {
        StagedDirectoryError::OutputNotDirectory(path) => {
            ProcessBundleError::Io(std::io::Error::new(
                std::io::ErrorKind::AlreadyExists,
                format!(
                    "output path exists and is not a directory: {}",
                    path.display()
                ),
            ))
        }
        StagedDirectoryError::CommitRollback {
            source, restore, ..
        } => ProcessBundleError::CommitRollback { source, restore },
        StagedDirectoryError::Io(source) => ProcessBundleError::Io(source),
    }
}

#[derive(Debug, Error)]
pub enum ProcessBundleError {
    #[error("TIDAS package is not a directory: {0}")]
    InputNotDirectory(PathBuf),
    #[error("process bundle size overflow")]
    SizeOverflow,
    #[error(
        "failed to commit process bundles and restore previous output: commit={source}; restore={restore}"
    )]
    CommitRollback {
        source: std::io::Error,
        restore: std::io::Error,
    },
    #[error("process bundle I/O failed: {0}")]
    Io(#[from] std::io::Error),
    #[error("process bundle JSON failed: {0}")]
    Json(#[from] serde_json::Error),
    #[error("process bundle traversal failed: {0}")]
    Walk(#[from] walkdir::Error),
    #[error("process bundle runtime failed: {0}")]
    Runtime(#[from] RuntimeError),
    #[error("process bundle canonical store failed: {0}")]
    Store(#[from] StoreError),
}

#[cfg(test)]
mod tests {
    use tempfile::tempdir;
    use tidas_runtime::{CancellationToken, MemoryBudget};
    use tidas_validation::{ValidationRequest, validate_tidas_package};

    use super::*;
    use crate::adapters::{AdapterContext, SimaProCsvAdapter, SourceAdapter};
    use crate::report::IssueSpool;
    use crate::writers::{TidasWriteRequest, write_tidas_package};

    #[test]
    fn bundle_materialization_uses_disk_dependencies_and_is_valid() {
        let directory = tempdir().unwrap();
        let source = directory.path().join("source.csv");
        fs::write(
            &source,
            b"{SimaPro 9.5}\n\nProcess\n\nProcess name\nSteel\n\nProducts\nSteel | production route | GLO;kg;1\n\nEnd\n",
        )
        .unwrap();
        let cancellation = CancellationToken::default();
        let memory_budget = MemoryBudget::new(16 * 1024 * 1024);
        let mut store = CanonicalStore::create(Some(directory.path())).unwrap();
        let mut issues = IssueSpool::new(Vec::new(), 64 * 1024);
        SimaProCsvAdapter
            .read(
                &AdapterContext {
                    source: &source,
                    cancellation: &cancellation,
                    memory_budget: &memory_budget,
                    max_entry_bytes: 1024 * 1024,
                },
                &mut store,
                &mut issues,
            )
            .unwrap();
        issues.finish().unwrap();
        let tidas = directory.path().join("tidas");
        write_tidas_package(&TidasWriteRequest {
            store: &store,
            output_dir: &tidas,
            cancellation: &cancellation,
            memory_budget: &memory_budget,
        })
        .unwrap();
        let bundles = directory.path().join("bundles");
        let report = write_process_bundles(&ProcessBundleRequest {
            store: &store,
            tidas_dir: &tidas,
            output_dir: &bundles,
            cancellation: &cancellation,
            memory_budget: &memory_budget,
        })
        .unwrap();
        assert_eq!(report.process_count, 1);
        assert_eq!(report.unresolved_reference_count, 0);
        let process_id = store
            .iter_type("processes")
            .unwrap()
            .next()
            .unwrap()
            .unwrap()
            .internal_id;
        let validation = validate_tidas_package(&ValidationRequest {
            input_dir: bundles.join(process_id).join("tidas"),
            issue_spool: None,
            cancellation,
            memory_budget,
            queue_capacity: 2,
            progress: None,
        })
        .unwrap();
        assert!(validation.summary.ok, "{:?}", validation.summary);
    }

    #[test]
    #[allow(clippy::too_many_lines)]
    fn bundle_blocks_traversal_copies_multi_properties_ilcd_sources_and_counts_missing_base() {
        let directory = tempdir().unwrap();
        let tidas = directory.path().join("tidas");
        for category in [
            "contacts",
            "sources",
            "unitgroups",
            "flowproperties",
            "flows",
            "processes",
        ] {
            fs::create_dir_all(tidas.join(category)).unwrap();
        }
        // Plant a secret file outside `flows/` that `../secret` would reach without validation.
        fs::write(tidas.join("secret.json"), b"{\"secret\":true}").unwrap();
        let proc_id = "11111111-1111-4111-8111-111111111111";
        let flow_id = "22222222-2222-4222-8222-222222222222";
        let fp1 = "33333333-3333-4333-8333-333333333333";
        let fp2 = "44444444-4444-4444-8444-444444444444";
        let ug1 = "55555555-5555-4555-8555-555555555555";
        let ug2 = "66666666-6666-4666-8666-666666666666";
        let ilcd_source = "77777777-7777-4777-8777-777777777777";
        for (cat, id) in [
            ("processes", proc_id),
            ("contacts", &crate::writers::contact_id_for_import()),
            ("sources", &crate::writers::format_source_id_for_import()),
            ("sources", ilcd_source),
            ("flows", flow_id),
            ("flowproperties", fp1),
            ("flowproperties", fp2),
            ("unitgroups", ug1),
            ("unitgroups", ug2),
        ] {
            fs::write(tidas.join(cat).join(format!("{id}.json")), b"{}").unwrap();
        }
        // Intentionally omit compliance_source_id_for_import() to verify base-dependency counting.

        let mut store = CanonicalStore::create(Some(directory.path())).unwrap();
        store
            .add(&CanonicalEntity {
                entity_type: "unitgroups".to_owned(),
                internal_id: ug1.to_owned(),
                external_id: None,
                name: Some("Mass".to_owned()),
                category_path: Vec::new(),
                raw: serde_json::Map::new(),
            })
            .unwrap();
        store
            .add(&CanonicalEntity {
                entity_type: "unitgroups".to_owned(),
                internal_id: ug2.to_owned(),
                external_id: None,
                name: Some("Energy".to_owned()),
                category_path: Vec::new(),
                raw: serde_json::Map::new(),
            })
            .unwrap();
        for (fp, ug) in [(fp1, ug1), (fp2, ug2)] {
            store
                .add(&CanonicalEntity {
                    entity_type: "flowproperties".to_owned(),
                    internal_id: fp.to_owned(),
                    external_id: None,
                    name: Some("Prop".to_owned()),
                    category_path: Vec::new(),
                    raw: serde_json::Map::from_iter([(
                        "unitGroupRefId".to_owned(),
                        Value::String(ug.to_owned()),
                    )]),
                })
                .unwrap();
        }
        store
            .add(&CanonicalEntity {
                entity_type: "flows".to_owned(),
                internal_id: flow_id.to_owned(),
                external_id: None,
                name: Some("Fuel".to_owned()),
                category_path: Vec::new(),
                raw: serde_json::Map::from_iter([
                    ("flowType".to_owned(), json!("PRODUCT_FLOW")),
                    (
                        "flowName".to_owned(),
                        json!({"treatmentStandardsRoutes": "route", "mixAndLocationTypes": "GLO"}),
                    ),
                    (
                        "flowProperties".to_owned(),
                        json!([
                            {"flowProperty": {"@id": fp1, "name": "Mass"}, "conversionFactor": "1", "isRefFlowProperty": true},
                            {"flowProperty": {"@id": fp2, "name": "Energy"}, "conversionFactor": "42", "isRefFlowProperty": false}
                        ]),
                    ),
                ]),
            })
            .unwrap();
        store
            .add(&CanonicalEntity {
                entity_type: "processes".to_owned(),
                internal_id: proc_id.to_owned(),
                external_id: None,
                name: Some("P".to_owned()),
                category_path: Vec::new(),
                raw: serde_json::Map::from_iter([(
                    "ilcdReferenceToDataSource".to_owned(),
                    json!({"@refObjectId": ilcd_source}),
                )]),
            })
            .unwrap();
        let mut ex_writer = store.open_process_exchange_writer(proc_id).unwrap();
        ex_writer
            .push(json!({"flowRefId": "../secret"}).as_object().unwrap())
            .unwrap();
        ex_writer
            .push(json!({"flowRefId": flow_id}).as_object().unwrap())
            .unwrap();
        ex_writer.finish().unwrap();

        let bundles = directory.path().join("bundles");
        let report = write_process_bundles(&ProcessBundleRequest {
            store: &store,
            tidas_dir: &tidas,
            output_dir: &bundles,
            cancellation: &CancellationToken::default(),
            memory_budget: &MemoryBudget::new(8 * 1024 * 1024),
        })
        .unwrap();
        assert_eq!(report.process_count, 1);
        // Missing compliance source (1) + traversal flowRefId "../secret" (1)
        assert_eq!(report.unresolved_reference_count, 2);
        let bundle_tidas = bundles.join(proc_id).join("tidas");
        assert!(!bundle_tidas.join("secret.json").exists());
        assert!(
            bundle_tidas
                .join(format!("flowproperties/{fp1}.json"))
                .is_file()
        );
        assert!(
            bundle_tidas
                .join(format!("flowproperties/{fp2}.json"))
                .is_file()
        );
        assert!(
            bundle_tidas
                .join(format!("unitgroups/{ug1}.json"))
                .is_file()
        );
        assert!(
            bundle_tidas
                .join(format!("unitgroups/{ug2}.json"))
                .is_file()
        );
        assert!(
            bundle_tidas
                .join(format!("sources/{ilcd_source}.json"))
                .is_file()
        );
    }
}

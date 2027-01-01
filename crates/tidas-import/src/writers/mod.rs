mod common;
mod contact_source;
mod lifecycle;
mod process;
mod unit_flow;

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{BufReader, BufWriter, Read, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tempfile::Builder;
use thiserror::Error;
use tidas_conversion::{
    ConversionDirection, ConversionError, ConversionReportV1, ConversionRequest, convert_directory,
};
use tidas_runtime::{
    CancellationToken, MemoryBudget, MemoryReservation, RuntimeError, StagedDirectory,
    StagedDirectoryError, digest_hex,
};
use walkdir::WalkDir;

use crate::normalization::{FlowDatasetType, FlowNormalizationError, normalize_flow};
use crate::store::{CanonicalStore, StoreError};

use self::process::ProcessWriteError;
pub(crate) use self::process::annual_volume;

pub(crate) fn contact_id_for_import() -> String {
    common::contact_id()
}

pub(crate) fn format_source_id_for_import() -> String {
    common::format_source_id()
}

pub(crate) fn compliance_source_id_for_import() -> String {
    common::compliance_source_id()
}

pub const IMPORT_PACKAGE_REPORT_SCHEMA_V1: &str = "tidas.import-package-report.v1";
pub const IMPORT_PACKAGE_REPORT_JSON_SCHEMA_V1: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/contracts/import-package-report.v1.schema.json"
));
const CATEGORY_ORDER: [&str; 8] = [
    "contacts",
    "sources",
    "unitgroups",
    "flowproperties",
    "flows",
    "processes",
    "lciamethods",
    "lifecyclemodels",
];
const HASH_BUFFER_BYTES: usize = 1024 * 1024;

pub struct TidasWriteRequest<'a> {
    pub store: &'a CanonicalStore,
    pub output_dir: &'a Path,
    pub cancellation: &'a CancellationToken,
    pub memory_budget: &'a MemoryBudget,
}

pub struct IlcdWriteRequest<'a> {
    pub store: &'a CanonicalStore,
    pub output_dir: &'a Path,
    pub cancellation: &'a CancellationToken,
    pub memory_budget: &'a MemoryBudget,
    pub queue_capacity: usize,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PackageWriteReportV1 {
    pub schema_version: String,
    pub output_format: String,
    pub object_counts: BTreeMap<String, u64>,
    pub output_bytes: u64,
    pub output_tree_sha256: String,
    pub asset_fingerprint: String,
    pub peak_accounted_memory_bytes: u64,
}

#[derive(Clone, Debug)]
pub struct IlcdWriteReportV1 {
    pub canonical_tidas: PackageWriteReportV1,
    pub conversion: ConversionReportV1,
}

pub fn write_tidas_package(
    request: &TidasWriteRequest<'_>,
) -> Result<PackageWriteReportV1, PackageWriteError> {
    request.cancellation.check()?;
    reject_unsupported_entities(request.store)?;
    let staging = StagedDirectory::new(
        request.output_dir,
        ".tidas-import-output-",
        ".tidas-import-backup-",
    )
    .map_err(map_staged_error)?;
    for category in CATEGORY_ORDER {
        fs::create_dir_all(staging.path().join(category))?;
    }
    let mut counts = BTreeMap::new();
    let (contact_id, contact) = contact_source::contact();
    write_dataset(staging.path(), "contacts", &contact_id, &contact, request)?;
    counts.insert("contacts".to_owned(), 1);
    for (id, source) in contact_source::sources() {
        write_dataset(staging.path(), "sources", &id, &source, request)?;
        *counts.entry("sources".to_owned()).or_default() += 1;
    }
    write_entities(request, staging.path(), "contacts", &mut counts, |entity| {
        Ok(contact_source::canonical_contact(entity))
    })?;
    write_entities(request, staging.path(), "sources", &mut counts, |entity| {
        Ok(contact_source::canonical_source(entity))
    })?;
    let (unit_group_versions, ug_reservation) = write_versioned_entities(
        request,
        staging.path(),
        "unitgroups",
        &mut counts,
        |entity| Ok(unit_flow::unit_group(entity)),
    )?;
    let (flow_property_versions, fp_reservation) = write_versioned_entities(
        request,
        staging.path(),
        "flowproperties",
        &mut counts,
        |entity| Ok(unit_flow::flow_property(entity, &unit_group_versions)),
    )?;
    drop((unit_group_versions, ug_reservation));
    let (flow_types, flow_versions, flow_index_reservation) = write_flow_entities(
        request,
        staging.path(),
        &flow_property_versions,
        &mut counts,
    )?;
    drop((flow_property_versions, fp_reservation));
    write_process_entities(
        request,
        staging.path(),
        &flow_types,
        &flow_versions,
        &mut counts,
    )?;
    drop((flow_types, flow_versions, flow_index_reservation));
    write_entities(
        request,
        staging.path(),
        "lifecyclemodels",
        &mut counts,
        |entity| Ok(lifecycle::lifecycle_model(entity)),
    )?;
    let (output_bytes, output_tree_sha256) = hash_tree(staging.path(), request)?;
    let report = PackageWriteReportV1 {
        schema_version: IMPORT_PACKAGE_REPORT_SCHEMA_V1.to_owned(),
        output_format: "tidas-json".to_owned(),
        object_counts: counts,
        output_bytes,
        output_tree_sha256,
        asset_fingerprint: tidas_assets::asset_fingerprint()?,
        peak_accounted_memory_bytes: request.memory_budget.peak(),
    };
    request.cancellation.check()?;
    staging.commit().map_err(map_staged_error)?;
    Ok(report)
}

type FlowIndexResult = (
    BTreeMap<String, FlowDatasetType>,
    BTreeMap<String, String>,
    MemoryReservation,
);

fn write_flow_entities(
    request: &TidasWriteRequest<'_>,
    root: &Path,
    flow_property_versions: &BTreeMap<String, String>,
    counts: &mut BTreeMap<String, u64>,
) -> Result<FlowIndexResult, PackageWriteError> {
    let mut flow_types = BTreeMap::new();
    let mut flow_versions = BTreeMap::new();
    let mut reservation = request.memory_budget.reserve(0)?;
    for entity in request.store.iter_type("flows")? {
        request.cancellation.check()?;
        let entity = entity?;
        let flow = normalize_flow(&entity)?;
        let dataset = unit_flow::flow(&flow, flow_property_versions);
        write_dataset(root, "flows", &flow.id, &dataset, request)?;
        *counts.entry("flows".to_owned()).or_default() += 1;
        let mut entry_bytes = u64::try_from(flow.id.len().saturating_add(64))
            .map_err(|_| PackageWriteError::SizeOverflow)?;
        if let Some(version) = common::normalize_version(flow.version.as_deref()) {
            entry_bytes = entry_bytes
                .checked_add(
                    u64::try_from(
                        flow.id
                            .len()
                            .saturating_add(version.len())
                            .saturating_add(64),
                    )
                    .map_err(|_| PackageWriteError::SizeOverflow)?,
                )
                .ok_or(PackageWriteError::SizeOverflow)?;
            flow_versions.insert(flow.id.clone(), version);
        }
        reservation.reserve_additional(entry_bytes)?;
        flow_types.insert(flow.id, flow.dataset_type);
    }
    Ok((flow_types, flow_versions, reservation))
}

pub fn write_ilcd_package(
    request: &IlcdWriteRequest<'_>,
) -> Result<IlcdWriteReportV1, PackageWriteError> {
    request.cancellation.check()?;
    let parent = tidas_runtime::parent_dir_or_current(request.output_dir);
    fs::create_dir_all(parent)?;
    let canonical = Builder::new()
        .prefix(".tidas-import-canonical-")
        .tempdir_in(parent)?;
    let canonical_root = canonical.path().join("tidas");
    let canonical_tidas = write_tidas_package(&TidasWriteRequest {
        store: request.store,
        output_dir: &canonical_root,
        cancellation: request.cancellation,
        memory_budget: request.memory_budget,
    })?;
    let conversion = convert_directory(&ConversionRequest {
        input_dir: canonical_root,
        output_dir: request.output_dir.to_path_buf(),
        direction: ConversionDirection::TidasToIlcd,
        cancellation: request.cancellation.clone(),
        memory_budget: request.memory_budget.clone(),
        queue_capacity: request.queue_capacity,
        progress: None,
    })?;
    Ok(IlcdWriteReportV1 {
        canonical_tidas,
        conversion,
    })
}

fn write_versioned_entities(
    request: &TidasWriteRequest<'_>,
    root: &Path,
    category: &str,
    counts: &mut BTreeMap<String, u64>,
    build: impl Fn(&crate::model::CanonicalEntity) -> Result<Value, PackageWriteError>,
) -> Result<(BTreeMap<String, String>, MemoryReservation), PackageWriteError> {
    let mut versions = BTreeMap::new();
    let mut reservation = request.memory_budget.reserve(0)?;
    for entity in request.store.iter_type(category)? {
        request.cancellation.check()?;
        let entity = entity?;
        if let Some(version) =
            common::normalize_version(entity.raw.get("version").and_then(Value::as_str))
        {
            let entry_bytes = u64::try_from(
                entity
                    .internal_id
                    .len()
                    .saturating_add(version.len())
                    .saturating_add(64),
            )
            .map_err(|_| PackageWriteError::SizeOverflow)?;
            reservation.reserve_additional(entry_bytes)?;
            versions.insert(entity.internal_id.clone(), version);
        }
        let dataset = build(&entity)?;
        write_dataset(root, category, &entity.internal_id, &dataset, request)?;
        *counts.entry(category.to_owned()).or_default() += 1;
    }
    Ok((versions, reservation))
}

fn write_entities(
    request: &TidasWriteRequest<'_>,
    root: &Path,
    category: &str,
    counts: &mut BTreeMap<String, u64>,
    build: impl Fn(&crate::model::CanonicalEntity) -> Result<Value, PackageWriteError>,
) -> Result<(), PackageWriteError> {
    for entity in request.store.iter_type(category)? {
        request.cancellation.check()?;
        let entity = entity?;
        let dataset = build(&entity)?;
        write_dataset(root, category, &entity.internal_id, &dataset, request)?;
        *counts.entry(category.to_owned()).or_default() += 1;
    }
    Ok(())
}

fn write_process_entities(
    request: &TidasWriteRequest<'_>,
    root: &Path,
    flow_types: &BTreeMap<String, FlowDatasetType>,
    flow_versions: &BTreeMap<String, String>,
    counts: &mut BTreeMap<String, u64>,
) -> Result<(), PackageWriteError> {
    for entity in request.store.iter_type("processes")? {
        request.cancellation.check()?;
        let mut entity = entity?;
        if let Some(original_references) = entity.raw.get("ilcdReferenceToDataSource") {
            let process_file = entity
                .raw
                .get("sourceTrace")
                .and_then(|trace| trace.get("file"))
                .and_then(Value::as_str)
                .ok_or(PackageWriteError::InvalidIlcdSourceReference)?;
            let canonical =
                canonical_ilcd_source_references(request.store, original_references, process_file)?;
            entity
                .raw
                .insert("ilcdCanonicalSourceReferences".to_owned(), canonical);
        }
        let preserve_ilcd_ids = entity
            .raw
            .get("sourceTrace")
            .and_then(|trace| trace.get("format"))
            .and_then(Value::as_str)
            == Some("ilcd");
        let mut declared_reference = None;
        let mut output_reference = None;
        let mut first_non_avoided_reference = None;
        let mut first_reference = None;
        for (index, exchange) in request
            .store
            .iter_process_exchanges(&entity.internal_id)?
            .enumerate()
        {
            request.cancellation.check()?;
            let exchange = exchange?;
            let is_avoided = exchange
                .get("isAvoidedProduct")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let reference = (
                process_exchange_id(&exchange, index, preserve_ilcd_ids),
                process::functional_unit(&exchange),
            );
            first_reference.get_or_insert_with(|| reference.clone());
            if !is_avoided {
                first_non_avoided_reference.get_or_insert_with(|| reference.clone());
            }
            if declared_reference.is_none()
                && exchange
                    .get("isQuantitativeReference")
                    .and_then(Value::as_bool)
                    .unwrap_or(false)
            {
                declared_reference = Some(reference.clone());
            }
            if output_reference.is_none()
                && !exchange
                    .get("isInput")
                    .and_then(Value::as_bool)
                    .unwrap_or(false)
                && !is_avoided
            {
                output_reference = Some(reference);
            }
        }
        let quantitative_reference = if let Some(reference) = entity.raw.get("ilcdNonFlowReference")
        {
            reference.clone()
        } else {
            let (reference, functional_unit) = declared_reference
                .or(output_reference)
                .or(first_non_avoided_reference)
                .or(first_reference)
                .ok_or_else(|| PackageWriteError::ProcessNoExchanges(entity.internal_id.clone()))?;
            json!({
                "@type": "Reference flow(s)",
                "referenceToReferenceFlow": reference,
                "functionalUnitOrOther": common::localized(&functional_unit),
            })
        };
        let base = process::process_base(&entity, &quantitative_reference)?;
        write_process_dataset(
            root,
            &entity.internal_id,
            &base,
            request,
            preserve_ilcd_ids,
            flow_types,
            flow_versions,
        )?;
        *counts.entry("processes".to_owned()).or_default() += 1;
    }
    Ok(())
}

fn process_exchange_id(
    exchange: &serde_json::Map<String, Value>,
    index: usize,
    preserve_ilcd_ids: bool,
) -> String {
    if preserve_ilcd_ids && let Some(id) = exchange.get("internalId").and_then(Value::as_str) {
        return id.to_owned();
    }
    index.saturating_add(1).to_string()
}

fn canonical_ilcd_source_references(
    store: &CanonicalStore,
    original: &Value,
    process_file: &str,
) -> Result<Value, PackageWriteError> {
    let mut references = Vec::new();
    let originals = original
        .as_array()
        .map_or_else(|| vec![original], |items| items.iter().collect());
    for reference in originals {
        let Some(id) = reference.get("@refObjectId").and_then(Value::as_str) else {
            return Err(PackageWriteError::InvalidIlcdSourceReference);
        };
        let source = store
            .get("sources", id)?
            .ok_or_else(|| PackageWriteError::MissingIlcdSource(id.to_owned()))?;
        if let Some(uri) = reference.get("@uri").and_then(Value::as_str)
            && let Some(resolved) = package_local_source_path(process_file, uri)?
        {
            let source_file = source
                .raw
                .get("sourceTrace")
                .and_then(|trace| trace.get("file"))
                .and_then(Value::as_str)
                .ok_or(PackageWriteError::InvalidIlcdSourceReference)?;
            if resolved != source_file.replace('\\', "/") {
                return Err(PackageWriteError::IlcdSourceUriMismatch(id.to_owned()));
            }
        }
        let version = source
            .raw
            .get("version")
            .and_then(Value::as_str)
            .unwrap_or(common::DEFAULT_VERSION);
        if let Some(referenced_version) = reference.get("@version").and_then(Value::as_str)
            && referenced_version != version
        {
            return Err(PackageWriteError::IlcdSourceVersionMismatch {
                id: id.to_owned(),
                referenced: referenced_version.to_owned(),
                imported: version.to_owned(),
            });
        }
        let description = reference
            .get("common:shortDescription")
            .map(common::localized_from_source)
            .or_else(|| {
                source
                    .raw
                    .get("ilcdShortName")
                    .map(common::localized_from_source)
            })
            .unwrap_or_else(|| common::localized(source.name.as_deref().unwrap_or("Source")));
        let mut canonical = common::dataset_ref_version(
            reference
                .get("@type")
                .and_then(Value::as_str)
                .unwrap_or("source data set"),
            id,
            source.name.as_deref().unwrap_or("Source"),
            "sources",
            Some(version),
        );
        canonical["common:shortDescription"] = description;
        if let Some(sub_reference) = reference.get("common:subReference") {
            canonical["common:subReference"] = sub_reference.clone();
        }
        references.push(canonical);
    }
    Ok(if references.len() == 1 {
        references.remove(0)
    } else {
        Value::Array(references)
    })
}

fn package_local_source_path(
    process_file: &str,
    uri: &str,
) -> Result<Option<String>, PackageWriteError> {
    let normalized_uri = uri.replace('\\', "/");
    let has_scheme = normalized_uri.split_once(':').is_some_and(|(scheme, _)| {
        !scheme.is_empty()
            && scheme.bytes().enumerate().all(|(index, byte)| {
                byte.is_ascii_alphabetic()
                    || (index > 0 && (byte.is_ascii_digit() || matches!(byte, b'+' | b'-' | b'.')))
            })
    });
    if has_scheme || normalized_uri.starts_with("//") {
        return Ok(None);
    }
    let path = normalized_uri.split(['?', '#']).next().unwrap_or_default();
    if path.is_empty() || path.starts_with('/') {
        return Err(PackageWriteError::InvalidIlcdLocalSourceUri);
    }
    let mut parts = process_file
        .split('/')
        .map(ToOwned::to_owned)
        .collect::<Vec<_>>();
    if parts.pop().is_none() {
        return Err(PackageWriteError::InvalidIlcdSourceReference);
    }
    for segment in path.split('/') {
        match segment {
            "" | "." => {}
            ".." => {
                if parts.pop().is_none() {
                    return Err(PackageWriteError::InvalidIlcdLocalSourceUri);
                }
            }
            _ => parts.push(segment.to_owned()),
        }
    }
    Ok(Some(parts.join("/")))
}

fn write_process_dataset(
    root: &Path,
    process_id: &str,
    base: &Value,
    request: &TidasWriteRequest<'_>,
    preserve_ilcd_ids: bool,
    flow_types: &BTreeMap<String, FlowDatasetType>,
    flow_versions: &BTreeMap<String, String>,
) -> Result<(), PackageWriteError> {
    let dataset = base
        .get("processDataSet")
        .ok_or(PackageWriteError::ProcessBaseShape)?;
    let mut dataset_bytes = serde_json::to_vec(dataset)?;
    if dataset_bytes.pop() != Some(b'}') {
        return Err(PackageWriteError::ProcessBaseShape);
    }
    let accounted =
        u64::try_from(dataset_bytes.len()).map_err(|_| PackageWriteError::SizeOverflow)?;
    let _base_reservation = request.memory_budget.reserve(accounted)?;
    let path = root.join("processes").join(format!("{process_id}.json"));
    let mut writer = BufWriter::new(File::create(path)?);
    writer.write_all(br#"{"processDataSet":"#)?;
    writer.write_all(&dataset_bytes)?;
    writer.write_all(br#","exchanges":{"exchange":["#)?;
    let mut first = true;
    for (index, exchange) in request
        .store
        .iter_process_exchanges(process_id)?
        .enumerate()
    {
        request.cancellation.check()?;
        let exchange = exchange?;
        let internal_id = process_exchange_id(&exchange, index, preserve_ilcd_ids);
        let flow_ref_id = exchange.get("flowRefId").and_then(Value::as_str);
        let store_flow_type = flow_ref_id.and_then(|id| flow_types.get(id).copied());
        let store_flow_version =
            flow_ref_id.and_then(|id| flow_versions.get(id).map(String::as_str));
        let item =
            process::exchange_item(&exchange, &internal_id, store_flow_type, store_flow_version)?;
        let bytes = serde_json::to_vec(&item)?;
        let accounted = u64::try_from(bytes.len()).map_err(|_| PackageWriteError::SizeOverflow)?;
        let _reservation = request.memory_budget.reserve(accounted)?;
        if !first {
            writer.write_all(b",")?;
        }
        writer.write_all(&bytes)?;
        first = false;
    }
    writer.write_all(b"]}}}\n")?;
    writer.flush()?;
    Ok(())
}

fn write_dataset(
    root: &Path,
    category: &str,
    id: &str,
    dataset: &Value,
    request: &TidasWriteRequest<'_>,
) -> Result<(), PackageWriteError> {
    let mut bytes = serde_json::to_vec_pretty(dataset)?;
    bytes.push(b'\n');
    let accounted = u64::try_from(bytes.len()).map_err(|_| PackageWriteError::SizeOverflow)?;
    let _reservation = request.memory_budget.reserve(accounted)?;
    let path = root.join(category).join(format!("{id}.json"));
    let mut writer = BufWriter::new(File::create(path)?);
    writer.write_all(&bytes)?;
    writer.flush()?;
    Ok(())
}

fn reject_unsupported_entities(store: &CanonicalStore) -> Result<(), PackageWriteError> {
    if store.counts().get("lciamethods").copied().unwrap_or(0) > 0 {
        return Err(PackageWriteError::UnsupportedCanonicalType(
            "lciamethods".to_owned(),
        ));
    }
    for (category, reserved) in [
        ("contacts", vec![common::contact_id()]),
        (
            "sources",
            vec![common::format_source_id(), common::compliance_source_id()],
        ),
    ] {
        for id in reserved {
            if store.get(category, &id)?.is_some() {
                return Err(PackageWriteError::ReservedIdentifier { category, id });
            }
        }
    }
    Ok(())
}

fn hash_tree(
    root: &Path,
    request: &TidasWriteRequest<'_>,
) -> Result<(u64, String), PackageWriteError> {
    let buffer_bytes =
        u64::try_from(HASH_BUFFER_BYTES).map_err(|_| PackageWriteError::SizeOverflow)?;
    let _reservation = request.memory_budget.reserve(buffer_bytes)?;
    let mut buffer = vec![0_u8; HASH_BUFFER_BYTES];
    let mut hasher = Sha256::new();
    let mut total = 0_u64;
    let entries = WalkDir::new(root)
        .follow_links(false)
        .sort_by_file_name()
        .into_iter();
    for entry in entries {
        request.cancellation.check()?;
        let entry = entry?;
        if !entry.file_type().is_file() {
            continue;
        }
        let relative = entry
            .path()
            .strip_prefix(root)
            .map_err(|_| PackageWriteError::OutsideOutput(entry.path().to_path_buf()))?;
        let normalized = relative.to_string_lossy().replace('\\', "/");
        hasher.update(normalized.as_bytes());
        hasher.update([0]);
        let mut reader = BufReader::new(File::open(entry.path())?);
        loop {
            request.cancellation.check()?;
            let read = reader.read(&mut buffer)?;
            if read == 0 {
                break;
            }
            total = total
                .checked_add(u64::try_from(read).map_err(|_| PackageWriteError::SizeOverflow)?)
                .ok_or(PackageWriteError::SizeOverflow)?;
            hasher.update(&buffer[..read]);
        }
        hasher.update([0xff]);
    }
    Ok((total, digest_hex(hasher.finalize())))
}

fn map_staged_error(error: StagedDirectoryError) -> PackageWriteError {
    match error {
        StagedDirectoryError::OutputNotDirectory(path) => {
            PackageWriteError::OutputNotDirectory(path)
        }
        StagedDirectoryError::CommitRollback {
            source, restore, ..
        } => PackageWriteError::CommitRollback { source, restore },
        StagedDirectoryError::Io(source) => PackageWriteError::Io(source),
    }
}

#[derive(Debug, Error)]
pub enum PackageWriteError {
    #[error("output path exists and is not a directory: {0}")]
    OutputNotDirectory(PathBuf),
    #[error("canonical entity type has no native TIDAS writer yet: {0}")]
    UnsupportedCanonicalType(String),
    #[error("canonical {category} entity uses reserved import dependency id {id}")]
    ReservedIdentifier { category: &'static str, id: String },
    #[error("process {0} has no canonical exchanges")]
    ProcessNoExchanges(String),
    #[error("ILCD Process has a source reference without a data set UUID")]
    InvalidIlcdSourceReference,
    #[error("ILCD Process source reference has a package-local URI that cannot be resolved")]
    InvalidIlcdLocalSourceUri,
    #[error("ILCD Process source reference {0} has a local URI pointing to a different file")]
    IlcdSourceUriMismatch(String),
    #[error("ILCD Process references source {0}, which is absent from the imported package")]
    MissingIlcdSource(String),
    #[error(
        "ILCD Process references source {id} version {referenced}, but imported version is {imported}"
    )]
    IlcdSourceVersionMismatch {
        id: String,
        referenced: String,
        imported: String,
    },
    #[error("native process base dataset has an invalid shape")]
    ProcessBaseShape,
    #[error("output path escaped staging root: {0}")]
    OutsideOutput(PathBuf),
    #[error("package size overflow")]
    SizeOverflow,
    #[error(
        "failed to commit output and restore previous output: commit={source}; restore={restore}"
    )]
    CommitRollback {
        source: std::io::Error,
        restore: std::io::Error,
    },
    #[error("package writer I/O failed: {0}")]
    Io(#[from] std::io::Error),
    #[error("package writer JSON failed: {0}")]
    Json(#[from] serde_json::Error),
    #[error("package writer traversal failed: {0}")]
    Walk(#[from] walkdir::Error),
    #[error("package writer runtime failed: {0}")]
    Runtime(#[from] RuntimeError),
    #[error("canonical store failed: {0}")]
    Store(#[from] StoreError),
    #[error("flow normalization/preflight failed: {0}")]
    FlowPreflight(#[from] FlowNormalizationError),
    #[error("process writer failed: {0}")]
    Process(#[from] ProcessWriteError),
    #[error("asset verification failed: {0}")]
    Asset(#[from] tidas_assets::AssetError),
    #[error("ILCD conversion failed: {0}")]
    Conversion(#[from] ConversionError),
}

#[cfg(test)]
mod tests {
    use tempfile::tempdir;
    use tidas_validation::{ValidationRequest, validate_tidas_package};

    use super::*;
    use crate::adapters::{AdapterContext, SourceAdapter};
    use crate::report::IssueSpool;

    #[test]
    fn simapro_store_writes_schema_valid_deterministic_tidas_and_ilcd() {
        let directory = tempdir().unwrap();
        let source = directory.path().join("source.csv");
        fs::write(
            &source,
            b"{SimaPro 9.5}\n{CSV separator: semicolon}\n\nProcess\n\nProcess name\nSteel production\n\nComment\nfixture\n\nProducts\nSteel | production route | GLO;kg;1\n\nEmissions to air\nCarbon dioxide;air;kg;2.5\n\nEnd\n",
        )
        .unwrap();
        let cancellation = CancellationToken::default();
        let memory_budget = MemoryBudget::new(32 * 1024 * 1024);
        let mut store = CanonicalStore::create(Some(directory.path())).unwrap();
        let mut issues = IssueSpool::new(Vec::new(), 64 * 1024);
        crate::adapters::SimaProCsvAdapter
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

        let first = directory.path().join("first");
        let second = directory.path().join("second");
        let first_report = write_tidas_package(&TidasWriteRequest {
            store: &store,
            output_dir: &first,
            cancellation: &cancellation,
            memory_budget: &memory_budget,
        })
        .unwrap();
        let second_report = write_tidas_package(&TidasWriteRequest {
            store: &store,
            output_dir: &second,
            cancellation: &cancellation,
            memory_budget: &memory_budget,
        })
        .unwrap();
        assert_eq!(
            first_report.output_tree_sha256,
            second_report.output_tree_sha256
        );
        assert_eq!(first_report.object_counts["processes"], 1);
        assert_eq!(first_report.object_counts["flows"], 2);
        assert_eq!(first_report.object_counts["unitgroups"], 1);
        assert_eq!(first_report.object_counts["flowproperties"], 1);
        let tidas_issues = directory.path().join("tidas-issues.jsonl");
        let validation = validate_tidas_package(&ValidationRequest {
            input_dir: first.clone(),
            issue_spool: Some(tidas_issues.clone()),
            cancellation: cancellation.clone(),
            memory_budget: memory_budget.clone(),
            queue_capacity: 2,
            progress: None,
        })
        .unwrap();
        assert!(
            validation.summary.ok,
            "validation summary: {:?}; issues: {}",
            validation.summary,
            fs::read_to_string(tidas_issues).unwrap_or_default(),
        );
        let flow_property = fs::read_to_string(first.join("flowproperties").join(format!(
            "{}.json",
            common::stable_id("tidas-tools/import/flowproperty/kg")
        )))
        .unwrap();
        assert!(flow_property.contains("Amount in kg"));

        let ilcd = directory.path().join("ilcd");
        let ilcd_report = write_ilcd_package(&IlcdWriteRequest {
            store: &store,
            output_dir: &ilcd,
            cancellation: &cancellation,
            memory_budget: &memory_budget,
            queue_capacity: 2,
        })
        .unwrap();
        assert!(ilcd_report.conversion.converted_file_count > 0);
        assert!(ilcd.join("data/processes").is_dir());
        let ilcd_issues = directory.path().join("ilcd-issues.jsonl");
        let ilcd_validation = tidas_validation::validate_ilcd_package(&ValidationRequest {
            input_dir: ilcd.clone(),
            issue_spool: Some(ilcd_issues.clone()),
            cancellation: cancellation.clone(),
            memory_budget: memory_budget.clone(),
            queue_capacity: 2,
            progress: None,
        })
        .unwrap();
        assert!(
            ilcd_validation.summary.ok,
            "{}",
            fs::read_to_string(ilcd_issues).unwrap_or_default()
        );
        assert_eq!(memory_budget.used(), 0);
    }

    #[test]
    fn cancellation_preserves_existing_output() {
        let directory = tempdir().unwrap();
        let output = directory.path().join("output");
        fs::create_dir(&output).unwrap();
        fs::write(output.join("sentinel"), b"keep").unwrap();
        let store = CanonicalStore::create(Some(directory.path())).unwrap();
        let cancellation = CancellationToken::default();
        cancellation.cancel();
        let error = write_tidas_package(&TidasWriteRequest {
            store: &store,
            output_dir: &output,
            cancellation: &cancellation,
            memory_budget: &MemoryBudget::new(1024 * 1024),
        })
        .unwrap_err();
        assert!(matches!(
            error,
            PackageWriteError::Runtime(RuntimeError::Cancelled)
        ));
        assert_eq!(fs::read(output.join("sentinel")).unwrap(), b"keep");
    }

    #[test]
    fn flow_preflight_rejects_missing_source_name_facts_before_publication() {
        let directory = tempdir().unwrap();
        let source = directory.path().join("source.csv");
        fs::write(
            &source,
            b"{SimaPro 9.5}\n{CSV separator: semicolon}\n\nProcess\n\nProcess name\nSteel production\n\nProducts\nSteel;kg;1\n\nEnd\n",
        )
        .unwrap();
        let cancellation = CancellationToken::default();
        let memory_budget = MemoryBudget::new(8 * 1024 * 1024);
        let mut store = CanonicalStore::create(Some(directory.path())).unwrap();
        let mut issues = IssueSpool::new(Vec::new(), 64 * 1024);
        crate::adapters::SimaProCsvAdapter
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
        let output = directory.path().join("output");
        let error = write_tidas_package(&TidasWriteRequest {
            store: &store,
            output_dir: &output,
            cancellation: &cancellation,
            memory_budget: &memory_budget,
        })
        .unwrap_err();
        let message = error.to_string();
        assert!(matches!(error, PackageWriteError::FlowPreflight(_)));
        assert!(message.contains("simapro-csv:Products"));
        assert!(message.contains("CanonicalFlow.name.treatmentStandardsRoutes"));
        assert!(!output.exists());
    }

    #[test]
    fn extension_identity_survives_tidas_ilcd_tidas_round_trip() {
        let directory = tempdir().unwrap();
        let flow_id = "11111111-1111-4111-8111-111111111111";
        let mut store = CanonicalStore::create(Some(directory.path())).unwrap();
        store
            .add(&crate::model::CanonicalEntity {
                entity_type: "flows".to_owned(),
                internal_id: flow_id.to_owned(),
                external_id: None,
                name: Some("Carbon dioxide".to_owned()),
                category_path: vec![
                    "Emissions".to_owned(),
                    "Emissions to air".to_owned(),
                    "Emissions to non-urban air high stack".to_owned(),
                ],
                raw: serde_json::Map::from_iter([
                    (
                        "flowType".to_owned(),
                        Value::String("ELEMENTARY_FLOW".to_owned()),
                    ),
                    ("unitName".to_owned(), Value::String("kg".to_owned())),
                    (
                        "sourceTrace".to_owned(),
                        serde_json::json!({
                            "format": "fixture",
                            "sourceObject": "extension-round-trip"
                        }),
                    ),
                ]),
            })
            .unwrap();
        let cancellation = CancellationToken::default();
        let memory_budget = MemoryBudget::new(16 * 1024 * 1024);
        let ilcd = directory.path().join("ilcd");
        write_ilcd_package(&IlcdWriteRequest {
            store: &store,
            output_dir: &ilcd,
            cancellation: &cancellation,
            memory_budget: &memory_budget,
            queue_capacity: 2,
        })
        .unwrap();
        let mut round_trip_store = CanonicalStore::create(Some(directory.path())).unwrap();
        let mut issues = IssueSpool::new(Vec::new(), 64 * 1024);
        crate::adapters::IlcdAdapter
            .read(
                &AdapterContext {
                    source: &ilcd,
                    cancellation: &cancellation,
                    memory_budget: &memory_budget,
                    max_entry_bytes: 1024 * 1024,
                },
                &mut round_trip_store,
                &mut issues,
            )
            .unwrap();
        issues.finish().unwrap();
        let round_trip = round_trip_store.get("flows", flow_id).unwrap().unwrap();
        let normalized = normalize_flow(&round_trip).unwrap();
        assert_eq!(normalized.classification.taxonomy_id, "tidas-ef-extension");
        assert_eq!(normalized.classification.taxonomy_version, "1");
        assert_eq!(
            normalized.classification.extension_node_id.as_deref(),
            Some("1.3.12")
        );
        assert_eq!(
            normalized.classification.categories.last().unwrap().label,
            "Emissions to non-urban air high stack"
        );
    }

    fn seed_avoided_direct_writer_store(
        directory: &Path,
        product_flow_id: &str,
        waste_flow_id: &str,
        process_id: &str,
    ) -> CanonicalStore {
        let mut store = CanonicalStore::create(Some(directory)).unwrap();
        for (id, name, flow_type, unit, route) in [
            (product_flow_id, "Electricity", "PRODUCT_FLOW", "MJ", "grid"),
            (waste_flow_id, "MSW", "WASTE_FLOW", "kg", "treatment"),
        ] {
            store
                .add(&crate::model::CanonicalEntity {
                    entity_type: "flows".to_owned(),
                    internal_id: id.to_owned(),
                    external_id: None,
                    name: Some(name.to_owned()),
                    category_path: Vec::new(),
                    raw: serde_json::Map::from_iter([
                        ("flowType".to_owned(), Value::String(flow_type.to_owned())),
                        ("unitName".to_owned(), Value::String(unit.to_owned())),
                        (
                            "flowName".to_owned(),
                            json!({"treatmentStandardsRoutes": route, "mixAndLocationTypes": "US"}),
                        ),
                    ]),
                })
                .unwrap();
        }
        store.begin_process_exchanges(process_id).unwrap();
        for exchange in [
            json!({
                "internalId": 1, "flowRefId": product_flow_id, "flowName": "Electricity",
                "flow": {"@id": product_flow_id, "name": "Electricity"},
                "isInput": true, "isAvoidedProduct": true, "amount": 100.0, "unitName": "MJ"
            }),
            json!({
                "internalId": 2, "flowRefId": waste_flow_id, "flowName": "MSW",
                "flow": {"@id": waste_flow_id, "name": "MSW"},
                "isInput": false, "isAvoidedProduct": true, "amount": 5.5, "unitName": "kg"
            }),
            json!({
                "internalId": 3, "flowRefId": waste_flow_id, "flowName": "MSW",
                "flow": {"@id": waste_flow_id, "name": "MSW"},
                "isInput": true, "amount": "1", "unitName": "kg"
            }),
        ] {
            store
                .add_process_exchange(process_id, exchange.as_object().unwrap())
                .unwrap();
        }
        store
            .add(&crate::model::CanonicalEntity {
                entity_type: "processes".to_owned(),
                internal_id: process_id.to_owned(),
                external_id: None,
                name: Some("Waste treatment".to_owned()),
                category_path: Vec::new(),
                raw: serde_json::Map::new(),
            })
            .unwrap();
        store
    }

    #[test]
    fn direct_writer_uses_store_flow_type_for_avoided_waste_and_skips_avoided_qref() {
        let directory = tempdir().unwrap();
        let product_flow_id = "11111111-1111-4111-8111-111111111111";
        let waste_flow_id = "22222222-2222-4222-8222-222222222222";
        let process_id = "33333333-3333-4333-8333-333333333333";
        let store = seed_avoided_direct_writer_store(
            directory.path(),
            product_flow_id,
            waste_flow_id,
            process_id,
        );
        let cancellation = CancellationToken::default();
        let memory_budget = MemoryBudget::new(16 * 1024 * 1024);
        let output = directory.path().join("tidas");
        write_tidas_package(&TidasWriteRequest {
            store: &store,
            output_dir: &output,
            cancellation: &cancellation,
            memory_budget: &memory_budget,
        })
        .unwrap();

        let proc_doc: Value = serde_json::from_slice(
            &fs::read(output.join(format!("processes/{process_id}.json"))).unwrap(),
        )
        .unwrap();
        assert_eq!(
            proc_doc["processDataSet"]["processInformation"]["quantitativeReference"]["referenceToReferenceFlow"],
            "3"
        );
        let exchanges = proc_doc["processDataSet"]["exchanges"]["exchange"]
            .as_array()
            .unwrap();
        assert_eq!(exchanges[0]["exchangeDirection"], "Input");
        assert_eq!(exchanges[0]["meanAmount"], "-100.0");
        assert_eq!(exchanges[1]["exchangeDirection"], "Output");
        assert_eq!(exchanges[1]["meanAmount"], "-5.5");
        assert_eq!(exchanges[2]["exchangeDirection"], "Input");
        assert_eq!(exchanges[2]["meanAmount"], "1");
    }

    #[test]
    fn streaming_write_handles_2000_processes_and_5000_flows_within_tight_memory_budget() {
        let directory = tempdir().unwrap();
        let mut store = CanonicalStore::create(Some(directory.path())).unwrap();
        let mut flow_ids = Vec::with_capacity(5_000);
        for index in 0..5_000_usize {
            let flow_id = common::stable_id(&format!("stress/flow/{index}"));
            let entity = crate::model::CanonicalEntity {
                entity_type: "flows".to_owned(),
                internal_id: flow_id.clone(),
                external_id: None,
                name: Some(format!("Flow {index}")),
                category_path: Vec::new(),
                raw: serde_json::Map::from_iter([
                    ("flowType".to_owned(), json!("PRODUCT_FLOW")),
                    ("unitName".to_owned(), json!("kg")),
                    (
                        "flowName".to_owned(),
                        json!({
                            "treatmentStandardsRoutes": "production route",
                            "mixAndLocationTypes": "GLO"
                        }),
                    ),
                ]),
            };
            crate::adapters::generated_units::add_for_flow(&mut store, &entity).unwrap();
            store.add(&entity).unwrap();
            flow_ids.push(flow_id);
        }
        assert_eq!(store.counts()["unitgroups"], 1);
        assert_eq!(store.counts()["flowproperties"], 1);
        for index in 0..2_000_usize {
            let process_id = common::stable_id(&format!("stress/process/{index}"));
            let flow_id = &flow_ids[index % flow_ids.len()];
            let mut ex_writer = store.open_process_exchange_writer(&process_id).unwrap();
            ex_writer
                .push(
                    json!({
                        "internalId": 1,
                        "flowRefId": flow_id,
                        "flowName": format!("Flow {index}"),
                        "isInput": false,
                        "amount": "1",
                        "unitName": "kg"
                    })
                    .as_object()
                    .unwrap(),
                )
                .unwrap();
            ex_writer.finish().unwrap();
            store
                .add(&crate::model::CanonicalEntity {
                    entity_type: "processes".to_owned(),
                    internal_id: process_id,
                    external_id: None,
                    name: Some(format!("Process {index}")),
                    category_path: Vec::new(),
                    raw: serde_json::Map::new(),
                })
                .unwrap();
        }
        let cancellation = CancellationToken::default();
        // 8 MiB budget: would fail if all 5,000 CanonicalFlows were materialized in RAM alongside hashing.
        let memory_budget = MemoryBudget::new(8 * 1024 * 1024);
        let output = directory.path().join("tidas-stress");
        let report = write_tidas_package(&TidasWriteRequest {
            store: &store,
            output_dir: &output,
            cancellation: &cancellation,
            memory_budget: &memory_budget,
        })
        .unwrap();
        assert_eq!(report.object_counts["flows"], 5_000);
        assert_eq!(report.object_counts["processes"], 2_000);
        assert_eq!(report.object_counts["unitgroups"], 1);
        assert_eq!(report.object_counts["flowproperties"], 1);
        assert_eq!(memory_budget.used(), 0);
        assert!(report.peak_accounted_memory_bytes <= 8 * 1024 * 1024);
    }
}

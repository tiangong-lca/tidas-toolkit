use std::collections::BTreeMap;
use std::io::{Cursor, Read};

use quick_xml::XmlVersion;
use quick_xml::events::Event;
use quick_xml::reader::Reader;
use serde_json::{Map, Value, json};
use tidas_runtime::MemoryReservation;
use uuid::Uuid;
use zip::ZipArchive;

use super::xml_node::{XmlNode, resolve_general_ref};
use super::{AdapterContext, AdapterError, SourceAdapter};
use crate::detect::SourceFormat;
use crate::model::CanonicalEntity;
use crate::report::{ImportIssue, IssueSeverity, IssueSink};
use crate::source::{SourceReadRequest, visit_source_entries};
use crate::store::CanonicalStore;

const MAX_XLSX_COLUMNS: usize = 16_384;
const READ_CHUNK_BYTES: usize = 16 * 1024;

pub struct OpenLcaProcessXlsxAdapter;
type FlowExchange = (CanonicalEntity, Map<String, Value>);

impl SourceAdapter for OpenLcaProcessXlsxAdapter {
    fn format(&self) -> SourceFormat {
        SourceFormat::OpenlcaProcessXlsx
    }

    fn read(
        &self,
        context: &AdapterContext<'_>,
        store: &mut CanonicalStore,
        issues: &mut dyn IssueSink,
    ) -> Result<(), AdapterError> {
        let request = SourceReadRequest {
            source: context.source,
            allowed_extensions: &["xlsx"],
            max_entry_bytes: context.max_entry_bytes,
            cancellation: context.cancellation,
            memory_budget: context.memory_budget,
        };
        let mut count = 0_u64;
        visit_source_entries(&request, |entry| {
            let mut archive = ZipArchive::new(Cursor::new(entry.bytes))?;
            let layout = workbook_layout(&mut archive, context)?;
            let shared = shared_strings(&mut archive, context)?;
            let general_path = layout.get("General information").ok_or_else(|| {
                AdapterError::Io(std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    "workbook has no General information sheet",
                ))
            })?;
            let general = general_information(&mut archive, general_path, &shared.values, context)?;
            if general.is_empty() {
                issues.push(&ImportIssue {
                    severity: IssueSeverity::Error,
                    code: "invalid_process_xlsx".to_owned(),
                    message: "Workbook does not contain openLCA General information.".to_owned(),
                    source_object: Some(entry.label.clone()),
                    context: BTreeMap::new(),
                })?;
                return Ok::<(), AdapterError>(());
            }
            let process = process_entity(&general, &entry.stable_key);
            let mut exchange_writer = store.open_process_exchange_writer(&process.internal_id)?;
            if let Some(path) = layout.get("Flows") {
                visit_table_rows(&mut archive, path, &shared.values, context, |row| {
                    if let Some(flow) = flow_from_row(&row, &entry.stable_key) {
                        super::generated_units::add_for_flow(store, &flow)?;
                        store.add(&flow)?;
                    }
                    Ok(())
                })?;
            }
            let mut exchange_count = 0_usize;
            for (sheet, is_input) in [("Outputs", false), ("Inputs", true)] {
                let Some(path) = layout.get(sheet) else {
                    continue;
                };
                visit_table_rows(&mut archive, path, &shared.values, context, |row| {
                    let Some((flow, exchange)) = exchange_from_row(
                        &row,
                        &entry.stable_key,
                        is_input,
                        exchange_count.saturating_add(1),
                        store,
                    )?
                    else {
                        return Ok(());
                    };
                    super::generated_units::add_for_flow(store, &flow)?;
                    store.add(&flow)?;
                    exchange_writer.push(&exchange)?;
                    exchange_count = exchange_count.saturating_add(1);
                    Ok(())
                })?;
            }
            exchange_writer.finish()?;
            store.add(&process)?;
            count = count.saturating_add(1);
            issues.push(&ImportIssue {
                severity: IssueSeverity::Warning,
                code: "process_xlsx_mapping".to_owned(),
                message: "Mapped openLCA process workbook with native Rust rules.".to_owned(),
                source_object: Some(entry.label.clone()),
                context: BTreeMap::from([
                    ("process_id".to_owned(), Value::String(process.internal_id)),
                    ("exchange_count".to_owned(), json!(exchange_count)),
                ]),
            })?;
            Ok::<(), AdapterError>(())
        })?;
        if count == 0 {
            issues.push(&ImportIssue {
                severity: IssueSeverity::Error,
                code: "no_process_xlsx_workbooks".to_owned(),
                message: "No openLCA process workbooks were imported.".to_owned(),
                source_object: None,
                context: BTreeMap::new(),
            })?;
        }
        Ok(())
    }
}

struct SharedStrings {
    values: Vec<String>,
    _reservation: Option<MemoryReservation>,
}

fn workbook_layout(
    archive: &mut ZipArchive<Cursor<&[u8]>>,
    context: &AdapterContext<'_>,
) -> Result<BTreeMap<String, String>, AdapterError> {
    let workbook = read_entry(archive, "xl/workbook.xml", context, 4)?;
    let relationships = read_entry(archive, "xl/_rels/workbook.xml.rels", context, 4)?;
    let workbook = XmlNode::parse(&workbook.bytes).map_err(xml_node_io)?;
    let relationships = XmlNode::parse(&relationships.bytes).map_err(xml_node_io)?;
    let targets = relationships
        .descendants_named("Relationship")
        .filter_map(|node| Some((node.attr("Id")?.to_owned(), node.attr("Target")?.to_owned())))
        .collect::<BTreeMap<_, _>>();
    let mut result = BTreeMap::new();
    for sheet in workbook.descendants_named("sheet") {
        let Some(name) = sheet.attr("name") else {
            continue;
        };
        let Some(target) = sheet.attr("id").and_then(|id| targets.get(id)) else {
            continue;
        };
        result.insert(name.to_owned(), resolve_xl_target(target)?);
    }
    Ok(result)
}

fn shared_strings(
    archive: &mut ZipArchive<Cursor<&[u8]>>,
    context: &AdapterContext<'_>,
) -> Result<SharedStrings, AdapterError> {
    if archive.by_name("xl/sharedStrings.xml").is_err() {
        return Ok(SharedStrings {
            values: Vec::new(),
            _reservation: None,
        });
    }
    let entry = read_entry(archive, "xl/sharedStrings.xml", context, 6)?;
    let root = XmlNode::parse(&entry.bytes).map_err(xml_node_io)?;
    let values = root
        .descendants_named("si")
        .map(extract_shared_string)
        .collect();
    Ok(SharedStrings {
        values,
        _reservation: Some(entry.reservation),
    })
}

fn extract_shared_string(item: &XmlNode) -> String {
    let mut text = String::new();
    for child in &item.children {
        if child.name == "t" {
            text.push_str(&child.text);
        } else if child.name == "r" {
            for run_child in &child.children {
                if run_child.name == "t" {
                    text.push_str(&run_child.text);
                }
            }
        }
    }
    text
}

fn general_information(
    archive: &mut ZipArchive<Cursor<&[u8]>>,
    path: &str,
    shared: &[String],
    context: &AdapterContext<'_>,
) -> Result<BTreeMap<String, String>, AdapterError> {
    let mut found_heading = false;
    let mut seen_field = false;
    let mut stopped = false;
    let mut result = BTreeMap::new();
    visit_sheet_rows(archive, path, shared, context, |row| {
        if stopped {
            return Ok(());
        }
        if !found_heading {
            found_heading = row
                .first()
                .and_then(Option::as_deref)
                .is_some_and(|value| value.trim().eq_ignore_ascii_case("general information"));
            return Ok(());
        }
        let field = row.first().and_then(Option::as_deref).map_or("", str::trim);
        if field.is_empty() {
            if seen_field {
                stopped = true;
            }
            return Ok(());
        }
        let value = row
            .get(1)
            .and_then(Option::as_deref)
            .map(str::trim)
            .filter(|value| !value.is_empty());
        if let Some(value) = value {
            result.insert(field.to_ascii_lowercase(), value.to_owned());
            seen_field = true;
        } else if seen_field {
            stopped = true;
        }
        Ok(())
    })?;
    Ok(result)
}

fn visit_table_rows(
    archive: &mut ZipArchive<Cursor<&[u8]>>,
    path: &str,
    shared: &[String],
    context: &AdapterContext<'_>,
    mut visitor: impl FnMut(BTreeMap<String, String>) -> Result<(), AdapterError>,
) -> Result<(), AdapterError> {
    let mut headers: Option<Vec<String>> = None;
    visit_sheet_rows(archive, path, shared, context, |row| {
        if headers.is_none() {
            if row.iter().any(Option::is_some) {
                headers = Some(
                    row.iter()
                        .map(|value| value.as_deref().unwrap_or("").trim().to_ascii_lowercase())
                        .collect(),
                );
            }
            return Ok(());
        }
        if !row.iter().any(Option::is_some) {
            return Ok(());
        }
        let item = headers
            .as_ref()
            .expect("headers were initialized")
            .iter()
            .enumerate()
            .filter_map(|(index, header)| {
                (!header.is_empty())
                    .then(|| row.get(index).and_then(Option::as_ref))
                    .flatten()
                    .map(|value| (header.clone(), value.trim().to_owned()))
            })
            .collect();
        visitor(item)
    })
}

fn visit_sheet_rows(
    archive: &mut ZipArchive<Cursor<&[u8]>>,
    path: &str,
    shared: &[String],
    context: &AdapterContext<'_>,
    mut visitor: impl FnMut(Vec<Option<String>>) -> Result<(), AdapterError>,
) -> Result<(), AdapterError> {
    context.cancellation.check()?;
    let mut file = archive.by_name(path)?;
    validate_zip_entry(&file, context)?;
    let stream_buffer_bytes = u64::try_from(READ_CHUNK_BYTES.saturating_mul(2)).unwrap_or(u64::MAX);
    let _stream_reservation = context.memory_budget.reserve(stream_buffer_bytes)?;
    let mut runtime_error = None;
    let bounded = BoundedZipReader {
        inner: &mut file,
        limit: context.max_entry_bytes,
        read_bytes: 0,
        cancellation: context.cancellation,
        runtime_error: &mut runtime_error,
    };
    let mut reader = Reader::from_reader(std::io::BufReader::new(bounded));
    reader.config_mut().check_end_names = true;
    let mut buffer = Vec::new();
    let mut row = None;
    let mut row_reservation: Option<MemoryReservation> = None;
    let mut cell_column = 0_usize;
    let mut cell_type = String::new();
    let mut cell_value = String::new();
    let mut in_value = false;
    loop {
        context.cancellation.check()?;
        let event = match reader.read_event_into(&mut buffer) {
            Ok(event) => event,
            Err(error) => {
                drop(reader);
                if let Some(runtime_error) = runtime_error.take() {
                    return Err(AdapterError::Runtime(runtime_error));
                }
                return Err(error.into());
            }
        };
        match event {
            Event::Start(element) => {
                let name = local_name(element.name().as_ref());
                match name.as_str() {
                    "row" => {
                        row = Some(Vec::new());
                        row_reservation = Some(context.memory_budget.reserve(0)?);
                    }
                    "c" => {
                        cell_column = 0;
                        cell_type.clear();
                        cell_value.clear();
                        for attribute in element.attributes() {
                            let attribute = attribute?;
                            let key = local_name(attribute.key.as_ref());
                            let value = attribute
                                .normalized_value(XmlVersion::Implicit1_0)?
                                .into_owned();
                            if key == "r" {
                                cell_column = column_index(&value)?;
                            } else if key == "t" {
                                cell_type = value;
                            }
                        }
                    }
                    "v" | "t" => in_value = true,
                    _ => {}
                }
            }
            Event::Text(text) if in_value => {
                cell_value.push_str(&text.xml_content(XmlVersion::Implicit1_0));
            }
            Event::CData(text) if in_value => {
                cell_value.push_str(&text);
            }
            Event::GeneralRef(reference) if in_value => {
                cell_value.push_str(&resolve_general_ref(&reference).map_err(xml_node_io)?);
            }
            Event::End(element) => match local_name(element.name().as_ref()).as_str() {
                "v" | "t" => in_value = false,
                "c" => {
                    if let Some(row) = row.as_mut() {
                        push_sheet_cell(
                            row,
                            row_reservation.as_mut(),
                            cell_column,
                            resolve_cell(&cell_type, &cell_value, shared),
                        )?;
                    }
                }
                "row" => {
                    if let Some(row) = row.take() {
                        visitor(row)?;
                    }
                    row_reservation = None;
                }
                _ => {}
            },
            Event::Eof => break,
            _ => {}
        }
        buffer.clear();
    }
    Ok(())
}

fn push_sheet_cell(
    row: &mut Vec<Option<String>>,
    row_reservation: Option<&mut MemoryReservation>,
    cell_column: usize,
    resolved: Option<String>,
) -> Result<(), AdapterError> {
    if let Some(reservation) = row_reservation {
        let extra_slots = cell_column.saturating_add(1).saturating_sub(row.len());
        let cell_bytes = extra_slots
            .saturating_mul(std::mem::size_of::<Option<String>>())
            .saturating_add(resolved.as_ref().map_or(0, String::len));
        if cell_bytes > 0 {
            reservation.reserve_additional(u64::try_from(cell_bytes).unwrap_or(u64::MAX))?;
        }
    }
    while row.len() <= cell_column {
        row.push(None);
    }
    row[cell_column] = resolved;
    Ok(())
}

fn process_entity(info: &BTreeMap<String, String>, source: &str) -> CanonicalEntity {
    let name = info
        .get("name")
        .cloned()
        .unwrap_or_else(|| "openLCA process".to_owned());
    let declared_id = info
        .get("uuid")
        .and_then(|value| Uuid::parse_str(value).ok())
        .map(|uuid| uuid.to_string());
    CanonicalEntity {
        entity_type: "processes".to_owned(),
        internal_id: declared_id
            .clone()
            .unwrap_or_else(|| stable_id(&format!("openlca-process-xlsx/{source}/{name}"))),
        external_id: declared_id,
        name: Some(name),
        category_path: info
            .get("category")
            .map_or_default(|value| split_path(value)),
        raw: Map::from_iter([(
            "description".to_owned(),
            Value::String(
                info.get("description")
                    .cloned()
                    .unwrap_or_else(|| "Imported from openLCA XLSX.".to_owned()),
            ),
        )]),
    }
}

fn flow_from_row(row: &BTreeMap<String, String>, source: &str) -> Option<CanonicalEntity> {
    let name = row.get("name")?.to_owned();
    let category = row.get("category").cloned().unwrap_or_default();
    let declared_id = row
        .get("uuid")
        .and_then(|value| Uuid::parse_str(value).ok())
        .map(|uuid| uuid.to_string());
    let mut flow_metadata = Map::from_iter([(
        "flowType".to_owned(),
        Value::String(flow_type(row.get("type").map(String::as_str)).to_owned()),
    )]);
    let mut name_parts = Map::new();
    for (source_field, target_field) in [
        ("treatment standards routes", "treatmentStandardsRoutes"),
        ("mix and location types", "mixAndLocationTypes"),
        ("flow properties", "flowProperties"),
    ] {
        if let Some(value) = row
            .get(source_field)
            .filter(|value| !value.trim().is_empty())
        {
            name_parts.insert(target_field.to_owned(), Value::String(value.clone()));
        }
    }
    if !name_parts.is_empty() {
        flow_metadata.insert("flowName".to_owned(), Value::Object(name_parts));
    }
    flow_metadata.insert(
        "sourceTrace".to_owned(),
        json!({"format": "openlca-process-xlsx", "sourceObject": "Flows row"}),
    );
    Some(CanonicalEntity {
        entity_type: "flows".to_owned(),
        internal_id: declared_id.clone().unwrap_or_else(|| {
            stable_id(&format!(
                "openlca-process-xlsx/flow/{source}/{name}/{category}"
            ))
        }),
        external_id: Some(flow_key(&name, &category)),
        name: Some(name),
        category_path: split_path(&category),
        raw: flow_metadata,
    })
}

fn exchange_from_row(
    row: &BTreeMap<String, String>,
    source: &str,
    is_input: bool,
    index: usize,
    store: &CanonicalStore,
) -> Result<Option<FlowExchange>, AdapterError> {
    let Some(name) = row.get("flow") else {
        return Ok(None);
    };
    let category = row.get("category").cloned().unwrap_or_default();
    let key = flow_key(name, &category);
    let mut flow = store
        .get_by_external_id("flows", &key)?
        .unwrap_or_else(|| CanonicalEntity {
            entity_type: "flows".to_owned(),
            internal_id: stable_id(&format!(
                "openlca-process-xlsx/exchange-flow/{source}/{name}/{category}"
            )),
            external_id: Some(key),
            name: Some(name.clone()),
            category_path: split_path(&category),
            raw: Map::from_iter([(
                "flowType".to_owned(),
                Value::String("PRODUCT_FLOW".to_owned()),
            )]),
        });
    if let Some(unit) = row.get("unit") {
        flow.raw
            .insert("unitName".to_owned(), Value::String(unit.clone()));
    }
    let mut exchange = Map::from_iter([
        ("internalId".to_owned(), json!(index)),
        (
            "flow".to_owned(),
            json!({"@id": flow.internal_id, "name": flow.name}),
        ),
        (
            "flowRefId".to_owned(),
            Value::String(flow.internal_id.clone()),
        ),
        (
            "flowName".to_owned(),
            Value::String(flow.name.clone().unwrap_or_else(|| "Flow".to_owned())),
        ),
        ("isInput".to_owned(), Value::Bool(is_input)),
        (
            "amount".to_owned(),
            Value::String(row.get("amount").cloned().unwrap_or_else(|| "0".to_owned())),
        ),
    ]);
    if row.get("is reference?").is_some_and(|value| truthy(value)) {
        exchange.insert("isQuantitativeReference".to_owned(), Value::Bool(true));
    }
    if let Some(unit) = row.get("unit") {
        exchange.insert("unitName".to_owned(), Value::String(unit.clone()));
    }
    Ok(Some((flow, exchange)))
}

struct BudgetedEntry {
    bytes: Vec<u8>,
    reservation: MemoryReservation,
}

struct BoundedZipReader<'a, R> {
    inner: R,
    limit: u64,
    read_bytes: u64,
    cancellation: &'a tidas_runtime::CancellationToken,
    runtime_error: &'a mut Option<tidas_runtime::RuntimeError>,
}

impl<R: Read> Read for BoundedZipReader<'_, R> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if let Err(error) = self.cancellation.check() {
            *self.runtime_error = Some(error);
            return Err(std::io::Error::new(
                std::io::ErrorKind::Interrupted,
                "operation cancelled",
            ));
        }
        let remaining = self.limit.saturating_sub(self.read_bytes);
        let max_read = usize::try_from(remaining.saturating_add(1))
            .unwrap_or(buf.len())
            .min(buf.len());
        let count = self.inner.read(&mut buf[..max_read])?;
        let read_u64 = u64::try_from(count).map_err(|_| {
            std::io::Error::new(std::io::ErrorKind::InvalidData, "XLSX entry size overflow")
        })?;
        self.read_bytes = self.read_bytes.saturating_add(read_u64);
        if self.read_bytes > self.limit {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "XLSX entry exceeds configured size limit",
            ));
        }
        Ok(count)
    }
}

fn read_entry(
    archive: &mut ZipArchive<Cursor<&[u8]>>,
    name: &str,
    context: &AdapterContext<'_>,
    multiplier: u64,
) -> Result<BudgetedEntry, AdapterError> {
    context.cancellation.check()?;
    let file = archive.by_name(name)?;
    validate_zip_entry(&file, context)?;
    let declared_size = file.size();
    read_bounded_entry(file, declared_size, context, multiplier)
}

fn read_bounded_entry(
    mut reader: impl Read,
    declared_size: u64,
    context: &AdapterContext<'_>,
    multiplier: u64,
) -> Result<BudgetedEntry, AdapterError> {
    let declared_accounted = accounted_bytes(declared_size, multiplier, context)?;
    let mut reservation = context.memory_budget.reserve(declared_accounted)?;
    let mut reserved = declared_accounted;
    let initial_capacity =
        usize::try_from(declared_size.min(READ_CHUNK_BYTES as u64)).unwrap_or(READ_CHUNK_BYTES);
    let mut bytes = Vec::with_capacity(initial_capacity);
    let mut bounded = reader
        .by_ref()
        .take(context.max_entry_bytes.saturating_add(1));
    let mut chunk = [0_u8; READ_CHUNK_BYTES];
    loop {
        context.cancellation.check()?;
        let read = bounded.read(&mut chunk)?;
        if read == 0 {
            break;
        }
        let actual = u64::try_from(bytes.len().saturating_add(read))
            .map_err(|_| tidas_runtime::RuntimeError::SizeOverflow)?;
        if actual > context.max_entry_bytes {
            return Err(AdapterError::Io(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "XLSX entry exceeds configured size limit",
            )));
        }
        let needed = accounted_bytes(actual, multiplier, context)?;
        if needed > reserved {
            reservation.reserve_additional(needed - reserved)?;
            reserved = needed;
        }
        bytes.extend_from_slice(&chunk[..read]);
    }
    Ok(BudgetedEntry { bytes, reservation })
}

fn accounted_bytes(
    size: u64,
    multiplier: u64,
    context: &AdapterContext<'_>,
) -> Result<u64, AdapterError> {
    size.checked_mul(multiplier)
        .ok_or(tidas_runtime::RuntimeError::BudgetExceeded {
            requested: size,
            used: context.memory_budget.used(),
            limit: context.memory_budget.limit(),
        })
        .map_err(AdapterError::from)
}

fn validate_zip_entry(
    file: &zip::read::ZipFile<'_, Cursor<&[u8]>>,
    context: &AdapterContext<'_>,
) -> Result<(), AdapterError> {
    if file.enclosed_name().is_none() || file.is_symlink() {
        return Err(AdapterError::Io(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "unsafe XLSX entry",
        )));
    }
    if file.size() > context.max_entry_bytes {
        return Err(AdapterError::Io(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "XLSX entry exceeds configured size limit",
        )));
    }
    Ok(())
}

fn resolve_xl_target(target: &str) -> Result<String, AdapterError> {
    let target = target.trim_start_matches('/');
    let path = if target.starts_with("xl/") {
        target.to_owned()
    } else {
        format!("xl/{target}")
    };
    if path.split('/').any(|part| part == "..") {
        return Err(AdapterError::Io(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "unsafe XLSX relationship target",
        )));
    }
    Ok(path)
}

fn resolve_cell(cell_type: &str, value: &str, shared: &[String]) -> Option<String> {
    let value = value.trim();
    if value.is_empty() {
        return None;
    }
    if cell_type == "s" {
        return value
            .parse::<usize>()
            .ok()
            .and_then(|index| shared.get(index))
            .cloned();
    }
    if cell_type == "b" {
        return Some((value == "1").to_string());
    }
    Some(value.to_owned())
}

fn column_index(reference: &str) -> Result<usize, AdapterError> {
    let mut column = 0_usize;
    for character in reference.bytes().take_while(u8::is_ascii_alphabetic) {
        let digit = usize::from(character.to_ascii_uppercase() - b'A' + 1);
        column = column
            .checked_mul(26)
            .and_then(|value| value.checked_add(digit))
            .filter(|&value| value <= MAX_XLSX_COLUMNS)
            .ok_or_else(|| {
                AdapterError::Io(std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    format!(
                        "XLSX cell reference '{reference}' exceeds maximum column limit ({MAX_XLSX_COLUMNS})"
                    ),
                ))
            })?;
    }
    Ok(column.saturating_sub(1))
}

fn local_name(name: &str) -> String {
    name.rsplit(':').next().unwrap_or_default().to_owned()
}

fn flow_key(name: &str, category: &str) -> String {
    format!(
        "{}|{}",
        sanitize_key_part(name),
        sanitize_key_part(category)
    )
}

fn sanitize_key_part(value: &str) -> String {
    value
        .chars()
        .map(|character| {
            if character.is_control() {
                ' '
            } else {
                character
            }
        })
        .collect::<String>()
        .trim()
        .to_ascii_lowercase()
}

fn flow_type(value: Option<&str>) -> &'static str {
    match value
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase()
        .chars()
        .next()
    {
        Some('w') => "WASTE_FLOW",
        Some('p') => "PRODUCT_FLOW",
        _ => "ELEMENTARY_FLOW",
    }
}

fn split_path(value: &str) -> Vec<String> {
    value
        .split('/')
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .map(ToOwned::to_owned)
        .collect()
}

fn truthy(value: &str) -> bool {
    matches!(
        value.trim().to_ascii_lowercase().as_str(),
        "true" | "yes" | "y" | "1" | "x"
    )
}

fn stable_id(seed: &str) -> String {
    Uuid::new_v5(&Uuid::NAMESPACE_URL, seed.as_bytes()).to_string()
}

fn xml_node_io(error: impl std::fmt::Display) -> AdapterError {
    AdapterError::Io(std::io::Error::new(
        std::io::ErrorKind::InvalidData,
        error.to_string(),
    ))
}

#[cfg(test)]
mod tests {
    use std::fmt::Write as _;
    use std::fs::File;
    use std::io::Write;

    use tempfile::tempdir;
    use tidas_runtime::{CancellationToken, MemoryBudget};
    use tidas_validation::{ValidationRequest, validate_tidas_package};
    use zip::write::SimpleFileOptions;

    use super::*;
    use crate::report::IssueSpool;
    use crate::writers::{TidasWriteRequest, write_tidas_package};

    #[test]
    #[allow(clippy::too_many_lines)]
    fn process_workbook_is_streamed_into_a_valid_package() {
        let directory = tempdir().unwrap();
        let source = directory.path().join("process.xlsx");
        let mut archive = zip::ZipWriter::new(File::create(&source).unwrap());
        let options = SimpleFileOptions::default();
        write_entry(
            &mut archive,
            options,
            "xl/workbook.xml",
            r#"<workbook xmlns:r="relationships"><sheets><sheet name="General information" r:id="rId1"/><sheet name="Flows" r:id="rId2"/><sheet name="Outputs" r:id="rId3"/></sheets></workbook>"#,
        );
        write_entry(
            &mut archive,
            options,
            "xl/_rels/workbook.xml.rels",
            r#"<Relationships><Relationship Id="rId1" Target="worksheets/sheet1.xml"/><Relationship Id="rId2" Target="worksheets/sheet2.xml"/><Relationship Id="rId3" Target="worksheets/sheet3.xml"/></Relationships>"#,
        );
        write_entry(
            &mut archive,
            options,
            "xl/worksheets/sheet1.xml",
            &sheet(&[
                &["General information"],
                &["uuid", "22222222-2222-4222-8222-222222222222"],
                &["name", "Steel production"],
                &["description", "XLSX fixture"],
            ]),
        );
        write_entry(
            &mut archive,
            options,
            "xl/worksheets/sheet2.xml",
            &sheet(&[
                &[
                    "name",
                    "category",
                    "type",
                    "uuid",
                    "treatment standards routes",
                    "mix and location types",
                ],
                &[
                    "Steel",
                    "Products/Metals",
                    "Product flow",
                    "11111111-1111-4111-8111-111111111111",
                    "production route",
                    "GLO",
                ],
            ]),
        );
        write_entry(
            &mut archive,
            options,
            "xl/worksheets/sheet3.xml",
            &sheet(&[
                &["flow", "category", "amount", "unit", "is reference?"],
                &["Steel", "Products/Metals", "1", "kg", "true"],
            ]),
        );
        archive.finish().unwrap();

        let cancellation = CancellationToken::default();
        let memory_budget = MemoryBudget::new(16 * 1024 * 1024);
        let mut store = CanonicalStore::create(Some(directory.path())).unwrap();
        let mut issues = IssueSpool::new(Vec::new(), 64 * 1024);
        OpenLcaProcessXlsxAdapter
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
        assert_eq!(store.counts()["processes"], 1);
        assert_eq!(store.counts()["flows"], 1);
        assert_eq!(
            store
                .iter_process_exchanges("22222222-2222-4222-8222-222222222222")
                .unwrap()
                .count(),
            1
        );
        let output = directory.path().join("tidas");
        write_tidas_package(&TidasWriteRequest {
            store: &store,
            output_dir: &output,
            cancellation: &cancellation,
            memory_budget: &memory_budget,
        })
        .unwrap();
        let validation = validate_tidas_package(&ValidationRequest {
            input_dir: output,
            issue_spool: None,
            cancellation,
            memory_budget,
            queue_capacity: 2,
            progress: None,
        })
        .unwrap();
        assert!(validation.summary.ok, "{:?}", validation.summary);
    }

    fn write_entry(
        archive: &mut zip::ZipWriter<File>,
        options: SimpleFileOptions,
        name: &str,
        content: &str,
    ) {
        archive.start_file(name, options).unwrap();
        archive.write_all(content.as_bytes()).unwrap();
    }

    fn sheet(rows: &[&[&str]]) -> String {
        let mut output = String::from("<worksheet><sheetData>");
        for (row_index, row) in rows.iter().enumerate() {
            output.push_str("<row>");
            for (column, value) in row.iter().enumerate() {
                let reference = format!("{}{}", column_name(column), row_index + 1);
                write!(
                    output,
                    r#"<c r="{reference}" t="inlineStr"><is><t>{value}</t></is></c>"#
                )
                .unwrap();
            }
            output.push_str("</row>");
        }
        output.push_str("</sheetData></worksheet>");
        output
    }

    fn column_name(mut index: usize) -> String {
        index = index.saturating_add(1);
        let mut output = String::new();
        while index > 0 {
            let remainder = (index - 1) % 26;
            output.insert(
                0,
                char::from_u32(u32::try_from(remainder + 65).unwrap()).unwrap(),
            );
            index = (index - 1) / 26;
        }
        output
    }

    fn spoof_zip_entry_size(bytes: &mut [u8], entry_name: &[u8], claimed_size: u32) {
        let claimed = claimed_size.to_le_bytes();
        let mut local_patched = 0;
        let mut central_patched = 0;
        for offset in 0..bytes.len().saturating_sub(30) {
            if &bytes[offset..offset + 4] == b"PK\x03\x04" {
                let name_len =
                    usize::from(u16::from_le_bytes([bytes[offset + 26], bytes[offset + 27]]));
                let start = offset + 30;
                if start + name_len <= bytes.len() && &bytes[start..start + name_len] == entry_name
                {
                    bytes[offset + 22..offset + 26].copy_from_slice(&claimed);
                    local_patched += 1;
                }
            }
            if offset + 46 <= bytes.len() && &bytes[offset..offset + 4] == b"PK\x01\x02" {
                let name_len =
                    usize::from(u16::from_le_bytes([bytes[offset + 28], bytes[offset + 29]]));
                let start = offset + 46;
                if start + name_len <= bytes.len() && &bytes[start..start + name_len] == entry_name
                {
                    bytes[offset + 24..offset + 28].copy_from_slice(&claimed);
                    central_patched += 1;
                }
            }
        }
        assert_eq!(local_patched, 1, "expected one local header match");
        assert_eq!(central_patched, 1, "expected one central header match");
    }

    #[test]
    fn xlsx_preserves_xml_entities_char_refs_and_cdata_in_shared_and_inline_cells() {
        let directory = tempdir().unwrap();
        let source = directory.path().join("entities.xlsx");
        let mut archive = zip::ZipWriter::new(File::create(&source).unwrap());
        let options = SimpleFileOptions::default();
        write_entry(
            &mut archive,
            options,
            "xl/workbook.xml",
            r#"<workbook xmlns:r="relationships"><sheets><sheet name="General information" r:id="rId1"/><sheet name="Flows" r:id="rId2"/></sheets></workbook>"#,
        );
        write_entry(
            &mut archive,
            options,
            "xl/_rels/workbook.xml.rels",
            r#"<Relationships><Relationship Id="rId1" Target="worksheets/sheet1.xml"/><Relationship Id="rId2" Target="worksheets/sheet2.xml"/></Relationships>"#,
        );
        write_entry(
            &mut archive,
            options,
            "xl/sharedStrings.xml",
            "<sst><si><t>Oil &amp; gas R&#38;D</t></si><si><t>Particulates, &lt; 2.5 um</t></si></sst>",
        );
        write_entry(
            &mut archive,
            options,
            "xl/worksheets/sheet1.xml",
            concat!(
                "<worksheet><sheetData>",
                r#"<row><c r="A1" t="inlineStr"><is><t>General information</t></is></c></row>"#,
                r#"<row><c r="A2" t="inlineStr"><is><t>name</t></is></c><c r="B2" t="s"><v>0</v></c></row>"#,
                r#"<row><c r="A3" t="inlineStr"><is><t>description</t></is></c><c r="B3" t="inlineStr"><is><t><![CDATA[Filter < 2.5 & >= 1.0]]></t></is></c></row>"#,
                "</sheetData></worksheet>",
            ),
        );
        write_entry(
            &mut archive,
            options,
            "xl/worksheets/sheet2.xml",
            concat!(
                "<worksheet><sheetData>",
                r#"<row><c r="A1" t="inlineStr"><is><t>name</t></is></c><c r="B1" t="inlineStr"><is><t>category</t></is></c><c r="C1" t="inlineStr"><is><t>type</t></is></c></row>"#,
                r#"<row><c r="A2" t="s"><v>1</v></c><c r="B2" t="inlineStr"><is><t>Emissions/air</t></is></c><c r="C2" t="inlineStr"><is><t>Elementary flow</t></is></c></row>"#,
                r#"<row><c r="A3" t="inlineStr"><is><t>Dust, &lt; 10 um &amp; &#38;</t></is></c><c r="B3" t="inlineStr"><is><t>Emissions/air</t></is></c><c r="C3" t="inlineStr"><is><t>Elementary flow</t></is></c></row>"#,
                "</sheetData></worksheet>",
            ),
        );
        archive.finish().unwrap();

        let cancellation = CancellationToken::default();
        let memory_budget = MemoryBudget::new(16 * 1024 * 1024);
        let mut store = CanonicalStore::create(Some(directory.path())).unwrap();
        let mut issues = IssueSpool::new(Vec::new(), 64 * 1024);
        OpenLcaProcessXlsxAdapter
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
        let process = store
            .iter_type("processes")
            .unwrap()
            .next()
            .unwrap()
            .unwrap();
        assert_eq!(process.name.as_deref(), Some("Oil & gas R&D"));
        assert_eq!(process.raw["description"], "Filter < 2.5 & >= 1.0");
        let flow_names: Vec<String> = store
            .iter_type("flows")
            .unwrap()
            .map(|flow| flow.unwrap().name.unwrap())
            .collect();
        assert!(
            flow_names
                .iter()
                .any(|name| name == "Particulates, < 2.5 um")
        );
        assert!(flow_names.iter().any(|name| name == "Dust, < 10 um & &"));
    }

    #[test]
    fn xlsx_rejects_out_of_range_column_indices_without_allocating() {
        assert_eq!(column_index("A1").unwrap(), 0);
        assert_eq!(column_index("XFD1").unwrap(), MAX_XLSX_COLUMNS - 1);
        assert!(column_index("XFE1").is_err());
        assert!(column_index("ZZZZZZ1").is_err());

        let directory = tempdir().unwrap();
        let source = directory.path().join("wide.xlsx");
        let mut archive = zip::ZipWriter::new(File::create(&source).unwrap());
        let options = SimpleFileOptions::default();
        write_entry(
            &mut archive,
            options,
            "xl/workbook.xml",
            r#"<workbook xmlns:r="relationships"><sheets><sheet name="General information" r:id="rId1"/></sheets></workbook>"#,
        );
        write_entry(
            &mut archive,
            options,
            "xl/_rels/workbook.xml.rels",
            r#"<Relationships><Relationship Id="rId1" Target="worksheets/sheet1.xml"/></Relationships>"#,
        );
        write_entry(
            &mut archive,
            options,
            "xl/worksheets/sheet1.xml",
            r#"<worksheet><sheetData><row><c r="ZZZZZZ1" t="inlineStr"><is><t>boom</t></is></c></row></sheetData></worksheet>"#,
        );
        archive.finish().unwrap();

        let cancellation = CancellationToken::default();
        let memory_budget = MemoryBudget::new(16 * 1024 * 1024);
        let mut store = CanonicalStore::create(Some(directory.path())).unwrap();
        let mut issues = IssueSpool::new(Vec::new(), 64 * 1024);
        let error = OpenLcaProcessXlsxAdapter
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
            .unwrap_err();
        assert!(error.to_string().contains("maximum column limit"));
    }

    #[test]
    #[allow(clippy::too_many_lines)]
    fn xlsx_rejects_spoofed_zip_header_sizes_for_entries_and_sheets() {
        let directory = tempdir().unwrap();
        let payload = "A".repeat(4096);

        // Case 1: spoofed xl/sharedStrings.xml exceeding max_entry_bytes / memory_budget
        let shared_bomb = directory.path().join("shared_bomb.xlsx");
        {
            let mut archive = zip::ZipWriter::new(File::create(&shared_bomb).unwrap());
            let options =
                SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
            write_entry(
                &mut archive,
                options,
                "xl/workbook.xml",
                r#"<workbook xmlns:r="relationships"><sheets><sheet name="General information" r:id="rId1"/></sheets></workbook>"#,
            );
            write_entry(
                &mut archive,
                options,
                "xl/_rels/workbook.xml.rels",
                r#"<Relationships><Relationship Id="rId1" Target="worksheets/sheet1.xml"/></Relationships>"#,
            );
            write_entry(
                &mut archive,
                options,
                "xl/sharedStrings.xml",
                &format!("<sst><si><t>{payload}</t></si></sst>"),
            );
            write_entry(
                &mut archive,
                options,
                "xl/worksheets/sheet1.xml",
                r#"<worksheet><sheetData><row><c r="A1" t="inlineStr"><is><t>General information</t></is></c></row></sheetData></worksheet>"#,
            );
            archive.finish().unwrap();
        }
        let mut bytes = std::fs::read(&shared_bomb).unwrap();
        spoof_zip_entry_size(&mut bytes, b"xl/sharedStrings.xml", 1);
        std::fs::write(&shared_bomb, bytes).unwrap();

        let cancellation = CancellationToken::default();
        let memory_budget = MemoryBudget::new(16 * 1024 * 1024);
        let mut store = CanonicalStore::create(Some(directory.path())).unwrap();
        let mut issues = IssueSpool::new(Vec::new(), 64 * 1024);
        assert!(
            OpenLcaProcessXlsxAdapter
                .read(
                    &AdapterContext {
                        source: &shared_bomb,
                        cancellation: &cancellation,
                        memory_budget: &memory_budget,
                        max_entry_bytes: 2048,
                    },
                    &mut store,
                    &mut issues,
                )
                .is_err()
        );
        assert_eq!(memory_budget.used(), 0);

        // Directly verify the bounded stream reader enforces both max_entry_bytes and memory_budget
        // even when a stream yields more bytes than declared_size without an underlying ZIP error.
        let raw_payload = vec![b'A'; 4096];
        let size_error = read_bounded_entry(
            Cursor::new(raw_payload.as_slice()),
            1,
            &AdapterContext {
                source: &shared_bomb,
                cancellation: &cancellation,
                memory_budget: &memory_budget,
                max_entry_bytes: 2048,
            },
            6,
        )
        .err()
        .expect("oversized stream must be rejected");
        assert!(
            size_error
                .to_string()
                .contains("exceeds configured size limit"),
            "unexpected error: {size_error}"
        );
        assert_eq!(memory_budget.used(), 0);

        let tight_budget = MemoryBudget::new(8 * 1024);
        let budget_error = read_bounded_entry(
            Cursor::new(raw_payload.as_slice()),
            1,
            &AdapterContext {
                source: &shared_bomb,
                cancellation: &cancellation,
                memory_budget: &tight_budget,
                max_entry_bytes: 64 * 1024,
            },
            6,
        )
        .err()
        .expect("under-declared stream exceeding memory budget must be rejected");
        assert!(
            matches!(
                budget_error,
                AdapterError::Runtime(tidas_runtime::RuntimeError::BudgetExceeded { .. })
            ),
            "unexpected error: {budget_error}"
        );
        assert_eq!(tight_budget.used(), 0);

        // Verify BoundedZipReader (used by visit_sheet_rows) enforces max_entry_bytes as well.
        {
            let mut runtime_error = None;
            let mut reader = BoundedZipReader {
                inner: Cursor::new(raw_payload.as_slice()),
                limit: 2048,
                read_bytes: 0,
                cancellation: &cancellation,
                runtime_error: &mut runtime_error,
            };
            let mut out = Vec::new();
            let err = reader.read_to_end(&mut out).unwrap_err();
            assert!(err.to_string().contains("exceeds configured size limit"));
            assert!(runtime_error.is_none());
        }
        assert_eq!(tight_budget.used(), 0);

        // Case 2: spoofed worksheet entry in an archive is rejected cleanly
        let sheet_bomb = directory.path().join("sheet_bomb.xlsx");
        {
            let mut archive = zip::ZipWriter::new(File::create(&sheet_bomb).unwrap());
            let options =
                SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
            write_entry(
                &mut archive,
                options,
                "xl/workbook.xml",
                r#"<workbook xmlns:r="relationships"><sheets><sheet name="General information" r:id="rId1"/></sheets></workbook>"#,
            );
            write_entry(
                &mut archive,
                options,
                "xl/_rels/workbook.xml.rels",
                r#"<Relationships><Relationship Id="rId1" Target="worksheets/sheet1.xml"/></Relationships>"#,
            );
            write_entry(
                &mut archive,
                options,
                "xl/worksheets/sheet1.xml",
                &format!(
                    r#"<worksheet><sheetData><row><c r="A1" t="inlineStr"><is><t>{payload}</t></is></c></row></sheetData></worksheet>"#
                ),
            );
            archive.finish().unwrap();
        }
        let mut bytes = std::fs::read(&sheet_bomb).unwrap();
        spoof_zip_entry_size(&mut bytes, b"xl/worksheets/sheet1.xml", 1);
        std::fs::write(&sheet_bomb, bytes).unwrap();

        assert!(
            OpenLcaProcessXlsxAdapter
                .read(
                    &AdapterContext {
                        source: &sheet_bomb,
                        cancellation: &cancellation,
                        memory_budget: &memory_budget,
                        max_entry_bytes: 2048,
                    },
                    &mut store,
                    &mut issues,
                )
                .is_err()
        );
        assert_eq!(memory_budget.used(), 0);
    }

    #[test]
    fn xlsx_handles_rich_text_phonetic_runs_section_boundaries_and_multiline_flow_keys() {
        let directory = tempdir().unwrap();
        let source = directory.path().join("rich.xlsx");
        let mut archive = zip::ZipWriter::new(File::create(&source).unwrap());
        let options = SimpleFileOptions::default();
        write_entry(
            &mut archive,
            options,
            "xl/workbook.xml",
            r#"<workbook xmlns:r="relationships"><sheets><sheet name="General information" r:id="rId1"/><sheet name="Flows" r:id="rId2"/><sheet name="Outputs" r:id="rId3"/></sheets></workbook>"#,
        );
        write_entry(
            &mut archive,
            options,
            "xl/_rels/workbook.xml.rels",
            r#"<Relationships><Relationship Id="rId1" Target="worksheets/sheet1.xml"/><Relationship Id="rId2" Target="worksheets/sheet2.xml"/><Relationship Id="rId3" Target="worksheets/sheet3.xml"/></Relationships>"#,
        );
        write_entry(
            &mut archive,
            options,
            "xl/sharedStrings.xml",
            concat!(
                "<sst>",
                r#"<si><r><t xml:space="preserve">Primary </t></r><r><t>Steel</t></r><rPh sb="0" eb="1"><t>FURIGANA</t></rPh></si>"#,
                "<si><t>Line1\nLine2</t></si>",
                "</sst>",
            ),
        );
        write_entry(
            &mut archive,
            options,
            "xl/worksheets/sheet1.xml",
            concat!(
                "<worksheet><sheetData>",
                r#"<row><c r="A1" t="inlineStr"><is><t>General information</t></is></c></row>"#,
                r#"<row><c r="A2" t="inlineStr"><is><t>name</t></is></c><c r="B2" t="s"><v>0</v></c></row>"#,
                r#"<row><c r="A3" t="inlineStr"><is><t>description</t></is></c><c r="B3" t="inlineStr"><is><t>Keep me</t></is></c></row>"#,
                r#"<row></row>"#,
                r#"<row><c r="A5" t="inlineStr"><is><t>Administrative information</t></is></c></row>"#,
                r#"<row><c r="A6" t="inlineStr"><is><t>name</t></is></c><c r="B6" t="inlineStr"><is><t>WRONG OVERWRITE</t></is></c></row>"#,
                "</sheetData></worksheet>",
            ),
        );
        write_entry(
            &mut archive,
            options,
            "xl/worksheets/sheet2.xml",
            concat!(
                "<worksheet><sheetData>",
                r#"<row><c r="A1" t="inlineStr"><is><t>name</t></is></c><c r="B1" t="inlineStr"><is><t>category</t></is></c><c r="C1" t="inlineStr"><is><t>type</t></is></c></row>"#,
                r#"<row><c r="A2" t="s"><v>1</v></c><c r="B2" t="inlineStr"><is><t>Products</t></is></c><c r="C2" t="inlineStr"><is><t>Product flow</t></is></c></row>"#,
                "</sheetData></worksheet>",
            ),
        );
        write_entry(
            &mut archive,
            options,
            "xl/worksheets/sheet3.xml",
            concat!(
                "<worksheet><sheetData>",
                r#"<row><c r="A1" t="inlineStr"><is><t>flow</t></is></c><c r="B1" t="inlineStr"><is><t>category</t></is></c><c r="C1" t="inlineStr"><is><t>amount</t></is></c><c r="D1" t="inlineStr"><is><t>unit</t></is></c></row>"#,
                r#"<row><c r="A2" t="s"><v>1</v></c><c r="B2" t="inlineStr"><is><t>Products</t></is></c><c r="C2" t="inlineStr"><is><t>1</t></is></c><c r="D2" t="inlineStr"><is><t>kg</t></is></c></row>"#,
                "</sheetData></worksheet>",
            ),
        );
        archive.finish().unwrap();

        let cancellation = CancellationToken::default();
        let memory_budget = MemoryBudget::new(16 * 1024 * 1024);
        let mut store = CanonicalStore::create(Some(directory.path())).unwrap();
        let mut issues = IssueSpool::new(Vec::new(), 64 * 1024);
        OpenLcaProcessXlsxAdapter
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
        let process = store
            .iter_type("processes")
            .unwrap()
            .next()
            .unwrap()
            .unwrap();
        assert_eq!(process.name.as_deref(), Some("Primary Steel"));
        assert_eq!(process.raw["description"], "Keep me");
        assert_eq!(store.counts()["flows"], 1);
    }
}

use std::collections::BTreeMap;
use std::str::FromStr;

use bigdecimal::{BigDecimal, RoundingMode};
use serde_json::{Map, Value, json};
use tidas_runtime::{MemoryReservation, RuntimeError};
use uuid::Uuid;

use super::{AdapterContext, AdapterError, SourceAdapter};
use crate::detect::SourceFormat;
use crate::model::CanonicalEntity;
use crate::report::{ImportIssue, IssueSeverity, IssueSink};
use crate::source::{SourceReadRequest, visit_source_entries};
use crate::store::CanonicalStore;

const MAX_PROVIDER_GRAPH_PROCESSES: usize = 2_000;
const MAX_PROVIDER_GRAPH_CONNECTIONS: usize = 10_000;

pub struct OpenLcaJsonLdAdapter;

impl SourceAdapter for OpenLcaJsonLdAdapter {
    fn format(&self) -> SourceFormat {
        SourceFormat::OpenlcaJsonld
    }

    fn read(
        &self,
        context: &AdapterContext<'_>,
        store: &mut CanonicalStore,
        issues: &mut dyn IssueSink,
    ) -> Result<(), AdapterError> {
        let request = SourceReadRequest {
            source: context.source,
            allowed_extensions: &["json", "jsonld"],
            max_entry_bytes: context.max_entry_bytes,
            cancellation: context.cancellation,
            memory_budget: context.memory_budget,
        };
        let mut supported = 0_u64;
        visit_source_entries(&request, |entry| {
            let _structured_reservation =
                context.reserve_structured_expansion(entry.bytes.len(), 4)?;
            let stripped = entry
                .bytes
                .strip_prefix(b"\xef\xbb\xbf")
                .unwrap_or(entry.bytes);
            let value: Value = match serde_json::from_slice(stripped) {
                Ok(value) => value,
                Err(error) => {
                    issues.push(&ImportIssue {
                        severity: IssueSeverity::Error,
                        code: "invalid_openlca_jsonld".to_owned(),
                        message: format!("Skipped invalid openLCA JSON-LD: {error}"),
                        source_object: Some(entry.label.clone()),
                        context: BTreeMap::new(),
                    })?;
                    return Ok::<(), AdapterError>(());
                }
            };
            for object in objects(&value) {
                context.cancellation.check()?;
                let Some(mut entity) = to_entity(object, &entry.stable_key) else {
                    continue;
                };
                if entity.entity_type == "flows" {
                    super::generated_units::add_for_flow(store, &entity)?;
                }
                if entity.entity_type == "processes" {
                    let mut exchange_writer =
                        store.open_process_exchange_writer(&entity.internal_id)?;
                    if let Some(Value::Array(exchanges)) = entity.raw.remove("exchanges") {
                        for exchange in exchanges {
                            context.cancellation.check()?;
                            if let Value::Object(exchange) = exchange {
                                exchange_writer.push(&exchange)?;
                            }
                        }
                    }
                    exchange_writer.finish()?;
                }
                let auxiliary = matches!(entity.entity_type.as_str(), "dqsystems" | "locations");
                store.add(&entity)?;
                if !auxiliary {
                    supported = supported.saturating_add(1);
                }
            }
            Ok::<(), AdapterError>(())
        })?;
        resolve_process_locations(context, store)?;
        resolve_flow_name_locations(context, store)?;
        store.remove_type("locations")?;
        resolve_process_data_quality(context, store)?;
        super::openlca_normalize::normalize_exchanges(context, store, issues)?;
        if let Some(model) = provider_graph_lifecycle_model(context, store, issues)? {
            store.add(&model)?;
            supported = supported.saturating_add(1);
        }
        if supported == 0 {
            issues.push(&ImportIssue {
                severity: IssueSeverity::Error,
                code: "no_openlca_jsonld_entities".to_owned(),
                message: "No supported openLCA JSON-LD entities were found.".to_owned(),
                source_object: None,
                context: BTreeMap::new(),
            })?;
        } else {
            issues.push(&ImportIssue {
                severity: IssueSeverity::Warning,
                code: "openlca_jsonld_mapping".to_owned(),
                message: "Mapped openLCA JSON-LD entities with native Rust rules.".to_owned(),
                source_object: None,
                context: BTreeMap::from([("entity_count".to_owned(), json!(supported))]),
            })?;
        }
        Ok(())
    }
}

fn objects(value: &Value) -> Box<dyn Iterator<Item = &Map<String, Value>> + '_> {
    match value {
        Value::Object(object) => Box::new(std::iter::once(object)),
        Value::Array(items) => Box::new(items.iter().filter_map(Value::as_object)),
        _ => Box::new(std::iter::empty()),
    }
}

fn to_entity(object: &Map<String, Value>, source: &str) -> Option<CanonicalEntity> {
    let object_type = text(object.get("@type"))?;
    let external_id = text(object.get("@id"))
        .filter(|value| !value.is_empty())
        .map(ToOwned::to_owned);
    let (entity_type, entity_name, raw) = match object_type {
        "UnitGroup" => ("unitgroups", name(object), unit_group_raw(object)),
        "FlowProperty" => ("flowproperties", name(object), flow_property_raw(object)),
        "Flow" => {
            let (base_name, raw) = flow_name_and_raw(object);
            ("flows", base_name, raw)
        }
        "Process" => ("processes", name(object), process_raw(object)),
        "Actor" => ("contacts", name(object), actor_raw(object)),
        "Source" => ("sources", name(object), source_raw(object)),
        "Location" => (
            "locations",
            name(object),
            copy_fields(object, &["code", "category", "description"]),
        ),
        "DQSystem" => (
            "dqsystems",
            name(object),
            copy_fields(object, &["indicators", "source"]),
        ),
        _ => return None,
    };
    let id = external_id.as_deref().map_or_else(
        || stable_id(&format!("openlca/{object_type}/{source}/{entity_name}")),
        |raw_id| canonical_entity_id(entity_type, raw_id),
    );
    Some(CanonicalEntity {
        entity_type: entity_type.to_owned(),
        internal_id: id,
        external_id,
        name: Some(entity_name),
        category_path: extract_category_path(object.get("category")),
        raw,
    })
}

fn canonical_entity_id(entity_type: &str, raw_id: &str) -> String {
    Uuid::parse_str(raw_id).map_or_else(
        |_| stable_id(&format!("openlca/{entity_type}/{raw_id}")),
        |uuid| uuid.to_string(),
    )
}

fn normalize_unit_id(raw_id: &str) -> String {
    Uuid::parse_str(raw_id).map_or_else(|_| raw_id.to_owned(), |uuid| uuid.to_string())
}

fn unit_group_raw(object: &Map<String, Value>) -> Map<String, Value> {
    let units = object
        .get("units")
        .and_then(Value::as_array)
        .map_or_else(Vec::new, |items| {
            items
                .iter()
                .map(|item| {
                    let mut cloned = item.clone();
                    if let Some(unit) = cloned.as_object_mut()
                        && let Some(id) = text(unit.get("@id")).map(normalize_unit_id)
                    {
                        unit.insert("@id".to_owned(), Value::String(id));
                    }
                    cloned
                })
                .collect()
        });
    Map::from_iter([("units".to_owned(), Value::Array(units))])
}

fn flow_property_raw(object: &Map<String, Value>) -> Map<String, Value> {
    let mut raw = Map::new();
    if let Some(unit_group) = object.get("unitGroup").and_then(Value::as_object) {
        copy_canonical_ref(
            unit_group,
            &mut raw,
            "unitgroups",
            "unitGroupRefId",
            "unitGroupName",
        );
    }
    raw
}

fn flow_name_and_raw(object: &Map<String, Value>) -> (String, Map<String, Value>) {
    let mut raw = Map::new();
    let flow_type = text(object.get("flowType")).unwrap_or("PRODUCT_FLOW");
    raw.insert("flowType".to_owned(), Value::String(flow_type.to_owned()));
    copy_flow_metadata(object, &mut raw);
    let raw_name = name(object);
    let (base_name, name_parts) = derive_flow_name_parts(object, &raw, flow_type, &raw_name);
    if !name_parts.is_empty() {
        raw.insert("flowName".to_owned(), Value::Object(name_parts));
    }
    raw.insert(
        "sourceTrace".to_owned(),
        json!({
            "format": "openlca-jsonld",
            "sourceObject": "Flow",
            "sourceId": object.get("@id")
        }),
    );
    (base_name, raw)
}

fn copy_flow_metadata(object: &Map<String, Value>, raw: &mut Map<String, Value>) {
    if let Some(cas) = object
        .get("cas")
        .and_then(Value::as_str)
        .and_then(valid_cas_number)
    {
        raw.insert("CASNumber".to_owned(), Value::String(cas));
    }
    if let Some(formula) = object
        .get("formula")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty() && !is_missing_token(value))
    {
        raw.insert("sumFormula".to_owned(), Value::String(formula.to_owned()));
    }
    if let Some(properties) = object.get("flowProperties").and_then(Value::as_array) {
        let normalized = properties
            .iter()
            .map(|entry| {
                let mut cloned = entry.clone();
                if let Some(property) = cloned
                    .get_mut("flowProperty")
                    .and_then(Value::as_object_mut)
                    && let Some(id) = text(property.get("@id"))
                        .map(|raw_id| canonical_entity_id("flowproperties", raw_id))
                {
                    property.insert("@id".to_owned(), Value::String(id));
                }
                cloned
            })
            .collect();
        raw.insert("flowProperties".to_owned(), Value::Array(normalized));
    }
    if let Some(property) = object
        .get("flowProperties")
        .and_then(Value::as_array)
        .and_then(|items| {
            items
                .iter()
                .find(|item| {
                    item.get("isRefFlowProperty")
                        .and_then(Value::as_bool)
                        .unwrap_or(false)
                })
                .or_else(|| items.first())
        })
        .and_then(|item| item.get("flowProperty"))
        .and_then(Value::as_object)
    {
        copy_canonical_ref(
            property,
            raw,
            "flowproperties",
            "flowPropertyRefId",
            "flowPropertyName",
        );
    }
    if let Some(unit) = text(object.get("refUnit")) {
        raw.insert("unitName".to_owned(), Value::String(unit.to_owned()));
    }
    if let Some(location) = object.get("location").and_then(Value::as_object) {
        if let Some(loc_id) = text(location.get("@id")) {
            raw.insert("locationRefId".to_owned(), Value::String(loc_id.to_owned()));
        }
        if let Some(loc_label) = text(location.get("code"))
            .or_else(|| text(location.get("name")))
            .map(str::trim)
            .filter(|value| !value.is_empty())
        {
            raw.insert(
                "locationLabel".to_owned(),
                Value::String(loc_label.to_owned()),
            );
        }
    }
    if let Some(desc_line) = text(object.get("description")).and_then(first_concise_line) {
        raw.insert("sourceDescription".to_owned(), Value::String(desc_line));
    }
}

fn derive_flow_name_parts(
    object: &Map<String, Value>,
    raw: &Map<String, Value>,
    flow_type: &str,
    raw_name: &str,
) -> (String, Map<String, Value>) {
    let mut base_name = raw_name.to_owned();
    let mut name_parts = Map::new();
    for field in [
        "treatmentStandardsRoutes",
        "mixAndLocationTypes",
        "flowProperties",
    ] {
        if let Some(value) = object
            .get(field)
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|value| !value.is_empty())
        {
            name_parts.insert(field.to_owned(), Value::String(value.to_owned()));
        }
    }
    if flow_type.eq_ignore_ascii_case("ELEMENTARY_FLOW") {
        return (base_name, name_parts);
    }
    let segments: Vec<&str> = raw_name
        .split(';')
        .map(str::trim)
        .filter(|segment| !segment.is_empty())
        .collect();
    if segments.len() > 1 {
        segments[0].clone_into(&mut base_name);
        let (mix_segments, route_segments): (Vec<&str>, Vec<&str>) = segments[1..]
            .iter()
            .copied()
            .partition(|segment| is_mix_or_location_segment(segment));
        if !name_parts.contains_key("treatmentStandardsRoutes") && !route_segments.is_empty() {
            name_parts.insert(
                "treatmentStandardsRoutes".to_owned(),
                Value::String(route_segments.join("; ")),
            );
        }
        if !name_parts.contains_key("mixAndLocationTypes") && !mix_segments.is_empty() {
            name_parts.insert(
                "mixAndLocationTypes".to_owned(),
                Value::String(mix_segments.join("; ")),
            );
        }
    }
    if !name_parts.contains_key("treatmentStandardsRoutes")
        && let Some(leaf_category) = extract_category_path(object.get("category"))
            .into_iter()
            .last()
            .filter(|value| !value.is_empty())
    {
        name_parts.insert(
            "treatmentStandardsRoutes".to_owned(),
            Value::String(leaf_category),
        );
    }
    if !name_parts.contains_key("mixAndLocationTypes")
        && let Some(loc_label) = raw
            .get("locationLabel")
            .and_then(Value::as_str)
            .map(ToOwned::to_owned)
    {
        name_parts.insert("mixAndLocationTypes".to_owned(), Value::String(loc_label));
    }
    (base_name, name_parts)
}

fn is_mix_or_location_segment(segment: &str) -> bool {
    let lower = segment.trim().to_ascii_lowercase();
    if lower.starts_with("at ")
        || lower.starts_with("to ")
        || lower.starts_with("from ")
        || lower.starts_with("in ")
    {
        return true;
    }
    [
        "consumption mix",
        "production mix",
        "market mix",
        "grid mix",
        "supply mix",
        "mix - ",
        "us average",
        "north america",
        "ferc",
        "nerc",
        "curbside",
        "roadside",
        "regional",
        "national",
    ]
    .iter()
    .any(|keyword| lower.contains(keyword))
        || matches!(lower.as_str(), "us" | "rna" | "glo" | "row" | "ca")
}

fn first_concise_line(text: &str) -> Option<String> {
    let line = text.lines().map(str::trim).find(|line| !line.is_empty())?;
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return None;
    }
    let truncated: String = trimmed.chars().take(160).collect();
    Some(truncated.trim().to_owned())
}

fn process_raw(object: &Map<String, Value>) -> Map<String, Value> {
    let mut exchanges = object
        .get("exchanges")
        .and_then(Value::as_array)
        .map_or_default(|items| {
            items
                .iter()
                .enumerate()
                .filter_map(|(index, item)| exchange(item.as_object()?, index))
                .collect::<Vec<_>>()
        });
    apply_allocations(object, &mut exchanges);
    // Strip the raw `exchanges` array from the process-level trace: each
    // exchange already spools its own `sourceTrace` into the disk-backed
    // exchange stream, so retaining it here would duplicate the full exchange
    // list into `process.raw` and the emitted `common:other` metadata.
    let trace_process: Map<String, Value> = object
        .iter()
        .filter(|(key, _)| key.as_str() != "exchanges")
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect();
    let mut raw = Map::from_iter([
        (
            "description".to_owned(),
            Value::String(
                text(object.get("description"))
                    .unwrap_or("Imported from openLCA JSON-LD.")
                    .to_owned(),
            ),
        ),
        ("exchanges".to_owned(), Value::Array(exchanges)),
        (
            "sourceTrace".to_owned(),
            json!({"format": "openlca-jsonld", "process": trace_process}),
        ),
    ]);
    if let Some(process_type) = text(object.get("processType")) {
        raw.insert(
            "sourceProcessType".to_owned(),
            Value::String(process_type.to_owned()),
        );
    }
    for (source, target) in [
        ("defaultAllocationMethod", "sourceDefaultAllocationMethod"),
        ("version", "version"),
        ("lastChange", "lastChange"),
        ("allocationFactors", "allocationFactors"),
        ("dqEntry", "dqEntry"),
        ("dqSystem", "dqSystem"),
    ] {
        if let Some(value) = object.get(source).cloned() {
            raw.insert(target.to_owned(), value);
        }
    }
    apply_process_documentation(object, &mut raw);
    apply_process_location(object, &mut raw);
    raw
}

fn apply_process_documentation(object: &Map<String, Value>, raw: &mut Map<String, Value>) {
    let Some(documentation) = object
        .get("processDocumentation")
        .and_then(Value::as_object)
    else {
        return;
    };
    for (source, target) in [
        ("validUntil", "dataSetValidUntil"),
        ("timeDescription", "timeDescription"),
        ("geographyDescription", "locationDescription"),
        ("technologyDescription", "technologyDescription"),
        ("samplingDescription", "samplingProcedure"),
        ("dataCollectionDescription", "dataCollectionPeriod"),
        (
            "dataSelectionDescription",
            "dataSelectionAndCombinationPrinciples",
        ),
        (
            "dataTreatmentDescription",
            "dataTreatmentAndExtrapolationsPrinciples",
        ),
        (
            "completenessDescription",
            "dataCutOffAndCompletenessPrinciples",
        ),
        ("uncertaintyAdjustments", "uncertaintyAdjustments"),
        ("useAdvice", "useAdviceForDataSet"),
        ("intendedApplication", "intendedApplications"),
        ("projectDescription", "project"),
        ("modelingConstantsDescription", "modellingConstants"),
        (
            "inventoryMethodDescription",
            "deviationsFromLCIMethodPrinciple",
        ),
        ("restrictionsDescription", "accessRestrictions"),
        ("creationDate", "creationDate"),
        ("sources", "sourceRefs"),
        ("reviews", "sourceReviews"),
    ] {
        if let Some(value) = documentation.get(source).cloned() {
            raw.insert(target.to_owned(), value);
        }
    }
    let year_source = documentation
        .get("validFrom")
        .or_else(|| documentation.get("creationDate"));
    if let Some(year) = year_source.and_then(year) {
        raw.insert("referenceYear".to_owned(), json!(year));
    }
}

fn apply_process_location(object: &Map<String, Value>, raw: &mut Map<String, Value>) {
    let Some(location) = object.get("location").and_then(Value::as_object) else {
        return;
    };
    if let Some(code) = text(location.get("code")) {
        raw.insert("location".to_owned(), Value::String(code.to_owned()));
    }
    if let Some(id) = text(location.get("@id")) {
        raw.insert("locationRefId".to_owned(), Value::String(id.to_owned()));
    }
}

fn exchange(object: &Map<String, Value>, index: usize) -> Option<Value> {
    let flow = object.get("flow")?.as_object()?;
    let raw_flow_id = text(flow.get("@id"))?;
    let flow_id = canonical_entity_id("flows", raw_flow_id);
    let flow_name = text(flow.get("name")).unwrap_or("Flow");
    let amount = object
        .get("amount")
        .map_or_else(|| "0".to_owned(), number_text);
    let mut exchange = Map::from_iter([
        (
            "internalId".to_owned(),
            object
                .get("internalId")
                .cloned()
                .unwrap_or_else(|| json!(index.saturating_add(1))),
        ),
        ("flowRefId".to_owned(), Value::String(flow_id)),
        ("flowName".to_owned(), Value::String(flow_name.to_owned())),
        ("flow".to_owned(), Value::Object(flow.clone())),
        (
            "isInput".to_owned(),
            Value::Bool(
                object
                    .get("isInput")
                    .and_then(Value::as_bool)
                    .unwrap_or(false),
            ),
        ),
        ("amount".to_owned(), Value::String(amount)),
    ]);
    if let Some(reference) = object.get("isQuantitativeReference").cloned() {
        exchange.insert("isQuantitativeReference".to_owned(), reference);
    }
    for field in [
        "amountFormula",
        "isAvoidedProduct",
        "dqEntry",
        "description",
    ] {
        if let Some(value) = object.get(field).cloned() {
            let target = if field == "description" {
                "generalComment"
            } else {
                field
            };
            exchange.insert(target.to_owned(), value);
        }
    }
    if let Some(unit) = object.get("unit").and_then(Value::as_object) {
        if let Some(id) = text(unit.get("@id")).map(normalize_unit_id) {
            exchange.insert("unitId".to_owned(), Value::String(id));
        }
        if let Some(name) = unit.get("name").cloned() {
            exchange.insert("unitName".to_owned(), name);
        }
    } else if let Some(unit) = text(flow.get("refUnit")) {
        exchange.insert("unitName".to_owned(), Value::String(unit.to_owned()));
    }
    if let Some(property) = object.get("flowProperty").and_then(Value::as_object) {
        copy_canonical_ref(
            property,
            &mut exchange,
            "flowproperties",
            "flowPropertyRefId",
            "flowPropertyName",
        );
    }
    if let Some(provider) = object.get("defaultProvider").and_then(Value::as_object)
        && let Some(provider_id) = text(provider.get("@id"))
    {
        exchange.insert(
            "providerRefId".to_owned(),
            Value::String(canonical_entity_id("processes", provider_id)),
        );
    }
    if let Some(location) = object.get("location").and_then(Value::as_object) {
        if let Some(code) = text(location.get("code")) {
            exchange.insert("location".to_owned(), Value::String(code.to_owned()));
        }
        exchange.insert("sourceLocation".to_owned(), Value::Object(location.clone()));
    }
    add_uncertainty(&mut exchange, object.get("uncertainty"));
    exchange.insert(
        "sourceTrace".to_owned(),
        json!({"format": "openlca-jsonld", "exchange": object}),
    );
    Some(Value::Object(exchange))
}

fn add_uncertainty(exchange: &mut Map<String, Value>, value: Option<&Value>) {
    let Some(uncertainty) = value.and_then(Value::as_object) else {
        return;
    };
    if let Some(kind) = uncertainty
        .get("distributionType")
        .and_then(Value::as_str)
        .and_then(uncertainty_type)
    {
        exchange.insert(
            "uncertaintyDistributionType".to_owned(),
            Value::String(kind.to_owned()),
        );
    }
    for (source, target) in [("minimum", "minimumAmount"), ("maximum", "maximumAmount")] {
        if let Some(value) = uncertainty.get(source) {
            exchange.insert(target.to_owned(), Value::String(number_text(value)));
        }
    }
    if let Some(dispersion) = uncertainty_dispersion(uncertainty) {
        exchange.insert(
            "relativeStandardDeviation95In".to_owned(),
            Value::String(dispersion),
        );
    }
}

fn uncertainty_type(value: &str) -> Option<&'static str> {
    match value {
        "LOG_NORMAL_DISTRIBUTION" => Some("log-normal"),
        "NORMAL_DISTRIBUTION" => Some("normal"),
        "TRIANGLE_DISTRIBUTION" | "TRIANGULAR_DISTRIBUTION" => Some("triangular"),
        "UNIFORM_DISTRIBUTION" => Some("uniform"),
        _ => None,
    }
}

fn uncertainty_dispersion(uncertainty: &Map<String, Value>) -> Option<String> {
    let distribution = text(uncertainty.get("distributionType"))?;
    let value = match distribution {
        "LOG_NORMAL_DISTRIBUTION" => {
            let value = decimal(uncertainty.get("geomSd"))?;
            &value * &value
        }
        "NORMAL_DISTRIBUTION" => decimal(uncertainty.get("sd"))? * BigDecimal::from(2),
        _ => return None,
    };
    let rounded = value.with_scale_round(3, RoundingMode::HalfEven);
    (BigDecimal::from(0)..=BigDecimal::from(100))
        .contains(&rounded)
        .then(|| rounded.to_string())
}

struct AllocationExchangeIndex {
    by_internal_id: BTreeMap<String, usize>,
    coproduct_flows: BTreeMap<String, String>,
    coproduct_positions: std::collections::BTreeSet<usize>,
}

fn index_exchanges_for_allocation(exchanges: &[Value]) -> AllocationExchangeIndex {
    let mut by_internal_id = BTreeMap::new();
    let mut coproduct_flows = BTreeMap::new();
    let mut coproduct_positions = std::collections::BTreeSet::new();
    for (index, exchange) in exchanges.iter().filter_map(Value::as_object).enumerate() {
        let emitted_id = index.saturating_add(1).to_string();
        if let Some(internal_id) = exchange.get("internalId") {
            by_internal_id.insert(value_key(internal_id), index);
        }
        let is_input = exchange
            .get("isInput")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let is_avoided = exchange
            .get("isAvoidedProduct")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let flow_type = exchange
            .get("flow")
            .and_then(Value::as_object)
            .and_then(|flow| text(flow.get("flowType")));
        let is_coproduct = if is_avoided {
            false
        } else {
            match flow_type {
                Some("ELEMENTARY_FLOW") => false,
                Some("WASTE_FLOW") => is_input,
                _ => !is_input,
            }
        };
        if is_coproduct && let Some(flow_id) = text(exchange.get("flowRefId")) {
            coproduct_flows
                .entry(flow_id.to_owned())
                .or_insert(emitted_id);
            coproduct_positions.insert(index);
        }
    }
    AllocationExchangeIndex {
        by_internal_id,
        coproduct_flows,
        coproduct_positions,
    }
}

fn collect_process_level_allocations(
    factors: &[Value],
    allocation_type: &str,
    coproduct_flow_indexes: &BTreeMap<String, String>,
) -> Vec<Value> {
    let mut by_coproduct: BTreeMap<usize, (String, BigDecimal)> = BTreeMap::new();
    for factor in factors.iter().filter_map(Value::as_object) {
        if text(factor.get("allocationType")) != Some(allocation_type)
            || factor.get("exchange").is_some()
        {
            continue;
        }
        let Some(product_id) = factor
            .get("product")
            .and_then(Value::as_object)
            .and_then(|product| text(product.get("@id")))
            .map(|raw_id| canonical_entity_id("flows", raw_id))
        else {
            continue;
        };
        let Some(coproduct) = coproduct_flow_indexes.get(&product_id) else {
            continue;
        };
        let Some(raw_value) = decimal(factor.get("value")) else {
            continue;
        };
        let sort_key = coproduct.parse::<usize>().unwrap_or(usize::MAX);
        by_coproduct.insert(sort_key, (coproduct.clone(), raw_value));
    }
    format_allocation_entries(by_coproduct.into_values().collect())
}

fn apply_allocations(process: &Map<String, Value>, exchanges: &mut [Value]) {
    let default_method = text(process.get("defaultAllocationMethod"));
    if default_method == Some("NO_ALLOCATION") {
        return;
    }
    let Some(factors) = process.get("allocationFactors").and_then(Value::as_array) else {
        return;
    };
    let idx = index_exchanges_for_allocation(exchanges);

    if let Some(method @ ("PHYSICAL_ALLOCATION" | "ECONOMIC_ALLOCATION")) = default_method {
        let entries = collect_process_level_allocations(factors, method, &idx.coproduct_flows);
        if !entries.is_empty() {
            for (index, exchange) in exchanges.iter_mut().enumerate() {
                if idx.coproduct_positions.contains(&index) {
                    continue;
                }
                if let Some(object) = exchange.as_object_mut() {
                    object.insert("allocations".to_owned(), Value::Array(entries.clone()));
                }
            }
        }
        return;
    }

    let mut causal_by_exchange: BTreeMap<usize, Vec<(String, BigDecimal)>> = BTreeMap::new();
    for factor in factors.iter().filter_map(Value::as_object) {
        if default_method == Some("CAUSAL_ALLOCATION")
            && let Some(allocation_type) = text(factor.get("allocationType"))
            && allocation_type != "CAUSAL_ALLOCATION"
        {
            continue;
        }
        let Some(exchange_id) = factor
            .get("exchange")
            .and_then(Value::as_object)
            .and_then(|exchange| exchange.get("internalId"))
            .map(value_key)
        else {
            continue;
        };
        let Some(target_index) = idx.by_internal_id.get(&exchange_id).copied() else {
            continue;
        };
        let Some(product_id) = factor
            .get("product")
            .and_then(Value::as_object)
            .and_then(|product| text(product.get("@id")))
            .map(|raw_id| canonical_entity_id("flows", raw_id))
        else {
            continue;
        };
        let Some(coproduct) = idx.coproduct_flows.get(&product_id) else {
            continue;
        };
        let Some(raw_value) = decimal(factor.get("value")) else {
            continue;
        };
        if raw_value == 0 {
            continue;
        }
        causal_by_exchange
            .entry(target_index)
            .or_default()
            .push((coproduct.clone(), raw_value));
    }

    let physical_fallback = if default_method == Some("CAUSAL_ALLOCATION") {
        collect_process_level_allocations(factors, "PHYSICAL_ALLOCATION", &idx.coproduct_flows)
    } else {
        Vec::new()
    };

    for (index, exchange) in exchanges.iter_mut().enumerate() {
        let entries = if let Some(raw_entries) = causal_by_exchange.remove(&index) {
            format_allocation_entries(raw_entries)
        } else if !physical_fallback.is_empty() && !idx.coproduct_positions.contains(&index) {
            physical_fallback.clone()
        } else {
            Vec::new()
        };
        if !entries.is_empty()
            && let Some(object) = exchange.as_object_mut()
        {
            object.insert("allocations".to_owned(), Value::Array(entries));
        }
    }
}

fn format_allocation_entries(raw_entries: Vec<(String, BigDecimal)>) -> Vec<Value> {
    let zero = BigDecimal::from(0);
    let positive: Vec<(String, BigDecimal)> = raw_entries
        .into_iter()
        .filter(|(_, value)| value > &zero)
        .collect();
    if positive.is_empty() {
        return Vec::new();
    }
    let scale_factor = BigDecimal::from(100_000);
    let raw_sum: BigDecimal = positive.iter().map(|(_, value)| value).sum();
    let mut scaled_milli_pct: Vec<i64> = Vec::with_capacity(positive.len());
    let mut remainders: Vec<(usize, BigDecimal)> = Vec::with_capacity(positive.len());

    for (idx, (_, value)) in positive.iter().enumerate() {
        let exact_milli = value * &scale_factor;
        let rounded = exact_milli.with_scale_round(0, RoundingMode::HalfEven);
        let rounded_i64 = rounded
            .to_string()
            .parse::<i64>()
            .unwrap_or_default()
            .max(0);
        remainders.push((idx, exact_milli - BigDecimal::from(rounded_i64)));
        scaled_milli_pct.push(rounded_i64);
    }

    // If raw factors represent a closed 100% vector (within 0.01%), adjust rounding
    // residuals at 0.001% precision (Hamilton largest-remainder) so the emitted
    // percentages sum to exactly 100.000% (required by strict TIDAS solver semantics).
    let low = BigDecimal::from_str("0.9999").expect("valid decimal");
    let high = BigDecimal::from_str("1.0001").expect("valid decimal");
    if raw_sum >= low && raw_sum <= high {
        let total: i64 = scaled_milli_pct.iter().sum();
        let diff = 100_000 - total;
        if diff > 0 {
            remainders.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
            for step in 0..usize::try_from(diff).unwrap_or(0) {
                let target = remainders[step % remainders.len()].0;
                scaled_milli_pct[target] += 1;
            }
        } else if diff < 0 {
            remainders.sort_by(|a, b| a.1.cmp(&b.1).then_with(|| a.0.cmp(&b.0)));
            for step in 0..usize::try_from(-diff).unwrap_or(0) {
                let target = remainders[step % remainders.len()].0;
                if scaled_milli_pct[target] > 0 {
                    scaled_milli_pct[target] -= 1;
                }
            }
        }
    }

    positive
        .into_iter()
        .zip(scaled_milli_pct)
        .filter(|(_, milli)| *milli > 0)
        .map(|((coproduct, _), milli)| {
            let pct = (BigDecimal::from(milli) / BigDecimal::from(1000))
                .with_scale_round(3, RoundingMode::HalfEven)
                .normalized()
                .to_string();
            json!({
                "internalReferenceToCoProduct": coproduct,
                "allocatedFraction": pct,
            })
        })
        .collect()
}

fn decimal(value: Option<&Value>) -> Option<BigDecimal> {
    match value? {
        Value::String(value) => BigDecimal::from_str(value.trim()).ok(),
        Value::Number(value) => BigDecimal::from_str(&value.to_string()).ok(),
        _ => None,
    }
}

fn value_key(value: &Value) -> String {
    match value {
        Value::String(value) => value.clone(),
        other => other.to_string(),
    }
}

fn year(value: &Value) -> Option<u64> {
    let text = match value {
        Value::String(value) => value.as_str(),
        Value::Number(value) => return value.as_u64(),
        _ => return None,
    };
    text.split(|character: char| !character.is_ascii_digit())
        .find(|token| token.len() == 4)
        .and_then(|token| token.parse().ok())
}

fn is_missing_token(value: &str) -> bool {
    matches!(
        value.trim().to_ascii_lowercase().as_str(),
        "" | "nan" | "n.a." | "n/a" | "na" | "none" | "null" | "-"
    )
}

pub(super) fn valid_cas_number(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    let stripped = trimmed
        .strip_prefix("CAS ")
        .or_else(|| trimmed.strip_prefix("cas "))
        .unwrap_or(trimmed)
        .trim();
    let parts: Vec<&str> = stripped.split('-').collect();
    if parts.len() != 3 {
        return None;
    }
    let (p1, p2, p3) = (parts[0], parts[1], parts[2]);
    if !(2..=7).contains(&p1.len())
        || p2.len() != 2
        || p3.len() != 1
        || !p1.bytes().all(|b| b.is_ascii_digit())
        || !p2.bytes().all(|b| b.is_ascii_digit())
        || !p3.bytes().all(|b| b.is_ascii_digit())
    {
        return None;
    }
    let digits: Vec<u32> = p1
        .bytes()
        .chain(p2.bytes())
        .map(|b| u32::from(b - b'0'))
        .collect();
    let checksum: u32 = digits
        .iter()
        .rev()
        .enumerate()
        .map(|(idx, digit)| (u32::try_from(idx).unwrap_or(0) + 1) * digit)
        .sum();
    let check_digit = u32::from(p3.as_bytes()[0] - b'0');
    (checksum % 10 == check_digit).then(|| stripped.to_owned())
}

fn actor_raw(object: &Map<String, Value>) -> Map<String, Value> {
    let mut raw = copy_fields(object, &["description"]);
    if let Some(email) = object
        .get("email")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| {
            !value.is_empty()
                && !is_missing_token(value)
                && value.contains('@')
                && !value.contains(char::is_whitespace)
                && !value.contains("://")
        })
    {
        raw.insert("email".to_owned(), Value::String(email.to_owned()));
    }
    raw
}

fn source_raw(object: &Map<String, Value>) -> Map<String, Value> {
    let mut raw = copy_fields(object, &["textReference", "description"]);
    if let Some(url) = object
        .get("url")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| {
            !value.is_empty()
                && !is_missing_token(value)
                && (value.starts_with("http://") || value.starts_with("https://"))
        })
    {
        raw.insert("url".to_owned(), Value::String(url.to_owned()));
    }
    raw
}

fn copy_fields(object: &Map<String, Value>, fields: &[&str]) -> Map<String, Value> {
    fields
        .iter()
        .filter_map(|field| {
            let value = object.get(*field)?;
            if let Some(s) = value.as_str()
                && s.trim().is_empty()
            {
                return None;
            }
            Some(((*field).to_owned(), value.clone()))
        })
        .collect()
}

fn copy_canonical_ref(
    source: &Map<String, Value>,
    target: &mut Map<String, Value>,
    entity_type: &str,
    id_field: &str,
    name_field: &str,
) {
    if let Some(id) = text(source.get("@id")) {
        target.insert(
            id_field.to_owned(),
            Value::String(canonical_entity_id(entity_type, id)),
        );
    }
    if let Some(name) = source.get("name").cloned() {
        target.insert(name_field.to_owned(), name);
    }
}

fn name(object: &Map<String, Value>) -> String {
    text(object.get("name"))
        .or_else(|| text(object.get("@id")))
        .unwrap_or("Unnamed openLCA entity")
        .to_owned()
}

fn text(value: Option<&Value>) -> Option<&str> {
    value.and_then(Value::as_str)
}

fn number_text(value: &Value) -> String {
    match value {
        Value::String(value) => value.clone(),
        Value::Number(value) => value.to_string(),
        _ => "0".to_owned(),
    }
}

pub(super) fn extract_category_path(value: Option<&Value>) -> Vec<String> {
    let Some(value) = value else {
        return Vec::new();
    };
    if let Some(path) = value.as_str() {
        return split_path(path);
    }
    let Some(object) = value.as_object() else {
        return Vec::new();
    };
    let mut segments: Vec<String> = object
        .get("categoryPath")
        .and_then(Value::as_array)
        .map_or_default(|items| {
            items
                .iter()
                .filter_map(Value::as_str)
                .flat_map(split_path)
                .collect()
        });
    if let Some(name) = text(object.get("name")) {
        for segment in split_path(name) {
            if segments
                .last()
                .is_none_or(|last| !last.eq_ignore_ascii_case(&segment))
            {
                segments.push(segment);
            }
        }
    }
    segments
}

fn split_path(value: &str) -> Vec<String> {
    value
        .split('/')
        .map(str::trim)
        .filter(|item| !item.is_empty())
        .map(ToOwned::to_owned)
        .collect()
}

fn stable_id(seed: &str) -> String {
    Uuid::new_v5(&Uuid::NAMESPACE_URL, seed.as_bytes()).to_string()
}

fn resolve_process_locations(
    context: &AdapterContext<'_>,
    store: &mut CanonicalStore,
) -> Result<(), AdapterError> {
    for process_id in store.iter_type_ids("processes")? {
        context.cancellation.check()?;
        let process_id = process_id?;
        let mut process = store.get_required("processes", &process_id)?;
        if process.raw.contains_key("location") {
            continue;
        }
        let Some(reference) = process.raw.get("locationRefId").and_then(Value::as_str) else {
            continue;
        };
        let Some(location) = store.get_by_external_id("locations", reference)? else {
            continue;
        };
        if let Some(code) = location.raw.get("code").and_then(Value::as_str) {
            process
                .raw
                .insert("location".to_owned(), Value::String(code.to_owned()));
            store.add(&process)?;
        }
    }
    Ok(())
}

type FlowLocationCounts = BTreeMap<String, BTreeMap<String, usize>>;

fn collect_flow_process_locations(
    context: &AdapterContext<'_>,
    store: &CanonicalStore,
) -> Result<(FlowLocationCounts, FlowLocationCounts, MemoryReservation), AdapterError> {
    let mut provider_locs: FlowLocationCounts = BTreeMap::new();
    let mut consumer_locs: FlowLocationCounts = BTreeMap::new();
    let mut reservation = context.memory_budget.reserve(0)?;
    for process in store.iter_type("processes")? {
        context.cancellation.check()?;
        let process = process?;
        let Some(loc) = process
            .raw
            .get("location")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(ToOwned::to_owned)
        else {
            continue;
        };
        for exchange in store.iter_process_exchanges(&process.internal_id)? {
            context.cancellation.check()?;
            let exchange = exchange?;
            let Some(flow_id) = exchange.get("flowRefId").and_then(Value::as_str) else {
                continue;
            };
            let is_input = exchange
                .get("isInput")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let is_ref = exchange
                .get("isQuantitativeReference")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let is_avoided = exchange
                .get("isAvoidedProduct")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let map = if !is_avoided && (is_ref || !is_input) {
                &mut provider_locs
            } else {
                &mut consumer_locs
            };
            let is_new_flow = !map.contains_key(flow_id);
            let target = map.entry(flow_id.to_owned()).or_default();
            let is_new_loc = !target.contains_key(&loc);
            if is_new_flow || is_new_loc {
                let extra = if is_new_flow {
                    flow_id.len().saturating_add(64)
                } else {
                    0
                }
                .saturating_add(if is_new_loc {
                    loc.len().saturating_add(48)
                } else {
                    0
                });
                reservation.reserve_additional(u64::try_from(extra).unwrap_or(u64::MAX))?;
            }
            *target.entry(loc.clone()).or_insert(0) += 1;
        }
    }
    Ok((provider_locs, consumer_locs, reservation))
}

fn pick_top_location(counts: Option<&BTreeMap<String, usize>>) -> Option<String> {
    counts?
        .iter()
        .max_by(|(loc_a, cnt_a), (loc_b, cnt_b)| cnt_a.cmp(cnt_b).then_with(|| loc_b.cmp(loc_a)))
        .map(|(loc, _)| loc.clone())
}

fn resolve_flow_name_locations(
    context: &AdapterContext<'_>,
    store: &mut CanonicalStore,
) -> Result<(), AdapterError> {
    let (provider_locs, consumer_locs, _reservation) =
        collect_flow_process_locations(context, store)?;
    for flow_id in store.iter_type_ids("flows")? {
        context.cancellation.check()?;
        let flow_id = flow_id?;
        let mut flow = store.get_required("flows", &flow_id)?;
        let flow_type = flow
            .raw
            .get("flowType")
            .and_then(Value::as_str)
            .unwrap_or("PRODUCT_FLOW");
        if flow_type.eq_ignore_ascii_case("ELEMENTARY_FLOW") {
            continue;
        }
        let has_mix = flow
            .raw
            .get("flowName")
            .and_then(Value::as_object)
            .and_then(|parts| parts.get("mixAndLocationTypes"))
            .and_then(Value::as_str)
            .is_some_and(|value| !value.trim().is_empty());
        if has_mix {
            continue;
        }
        let resolved_loc = lookup_flow_location(store, &flow, &provider_locs, &consumer_locs)?;
        if let Some(mix_value) = resolved_loc {
            let entry = flow
                .raw
                .entry("flowName".to_owned())
                .or_insert_with(|| Value::Object(Map::new()));
            if let Some(parts) = entry.as_object_mut() {
                parts.insert("mixAndLocationTypes".to_owned(), Value::String(mix_value));
            }
            store.add(&flow)?;
        }
    }
    Ok(())
}

fn lookup_flow_location(
    store: &CanonicalStore,
    flow: &CanonicalEntity,
    provider_locs: &FlowLocationCounts,
    consumer_locs: &FlowLocationCounts,
) -> Result<Option<String>, AdapterError> {
    if let Some(loc_ref) = flow.raw.get("locationRefId").and_then(Value::as_str)
        && let Some(loc) = store.get_by_external_id("locations", loc_ref)?
        && let Some(code) = loc
            .raw
            .get("code")
            .and_then(Value::as_str)
            .or(loc.name.as_deref())
            .map(str::trim)
            .filter(|value| !value.is_empty())
    {
        return Ok(Some(code.to_owned()));
    }
    let key = flow.external_id.as_deref().unwrap_or(&flow.internal_id);
    Ok(pick_top_location(provider_locs.get(key))
        .or_else(|| pick_top_location(provider_locs.get(&flow.internal_id)))
        .or_else(|| pick_top_location(consumer_locs.get(key)))
        .or_else(|| pick_top_location(consumer_locs.get(&flow.internal_id)))
        .or_else(|| {
            flow.raw
                .get("sourceDescription")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .map(ToOwned::to_owned)
        }))
}

fn resolve_process_data_quality(
    context: &AdapterContext<'_>,
    store: &mut CanonicalStore,
) -> Result<(), AdapterError> {
    for process_id in store.iter_type_ids("processes")? {
        context.cancellation.check()?;
        let process_id = process_id?;
        let mut process = store.get_required("processes", &process_id)?;
        let Some(entry) = process.raw.get("dqEntry").and_then(Value::as_str) else {
            continue;
        };
        let Some(system_id) = process
            .raw
            .get("dqSystem")
            .and_then(Value::as_object)
            .and_then(|system| text(system.get("@id")))
        else {
            continue;
        };
        let Some(system) = store.get_by_external_id("dqsystems", system_id)? else {
            continue;
        };
        let indicators = data_quality_indicators(entry, &system.raw);
        if !indicators.is_empty() {
            process
                .raw
                .insert("dataQualityIndicators".to_owned(), Value::Array(indicators));
            store.add(&process)?;
        }
    }
    store.remove_type("dqsystems")?;
    Ok(())
}

fn data_quality_indicators(entry: &str, system: &Map<String, Value>) -> Vec<Value> {
    let scores = entry
        .trim()
        .trim_matches(|character| matches!(character, '(' | ')'))
        .split(';')
        .map(str::trim)
        .filter_map(|score| score.parse::<u8>().ok())
        .collect::<Vec<_>>();
    let mut names = BTreeMap::new();
    if let Some(indicators) = system.get("indicators").and_then(Value::as_array) {
        for indicator in indicators.iter().filter_map(Value::as_object) {
            if let (Some(position), Some(name)) = (
                indicator.get("position").and_then(Value::as_u64),
                text(indicator.get("name")),
            ) {
                names.insert(position, name);
            }
        }
    }
    let mut used = std::collections::BTreeSet::new();
    scores
        .into_iter()
        .enumerate()
        .filter_map(|(index, score)| {
            let name = names.get(&u64::try_from(index).ok()?.saturating_add(1))?;
            let mapped_name = quality_indicator_name(name)?;
            let level = quality_level(score)?;
            used.insert(mapped_name).then(|| {
                json!({
                    "@name": mapped_name,
                    "@value": level,
                })
            })
        })
        .collect()
}

fn quality_indicator_name(name: &str) -> Option<&'static str> {
    let name = name.to_ascii_lowercase();
    [
        ("complete", "Completeness"),
        ("temporal", "Time representativeness"),
        ("time", "Time representativeness"),
        ("geograph", "Geographical representativeness"),
        ("technolog", "Technological representativeness"),
        ("reliab", "Precision"),
        ("review", "Methodological appropriateness and consistency"),
        (
            "data collection",
            "Methodological appropriateness and consistency",
        ),
        ("method", "Methodological appropriateness and consistency"),
    ]
    .into_iter()
    .find_map(|(keyword, mapped)| name.contains(keyword).then_some(mapped))
}

fn quality_level(score: u8) -> Option<&'static str> {
    match score {
        1 => Some("Very good"),
        2 => Some("Good"),
        3 => Some("Fair"),
        4 => Some("Poor"),
        5 => Some("Very poor"),
        _ => None,
    }
}

enum ProviderConnections {
    Collected(Vec<Value>),
    Skipped(&'static str),
}

fn collect_provider_connections(
    context: &AdapterContext<'_>,
    store: &CanonicalStore,
    process_ids: &std::collections::BTreeSet<String>,
    reservation: &mut MemoryReservation,
) -> Result<ProviderConnections, AdapterError> {
    let mut connections = Vec::new();
    for consumer_id in store.iter_type_ids("processes")? {
        context.cancellation.check()?;
        let consumer_id = consumer_id?;
        for exchange in store.iter_process_exchanges(&consumer_id)? {
            context.cancellation.check()?;
            let exchange = exchange?;
            let Some(provider_id) = exchange.get("providerRefId").and_then(Value::as_str) else {
                continue;
            };
            if !exchange
                .get("isInput")
                .and_then(Value::as_bool)
                .unwrap_or(false)
                || !process_ids.contains(provider_id)
            {
                continue;
            }
            let Some(flow_id) = exchange.get("flowRefId").and_then(Value::as_str) else {
                continue;
            };
            if Uuid::parse_str(flow_id).is_err() {
                continue;
            }
            if connections.len() >= MAX_PROVIDER_GRAPH_CONNECTIONS {
                return Ok(ProviderConnections::Skipped("connection_limit_exceeded"));
            }
            if let Err(RuntimeError::BudgetExceeded { .. }) = reservation.reserve_additional(512) {
                return Ok(ProviderConnections::Skipped("memory_budget_exceeded"));
            }
            connections.push(json!({
                "providerProcessId": provider_id,
                "consumerProcessId": consumer_id,
                "flowRefId": flow_id,
                "flowName": exchange.get("flowName").cloned().unwrap_or(Value::Null),
                "consumerExchangeInternalId": exchange.get("internalId").cloned().unwrap_or(Value::Null),
                "amount": exchange.get("amount").cloned().unwrap_or(Value::String("0".to_owned())),
                "location": exchange.get("location").cloned().unwrap_or(Value::Null),
            }));
        }
    }
    Ok(ProviderConnections::Collected(connections))
}

fn emit_provider_graph_skipped(
    issues: &mut dyn IssueSink,
    reason: &str,
    process_count: usize,
) -> Result<(), AdapterError> {
    issues.push(&ImportIssue {
        severity: IssueSeverity::Warning,
        code: "openlca_provider_graph_skipped".to_owned(),
        message: "Skipped candidate provider-graph lifecycle model synthesis to stay within bounded-memory and graph-size limits.".to_owned(),
        source_object: None,
        context: BTreeMap::from([
            ("reason".to_owned(), Value::String(reason.to_owned())),
            ("process_count".to_owned(), json!(process_count)),
            ("max_processes".to_owned(), json!(MAX_PROVIDER_GRAPH_PROCESSES)),
            ("max_connections".to_owned(), json!(MAX_PROVIDER_GRAPH_CONNECTIONS)),
        ]),
    })?;
    Ok(())
}

fn provider_graph_lifecycle_model(
    context: &AdapterContext<'_>,
    store: &CanonicalStore,
    issues: &mut dyn IssueSink,
) -> Result<Option<CanonicalEntity>, AdapterError> {
    let process_count = usize::try_from(store.counts().get("processes").copied().unwrap_or(0))
        .unwrap_or(usize::MAX);
    if process_count < 2 {
        return Ok(None);
    }
    if process_count > MAX_PROVIDER_GRAPH_PROCESSES {
        emit_provider_graph_skipped(issues, "process_limit_exceeded", process_count)?;
        return Ok(None);
    }
    let mut reservation = context.memory_budget.reserve(0)?;
    let mut process_ids = std::collections::BTreeSet::new();
    for process_id in store.iter_type_ids("processes")? {
        context.cancellation.check()?;
        let process_id = process_id?;
        if let Err(RuntimeError::BudgetExceeded { .. }) = reservation.reserve_additional(
            u64::try_from(process_id.len().saturating_add(64)).unwrap_or(u64::MAX),
        ) {
            emit_provider_graph_skipped(issues, "memory_budget_exceeded", process_count)?;
            return Ok(None);
        }
        process_ids.insert(process_id);
    }
    let connections =
        match collect_provider_connections(context, store, &process_ids, &mut reservation)? {
            ProviderConnections::Collected(connections) if !connections.is_empty() => connections,
            ProviderConnections::Collected(_) => return Ok(None),
            ProviderConnections::Skipped(reason) => {
                emit_provider_graph_skipped(issues, reason, process_ids.len())?;
                return Ok(None);
            }
        };
    let provider_connection_count = connections.len();
    let mut first_process_id = None;
    let mut lci_result_process_id = None;
    let mut process_refs = Vec::new();
    let mut model_seed = String::new();
    for process in store.iter_type("processes")? {
        context.cancellation.check()?;
        let process = process?;
        if first_process_id.is_none() {
            first_process_id = Some(process.internal_id.clone());
        }
        let source_process_type = process.raw.get("sourceProcessType");
        if lci_result_process_id.is_none()
            && source_process_type.and_then(Value::as_str) == Some("LCI_RESULT")
        {
            lci_result_process_id = Some(process.internal_id.clone());
        }
        if !model_seed.is_empty() {
            model_seed.push('/');
        }
        model_seed.push_str(&process.internal_id);
        if let Err(RuntimeError::BudgetExceeded { .. }) = reservation.reserve_additional(256) {
            emit_provider_graph_skipped(issues, "memory_budget_exceeded", process_ids.len())?;
            return Ok(None);
        }
        process_refs.push(json!({
            "id": process.internal_id,
            "name": process.name.as_deref().unwrap_or("Process"),
            "processType": source_process_type.cloned().unwrap_or(Value::Null),
        }));
    }
    let Some(reference_process_id) = lci_result_process_id.or(first_process_id) else {
        return Ok(None);
    };
    Ok(Some(CanonicalEntity {
        entity_type: "lifecyclemodels".to_owned(),
        internal_id: stable_id(&format!("openlca-jsonld/lifecyclemodel/{model_seed}")),
        external_id: None,
        name: Some("openLCA JSON-LD provider graph".to_owned()),
        category_path: Vec::new(),
        raw: Map::from_iter([
            (
                "description".to_owned(),
                Value::String(
                    "Candidate lifecycle model derived from openLCA JSON-LD exchange defaultProvider hints."
                        .to_owned(),
                ),
            ),
            (
                "referenceProcessId".to_owned(),
                Value::String(reference_process_id),
            ),
            ("processRefs".to_owned(), Value::Array(process_refs)),
            ("connections".to_owned(), Value::Array(connections)),
            (
                "sourceTrace".to_owned(),
                json!({
                    "format": "openlca-jsonld",
                    "sourceObject": "provider-graph",
                    "derivedEntity": "default-provider-candidate-lifecyclemodel",
                    "providerConnectionCount": provider_connection_count,
                }),
            ),
        ]),
    }))
}

#[cfg(test)]
mod tests {
    use tempfile::tempdir;
    use tidas_runtime::{CancellationToken, MemoryBudget};
    use tidas_validation::{ValidationRequest, validate_ilcd_package, validate_tidas_package};

    use super::*;
    use crate::normalization::normalize_flow;
    use crate::report::IssueSpool;
    use crate::writers::{
        IlcdWriteRequest, TidasWriteRequest, write_ilcd_package, write_tidas_package,
    };

    #[test]
    fn openlca_entities_and_decimal_lexemes_are_preserved() {
        let directory = tempdir().unwrap();
        std::fs::write(
            directory.path().join("flow.json"),
            br#"{"@type":"Flow","@id":"11111111-1111-4111-8111-111111111111","name":"Steel","flowType":"PRODUCT_FLOW","refUnit":"kg","treatmentStandardsRoutes":"production route","mixAndLocationTypes":"GLO"}"#,
        )
        .unwrap();
        std::fs::write(
            directory.path().join("process.json"),
            br#"{"@type":"Process","@id":"22222222-2222-4222-8222-222222222222","name":"Steel process","exchanges":[{"internalId":1,"flow":{"@id":"11111111-1111-4111-8111-111111111111","name":"Steel"},"amount":0.123456789012345678,"isInput":false}]}"#,
        )
        .unwrap();
        let cancellation = CancellationToken::default();
        let memory_budget = MemoryBudget::new(4 * 1024 * 1024);
        let mut store = CanonicalStore::create(Some(directory.path())).unwrap();
        let mut issues = IssueSpool::new(Vec::new(), 64 * 1024);
        OpenLcaJsonLdAdapter
            .read(
                &AdapterContext {
                    source: directory.path(),
                    cancellation: &cancellation,
                    memory_budget: &memory_budget,
                    max_entry_bytes: 1024 * 1024,
                },
                &mut store,
                &mut issues,
            )
            .unwrap();
        issues.finish().unwrap();
        let process = store
            .get("processes", "22222222-2222-4222-8222-222222222222")
            .unwrap()
            .unwrap();
        let exchange = store
            .iter_process_exchanges(&process.internal_id)
            .unwrap()
            .next()
            .unwrap()
            .unwrap();
        assert_eq!(exchange["amount"], "0.123456789012345678");
        assert_eq!(store.counts()["flows"], 1);
        assert_eq!(store.counts()["unitgroups"], 1);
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

    #[test]
    fn openlca_all_flow_properties_reach_typed_normalization() {
        let object = json!({
            "@type": "Flow",
            "@id": "11111111-1111-4111-8111-111111111111",
            "name": "Fuel",
            "flowType": "PRODUCT_FLOW",
            "treatmentStandardsRoutes": "production route",
            "mixAndLocationTypes": "GLO",
            "flowProperties": [
                {
                    "flowProperty": {
                        "@id": "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb",
                        "name": "Mass"
                    },
                    "conversionFactor": "1",
                    "isRefFlowProperty": true
                },
                {
                    "flowProperty": {
                        "@id": "cccccccc-cccc-4ccc-8ccc-cccccccccccc",
                        "name": "Net calorific value"
                    },
                    "conversionFactor": "42.500",
                    "isRefFlowProperty": false
                }
            ]
        });
        let entity = to_entity(object.as_object().unwrap(), "fixture.json").unwrap();
        let normalized = normalize_flow(&entity).unwrap();
        assert_eq!(normalized.flow_properties.len(), 2);
        assert_eq!(
            normalized.flow_properties[0].flow_property_uuid,
            "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb"
        );
        assert!(normalized.flow_properties[0].is_reference);
        assert_eq!(
            normalized.flow_properties[1].flow_property_uuid,
            "cccccccc-cccc-4ccc-8ccc-cccccccccccc"
        );
        assert_eq!(normalized.flow_properties[1].conversion_factor, "42.500");
    }

    #[test]
    fn uncertainty_and_allocation_match_the_frozen_python_rules() {
        assert_eq!(
            uncertainty_dispersion(
                json!({
                    "distributionType": "LOG_NORMAL_DISTRIBUTION",
                    "geomSd": "1.05"
                })
                .as_object()
                .unwrap()
            ),
            Some("1.102".to_owned())
        );
        assert_eq!(
            uncertainty_dispersion(
                json!({
                    "distributionType": "NORMAL_DISTRIBUTION",
                    "sd": 3
                })
                .as_object()
                .unwrap()
            ),
            Some("6.000".to_owned())
        );
        assert_eq!(
            uncertainty_dispersion(
                json!({
                    "distributionType": "LOG_NORMAL_DISTRIBUTION",
                    "geomSd": 11
                })
                .as_object()
                .unwrap()
            ),
            None
        );

        let raw = process_raw(
            json!({
                "@type": "Process",
                "@id": "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb",
                "name": "allocation fixture",
                "exchanges": [
                    {"internalId": 7, "isInput": true, "flow": {"@id": "in-x", "name": "input"}, "amount": 5},
                    {"internalId": 1, "isInput": false, "flow": {"@id": "prod-a", "name": "A"}, "amount": 1},
                    {"internalId": 2, "isInput": false, "flow": {"@id": "prod-b", "name": "B"}, "amount": 1}
                ],
                "allocationFactors": [
                    {"exchange": {"internalId": 7}, "product": {"@id": "prod-a"}, "value": 0.6},
                    {"exchange": {"internalId": 7}, "product": {"@id": "prod-b"}, "value": 0.4},
                    {"exchange": {"internalId": 7}, "product": {"@id": "prod-a"}, "value": 0}
                ]
            })
            .as_object()
            .unwrap(),
        );
        let allocations = &raw["exchanges"][0]["allocations"];
        assert_eq!(
            allocations,
            &json!([
                {"internalReferenceToCoProduct": "2", "allocatedFraction": "60"},
                {"internalReferenceToCoProduct": "3", "allocatedFraction": "40"}
            ])
        );
        assert!(raw["exchanges"][1].get("allocations").is_none());

        let indicators = data_quality_indicators(
            "(2;1)",
            json!({
                "indicators": [
                    {"position": 1, "name": "Process Review"},
                    {"position": 2, "name": "Process Completeness"}
                ]
            })
            .as_object()
            .unwrap(),
        );
        assert_eq!(
            indicators,
            vec![
                json!({"@name": "Methodological appropriateness and consistency", "@value": "Good"}),
                json!({"@name": "Completeness", "@value": "Very good"})
            ]
        );
    }

    #[test]
    fn provider_links_create_a_schema_valid_lifecycle_model() {
        let directory = tempdir().unwrap();
        write_provider_fixture(directory.path());
        let cancellation = CancellationToken::default();
        let memory_budget = MemoryBudget::new(16 * 1024 * 1024);
        let mut store = CanonicalStore::create(Some(directory.path())).unwrap();
        let mut issues = IssueSpool::new(Vec::new(), 64 * 1024);
        OpenLcaJsonLdAdapter
            .read(
                &AdapterContext {
                    source: directory.path(),
                    cancellation: &cancellation,
                    memory_budget: &memory_budget,
                    max_entry_bytes: 1024 * 1024,
                },
                &mut store,
                &mut issues,
            )
            .unwrap();
        issues.finish().unwrap();
        assert_eq!(store.counts()["lifecyclemodels"], 1);
        let output = directory.path().join("tidas");
        write_tidas_package(&TidasWriteRequest {
            store: &store,
            output_dir: &output,
            cancellation: &cancellation,
            memory_budget: &memory_budget,
        })
        .unwrap();
        let issue_path = directory.path().join("validation.jsonl");
        let validation = validate_tidas_package(&ValidationRequest {
            input_dir: output.clone(),
            issue_spool: Some(issue_path.clone()),
            cancellation,
            memory_budget,
            queue_capacity: 2,
            progress: None,
        })
        .unwrap();
        assert!(
            validation.summary.ok,
            "lifecycle model validation failed: {}",
            std::fs::read_to_string(issue_path).unwrap()
        );
        let model_path = std::fs::read_dir(output.join("lifecyclemodels"))
            .unwrap()
            .next()
            .unwrap()
            .unwrap()
            .path();
        let model: Value = serde_json::from_slice(&std::fs::read(model_path).unwrap()).unwrap();
        let instances =
            model["lifeCycleModelDataSet"]["lifeCycleModelInformation"]["technology"]["processes"]
                ["processInstance"]
                .as_array()
                .unwrap();
        let provider = instances
            .iter()
            .find(|instance| instance["referenceToProcess"]["@refObjectId"] == PROVIDER_PROCESS_ID)
            .unwrap();
        let downstream = &provider["connections"]["outputExchange"]["downstreamProcess"];
        assert_eq!(downstream["@flowUUID"], PROVIDER_FLOW_ID);
        assert_eq!(
            downstream["@id"],
            instances
                .iter()
                .find(|instance| {
                    instance["referenceToProcess"]["@refObjectId"] == CONSUMER_PROCESS_ID
                })
                .unwrap()["@dataSetInternalID"]
        );
        let ilcd = directory.path().join("ilcd");
        write_ilcd_package(&IlcdWriteRequest {
            store: &store,
            output_dir: &ilcd,
            cancellation: &CancellationToken::default(),
            memory_budget: &MemoryBudget::new(32 * 1024 * 1024),
            queue_capacity: 2,
        })
        .unwrap();
        let ilcd_issues = directory.path().join("ilcd-validation.jsonl");
        let ilcd_validation = validate_ilcd_package(&ValidationRequest {
            input_dir: ilcd,
            issue_spool: Some(ilcd_issues.clone()),
            cancellation: CancellationToken::default(),
            memory_budget: MemoryBudget::new(32 * 1024 * 1024),
            queue_capacity: 2,
            progress: None,
        })
        .unwrap();
        assert!(
            ilcd_validation.summary.ok,
            "lifecycle model ILCD validation failed: {}",
            std::fs::read_to_string(ilcd_issues).unwrap()
        );
    }

    const PROVIDER_FLOW_ID: &str = "11111111-1111-4111-8111-111111111111";
    const PROVIDER_PROCESS_ID: &str = "22222222-2222-4222-8222-222222222222";
    const CONSUMER_PROCESS_ID: &str = "33333333-3333-4333-8333-333333333333";

    fn write_provider_fixture(directory: &std::path::Path) {
        std::fs::write(
            directory.join("flow.json"),
            format!(
                r#"{{"@type":"Flow","@id":"{PROVIDER_FLOW_ID}","name":"Steel","flowType":"PRODUCT_FLOW","refUnit":"kg","treatmentStandardsRoutes":"production route","mixAndLocationTypes":"GLO"}}"#
            ),
        )
        .unwrap();
        std::fs::write(
            directory.join("provider.json"),
            format!(
                r#"{{"@type":"Process","@id":"{PROVIDER_PROCESS_ID}","name":"Steel provider","exchanges":[{{"internalId":1,"flow":{{"@id":"{PROVIDER_FLOW_ID}","name":"Steel"}},"amount":1,"isInput":false,"isQuantitativeReference":true}}]}}"#
            ),
        )
        .unwrap();
        std::fs::write(
            directory.join("consumer.json"),
            format!(
                r#"{{"@type":"Process","@id":"{CONSUMER_PROCESS_ID}","name":"Steel consumer","exchanges":[{{"internalId":1,"flow":{{"@id":"{PROVIDER_FLOW_ID}","name":"Steel"}},"amount":2.5,"isInput":true,"defaultProvider":{{"@type":"Process","@id":"{PROVIDER_PROCESS_ID}","name":"Steel provider"}}}},{{"internalId":2,"flow":{{"@id":"{PROVIDER_FLOW_ID}","name":"Steel"}},"amount":1,"isInput":false,"isQuantitativeReference":true}}]}}"#
            ),
        )
        .unwrap();
    }

    fn write_standard_flow_name_fixture(dir: &std::path::Path) {
        std::fs::write(
            dir.join("loc.json"),
            br#"{"@type":"Location","@id":"aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa","name":"United States","code":"US"}"#,
        )
        .unwrap();
        std::fs::write(
            dir.join("flow_semi.json"),
            br#"{"@type":"Flow","@id":"11111111-1111-4111-8111-111111111111","name":"Sawn lumber; hardwood; rough; kiln dried; at kiln","flowType":"PRODUCT_FLOW","category":"Technosphere flows/3211: Sawmills","refUnit":"m3"}"#,
        )
        .unwrap();
        std::fs::write(
            dir.join("flow_bare.json"),
            br#"{"@type":"Flow","@id":"22222222-2222-4222-8222-222222222222","name":"Waste oil","flowType":"WASTE_FLOW","category":"Technosphere flows/CUTOFF Waste Flows","refUnit":"kg"}"#,
        )
        .unwrap();
        std::fs::write(
            dir.join("flow_desc.json"),
            br#"{"@type":"Flow","@id":"33333333-3333-4333-8333-333333333333","name":"Corn products","flowType":"PRODUCT_FLOW","category":"Technosphere flows/3112: Grain and Oilseed Milling","description":"Flow generated for use in USEEIO models","refUnit":"kg"}"#,
        )
        .unwrap();
        std::fs::write(
            dir.join("proc.json"),
            br#"{"@type":"Process","@id":"44444444-4444-4444-8444-444444444444","name":"Mill","location":{"@type":"Location","@id":"aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa","name":"United States"},"exchanges":[{"internalId":1,"flow":{"@id":"11111111-1111-4111-8111-111111111111","name":"Sawn lumber","flowType":"PRODUCT_FLOW"},"amount":1,"isInput":false,"isQuantitativeReference":true},{"internalId":2,"flow":{"@id":"22222222-2222-4222-8222-222222222222","name":"Waste oil","flowType":"WASTE_FLOW"},"amount":0.2,"isInput":false}]}"#,
        )
        .unwrap();
    }

    #[test]
    fn standard_openlca_product_and_waste_flows_derive_source_backed_name_segments() {
        let directory = tempdir().unwrap();
        write_standard_flow_name_fixture(directory.path());
        let cancellation = CancellationToken::default();
        let memory_budget = MemoryBudget::new(16 * 1024 * 1024);
        let mut store = CanonicalStore::create(Some(directory.path())).unwrap();
        let mut issues = IssueSpool::new(Vec::new(), 64 * 1024);
        OpenLcaJsonLdAdapter
            .read(
                &AdapterContext {
                    source: directory.path(),
                    cancellation: &cancellation,
                    memory_budget: &memory_budget,
                    max_entry_bytes: 1024 * 1024,
                },
                &mut store,
                &mut issues,
            )
            .unwrap();
        issues.finish().unwrap();

        let assert_flow = |id: &str, base: &str, tsr: &str, mlt: &str| {
            let norm = normalize_flow(&store.get("flows", id).unwrap().unwrap()).unwrap();
            assert_eq!(norm.name.base_name, base);
            assert_eq!(norm.name.treatment_standards_routes.as_deref(), Some(tsr));
            assert_eq!(norm.name.mix_and_location_types.as_deref(), Some(mlt));
        };
        assert_flow(
            "11111111-1111-4111-8111-111111111111",
            "Sawn lumber",
            "hardwood; rough; kiln dried",
            "at kiln",
        );
        assert_flow(
            "22222222-2222-4222-8222-222222222222",
            "Waste oil",
            "CUTOFF Waste Flows",
            "US",
        );
        assert_flow(
            "33333333-3333-4333-8333-333333333333",
            "Corn products",
            "3112: Grain and Oilseed Milling",
            "Flow generated for use in USEEIO models",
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

    #[test]
    fn bare_openlca_product_flow_without_source_facts_still_fails_preflight() {
        let object = json!({
            "@type": "Flow",
            "@id": "11111111-1111-4111-8111-111111111111",
            "name": "Steel",
            "flowType": "PRODUCT_FLOW",
            "refUnit": "kg"
        });
        let entity = to_entity(object.as_object().unwrap(), "bare.json").unwrap();
        let error = normalize_flow(&entity).unwrap_err();
        assert!(
            error
                .to_string()
                .contains("CanonicalFlow.name.treatmentStandardsRoutes"),
            "unexpected error: {error}"
        );
    }

    #[test]
    fn default_allocation_method_governs_physical_economic_and_no_allocation() {
        let physical = process_raw(
            json!({
                "@type": "Process",
                "@id": "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb",
                "name": "Refinery",
                "defaultAllocationMethod": "PHYSICAL_ALLOCATION",
                "exchanges": [
                    {"internalId": 1, "isInput": false, "flow": {"@id": "prod-a", "name": "A", "flowType": "PRODUCT_FLOW"}, "amount": 1, "isQuantitativeReference": true},
                    {"internalId": 2, "isInput": false, "flow": {"@id": "prod-b", "name": "B", "flowType": "PRODUCT_FLOW"}, "amount": 1},
                    {"internalId": 3, "isInput": false, "flow": {"@id": "prod-c", "name": "C", "flowType": "PRODUCT_FLOW"}, "amount": 1},
                    {"internalId": 4, "isInput": true, "flow": {"@id": "in-x", "name": "Crude", "flowType": "PRODUCT_FLOW"}, "amount": 10},
                    {"internalId": 5, "isInput": false, "flow": {"@id": "co2", "name": "CO2", "flowType": "ELEMENTARY_FLOW"}, "amount": 2}
                ],
                "allocationFactors": [
                    {"allocationType": "PHYSICAL_ALLOCATION", "product": {"@id": "prod-a"}, "value": 0.333_333_333_3},
                    {"allocationType": "PHYSICAL_ALLOCATION", "product": {"@id": "prod-b"}, "value": 0.333_333_333_3},
                    {"allocationType": "PHYSICAL_ALLOCATION", "product": {"@id": "prod-c"}, "value": 0.333_333_333_4},
                    {"allocationType": "ECONOMIC_ALLOCATION", "product": {"@id": "prod-a"}, "value": 0.9},
                    {"allocationType": "ECONOMIC_ALLOCATION", "product": {"@id": "prod-b"}, "value": 0.1},
                    {"allocationType": "CAUSAL_ALLOCATION", "exchange": {"internalId": 4}, "product": {"@id": "prod-b"}, "value": 1.0}
                ]
            })
            .as_object()
            .unwrap(),
        );
        // Co-products themselves receive no allocations.
        assert!(physical["exchanges"][0].get("allocations").is_none());
        assert!(physical["exchanges"][1].get("allocations").is_none());
        assert!(physical["exchanges"][2].get("allocations").is_none());
        // Both input and elementary output receive conserved 100.000% physical allocation (ignoring CAUSAL/ECONOMIC).
        let expected = json!([
            {"internalReferenceToCoProduct": "1", "allocatedFraction": "33.333"},
            {"internalReferenceToCoProduct": "2", "allocatedFraction": "33.333"},
            {"internalReferenceToCoProduct": "3", "allocatedFraction": "33.334"}
        ]);
        assert_eq!(physical["exchanges"][3]["allocations"], expected);
        assert_eq!(physical["exchanges"][4]["allocations"], expected);

        let economic = process_raw(
            json!({
                "@type": "Process",
                "@id": "cccccccc-cccc-4ccc-8ccc-cccccccccccc",
                "name": "Sawmill",
                "defaultAllocationMethod": "ECONOMIC_ALLOCATION",
                "exchanges": [
                    {"internalId": 1, "isInput": false, "flow": {"@id": "prod-a", "name": "Lumber", "flowType": "PRODUCT_FLOW"}, "amount": 1, "isQuantitativeReference": true},
                    {"internalId": 2, "isInput": false, "flow": {"@id": "prod-b", "name": "Bark", "flowType": "PRODUCT_FLOW"}, "amount": 1},
                    {"internalId": 3, "isInput": true, "flow": {"@id": "in-x", "name": "Log", "flowType": "PRODUCT_FLOW"}, "amount": 5}
                ],
                "allocationFactors": [
                    {"allocationType": "PHYSICAL_ALLOCATION", "product": {"@id": "prod-a"}, "value": 0.5},
                    {"allocationType": "PHYSICAL_ALLOCATION", "product": {"@id": "prod-b"}, "value": 0.5},
                    {"allocationType": "ECONOMIC_ALLOCATION", "product": {"@id": "prod-a"}, "value": 0.85},
                    {"allocationType": "ECONOMIC_ALLOCATION", "product": {"@id": "prod-b"}, "value": 0.15}
                ]
            })
            .as_object()
            .unwrap(),
        );
        assert_eq!(
            economic["exchanges"][2]["allocations"],
            json!([
                {"internalReferenceToCoProduct": "1", "allocatedFraction": "85"},
                {"internalReferenceToCoProduct": "2", "allocatedFraction": "15"}
            ])
        );

        let none = process_raw(
            json!({
                "@type": "Process",
                "@id": "dddddddd-dddd-4ddd-8ddd-dddddddddddd",
                "name": "NoAlloc",
                "defaultAllocationMethod": "NO_ALLOCATION",
                "exchanges": [
                    {"internalId": 1, "isInput": false, "flow": {"@id": "prod-a", "name": "A", "flowType": "PRODUCT_FLOW"}, "amount": 1},
                    {"internalId": 2, "isInput": true, "flow": {"@id": "in-x", "name": "X", "flowType": "PRODUCT_FLOW"}, "amount": 5}
                ],
                "allocationFactors": [
                    {"allocationType": "CAUSAL_ALLOCATION", "exchange": {"internalId": 2}, "product": {"@id": "prod-a"}, "value": 1.0}
                ]
            })
            .as_object()
            .unwrap(),
        );
        assert!(none["exchanges"][1].get("allocations").is_none());
    }

    #[test]
    fn dirty_cas_email_url_and_non_ilcd_locations_produce_valid_tidas() {
        let directory = tempdir().unwrap();
        std::fs::write(
            directory.path().join("loc.json"),
            br#"{"@type":"Location","@id":"aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa","name":"California ISO","code":"CAISO"}"#,
        )
        .unwrap();
        std::fs::write(
            directory.path().join("actor.json"),
            br#"{"@type":"Actor","@id":"bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb","name":"NREL","email":"NULL"}"#,
        )
        .unwrap();
        std::fs::write(
            directory.path().join("source.json"),
            br#"{"@type":"Source","@id":"cccccccc-cccc-4ccc-8ccc-cccccccccccc","name":"Paper","url":"10.2527/jas2013-6506"}"#,
        )
        .unwrap();
        std::fs::write(
            directory.path().join("flow.json"),
            br#"{"@type":"Flow","@id":"11111111-1111-4111-8111-111111111111","name":"Electricity; at grid","flowType":"PRODUCT_FLOW","category":"Technosphere flows/Electricity","cas":"NaN","refUnit":"MJ"}"#,
        )
        .unwrap();
        std::fs::write(
            directory.path().join("proc.json"),
            br#"{"@type":"Process","@id":"22222222-2222-4222-8222-222222222222","name":"Grid mix","location":{"@type":"Location","@id":"aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa","code":"CAISO"},"exchanges":[{"internalId":1,"flow":{"@id":"11111111-1111-4111-8111-111111111111","name":"Electricity","flowType":"PRODUCT_FLOW"},"amount":1,"isInput":false,"isQuantitativeReference":true}]}"#,
        )
        .unwrap();

        let cancellation = CancellationToken::default();
        let memory_budget = MemoryBudget::new(16 * 1024 * 1024);
        let mut store = CanonicalStore::create(Some(directory.path())).unwrap();
        let mut issues = IssueSpool::new(Vec::new(), 64 * 1024);
        OpenLcaJsonLdAdapter
            .read(
                &AdapterContext {
                    source: directory.path(),
                    cancellation: &cancellation,
                    memory_budget: &memory_budget,
                    max_entry_bytes: 1024 * 1024,
                },
                &mut store,
                &mut issues,
            )
            .unwrap();
        issues.finish().unwrap();

        let output = directory.path().join("tidas");
        write_tidas_package(&TidasWriteRequest {
            store: &store,
            output_dir: &output,
            cancellation: &cancellation,
            memory_budget: &memory_budget,
        })
        .unwrap();
        let validation = validate_tidas_package(&ValidationRequest {
            input_dir: output.clone(),
            issue_spool: None,
            cancellation,
            memory_budget,
            queue_capacity: 2,
            progress: None,
        })
        .unwrap();
        assert!(validation.summary.ok, "{:?}", validation.summary);
        let proc_doc: Value = serde_json::from_slice(
            &std::fs::read(output.join("processes/22222222-2222-4222-8222-222222222222.json"))
                .unwrap(),
        )
        .unwrap();
        let geo = &proc_doc["processDataSet"]["processInformation"]["geography"]["locationOfOperationSupplyOrProduction"];
        assert_eq!(geo["@location"], "GLO");
        assert!(
            geo["descriptionOfRestrictions"]["#text"]
                .as_str()
                .unwrap()
                .contains("CAISO")
        );
    }

    #[test]
    fn process_source_trace_omits_exchanges_while_preserving_trace_metadata() {
        let directory = tempdir().unwrap();
        std::fs::write(
            directory.path().join("flow.json"),
            br#"{"@type":"Flow","@id":"11111111-1111-4111-8111-111111111111","name":"Steel","flowType":"PRODUCT_FLOW","refUnit":"kg","treatmentStandardsRoutes":"production route","mixAndLocationTypes":"GLO"}"#,
        )
        .unwrap();
        std::fs::write(
            directory.path().join("process.json"),
            br#"{
                "@type":"Process",
                "@id":"22222222-2222-4222-8222-222222222222",
                "name":"Steel process",
                "processType":"UNIT_PROCESS",
                "version":"01.00.000",
                "location":{"@type":"Location","@id":"aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa","code":"US"},
                "processDocumentation":{"validFrom":"2023-01-01","timeDescription":"2023 data"},
                "exchanges":[
                    {"internalId":1,"flow":{"@id":"11111111-1111-4111-8111-111111111111","name":"Steel"},"amount":1.5,"isInput":false,"isQuantitativeReference":true,"description":"primary output"}
                ]
            }"#,
        )
        .unwrap();

        let cancellation = CancellationToken::default();
        let memory_budget = MemoryBudget::new(16 * 1024 * 1024);
        let mut store = CanonicalStore::create(Some(directory.path())).unwrap();
        let mut issues = IssueSpool::new(Vec::new(), 64 * 1024);
        OpenLcaJsonLdAdapter
            .read(
                &AdapterContext {
                    source: directory.path(),
                    cancellation: &cancellation,
                    memory_budget: &memory_budget,
                    max_entry_bytes: 1024 * 1024,
                },
                &mut store,
                &mut issues,
            )
            .unwrap();
        issues.finish().unwrap();

        let process = store
            .get("processes", "22222222-2222-4222-8222-222222222222")
            .unwrap()
            .unwrap();
        let trace_process = process.raw["sourceTrace"]["process"].as_object().unwrap();
        assert!(!trace_process.contains_key("exchanges"));
        assert_eq!(trace_process["@type"], "Process");
        assert_eq!(trace_process["@id"], "22222222-2222-4222-8222-222222222222");
        assert_eq!(trace_process["name"], "Steel process");
        assert_eq!(trace_process["version"], "01.00.000");
        assert_eq!(
            trace_process["processDocumentation"]["timeDescription"],
            "2023 data"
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
            input_dir: output.clone(),
            issue_spool: None,
            cancellation,
            memory_budget,
            queue_capacity: 2,
            progress: None,
        })
        .unwrap();
        assert!(validation.summary.ok, "{:?}", validation.summary);

        let emitted: Value = serde_json::from_slice(
            &std::fs::read(output.join("processes/22222222-2222-4222-8222-222222222222.json"))
                .unwrap(),
        )
        .unwrap();
        let emitted_trace = emitted
            .pointer("/processDataSet/processInformation/dataSetInformation/common:other/tidasimport:sourceTrace/payload/process")
            .and_then(Value::as_object)
            .unwrap();
        assert!(!emitted_trace.contains_key("exchanges"));
        assert_eq!(emitted_trace["name"], "Steel process");
        assert_eq!(emitted_trace["processType"], "UNIT_PROCESS");

        // Exchange-level traceability remains preserved on the emitted exchange.
        let exchange_trace = emitted
            .pointer("/processDataSet/exchanges/exchange/0/common:other/tidasimport:sourceTrace/payload/sourceTrace/exchange")
            .and_then(Value::as_object)
            .unwrap();
        assert_eq!(exchange_trace["description"], "primary output");
    }

    fn seed_post_processing_store(root: &std::path::Path) -> CanonicalStore {
        let mut store = CanonicalStore::create(Some(root)).unwrap();
        store
            .add(&CanonicalEntity {
                entity_type: "locations".to_owned(),
                internal_id: "loc-us".to_owned(),
                external_id: Some("loc-us".to_owned()),
                name: Some("United States".to_owned()),
                category_path: Vec::new(),
                raw: Map::from_iter([("code".to_owned(), json!("US"))]),
            })
            .unwrap();
        store
            .add(&CanonicalEntity {
                entity_type: "dqsystems".to_owned(),
                internal_id: "dq-1".to_owned(),
                external_id: Some("dq-1".to_owned()),
                name: Some("DQ".to_owned()),
                category_path: Vec::new(),
                raw: Map::from_iter([(
                    "indicators".to_owned(),
                    json!([{"position": 1, "name": "Completeness"}]),
                )]),
            })
            .unwrap();
        store
            .add(&CanonicalEntity {
                entity_type: "flows".to_owned(),
                internal_id: PROVIDER_FLOW_ID.to_owned(),
                external_id: Some(PROVIDER_FLOW_ID.to_owned()),
                name: Some("Steel".to_owned()),
                category_path: Vec::new(),
                raw: Map::from_iter([
                    ("flowType".to_owned(), json!("PRODUCT_FLOW")),
                    ("locationRefId".to_owned(), json!("loc-us")),
                ]),
            })
            .unwrap();
        for process_id in [PROVIDER_PROCESS_ID, CONSUMER_PROCESS_ID] {
            store
                .add(&CanonicalEntity {
                    entity_type: "processes".to_owned(),
                    internal_id: process_id.to_owned(),
                    external_id: Some(process_id.to_owned()),
                    name: Some(process_id.to_owned()),
                    category_path: Vec::new(),
                    raw: Map::from_iter([
                        ("locationRefId".to_owned(), json!("loc-us")),
                        ("dqEntry".to_owned(), json!("(1)")),
                        ("dqSystem".to_owned(), json!({"@id": "dq-1"})),
                    ]),
                })
                .unwrap();
            store.begin_process_exchanges(process_id).unwrap();
            store
                .add_process_exchange(
                    process_id,
                    &Map::from_iter([
                        ("internalId".to_owned(), json!(1)),
                        ("flowRefId".to_owned(), json!(PROVIDER_FLOW_ID)),
                        (
                            "isInput".to_owned(),
                            json!(process_id == CONSUMER_PROCESS_ID),
                        ),
                        ("providerRefId".to_owned(), json!(PROVIDER_PROCESS_ID)),
                        ("amount".to_owned(), json!("1")),
                    ]),
                )
                .unwrap();
        }
        store
    }

    #[test]
    fn post_processing_stages_abort_cleanly_on_cancellation() {
        let directory = tempdir().unwrap();
        let mut store = seed_post_processing_store(directory.path());

        let cancelled = CancellationToken::default();
        cancelled.cancel();
        let memory_budget = MemoryBudget::new(4 * 1024 * 1024);
        let context = AdapterContext {
            source: directory.path(),
            cancellation: &cancelled,
            memory_budget: &memory_budget,
            max_entry_bytes: 1024 * 1024,
        };
        let mut issues = IssueSpool::new(Vec::new(), 64 * 1024);

        assert!(matches!(
            resolve_process_locations(&context, &mut store),
            Err(AdapterError::Runtime(
                tidas_runtime::RuntimeError::Cancelled
            ))
        ));
        assert!(matches!(
            resolve_flow_name_locations(&context, &mut store),
            Err(AdapterError::Runtime(
                tidas_runtime::RuntimeError::Cancelled
            ))
        ));
        assert!(matches!(
            resolve_process_data_quality(&context, &mut store),
            Err(AdapterError::Runtime(
                tidas_runtime::RuntimeError::Cancelled
            ))
        ));
        assert!(matches!(
            super::super::openlca_normalize::normalize_exchanges(&context, &store, &mut issues),
            Err(AdapterError::Runtime(
                tidas_runtime::RuntimeError::Cancelled
            ))
        ));
        assert!(matches!(
            provider_graph_lifecycle_model(&context, &store, &mut issues),
            Err(AdapterError::Runtime(
                tidas_runtime::RuntimeError::Cancelled
            ))
        ));

        // Verify store was not mutated by cancelled post-processing stages.
        let provider = store
            .get("processes", PROVIDER_PROCESS_ID)
            .unwrap()
            .unwrap();
        assert!(!provider.raw.contains_key("location"));
        assert!(!provider.raw.contains_key("dataQualityIndicators"));
        assert_eq!(store.counts().get("dqsystems"), Some(&1));
    }

    #[test]
    fn avoided_exchanges_are_excluded_from_allocation_coproducts() {
        let raw = process_raw(
            json!({
                "@type": "Process",
                "@id": "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb",
                "name": "allocation avoided fixture",
                "defaultAllocationMethod": "PHYSICAL_ALLOCATION",
                "exchanges": [
                    {"internalId": 1, "isInput": false, "flow": {"@id": "prod-a", "name": "A", "flowType": "PRODUCT_FLOW"}, "amount": 1},
                    {"internalId": 2, "isInput": false, "flow": {"@id": "prod-b", "name": "B", "flowType": "PRODUCT_FLOW"}, "amount": 1},
                    {"internalId": 3, "isInput": false, "isAvoidedProduct": true, "flow": {"@id": "avoided-p", "name": "Avoided electricity", "flowType": "PRODUCT_FLOW"}, "amount": 5},
                    {"internalId": 4, "isInput": true, "isAvoidedProduct": true, "flow": {"@id": "avoided-w", "name": "Avoided waste", "flowType": "WASTE_FLOW"}, "amount": 2}
                ],
                "allocationFactors": [
                    {"allocationType": "PHYSICAL_ALLOCATION", "product": {"@id": "prod-a"}, "value": 0.6},
                    {"allocationType": "PHYSICAL_ALLOCATION", "product": {"@id": "prod-b"}, "value": 0.4},
                    {"allocationType": "PHYSICAL_ALLOCATION", "product": {"@id": "avoided-p"}, "value": 0.5}
                ]
            })
            .as_object()
            .unwrap(),
        );
        // Co-products have no allocations; both avoided exchanges receive the 60/40 co-product allocation.
        assert!(raw["exchanges"][0].get("allocations").is_none());
        assert!(raw["exchanges"][1].get("allocations").is_none());
        let expected = json!([
            {"internalReferenceToCoProduct": "1", "allocatedFraction": "60"},
            {"internalReferenceToCoProduct": "2", "allocatedFraction": "40"}
        ]);
        assert_eq!(raw["exchanges"][2]["allocations"], expected);
        assert_eq!(raw["exchanges"][3]["allocations"], expected);
    }

    #[test]
    fn extract_category_path_supports_v2_strings_and_v1_category_objects() {
        assert_eq!(
            extract_category_path(Some(&json!(
                "Elementary flows/emission/water/fresh water body/river"
            ))),
            vec![
                "Elementary flows",
                "emission",
                "water",
                "fresh water body",
                "river"
            ]
        );
        assert_eq!(
            extract_category_path(Some(&json!({
                "@type": "Category",
                "categoryPath": ["Elementary flows", "Emission to water"],
                "name": "river"
            }))),
            vec!["Elementary flows", "Emission to water", "river"]
        );
        assert_eq!(
            extract_category_path(Some(&json!({
                "@type": "Category",
                "categoryPath": ["Elementary flows", "Emission to water", "river"],
                "name": "river"
            }))),
            vec!["Elementary flows", "Emission to water", "river"]
        );
    }

    #[test]
    fn bom_uppercase_and_non_uuid_ids_resolve_cleanly_and_locations_are_removed() {
        let directory = tempdir().unwrap();
        let loc_id = "LOC-US-RAW";
        let flow_id = "MY-NON-UUID-FLOW";
        let upper_proc_id = "22222222-2222-4222-8222-222222222222".to_ascii_uppercase();
        std::fs::write(
            directory.path().join("location.json"),
            format!(
                "\u{feff}{}",
                json!({"@type":"Location","@id":loc_id,"name":"United States","code":"US"})
            )
            .as_bytes(),
        )
        .unwrap();
        std::fs::write(
            directory.path().join("flow.json"),
            format!(
                "\u{feff}{}",
                json!({
                    "@type":"Flow",
                    "@id":flow_id,
                    "name":"Steel",
                    "flowType":"PRODUCT_FLOW",
                    "refUnit":"kg",
                    "treatmentStandardsRoutes":"production route",
                    "location":{"@id":loc_id}
                })
            )
            .as_bytes(),
        )
        .unwrap();
        std::fs::write(
            directory.path().join("process.json"),
            format!(
                "\u{feff}{}",
                json!({
                    "@type":"Process",
                    "@id":upper_proc_id,
                    "name":"Steel process",
                    "location":{"@id":loc_id},
                    "exchanges":[{"internalId":1,"flow":{"@id":flow_id,"name":"Steel"},"amount":1.0,"isInput":false}]
                })
            )
            .as_bytes(),
        )
        .unwrap();

        let cancellation = CancellationToken::default();
        let memory_budget = MemoryBudget::new(8 * 1024 * 1024);
        let mut store = CanonicalStore::create(Some(directory.path())).unwrap();
        let mut issues = IssueSpool::new(Vec::new(), 64 * 1024);
        OpenLcaJsonLdAdapter
            .read(
                &AdapterContext {
                    source: directory.path(),
                    cancellation: &cancellation,
                    memory_budget: &memory_budget,
                    max_entry_bytes: 1024 * 1024,
                },
                &mut store,
                &mut issues,
            )
            .unwrap();
        issues.finish().unwrap();
        assert!(!store.counts().contains_key("locations"));
        let canonical_flow_id = canonical_entity_id("flows", flow_id);
        assert!(Uuid::parse_str(&canonical_flow_id).is_ok());
        let flow = store.get("flows", &canonical_flow_id).unwrap().unwrap();
        assert_eq!(flow.external_id.as_deref(), Some(flow_id));
        assert_eq!(flow.raw["flowName"]["mixAndLocationTypes"], "US");
        let process = store
            .get("processes", "22222222-2222-4222-8222-222222222222")
            .unwrap()
            .unwrap();
        assert_eq!(process.raw["location"], "US");
        let exchange = store
            .iter_process_exchanges(&process.internal_id)
            .unwrap()
            .next()
            .unwrap()
            .unwrap();
        assert_eq!(exchange["flowRefId"], canonical_flow_id);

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

    #[test]
    fn provider_graph_skips_with_warning_when_memory_budget_is_too_tight() {
        let directory = tempdir().unwrap();
        let store = seed_post_processing_store(directory.path());
        let cancellation = CancellationToken::default();
        let tiny_budget = MemoryBudget::new(64);
        let context = AdapterContext {
            source: directory.path(),
            cancellation: &cancellation,
            memory_budget: &tiny_budget,
            max_entry_bytes: 1024 * 1024,
        };
        let mut issues = IssueSpool::new(Vec::new(), 64 * 1024);
        let model = provider_graph_lifecycle_model(&context, &store, &mut issues).unwrap();
        assert!(model.is_none());
        let (bytes, summary) = issues.finish().unwrap();
        assert_eq!(summary.warning_count, 1);
        assert!(
            String::from_utf8(bytes)
                .unwrap()
                .contains("openlca_provider_graph_skipped")
        );
        assert_eq!(tiny_budget.used(), 0);
    }
}

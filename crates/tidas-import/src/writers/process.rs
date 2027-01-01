use std::collections::HashSet;
use std::sync::OnceLock;

use serde_json::{Map, Value, json};
use thiserror::Error;

use crate::model::CanonicalEntity;
use crate::normalization::{
    FlowDatasetType, avoided_canonical_is_input, negate_decimal_text, negate_exchange_bounds,
};

use super::common::{
    CONTACT_NAME, administrative_for_entity, compliance_declarations, contact_id, dataset_ref,
    dataset_ref_version, format_source_id, import_trace, localized, localized_from_source,
    name_parts,
};
use super::unit_flow::exchange_metadata;

pub fn process_base(
    entity: &CanonicalEntity,
    quantitative_reference: &Value,
) -> Result<Value, ProcessWriteError> {
    let name = entity.name.as_deref().unwrap_or("Process");
    let description = entity
        .raw
        .get("description")
        .and_then(Value::as_str)
        .unwrap_or("Converted from external LCA package");
    let format_id = format_source_id();
    let contact_id = contact_id();
    let raw_location = entity
        .raw
        .get("location")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or("GLO");
    let (location, unmapped_location) = normalize_ilcd_location(raw_location);
    let reference_year = entity
        .raw
        .get("referenceYear")
        .and_then(Value::as_u64)
        .unwrap_or(9999);
    json_process(
        entity,
        &ProcessParts {
            name,
            description,
            quantitative_reference,
            format_id: &format_id,
            contact_id: &contact_id,
            location,
            raw_location,
            unmapped_location,
            reference_year,
        },
    )
}

fn valid_ilcd_locations() -> &'static HashSet<String> {
    static LOCATIONS: OnceLock<HashSet<String>> = OnceLock::new();
    LOCATIONS.get_or_init(|| {
        let asset =
            tidas_assets::bundled_asset("assets/tidas/schemas/tidas_locations_category.json")
                .expect("locations category schema is a locked executable asset");
        let value: Value =
            serde_json::from_slice(asset.bytes).expect("locked locations schema is valid JSON");
        let mut codes = HashSet::new();
        collect_location_codes(&value, &mut codes);
        assert!(
            !codes.is_empty(),
            "locked locations category schema must expose valid ILCD codes"
        );
        codes
    })
}

fn collect_location_codes(value: &Value, codes: &mut HashSet<String>) {
    match value {
        Value::Object(map) => {
            if let Some(code) = map.get("const").and_then(Value::as_str) {
                codes.insert(code.to_owned());
            }
            if let Some(items) = map.get("enum").and_then(Value::as_array) {
                for item in items.iter().filter_map(Value::as_str) {
                    codes.insert(item.to_owned());
                }
            }
            for child in map.values() {
                collect_location_codes(child, codes);
            }
        }
        Value::Array(items) => {
            for item in items {
                collect_location_codes(item, codes);
            }
        }
        _ => {}
    }
}

fn normalize_ilcd_location(raw: &str) -> (&str, Option<&str>) {
    let valid = valid_ilcd_locations();
    if valid.contains(raw) {
        return (raw, None);
    }
    if let Some((prefix, _)) = raw.split_once('-')
        && valid.contains(prefix)
    {
        return (prefix, Some(raw));
    }
    ("GLO", Some(raw))
}

struct ProcessParts<'a> {
    name: &'a str,
    description: &'a str,
    quantitative_reference: &'a Value,
    format_id: &'a str,
    contact_id: &'a str,
    location: &'a str,
    raw_location: &'a str,
    unmapped_location: Option<&'a str>,
    reference_year: u64,
}

fn json_process(
    entity: &CanonicalEntity,
    parts: &ProcessParts<'_>,
) -> Result<Value, ProcessWriteError> {
    let mut process_name = name_parts(parts.name, parts.raw_location);
    if let Some(base_name) = entity.raw.get("ilcdBaseName") {
        process_name["baseName"] = localized_from_source(base_name);
    }
    let general_comment = entity
        .raw
        .get("ilcdGeneralComment")
        .map_or_else(|| localized(parts.description), localized_from_source);
    let mut document = json!({
        "processDataSet": {
            "@xmlns": "http://lca.jrc.it/ILCD/Process",
            "@xmlns:common": "http://lca.jrc.it/ILCD/Common",
            "@xmlns:xsi": "http://www.w3.org/2001/XMLSchema-instance",
            "@version": "1.1",
            "@locations": "../ILCDLocations.xml",
            "@xsi:schemaLocation": "http://lca.jrc.it/ILCD/Process ../../schemas/ILCD_ProcessDataSet.xsd",
            "processInformation": {
                "dataSetInformation": {
                    "common:UUID": entity.internal_id,
                    "name": process_name,
                    "classificationInformation": {
                        "common:classification": {
                            "@name": "ISIC rev.4",
                            "common:class": [
                                {"@level": "0", "@classId": "T", "#text": "Other service activities"},
                                {"@level": "1", "@classId": "94", "#text": "Activities of membership organizations"},
                                {"@level": "2", "@classId": "949", "#text": "Activities of other membership organizations"},
                                {"@level": "3", "@classId": "9499", "#text": "Activities of other membership organizations n.e.c."}
                            ]
                        }
                    },
                    "common:generalComment": general_comment
                },
                "quantitativeReference": parts.quantitative_reference,
                "time": {"common:referenceYear": parts.reference_year},
                "geography": {
                    "locationOfOperationSupplyOrProduction": {
                        "@location": parts.location
                    }
                }
            },
            "modellingAndValidation": {
                "LCIMethodAndAllocation": lci_method(entity),
                "dataSourcesTreatmentAndRepresentativeness": data_sources(
                    entity,
                    parts.format_id
                ),
                "validation": {"review": review(entity)},
                "complianceDeclarations": compliance_declarations(true)
            },
            "administrativeInformation": {
                "common:commissionerAndGoal": {
                    "common:referenceToCommissioner": dataset_ref(
                        "contact data set",
                        parts.contact_id,
                        CONTACT_NAME,
                        "contacts"
                    ),
                    "common:intendedApplications": localized(
                        "Converted from external LCA package"
                    )
                },
                "dataEntryBy": administrative_for_entity("processes", entity, true)
                    .get("dataEntryBy")
                    .cloned()
                    .ok_or(ProcessWriteError::AdministrativeShape)?,
                "publicationAndOwnership": administrative_for_entity("processes", entity, true)
                .get("publicationAndOwnership")
                .cloned()
                .ok_or(ProcessWriteError::AdministrativeShape)?
            }
        }
    });
    apply_rich_process_information(entity, parts.unmapped_location, &mut document);
    Ok(document)
}

fn apply_rich_process_information(
    entity: &CanonicalEntity,
    unmapped_location: Option<&str>,
    document: &mut Value,
) {
    if let Some(trace) = entity.raw.get("sourceTrace") {
        insert_at(
            document,
            "/processDataSet/processInformation/dataSetInformation",
            "common:other",
            import_trace(trace),
        );
    }
    if let Some(year) = value_year(entity.raw.get("dataSetValidUntil")) {
        insert_at(
            document,
            "/processDataSet/processInformation/time",
            "common:dataSetValidUntil",
            json!(year),
        );
    }
    if let Some(description) = clean_text(entity.raw.get("timeDescription")) {
        insert_at(
            document,
            "/processDataSet/processInformation/time",
            "common:timeRepresentativenessDescription",
            localized(description),
        );
    }
    let loc_desc = match (
        clean_text(entity.raw.get("locationDescription")),
        unmapped_location,
    ) {
        (Some(desc), Some(orig)) if !desc.contains(orig) => {
            Some(format!("Source location: {orig}. {desc}"))
        }
        (Some(desc), _) => Some(desc.to_owned()),
        (None, Some(orig)) => Some(format!("Source location: {orig}")),
        (None, None) => None,
    };
    if let Some(description) = loc_desc {
        insert_at(
            document,
            "/processDataSet/processInformation/geography/locationOfOperationSupplyOrProduction",
            "descriptionOfRestrictions",
            localized(&description),
        );
    }
    if let Some(source_technology) = entity.raw.get("ilcdTechnology").and_then(Value::as_object) {
        let mut technology = Map::new();
        for field in [
            "technologyDescriptionAndIncludedProcesses",
            "technologicalApplicability",
        ] {
            if let Some(value) = source_technology.get(field) {
                technology.insert(field.to_owned(), localized_from_source(value));
            }
        }
        if !technology.is_empty() {
            technology
                .entry("technologyDescriptionAndIncludedProcesses".to_owned())
                .or_insert_with(|| {
                    localized(
                        "Source ILCD specifies applicability without a technology description.",
                    )
                });
            insert_at(
                document,
                "/processDataSet/processInformation",
                "technology",
                Value::Object(technology),
            );
        }
    } else if let Some(description) = clean_text(entity.raw.get("technologyDescription")) {
        insert_at(
            document,
            "/processDataSet/processInformation",
            "technology",
            json!({
                "technologyDescriptionAndIncludedProcesses": localized(description)
            }),
        );
    }
}

fn insert_at(document: &mut Value, pointer: &str, field: &str, value: Value) {
    document
        .pointer_mut(pointer)
        .and_then(Value::as_object_mut)
        .expect("native process writer pointer targets an object")
        .insert(field.to_owned(), value);
}

fn lci_method(entity: &CanonicalEntity) -> Value {
    let process_type = if entity.raw.contains_key("ilcdNonFlowReference") {
        entity.raw.get("ilcdProcessType").and_then(Value::as_str)
    } else {
        Some(
            match entity
                .raw
                .get("sourceProcessType")
                .and_then(Value::as_str)
                .unwrap_or_default()
            {
                "LCI_RESULT" => "LCI result",
                "UNIT_PROCESS_BLACK_BOX" => "Unit process, black box",
                "PARTLY_TERMINATED_SYSTEM" => "Partly terminated system",
                "AVOIDED_PRODUCT_SYSTEM" => "Avoided product system",
                _ => "Unit process, single operation",
            },
        )
    };
    let mut section = Map::new();
    if let Some(process_type) = process_type {
        section.insert(
            "typeOfDataSet".to_owned(),
            Value::String(process_type.to_owned()),
        );
    }
    if let Some(value) = clean_text(entity.raw.get("deviationsFromLCIMethodPrinciple")) {
        section.insert(
            "deviationsFromLCIMethodPrinciple".to_owned(),
            localized(value),
        );
    }
    if let Some(method) = entity
        .raw
        .get("sourceDefaultAllocationMethod")
        .and_then(Value::as_str)
        .and_then(allocation_method)
    {
        section.insert(
            "LCIMethodApproaches".to_owned(),
            Value::String(method.to_owned()),
        );
    }
    if let Some(value) = clean_text(entity.raw.get("modellingConstants")) {
        section.insert("modellingConstants".to_owned(), localized(value));
    }
    Value::Object(section)
}

fn allocation_method(value: &str) -> Option<&'static str> {
    match value {
        "ECONOMIC_ALLOCATION" => Some("Allocation - market value"),
        "PHYSICAL_ALLOCATION" | "CAUSAL_ALLOCATION" => Some("Allocation - physical causality"),
        "NO_ALLOCATION" => Some("Not applicable"),
        _ => None,
    }
}

fn data_sources(entity: &CanonicalEntity, format_id: &str) -> Value {
    let raw = &entity.raw;
    let mut section = Map::new();
    section.insert(
        "dataCutOffAndCompletenessPrinciples".to_owned(),
        localized(
            clean_text(raw.get("dataCutOffAndCompletenessPrinciples"))
                .unwrap_or("Converted from external LCA package"),
        ),
    );
    for (field, target) in [
        (
            "dataSelectionAndCombinationPrinciples",
            "dataSelectionAndCombinationPrinciples",
        ),
        (
            "dataTreatmentAndExtrapolationsPrinciples",
            "dataTreatmentAndExtrapolationsPrinciples",
        ),
    ] {
        if let Some(value) = clean_text(raw.get(field)) {
            section.insert(target.to_owned(), localized(value));
        }
    }
    section.insert(
        "referenceToDataSource".to_owned(),
        raw.get("ilcdCanonicalSourceReferences")
            .cloned()
            .unwrap_or_else(|| {
                dataset_ref(
                    "source data set",
                    format_id,
                    "External LCA source metadata",
                    "sources",
                )
            }),
    );
    if let Some(original) = raw.get("ilcdReferenceToDataSource") {
        section.insert(
            "common:other".to_owned(),
            import_trace(&json!({"originalIlcdReferences": original})),
        );
    }
    section.insert(
        "annualSupplyOrProductionVolume".to_owned(),
        annual_volume(entity).map_or_else(|| Value::Array(Vec::new()), localized),
    );
    for field in [
        "samplingProcedure",
        "dataCollectionPeriod",
        "uncertaintyAdjustments",
        "useAdviceForDataSet",
    ] {
        if let Some(value) = clean_text(raw.get(field)) {
            let localized_value = if field == "dataCollectionPeriod" {
                localized_max_chars(value, 500)
            } else {
                localized(value)
            };
            section.insert(field.to_owned(), localized_value);
        }
    }
    if let Some(advice) = raw.get("ilcdUseAdviceForDataSet") {
        section.insert(
            "useAdviceForDataSet".to_owned(),
            localized_from_source(advice),
        );
    }
    Value::Object(section)
}

/// A reference unit and the dataset year do not establish a production period.
/// Keep qualified text intact. The source trace retains unsupported observations.
pub(crate) fn annual_volume(entity: &CanonicalEntity) -> Option<&str> {
    let raw = clean_text(entity.raw.get("productionVolume"))?;
    if raw.chars().count() > 500 || raw.contains(['\n', '\r']) {
        return None;
    }
    let end = leading_number_len(raw)?;
    let suffix = &raw[end..];
    if !suffix.starts_with(char::is_whitespace) {
        return None;
    }
    let lower = suffix.trim().to_ascii_lowercase();
    // Require a unit before the annual denominator, with a boundary after the marker.
    // Retain any further context for review rather than extracting a scalar for weights.
    let mantissa = raw[..end].split(['e', 'E']).next()?;
    let zero = !mantissa.bytes().any(|b| matches!(b, b'1'..=b'9'));
    if zero && lower.ends_with("; source production volume unavailable") {
        return None;
    }
    let mut rest = lower.as_str();
    loop {
        let boundary = rest.find(|c: char| c == '/' || c.is_whitespace())?;
        let word = &rest[..boundary];
        if !word.starts_with(char::is_alphabetic)
            || !word
                .chars()
                .all(|c| c.is_alphanumeric() || matches!(c, '.' | '_' | '-' | '^' | '·'))
            || matches!(word, "missing-data-sentinel" | "not" | "or" | "and" | "per")
        {
            return None;
        }
        rest = rest[boundary..].trim_start();
        if let Some(period) = rest.strip_prefix('/') {
            return matches_period(period.trim_start(), &["year", "yr", "a"]).then_some(raw);
        }
        if let Some(period) = rest.strip_prefix("per")
            && period.starts_with(char::is_whitespace)
        {
            return matches_period(period.trim_start(), &["year", "annum"]).then_some(raw);
        }
    }
}

fn matches_period(rest: &str, markers: &[&str]) -> bool {
    markers.iter().any(|marker| {
        rest.strip_prefix(marker).is_some_and(|tail| {
            tail.is_empty()
                || tail.starts_with(char::is_whitespace)
                || tail.starts_with(['(', ',', ';'])
                || tail == "."
        })
    })
}

fn leading_number_len(s: &str) -> Option<usize> {
    let bytes = s.as_bytes();
    let mut i = 0;
    if i < bytes.len() && matches!(bytes[i], b'+' | b'-') {
        i += 1;
    }
    let int_start = i;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        i += 1;
    }
    let has_int = i > int_start;
    let mut has_frac = false;
    if i < bytes.len() && bytes[i] == b'.' {
        i += 1;
        let frac_start = i;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
        }
        has_frac = i > frac_start;
    }
    if !has_int && !has_frac {
        return None;
    }
    if i < bytes.len() && matches!(bytes[i], b'e' | b'E') {
        let exp_pos = i;
        i += 1;
        if i < bytes.len() && matches!(bytes[i], b'+' | b'-') {
            i += 1;
        }
        let exp_start = i;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
        }
        if i == exp_start {
            i = exp_pos;
        }
    }
    Some(i)
}

fn clean_text(value: Option<&Value>) -> Option<&str> {
    value
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| {
            !value.is_empty()
                && !matches!(
                    value.to_ascii_lowercase().as_str(),
                    "<null>" | "null" | "none"
                )
        })
}

fn value_year(value: Option<&Value>) -> Option<u64> {
    match value? {
        Value::Number(value) => value.as_u64(),
        Value::String(value) => value
            .split(|character: char| !character.is_ascii_digit())
            .find(|token| token.len() == 4)
            .and_then(|token| token.parse().ok()),
        _ => None,
    }
}

fn review(entity: &CanonicalEntity) -> Value {
    let Some(indicators) = entity
        .raw
        .get("dataQualityIndicators")
        .and_then(Value::as_array)
        .filter(|indicators| !indicators.is_empty())
    else {
        return json!({"@type": "Not reviewed"});
    };
    let indicator = if indicators.len() == 1 {
        indicators[0].clone()
    } else {
        Value::Array(indicators.clone())
    };
    json!({
        "@type": "Not reviewed",
        "common:dataQualityIndicators": {
            "common:dataQualityIndicator": indicator
        }
    })
}

pub fn exchange_item(
    exchange: &Map<String, Value>,
    internal_id: &str,
    store_flow_type: Option<FlowDatasetType>,
    store_flow_version: Option<&str>,
) -> Result<Value, ProcessWriteError> {
    let flow_id = exchange
        .get("flowRefId")
        .and_then(Value::as_str)
        .ok_or_else(|| ProcessWriteError::MissingFlowReference(internal_id.to_owned()))?;
    let flow_name = exchange
        .get("flowName")
        .and_then(Value::as_str)
        .unwrap_or("Flow");
    let raw_amount = amount_text(exchange.get("amount")).unwrap_or_else(|| "0".to_owned());
    let is_avoided = exchange
        .get("isAvoidedProduct")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let avoided_applied = exchange
        .get("avoidedProductApplied")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let flow_type = store_flow_type.unwrap_or_else(|| {
        FlowDatasetType::from_source(
            exchange
                .get("flow")
                .and_then(Value::as_object)
                .and_then(|flow| flow.get("flowType"))
                .and_then(Value::as_str),
        )
    });
    let apply_avoided_here =
        is_avoided && !avoided_applied && flow_type != FlowDatasetType::Elementary;
    let source_is_input = exchange
        .get("isInput")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let amount = if apply_avoided_here {
        negate_decimal_text(&raw_amount).unwrap_or_else(|| raw_amount.clone())
    } else {
        raw_amount.clone()
    };
    let is_input = if apply_avoided_here {
        avoided_canonical_is_input(flow_type)
    } else {
        source_is_input
    };
    let direction = if is_input { "Input" } else { "Output" };
    let explicit_flow_version =
        super::common::normalize_version(exchange.get("flowRefVersion").and_then(Value::as_str));
    let flow_version = explicit_flow_version.as_deref().or(store_flow_version);
    let mut reference =
        dataset_ref_version("flow data set", flow_id, flow_name, "flows", flow_version);
    if let Some(description) = exchange.get("ilcdFlowShortDescription") {
        reference["common:shortDescription"] = localized_from_source(description);
    }
    let mut item = Map::from_iter([
        (
            "@dataSetInternalID".to_owned(),
            Value::String(internal_id.to_owned()),
        ),
        ("referenceToFlowDataSet".to_owned(), reference),
        (
            "exchangeDirection".to_owned(),
            Value::String(direction.to_owned()),
        ),
        ("meanAmount".to_owned(), Value::String(amount.clone())),
        ("resultingAmount".to_owned(), Value::String(amount)),
    ]);
    apply_exchange_details(exchange, apply_avoided_here, &mut item);
    item.insert(
        "generalComment".to_owned(),
        exchange.get("ilcdGeneralComment").map_or_else(
            || localized_max_chars(&exchange_comment(exchange, internal_id), 500),
            localized_from_source,
        ),
    );
    let metadata = if apply_avoided_here {
        let mut enriched = exchange.clone();
        if !enriched.contains_key("sourceAmount") {
            enriched.insert("sourceAmount".to_owned(), Value::String(raw_amount));
        }
        enriched.insert("sourceIsInput".to_owned(), Value::Bool(source_is_input));
        enriched.insert("avoidedProductApplied".to_owned(), Value::Bool(true));
        enriched.insert(
            "avoidedProductNormalization".to_owned(),
            json!({
                "sourceDirection": if source_is_input { "Input" } else { "Output" },
                "canonicalDirection": direction,
                "flowType": flow_type.as_tidas(),
                "amountNegated": true,
            }),
        );
        exchange_metadata(&enriched)
    } else {
        exchange_metadata(exchange)
    };
    item.insert("common:other".to_owned(), metadata);
    Ok(Value::Object(item))
}

fn amount_text(value: Option<&Value>) -> Option<String> {
    match value? {
        Value::String(text) => Some(text.clone()),
        Value::Number(number) => Some(number.to_string()),
        _ => None,
    }
}

fn apply_exchange_details(
    exchange: &Map<String, Value>,
    negate_bounds: bool,
    item: &mut Map<String, Value>,
) {
    if let Some(location) = exchange.get("location").cloned() {
        item.insert("location".to_owned(), location);
    }
    for field in [
        "minimumAmount",
        "maximumAmount",
        "uncertaintyDistributionType",
    ] {
        if let Some(value) = exchange.get(field).cloned() {
            item.insert(field.to_owned(), value);
        }
    }
    if negate_bounds {
        negate_exchange_bounds(item);
    }
    if let Some(value) = exchange
        .get("relativeStandardDeviation95In")
        .and_then(percentage)
    {
        item.insert(
            "relativeStandardDeviation95In".to_owned(),
            Value::String(value),
        );
    }
    if let Some(allocations) = exchange.get("allocations").and_then(Value::as_array) {
        let allocations = allocations
            .iter()
            .filter_map(Value::as_object)
            .filter_map(|allocation| {
                Some(json!({
                    "@internalReferenceToCoProduct": allocation
                        .get("internalReferenceToCoProduct")?
                        .clone(),
                    "@allocatedFraction": allocation.get("allocatedFraction")?.clone(),
                }))
            })
            .collect::<Vec<_>>();
        if !allocations.is_empty() {
            item.insert("allocations".to_owned(), json!({"allocation": allocations}));
        }
    }
    let amount_missing = exchange
        .get("amountMissing")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let data_derivation = if amount_missing {
        "Unknown derivation"
    } else {
        exchange
            .get("dataDerivationTypeStatus")
            .and_then(Value::as_str)
            .filter(|value| matches!(*value, "Measured" | "Calculated" | "Estimated"))
            .unwrap_or("Unknown derivation")
    };
    item.insert(
        "dataDerivationTypeStatus".to_owned(),
        Value::String(data_derivation.to_owned()),
    );
}

fn exchange_comment(exchange: &Map<String, Value>, internal_id: &str) -> String {
    let mut comments =
        if let Some(value) = exchange.get("sourceExchangeNumber").and_then(Value::as_str) {
            vec![format!("Source EcoSpold1 exchange number: {value}.")]
        } else if let Some(value) = exchange.get("sourceExchangeId").and_then(Value::as_str) {
            vec![format!("Source EcoSpold2 exchange id: {value}.")]
        } else {
            vec![format!("Source exchange internal id: {internal_id}.")]
        };
    if exchange
        .get("amountMissing")
        .and_then(Value::as_bool)
        .unwrap_or(false)
    {
        comments.push(
            "Source exchange amount was missing or unparseable; serialized as 0 with amountMissing=true."
                .to_owned(),
        );
    }
    if let Some(comment) = exchange
        .get("generalComment")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|comment| !comment.is_empty())
    {
        comments.push(comment.to_owned());
    }
    comments.join(" ")
}

fn percentage(value: &Value) -> Option<String> {
    use std::str::FromStr as _;

    use bigdecimal::{BigDecimal, RoundingMode};

    let raw = match value {
        Value::String(value) => value.trim().to_owned(),
        Value::Number(value) => value.to_string(),
        _ => return None,
    };
    let parsed = BigDecimal::from_str(&raw).ok()?;
    let zero = BigDecimal::from(0);
    let hundred = BigDecimal::from(100);
    if parsed < zero || parsed > hundred {
        return None;
    }
    let rounded = parsed.with_scale_round(3, RoundingMode::HalfEven);
    if rounded < zero || rounded > hundred {
        return None;
    }
    let text = rounded.to_plain_string();
    let trimmed = if text.contains('.') {
        text.trim_end_matches('0').trim_end_matches('.')
    } else {
        text.as_str()
    };
    Some(if trimmed.is_empty() || trimmed == "-0" {
        "0".to_owned()
    } else {
        trimmed.to_owned()
    })
}

pub fn functional_unit(exchange: &Map<String, Value>) -> String {
    let amount_missing = exchange
        .get("amountMissing")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let amount = if amount_missing {
        "unknown"
    } else {
        exchange
            .get("amount")
            .and_then(Value::as_str)
            .unwrap_or("unknown")
    };
    let unit = exchange
        .get("unitName")
        .and_then(Value::as_str)
        .unwrap_or("unit");
    let flow = exchange
        .get("flowName")
        .and_then(Value::as_str)
        .unwrap_or("flow");
    truncate_chars(&format!("{amount} {unit} {flow}"), 500)
}

fn localized_max_chars(text: &str, max_chars: usize) -> Value {
    localized(truncate_chars(text, max_chars))
}

fn truncate_chars(text: &str, max_chars: usize) -> String {
    if text.chars().count() <= max_chars {
        text.to_owned()
    } else {
        text.chars().take(max_chars).collect()
    }
}

#[derive(Debug, Error)]
pub enum ProcessWriteError {
    #[error("exchange {0} has no flow reference")]
    MissingFlowReference(String),
    #[error("internal administrative dataset shape is invalid")]
    AdministrativeShape,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn annual_volume_distinguishes_missing_evidence_from_reported_zero() {
        let mut process = CanonicalEntity {
            entity_type: "processes".into(),
            internal_id: "test".into(),
            external_id: None,
            name: Some("Test".into()),
            category_path: Vec::new(),
            raw: Map::new(),
        };
        let field = |p: &CanonicalEntity| {
            data_sources(p, "fixture")["annualSupplyOrProductionVolume"].clone()
        };
        assert_eq!(field(&process), json!([]));
        process.raw.insert("referenceUnitName".into(), json!("kg"));
        for raw in [
            json!(null),
            json!(0),
            json!("not known"),
            json!(""),
            json!("0"),
            json!("123"),
            json!("123 kg"),
            json!("238 TWh"),
            json!("2023 total 33.3 million tons"),
            json!("1.2e-8"),
            json!("1,5 kg/year"),
            json!("1 /year"),
            json!("0 kg/year; source production volume unavailable"),
            json!("9999 missing-data-sentinel/year"),
            json!("0.0 kg/year; source production volume unavailable"),
            json!("+0 kg/year; source production volume unavailable"),
            json!("-0.00E+15 kg/year; source production volume unavailable"),
            json!("1 kg and 2 t per year"),
            json!("1 kg not per year"),
            json!("1 kg/yearly"),
            json!("1 kg/year plus ".to_string() + &"x".repeat(500)),
        ] {
            process.raw.insert("productionVolume".into(), raw.clone());
            assert_eq!(field(&process), json!([]), "{raw}");
        }
        for text in [
            "0 kg/year",
            "123 kg per year",
            "1.234567890123456789e-18 kg/yr",
            "9999 kg/year",
            "1.5 Mio.vkm/a",
            "1 t per annum",
            "0 t per year (2023)",
            "1 kg/year; source production volume unavailable in neighbouring regions",
            "1 megatons of crude oil per year in 2023",
            "0 billion Nm3 natural gas per year in 2023",
            "3 Mio tkm/a",
            "2 GWh / YEAR",
            "1e-30 kg/yr",
        ] {
            process.raw.insert("productionVolume".into(), json!(text));
            assert_eq!(field(&process), localized(text), "{text}");
        }
    }

    #[test]
    fn exchange_item_applies_avoided_product_and_waste_semantics_without_double_negation() {
        let avoided_product = Map::from_iter([
            (
                "flowRefId".to_owned(),
                Value::String("11111111-1111-4111-8111-111111111111".to_owned()),
            ),
            (
                "flowName".to_owned(),
                Value::String("Electricity".to_owned()),
            ),
            ("flow".to_owned(), json!({"flowType": "PRODUCT_FLOW"})),
            ("isInput".to_owned(), Value::Bool(true)),
            ("isAvoidedProduct".to_owned(), Value::Bool(true)),
            ("amount".to_owned(), Value::String("1881.5".to_owned())),
            ("minimumAmount".to_owned(), Value::String("1500".to_owned())),
            ("maximumAmount".to_owned(), Value::String("2100".to_owned())),
        ]);
        let item = exchange_item(&avoided_product, "1", None, None).unwrap();
        assert_eq!(item["exchangeDirection"], "Input");
        assert_eq!(item["meanAmount"], "-1881.5");
        assert_eq!(item["resultingAmount"], "-1881.5");
        assert_eq!(item["minimumAmount"], "-2100");
        assert_eq!(item["maximumAmount"], "-1500");

        let avoided_ui_output = Map::from_iter([
            (
                "flowRefId".to_owned(),
                Value::String("11111111-1111-4111-8111-111111111111".to_owned()),
            ),
            (
                "flowName".to_owned(),
                Value::String("Electricity".to_owned()),
            ),
            ("flow".to_owned(), json!({"flowType": "PRODUCT_FLOW"})),
            ("isInput".to_owned(), Value::Bool(false)),
            ("isAvoidedProduct".to_owned(), Value::Bool(true)),
            ("amount".to_owned(), Value::String("10".to_owned())),
        ]);
        let ui_item = exchange_item(&avoided_ui_output, "2", None, None).unwrap();
        assert_eq!(ui_item["exchangeDirection"], "Input");
        assert_eq!(ui_item["meanAmount"], "-10");

        let avoided_waste = Map::from_iter([
            (
                "flowRefId".to_owned(),
                Value::String("22222222-2222-4222-8222-222222222222".to_owned()),
            ),
            ("flowName".to_owned(), Value::String("MSW".to_owned())),
            ("flow".to_owned(), json!({"flowType": "WASTE_FLOW"})),
            ("isInput".to_owned(), Value::Bool(false)),
            ("isAvoidedProduct".to_owned(), Value::Bool(true)),
            ("amount".to_owned(), Value::String("4.25".to_owned())),
        ]);
        let waste_item = exchange_item(&avoided_waste, "3", None, None).unwrap();
        assert_eq!(waste_item["exchangeDirection"], "Output");
        assert_eq!(waste_item["meanAmount"], "-4.25");

        let zero_avoided = Map::from_iter([
            (
                "flowRefId".to_owned(),
                Value::String("11111111-1111-4111-8111-111111111111".to_owned()),
            ),
            (
                "flowName".to_owned(),
                Value::String("Electricity".to_owned()),
            ),
            ("flow".to_owned(), json!({"flowType": "PRODUCT_FLOW"})),
            ("isInput".to_owned(), Value::Bool(true)),
            ("isAvoidedProduct".to_owned(), Value::Bool(true)),
            ("amount".to_owned(), Value::String("0.0".to_owned())),
        ]);
        let zero_item = exchange_item(&zero_avoided, "4", None, None).unwrap();
        assert_eq!(zero_item["meanAmount"], "0");

        let already_applied = Map::from_iter([
            (
                "flowRefId".to_owned(),
                Value::String("11111111-1111-4111-8111-111111111111".to_owned()),
            ),
            (
                "flowName".to_owned(),
                Value::String("Electricity".to_owned()),
            ),
            ("flow".to_owned(), json!({"flowType": "PRODUCT_FLOW"})),
            ("isInput".to_owned(), Value::Bool(true)),
            ("isAvoidedProduct".to_owned(), Value::Bool(true)),
            ("avoidedProductApplied".to_owned(), Value::Bool(true)),
            ("amount".to_owned(), Value::String("-1881.5".to_owned())),
        ]);
        let applied_item = exchange_item(&already_applied, "5", None, None).unwrap();
        assert_eq!(applied_item["exchangeDirection"], "Input");
        assert_eq!(applied_item["meanAmount"], "-1881.5");
    }

    #[test]
    fn exchange_item_uses_store_flow_type_and_numeric_amount_for_avoided_waste() {
        let avoided_waste_no_inline = Map::from_iter([
            (
                "flowRefId".to_owned(),
                Value::String("22222222-2222-4222-8222-222222222222".to_owned()),
            ),
            ("flowName".to_owned(), Value::String("MSW".to_owned())),
            ("isInput".to_owned(), Value::Bool(false)),
            ("isAvoidedProduct".to_owned(), Value::Bool(true)),
            ("amount".to_owned(), json!(7.5)),
        ]);
        let item = exchange_item(
            &avoided_waste_no_inline,
            "3b",
            Some(FlowDatasetType::Waste),
            None,
        )
        .unwrap();
        assert_eq!(item["exchangeDirection"], "Output");
        assert_eq!(item["meanAmount"], "-7.5");
        assert_eq!(item["resultingAmount"], "-7.5");
        let meta = &item["common:other"]["tidasimport:sourceTrace"]["payload"]["exchangeMetadata"];
        assert_eq!(meta["avoidedProductApplied"], true);
        assert_eq!(meta["sourceAmount"], "7.5");
        assert_eq!(meta["sourceIsInput"], false);
    }

    #[test]
    fn percentage_rounds_four_decimals_and_parses_scientific_notation() {
        assert_eq!(percentage(&json!("0.1234")), Some("0.123".to_owned()));
        assert_eq!(percentage(&json!("0.1236")), Some("0.124".to_owned()));
        assert_eq!(percentage(&json!("1e-2")), Some("0.01".to_owned()));
        assert_eq!(percentage(&json!(100)), Some("100".to_owned()));
        assert_eq!(percentage(&json!("0.0001")), Some("0".to_owned()));
        assert_eq!(percentage(&json!("100.1")), None);
        assert_eq!(percentage(&json!("-0.5")), None);
        assert_eq!(percentage(&json!("NaN")), None);
    }
}

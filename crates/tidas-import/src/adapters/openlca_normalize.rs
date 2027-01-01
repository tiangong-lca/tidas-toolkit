use std::collections::BTreeMap;
use std::str::FromStr;

use bigdecimal::{BigDecimal, RoundingMode};
use serde_json::{Map, Value, json};
use tidas_runtime::MemoryReservation;

use super::{AdapterContext, AdapterError};
use crate::normalization::{
    FlowDatasetType, avoided_canonical_is_input, elementary_root_category,
    elementary_root_for_path, negate_decimal_text, negate_exchange_bounds,
};
use crate::report::{ImportIssue, IssueSeverity, IssueSink};
use crate::store::CanonicalStore;

const DIVISION_PRECISION_DIGITS: u64 = 34;

#[derive(Clone)]
struct UnitRecord {
    factor: BigDecimal,
    group_id: String,
    name: Option<String>,
}

#[derive(Clone)]
struct GroupReference {
    unit_id: Option<String>,
    unit_name: String,
}

#[derive(Clone)]
struct FlowRecord {
    factors: BTreeMap<String, BigDecimal>,
    reference_property_id: String,
    reference_property_name: Option<String>,
}

struct FlowDirectionInfo {
    flow_type: FlowDatasetType,
    elementary_root: Option<String>,
}

#[derive(Default)]
struct Indexes {
    units: BTreeMap<String, UnitRecord>,
    group_references: BTreeMap<String, GroupReference>,
    property_groups: BTreeMap<String, String>,
    group_properties: BTreeMap<String, Vec<String>>,
    flows: BTreeMap<String, FlowRecord>,
    flow_directions: BTreeMap<String, FlowDirectionInfo>,
}

#[derive(Default)]
struct Stats {
    scanned: u64,
    normalized_same_property: u64,
    normalized_cross_property: u64,
    already_reference: u64,
    no_unit_info: u64,
    unresolved: BTreeMap<String, u64>,
    unresolved_samples: Vec<Value>,
}

#[derive(Default)]
struct DirectionAvoidedStats {
    avoided_normalized: u64,
    avoided_unresolved: u64,
    avoided_samples: Vec<Value>,
    elementary_direction_normalized: u64,
    elementary_direction_unresolved: u64,
    elementary_samples: Vec<Value>,
}

pub(super) fn normalize_exchanges(
    context: &AdapterContext<'_>,
    store: &CanonicalStore,
    issues: &mut dyn IssueSink,
) -> Result<(), AdapterError> {
    let (indexes, _reservation) = build_indexes(context, store)?;
    let mut amount_stats = Stats::default();
    let mut direction_stats = DirectionAvoidedStats::default();
    for process_id in store.iter_type_ids("processes")? {
        context.cancellation.check()?;
        let process_id = process_id?;
        store.rewrite_process_exchanges_if_modified::<AdapterError>(&process_id, |exchange| {
            context.cancellation.check()?;
            amount_stats.scanned = amount_stats.scanned.saturating_add(1);
            let amount_changed = match normalize_exchange(exchange, &indexes) {
                Outcome::NoUnitInfo => {
                    amount_stats.no_unit_info = amount_stats.no_unit_info.saturating_add(1);
                    false
                }
                Outcome::AlreadyReference => {
                    amount_stats.already_reference =
                        amount_stats.already_reference.saturating_add(1);
                    false
                }
                Outcome::Normalized {
                    cross_property: true,
                } => {
                    amount_stats.normalized_cross_property =
                        amount_stats.normalized_cross_property.saturating_add(1);
                    true
                }
                Outcome::Normalized {
                    cross_property: false,
                } => {
                    amount_stats.normalized_same_property =
                        amount_stats.normalized_same_property.saturating_add(1);
                    true
                }
                Outcome::Unresolved(reason) => {
                    *amount_stats.unresolved.entry(reason.to_owned()).or_default() += 1;
                    if amount_stats.unresolved_samples.len() < 20 {
                        amount_stats.unresolved_samples.push(json!({
                            "process_id": process_id,
                            "internalId": exchange.get("internalId").cloned().unwrap_or(Value::Null),
                            "unitId": exchange.get("unitId").cloned().unwrap_or(Value::Null),
                            "unitName": exchange.get("unitName").cloned().unwrap_or(Value::Null),
                            "reason": reason,
                        }));
                    }
                    false
                }
            };
            let direction_changed = normalize_exchange_direction_and_avoided(
                &process_id,
                exchange,
                &indexes.flow_directions,
                &mut direction_stats,
            );
            Ok(amount_changed || direction_changed)
        })?;
    }
    emit_issues(&amount_stats, issues)?;
    emit_direction_and_avoided_issues(&direction_stats, issues)?;
    Ok(())
}

fn normalize_exchange_direction_and_avoided(
    process_id: &str,
    exchange: &mut Map<String, Value>,
    flow_info: &BTreeMap<String, FlowDirectionInfo>,
    stats: &mut DirectionAvoidedStats,
) -> bool {
    let flow_record = string(exchange.get("flowRefId")).and_then(|id| flow_info.get(id));
    let flow_type = flow_record.map_or_else(
        || {
            FlowDatasetType::from_source(
                exchange
                    .get("flow")
                    .and_then(Value::as_object)
                    .and_then(|flow| flow.get("flowType"))
                    .and_then(Value::as_str),
            )
        },
        |info| info.flow_type,
    );
    let is_avoided = exchange
        .get("isAvoidedProduct")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    if is_avoided && flow_type != FlowDatasetType::Elementary {
        return apply_avoided_normalization(process_id, exchange, flow_type, stats);
    }
    if flow_type == FlowDatasetType::Elementary {
        let root_id = flow_record
            .and_then(|info| info.elementary_root.clone())
            .or_else(|| inline_elementary_root(exchange));
        if let Some(root_id) = root_id {
            return apply_elementary_direction_normalization(process_id, exchange, &root_id, stats);
        }
    }
    false
}

fn inline_elementary_root(exchange: &Map<String, Value>) -> Option<String> {
    let flow = exchange.get("flow")?.as_object()?;
    let segments = super::openlca_jsonld::extract_category_path(flow.get("category"));
    if segments.is_empty() {
        return None;
    }
    let name = flow.get("name").and_then(Value::as_str);
    elementary_root_for_path(&segments, name)
}

fn apply_avoided_normalization(
    process_id: &str,
    exchange: &mut Map<String, Value>,
    flow_type: FlowDatasetType,
    stats: &mut DirectionAvoidedStats,
) -> bool {
    if exchange
        .get("avoidedProductApplied")
        .and_then(Value::as_bool)
        .unwrap_or(false)
    {
        return false;
    }
    let Some(raw_amount) = amount_string(exchange.get("amount")) else {
        stats.avoided_unresolved = stats.avoided_unresolved.saturating_add(1);
        return false;
    };
    let Some(negated) = negate_decimal_text(&raw_amount) else {
        stats.avoided_unresolved = stats.avoided_unresolved.saturating_add(1);
        return false;
    };
    let source_is_input = exchange
        .get("isInput")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let canonical_is_input = avoided_canonical_is_input(flow_type);
    if !exchange.contains_key("sourceAmount") {
        exchange.insert("sourceAmount".to_owned(), Value::String(raw_amount));
    }
    exchange.insert("sourceIsInput".to_owned(), Value::Bool(source_is_input));
    exchange.insert("isInput".to_owned(), Value::Bool(canonical_is_input));
    exchange.insert("amount".to_owned(), Value::String(negated));
    negate_exchange_bounds(exchange);
    exchange.insert("avoidedProductApplied".to_owned(), Value::Bool(true));
    exchange.insert(
        "avoidedProductNormalization".to_owned(),
        json!({
            "sourceDirection": direction_label(source_is_input),
            "canonicalDirection": direction_label(canonical_is_input),
            "flowType": flow_type.as_tidas(),
            "amountNegated": true,
        }),
    );
    stats.avoided_normalized = stats.avoided_normalized.saturating_add(1);
    if stats.avoided_samples.len() < 20 {
        stats.avoided_samples.push(json!({
            "process_id": process_id,
            "internalId": exchange.get("internalId").cloned().unwrap_or(Value::Null),
            "flowRefId": exchange.get("flowRefId").cloned().unwrap_or(Value::Null),
            "canonicalDirection": direction_label(canonical_is_input),
        }));
    }
    true
}

fn apply_elementary_direction_normalization(
    process_id: &str,
    exchange: &mut Map<String, Value>,
    root_id: &str,
    stats: &mut DirectionAvoidedStats,
) -> bool {
    let canonical_is_input = match root_id {
        "1" => false,
        "2" => true,
        _ => return false,
    };
    let source_is_input = exchange
        .get("isInput")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    if source_is_input == canonical_is_input {
        return false;
    }
    let Some(raw_amount) = amount_string(exchange.get("amount")) else {
        stats.elementary_direction_unresolved =
            stats.elementary_direction_unresolved.saturating_add(1);
        return false;
    };
    let Some(negated) = negate_decimal_text(&raw_amount) else {
        stats.elementary_direction_unresolved =
            stats.elementary_direction_unresolved.saturating_add(1);
        return false;
    };
    if !exchange.contains_key("sourceAmount") {
        exchange.insert("sourceAmount".to_owned(), Value::String(raw_amount));
    }
    exchange.insert("sourceIsInput".to_owned(), Value::Bool(source_is_input));
    exchange.insert("isInput".to_owned(), Value::Bool(canonical_is_input));
    exchange.insert("amount".to_owned(), Value::String(negated));
    negate_exchange_bounds(exchange);
    exchange.insert(
        "elementaryDirectionNormalization".to_owned(),
        json!({
            "sourceDirection": direction_label(source_is_input),
            "canonicalDirection": direction_label(canonical_is_input),
            "elementaryRootCategoryId": root_id,
            "amountNegated": true,
        }),
    );
    stats.elementary_direction_normalized = stats.elementary_direction_normalized.saturating_add(1);
    if stats.elementary_samples.len() < 20 {
        stats.elementary_samples.push(json!({
            "process_id": process_id,
            "internalId": exchange.get("internalId").cloned().unwrap_or(Value::Null),
            "flowRefId": exchange.get("flowRefId").cloned().unwrap_or(Value::Null),
            "sourceDirection": direction_label(source_is_input),
            "canonicalDirection": direction_label(canonical_is_input),
        }));
    }
    true
}

fn emit_direction_and_avoided_issues(
    stats: &DirectionAvoidedStats,
    issues: &mut dyn IssueSink,
) -> Result<(), AdapterError> {
    if stats.avoided_normalized > 0 || stats.avoided_unresolved > 0 {
        issues.push(&ImportIssue {
            severity: IssueSeverity::Warning,
            code: "openlca_avoided_exchanges_normalized".to_owned(),
            message: "Normalized openLCA avoided product/waste exchanges onto canonical signed avoided-burden semantics.".to_owned(),
            source_object: None,
            context: BTreeMap::from([
                ("normalized".to_owned(), json!(stats.avoided_normalized)),
                ("unresolved".to_owned(), json!(stats.avoided_unresolved)),
                ("samples".to_owned(), Value::Array(stats.avoided_samples.clone())),
            ]),
        })?;
    }
    if stats.elementary_direction_normalized > 0 || stats.elementary_direction_unresolved > 0 {
        issues.push(&ImportIssue {
            severity: IssueSeverity::Warning,
            code: "openlca_elementary_direction_normalized".to_owned(),
            message: "Normalized direction-flipped openLCA elementary exchanges onto canonical ILCD/EF direction with negated amounts.".to_owned(),
            source_object: None,
            context: BTreeMap::from([
                ("normalized".to_owned(), json!(stats.elementary_direction_normalized)),
                ("unresolved".to_owned(), json!(stats.elementary_direction_unresolved)),
                ("samples".to_owned(), Value::Array(stats.elementary_samples.clone())),
            ]),
        })?;
    }
    Ok(())
}

const fn direction_label(is_input: bool) -> &'static str {
    if is_input { "Input" } else { "Output" }
}

fn amount_string(value: Option<&Value>) -> Option<String> {
    match value? {
        Value::String(text) => Some(text.clone()),
        Value::Number(number) => Some(number.to_string()),
        _ => None,
    }
}

fn emit_issues(stats: &Stats, issues: &mut dyn IssueSink) -> Result<(), AdapterError> {
    let normalized = stats
        .normalized_same_property
        .saturating_add(stats.normalized_cross_property);
    let unresolved_total = stats.unresolved.values().copied().sum::<u64>();
    if stats.scanned == 0 || (normalized == 0 && unresolved_total == 0) {
        return Ok(());
    }
    let context = BTreeMap::from([
        ("scanned".to_owned(), json!(stats.scanned)),
        (
            "normalized_same_property".to_owned(),
            json!(stats.normalized_same_property),
        ),
        (
            "normalized_cross_property".to_owned(),
            json!(stats.normalized_cross_property),
        ),
        (
            "already_reference".to_owned(),
            json!(stats.already_reference),
        ),
        ("no_unit_info".to_owned(), json!(stats.no_unit_info)),
        ("unresolved".to_owned(), json!(stats.unresolved)),
        (
            "unresolved_samples".to_owned(),
            Value::Array(stats.unresolved_samples.clone()),
        ),
    ]);
    issues.push(&ImportIssue {
        severity: IssueSeverity::Warning,
        code: "exchange_amounts_normalized_to_reference_units".to_owned(),
        message: "Normalized exchange amounts to each flow's reference flow-property unit."
            .to_owned(),
        source_object: None,
        context,
    })?;
    if unresolved_total > 0 {
        issues.push(&ImportIssue {
            severity: IssueSeverity::Warning,
            code: "exchange_unit_normalization_unresolved".to_owned(),
            message: "Some exchange amounts could not be normalized and were left unchanged."
                .to_owned(),
            source_object: None,
            context: BTreeMap::from([
                ("scanned".to_owned(), json!(stats.scanned)),
                ("unresolved_total".to_owned(), json!(unresolved_total)),
                ("unresolved".to_owned(), json!(stats.unresolved)),
                (
                    "unresolved_samples".to_owned(),
                    Value::Array(stats.unresolved_samples.clone()),
                ),
            ]),
        })?;
    }
    Ok(())
}

enum Outcome {
    NoUnitInfo,
    AlreadyReference,
    Normalized { cross_property: bool },
    Unresolved(&'static str),
}

fn normalize_exchange(exchange: &mut Map<String, Value>, indexes: &Indexes) -> Outcome {
    let Some(unit_id) = string(exchange.get("unitId")) else {
        return Outcome::NoUnitInfo;
    };
    let Some(unit) = indexes.units.get(unit_id) else {
        return Outcome::Unresolved("unknown_unit");
    };
    let Some((property_id, property_group)) = exchange_property(exchange, unit, indexes) else {
        return Outcome::Unresolved("unknown_flow_property");
    };
    if property_group != unit.group_id {
        return Outcome::Unresolved("unit_not_in_property_group");
    }
    let Some(flow_id) = string(exchange.get("flowRefId")) else {
        return Outcome::Unresolved("missing_flow_factors");
    };
    let Some(flow) = indexes.flows.get(flow_id) else {
        return Outcome::Unresolved("missing_flow_factors");
    };
    let Some(property_factor) = flow.factors.get(property_id) else {
        return Outcome::Unresolved("missing_flow_factors");
    };
    let Some(reference_factor) = flow.factors.get(&flow.reference_property_id) else {
        return Outcome::Unresolved("missing_flow_factors");
    };
    if property_factor == &BigDecimal::from(0) || reference_factor == &BigDecimal::from(0) {
        return Outcome::Unresolved("zero_factor");
    }
    let cross_property = property_id != flow.reference_property_id;
    let target_group_id = if cross_property {
        let Some(group) = indexes.property_groups.get(&flow.reference_property_id) else {
            return Outcome::Unresolved("unknown_flow_property");
        };
        group
    } else {
        &unit.group_id
    };
    let Some(target) = indexes.group_references.get(target_group_id) else {
        return Outcome::Unresolved("missing_reference_unit");
    };
    let factor =
        ((&unit.factor * reference_factor) / property_factor).with_prec(DIVISION_PRECISION_DIGITS);
    if factor == 1 {
        return Outcome::AlreadyReference;
    }
    let Some(amount) = decimal(exchange.get("amount")) else {
        return Outcome::Unresolved("non_numeric_amount");
    };

    preserve(exchange, "amount", "sourceAmount");
    preserve(exchange, "unitId", "sourceUnitId");
    preserve(exchange, "unitName", "sourceUnitName");
    preserve(exchange, "flowPropertyRefId", "sourceFlowPropertyRefId");
    preserve(exchange, "flowPropertyName", "sourceFlowPropertyName");
    exchange.insert(
        "amount".to_owned(),
        Value::String(decimal_text(
            &(amount * &factor).with_prec(DIVISION_PRECISION_DIGITS),
        )),
    );
    match &target.unit_id {
        Some(id) => {
            exchange.insert("unitId".to_owned(), Value::String(id.clone()));
        }
        None => {
            exchange.remove("unitId");
        }
    }
    exchange.insert(
        "unitName".to_owned(),
        Value::String(target.unit_name.clone()),
    );
    if cross_property {
        exchange.insert(
            "flowPropertyRefId".to_owned(),
            Value::String(flow.reference_property_id.clone()),
        );
        match &flow.reference_property_name {
            Some(name) => {
                exchange.insert("flowPropertyName".to_owned(), Value::String(name.clone()));
            }
            None => {
                exchange.remove("flowPropertyName");
            }
        }
    }
    rescale_exchange_bounds_and_uncertainty(exchange, &factor);
    exchange.insert(
        "amountNormalization".to_owned(),
        json!({
            "factor": decimal_text(&factor),
            "sourceUnit": exchange.get("sourceUnitName").cloned().or_else(|| unit.name.clone().map(Value::String)).unwrap_or(Value::Null),
            "targetUnit": target.unit_name,
            "crossProperty": cross_property,
            "amountFormulaNotRescaled": exchange.contains_key("amountFormula"),
        }),
    );
    Outcome::Normalized { cross_property }
}

fn rescale_exchange_bounds_and_uncertainty(exchange: &mut Map<String, Value>, factor: &BigDecimal) {
    for key in ["minimumAmount", "maximumAmount"] {
        if let Some(bound) = decimal(exchange.get(key)) {
            exchange.insert(
                key.to_owned(),
                Value::String(decimal_text(
                    &(bound * factor).with_prec(DIVISION_PRECISION_DIGITS),
                )),
            );
        }
    }
    if exchange
        .get("uncertaintyDistributionType")
        .and_then(Value::as_str)
        == Some("normal")
        && let Some(dispersion) = decimal(exchange.get("relativeStandardDeviation95In"))
    {
        preserve(
            exchange,
            "relativeStandardDeviation95In",
            "sourceRelativeStandardDeviation95In",
        );
        let scaled = (dispersion * factor.abs()).with_scale_round(3, RoundingMode::HalfEven);
        if (BigDecimal::from(0)..=BigDecimal::from(100)).contains(&scaled) {
            exchange.insert(
                "relativeStandardDeviation95In".to_owned(),
                Value::String(plain_decimal_text(&scaled)),
            );
        } else {
            exchange.remove("relativeStandardDeviation95In");
        }
    }
}

fn exchange_property<'a>(
    exchange: &'a Map<String, Value>,
    unit: &'a UnitRecord,
    indexes: &'a Indexes,
) -> Option<(&'a str, &'a str)> {
    if let Some(property_id) = string(exchange.get("flowPropertyRefId")) {
        let group = indexes.property_groups.get(property_id)?;
        return Some((property_id, group));
    }
    let candidates = indexes.group_properties.get(&unit.group_id)?;
    let flow = string(exchange.get("flowRefId")).and_then(|id| indexes.flows.get(id));
    let mut matching = candidates
        .iter()
        .filter(|candidate| flow.is_none_or(|flow| flow.factors.contains_key(*candidate)));
    let property = matching.next()?;
    matching
        .next()
        .is_none()
        .then_some((property.as_str(), unit.group_id.as_str()))
}

fn build_indexes(
    context: &AdapterContext<'_>,
    store: &CanonicalStore,
) -> Result<(Indexes, MemoryReservation), AdapterError> {
    let mut indexes = Indexes::default();
    let mut reservation = context.memory_budget.reserve(0)?;
    add_unit_indexes(context, store, &mut indexes, &mut reservation)?;
    add_property_indexes(context, store, &mut indexes, &mut reservation)?;
    add_flow_indexes(context, store, &mut indexes, &mut reservation)?;
    Ok((indexes, reservation))
}

fn add_unit_indexes(
    context: &AdapterContext<'_>,
    store: &CanonicalStore,
    indexes: &mut Indexes,
    reservation: &mut MemoryReservation,
) -> Result<(), AdapterError> {
    for group in store.iter_type("unitgroups")? {
        context.cancellation.check()?;
        let group = group?;
        let Some(units) = group.raw.get("units").and_then(Value::as_array) else {
            continue;
        };
        let reference = units
            .iter()
            .filter_map(Value::as_object)
            .find(|unit| {
                unit.get("referenceUnit")
                    .and_then(Value::as_bool)
                    .unwrap_or(false)
            })
            .or_else(|| {
                units
                    .iter()
                    .filter_map(Value::as_object)
                    .find(|unit| decimal(unit.get("conversionFactor")) == Some(BigDecimal::from(1)))
            });
        if let Some(reference) = reference
            && let Some(name) = object_name(reference)
        {
            reservation.reserve_additional(
                u64::try_from(
                    group
                        .internal_id
                        .len()
                        .saturating_add(name.len())
                        .saturating_add(96),
                )
                .unwrap_or(u64::MAX),
            )?;
            indexes.group_references.insert(
                group.internal_id.clone(),
                GroupReference {
                    unit_id: object_id(reference).map(ToOwned::to_owned),
                    unit_name: name.to_owned(),
                },
            );
        }
        for unit in units.iter().filter_map(Value::as_object) {
            let Some(id) = object_id(unit) else {
                continue;
            };
            let Some(factor) = decimal(unit.get("conversionFactor")) else {
                continue;
            };
            reservation.reserve_additional(
                u64::try_from(
                    id.len()
                        .saturating_add(group.internal_id.len())
                        .saturating_add(128),
                )
                .unwrap_or(u64::MAX),
            )?;
            indexes.units.insert(
                id.to_owned(),
                UnitRecord {
                    factor,
                    group_id: group.internal_id.clone(),
                    name: object_name(unit).map(ToOwned::to_owned),
                },
            );
        }
    }
    Ok(())
}

fn add_property_indexes(
    context: &AdapterContext<'_>,
    store: &CanonicalStore,
    indexes: &mut Indexes,
    reservation: &mut MemoryReservation,
) -> Result<(), AdapterError> {
    for property in store.iter_type("flowproperties")? {
        context.cancellation.check()?;
        let property = property?;
        let Some(group_id) = string(property.raw.get("unitGroupRefId")) else {
            continue;
        };
        reservation.reserve_additional(
            u64::try_from(
                property
                    .internal_id
                    .len()
                    .saturating_mul(2)
                    .saturating_add(group_id.len())
                    .saturating_add(96),
            )
            .unwrap_or(u64::MAX),
        )?;
        indexes
            .property_groups
            .insert(property.internal_id.clone(), group_id.to_owned());
        indexes
            .group_properties
            .entry(group_id.to_owned())
            .or_default()
            .push(property.internal_id);
    }
    Ok(())
}

fn add_flow_indexes(
    context: &AdapterContext<'_>,
    store: &CanonicalStore,
    indexes: &mut Indexes,
    reservation: &mut MemoryReservation,
) -> Result<(), AdapterError> {
    for flow in store.iter_type("flows")? {
        context.cancellation.check()?;
        let flow = flow?;
        let flow_type =
            FlowDatasetType::from_source(flow.raw.get("flowType").and_then(Value::as_str));
        let elementary_root = if flow_type == FlowDatasetType::Elementary {
            elementary_root_category(&flow)
        } else {
            None
        };
        reservation.reserve_additional(
            u64::try_from(flow.internal_id.len().saturating_add(64)).unwrap_or(u64::MAX),
        )?;
        indexes.flow_directions.insert(
            flow.internal_id.clone(),
            FlowDirectionInfo {
                flow_type,
                elementary_root,
            },
        );
        let Some(entries) = flow.raw.get("flowProperties").and_then(Value::as_array) else {
            continue;
        };
        let mut factors = BTreeMap::new();
        let mut first = None;
        let mut reference = None;
        for entry in entries.iter().filter_map(Value::as_object) {
            let Some(property) = entry.get("flowProperty").and_then(Value::as_object) else {
                continue;
            };
            let Some(id) = object_id(property) else {
                continue;
            };
            let Some(factor) = entry
                .get("conversionFactor")
                .map_or_else(|| Some(BigDecimal::from(1)), |value| decimal(Some(value)))
            else {
                continue;
            };
            let pair = (id.to_owned(), object_name(property).map(ToOwned::to_owned));
            first.get_or_insert_with(|| pair.clone());
            if entry
                .get("isRefFlowProperty")
                .and_then(Value::as_bool)
                .unwrap_or(false)
            {
                reference.get_or_insert_with(|| pair.clone());
            }
            factors.insert(id.to_owned(), factor);
        }
        let Some((reference_property_id, reference_property_name)) = reference.or(first) else {
            continue;
        };
        reservation.reserve_additional(
            u64::try_from(
                flow.internal_id
                    .len()
                    .saturating_add(reference_property_id.len())
                    .saturating_add(factors.len().saturating_mul(96))
                    .saturating_add(96),
            )
            .unwrap_or(u64::MAX),
        )?;
        indexes.flows.insert(
            flow.internal_id,
            FlowRecord {
                factors,
                reference_property_id,
                reference_property_name,
            },
        );
    }
    Ok(())
}

fn preserve(exchange: &mut Map<String, Value>, source: &str, target: &str) {
    if let Some(value) = exchange.get(source).cloned() {
        exchange.insert(target.to_owned(), value);
    }
}

fn decimal(value: Option<&Value>) -> Option<BigDecimal> {
    match value? {
        Value::String(value) => BigDecimal::from_str(value.trim()).ok(),
        Value::Number(value) => BigDecimal::from_str(&value.to_string()).ok(),
        _ => None,
    }
}

fn decimal_text(value: &BigDecimal) -> String {
    value.normalized().to_string()
}

fn plain_decimal_text(value: &BigDecimal) -> String {
    let text = value.to_plain_string();
    let trimmed = if text.contains('.') {
        text.trim_end_matches('0').trim_end_matches('.')
    } else {
        text.as_str()
    };
    if trimmed.is_empty() || trimmed == "-0" {
        "0".to_owned()
    } else {
        trimmed.to_owned()
    }
}

fn string(value: Option<&Value>) -> Option<&str> {
    value
        .and_then(Value::as_str)
        .filter(|value| !value.is_empty())
}

fn object_id(object: &Map<String, Value>) -> Option<&str> {
    string(object.get("@id"))
}

fn object_name(object: &Map<String, Value>) -> Option<&str> {
    string(object.get("name"))
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use tidas_runtime::{CancellationToken, MemoryBudget};
    use tidas_validation::{ValidationRequest, validate_tidas_package};

    use super::*;
    use crate::model::CanonicalEntity;
    use crate::report::IssueSpool;
    use crate::writers::{TidasWriteRequest, write_tidas_package};

    const MASS_GROUP: &str = "11111111-1111-4111-8111-111111111111";
    const ENERGY_GROUP: &str = "22222222-2222-4222-8222-222222222222";
    const KG: &str = "33333333-3333-4333-8333-333333333333";
    const GRAM: &str = "44444444-4444-4444-8444-444444444444";
    const MJ: &str = "55555555-5555-4555-8555-555555555555";
    const UNKNOWN: &str = "66666666-6666-4666-8666-666666666666";
    const MASS_PROPERTY: &str = "77777777-7777-4777-8777-777777777777";
    const ENERGY_PROPERTY: &str = "88888888-8888-4888-8888-888888888888";
    const STEEL: &str = "99999999-9999-4999-8999-999999999999";
    const FUEL: &str = "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa";
    const PROCESS: &str = "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb";

    #[test]
    fn frozen_python_unit_normalization_semantics_are_streamed() {
        let store = normalization_fixture();
        let cancellation = CancellationToken::default();
        let memory_budget = MemoryBudget::new(4 * 1024 * 1024);
        let context = AdapterContext {
            source: Path::new("fixture"),
            cancellation: &cancellation,
            memory_budget: &memory_budget,
            max_entry_bytes: 1024,
        };
        let mut issues = IssueSpool::new(Vec::new(), 64 * 1024);
        normalize_exchanges(&context, &store, &mut issues).unwrap();
        let (issue_bytes, summary) = issues.finish().unwrap();
        let values = store
            .iter_process_exchanges(PROCESS)
            .unwrap()
            .collect::<Result<Vec<_>, _>>()
            .unwrap();

        assert_normalized_values(&values);
        assert_eq!(memory_budget.used(), 0);
        assert_eq!(summary.warning_count, 2);
        let issue_text = String::from_utf8(issue_bytes).unwrap();
        assert!(issue_text.contains("exchange_amounts_normalized_to_reference_units"));
        assert!(issue_text.contains("exchange_unit_normalization_unresolved"));

        let output = tempfile::tempdir().unwrap();
        write_tidas_package(&TidasWriteRequest {
            store: &store,
            output_dir: output.path(),
            cancellation: &cancellation,
            memory_budget: &memory_budget,
        })
        .unwrap();
        let validation = validate_tidas_package(&ValidationRequest {
            input_dir: output.path().to_path_buf(),
            issue_spool: None,
            cancellation,
            memory_budget,
            queue_capacity: 2,
            progress: None,
        })
        .unwrap();
        assert!(validation.summary.ok);
    }

    #[test]
    fn unit_normalization_aborts_cleanly_when_cancelled() {
        let store = normalization_fixture();
        let cancellation = CancellationToken::default();
        cancellation.cancel();
        let memory_budget = MemoryBudget::new(4 * 1024 * 1024);
        let context = AdapterContext {
            source: Path::new("fixture"),
            cancellation: &cancellation,
            memory_budget: &memory_budget,
            max_entry_bytes: 1024,
        };
        let mut issues = IssueSpool::new(Vec::new(), 64 * 1024);
        let error = normalize_exchanges(&context, &store, &mut issues).unwrap_err();
        assert!(matches!(
            error,
            AdapterError::Runtime(tidas_runtime::RuntimeError::Cancelled)
        ));
        let values = store
            .iter_process_exchanges(PROCESS)
            .unwrap()
            .collect::<Result<Vec<_>, _>>()
            .unwrap();
        assert_eq!(values[1]["amount"], "500");
        assert!(values[1].get("amountNormalization").is_none());
    }

    #[test]
    fn normal_uncertainty_rescales_linearly_and_repeating_division_is_precision_bounded() {
        let mut store = normalization_fixture();
        // Add a flow with property factor 3 so 1/3 triggers repeating division.
        let third_flow = "cccccccc-cccc-4ccc-8ccc-cccccccccccc";
        add_flow(
            &mut store,
            third_flow,
            vec![
                (MASS_PROPERTY, "Mass", "1", true),
                (ENERGY_PROPERTY, "Energy", "3", false),
            ],
        );
        let mut writer = store.open_process_exchange_writer(PROCESS).unwrap();
        let mut normal_ex = exchange(1, STEEL, "500", GRAM, "g", MASS_PROPERTY);
        normal_ex.insert("uncertaintyDistributionType".to_owned(), json!("normal"));
        normal_ex.insert("relativeStandardDeviation95In".to_owned(), json!("20.000"));
        writer.push(&normal_ex).unwrap();
        let mut lognorm_ex = exchange(2, STEEL, "500", GRAM, "g", MASS_PROPERTY);
        lognorm_ex.insert(
            "uncertaintyDistributionType".to_owned(),
            json!("log-normal"),
        );
        lognorm_ex.insert("relativeStandardDeviation95In".to_owned(), json!("1.25"));
        writer.push(&lognorm_ex).unwrap();
        writer
            .push(&exchange(3, third_flow, "1", MJ, "MJ", ENERGY_PROPERTY))
            .unwrap();
        writer.finish().unwrap();

        let cancellation = CancellationToken::default();
        let memory_budget = MemoryBudget::new(4 * 1024 * 1024);
        let context = AdapterContext {
            source: Path::new("fixture"),
            cancellation: &cancellation,
            memory_budget: &memory_budget,
            max_entry_bytes: 1024,
        };
        let mut issues = IssueSpool::new(Vec::new(), 64 * 1024);
        normalize_exchanges(&context, &store, &mut issues).unwrap();
        let values = store
            .iter_process_exchanges(PROCESS)
            .unwrap()
            .collect::<Result<Vec<_>, _>>()
            .unwrap();
        assert_eq!(values[0]["relativeStandardDeviation95In"], "0.02");
        assert_eq!(values[0]["sourceRelativeStandardDeviation95In"], "20.000");
        assert_eq!(values[1]["relativeStandardDeviation95In"], "1.25");
        let third_amount = values[2]["amount"].as_str().unwrap();
        assert!(third_amount.starts_with("0.3333333333"));
        assert!(
            third_amount.len() <= 40,
            "unbounded precision: {third_amount}"
        );
        assert_eq!(memory_budget.used(), 0);
    }

    fn normalization_fixture() -> CanonicalStore {
        let mut store = CanonicalStore::create(None).unwrap();
        add_entity(
            &mut store,
            "unitgroups",
            MASS_GROUP,
            json!([
                {"@id": KG, "name": "kg", "conversionFactor": 1, "referenceUnit": true},
                {"@id": GRAM, "name": "g", "conversionFactor": 0.001}
            ]),
        );
        add_entity(
            &mut store,
            "unitgroups",
            ENERGY_GROUP,
            json!([
                {"@id": MJ, "name": "MJ", "conversionFactor": 1, "referenceUnit": true}
            ]),
        );
        add_property(&mut store, MASS_PROPERTY, MASS_GROUP, "Mass");
        add_property(&mut store, ENERGY_PROPERTY, ENERGY_GROUP, "Energy");
        add_flow(&mut store, STEEL, vec![(MASS_PROPERTY, "Mass", "1", true)]);
        add_flow(
            &mut store,
            FUEL,
            vec![
                (MASS_PROPERTY, "Mass", "1", true),
                (ENERGY_PROPERTY, "Energy", "50", false),
            ],
        );
        store
            .add(&CanonicalEntity {
                entity_type: "processes".to_owned(),
                internal_id: PROCESS.to_owned(),
                external_id: Some(PROCESS.to_owned()),
                name: Some("Steel production".to_owned()),
                category_path: Vec::new(),
                raw: Map::from_iter([(
                    "dataQualityIndicators".to_owned(),
                    json!([
                        {"@name": "Methodological appropriateness and consistency", "@value": "Good"},
                        {"@name": "Completeness", "@value": "Very good"}
                    ]),
                )]),
            })
            .unwrap();
        store.begin_process_exchanges(PROCESS).unwrap();
        for exchange in [
            exchange(1, STEEL, "1", KG, "kg", MASS_PROPERTY),
            exchange(2, STEEL, "500", GRAM, "g", MASS_PROPERTY)
                .into_iter()
                .chain([
                    ("minimumAmount".to_owned(), json!(400)),
                    ("maximumAmount".to_owned(), json!(600)),
                ])
                .collect(),
            exchange(3, FUEL, "100", MJ, "MJ", ENERGY_PROPERTY),
            exchange(4, STEEL, "7", UNKNOWN, "bogus", MASS_PROPERTY),
        ] {
            store.add_process_exchange(PROCESS, &exchange).unwrap();
        }
        store
    }

    fn assert_normalized_values(values: &[Map<String, Value>]) {
        assert_eq!(values[0]["amount"], "1");
        assert_eq!(values[1]["amount"], "0.5");
        assert_eq!(values[1]["minimumAmount"], "0.4");
        assert_eq!(values[1]["maximumAmount"], "0.6");
        assert_eq!(values[1]["sourceAmount"], "500");
        assert_eq!(values[1]["sourceUnitId"], GRAM);
        assert_eq!(values[1]["unitId"], KG);
        assert_eq!(values[1]["amountNormalization"]["factor"], "0.001");
        assert_eq!(values[1]["amountNormalization"]["crossProperty"], false);
        assert_eq!(values[2]["amount"], "2");
        assert_eq!(values[2]["sourceUnitId"], MJ);
        assert_eq!(values[2]["unitId"], KG);
        assert_eq!(values[2]["flowPropertyRefId"], MASS_PROPERTY);
        assert_eq!(values[2]["sourceFlowPropertyRefId"], ENERGY_PROPERTY);
        assert_eq!(values[2]["amountNormalization"]["factor"], "0.02");
        assert_eq!(values[2]["amountNormalization"]["crossProperty"], true);
        assert_eq!(values[3]["amount"], "7");
        assert!(values[3].get("amountNormalization").is_none());
    }

    fn add_entity(store: &mut CanonicalStore, kind: &str, id: &str, units: Value) {
        store
            .add(&CanonicalEntity {
                entity_type: kind.to_owned(),
                internal_id: id.to_owned(),
                external_id: Some(id.to_owned()),
                name: Some(kind.to_owned()),
                category_path: Vec::new(),
                raw: Map::from_iter([("units".to_owned(), units)]),
            })
            .unwrap();
    }

    fn add_property(store: &mut CanonicalStore, id: &str, group_id: &str, name: &str) {
        store
            .add(&CanonicalEntity {
                entity_type: "flowproperties".to_owned(),
                internal_id: id.to_owned(),
                external_id: Some(id.to_owned()),
                name: Some(name.to_owned()),
                category_path: Vec::new(),
                raw: Map::from_iter([(
                    "unitGroupRefId".to_owned(),
                    Value::String(group_id.to_owned()),
                )]),
            })
            .unwrap();
    }

    fn add_flow(store: &mut CanonicalStore, id: &str, properties: Vec<(&str, &str, &str, bool)>) {
        let properties = properties
            .into_iter()
            .map(|(id, name, factor, reference)| {
                json!({
                    "flowProperty": {"@id": id, "name": name},
                    "conversionFactor": factor,
                    "isRefFlowProperty": reference,
                })
            })
            .collect();
        store
            .add(&CanonicalEntity {
                entity_type: "flows".to_owned(),
                internal_id: id.to_owned(),
                external_id: Some(id.to_owned()),
                name: Some(id.to_owned()),
                category_path: Vec::new(),
                raw: Map::from_iter([
                    ("flowProperties".to_owned(), Value::Array(properties)),
                    (
                        "flowName".to_owned(),
                        json!({
                            "treatmentStandardsRoutes": "fixture route",
                            "mixAndLocationTypes": "GLO"
                        }),
                    ),
                ]),
            })
            .unwrap();
    }

    fn exchange(
        internal_id: u64,
        flow_id: &str,
        amount: &str,
        unit_id: &str,
        unit_name: &str,
        property_id: &str,
    ) -> Map<String, Value> {
        Map::from_iter([
            ("internalId".to_owned(), json!(internal_id)),
            ("flowRefId".to_owned(), Value::String(flow_id.to_owned())),
            ("amount".to_owned(), Value::String(amount.to_owned())),
            ("unitId".to_owned(), Value::String(unit_id.to_owned())),
            ("unitName".to_owned(), Value::String(unit_name.to_owned())),
            (
                "flowPropertyRefId".to_owned(),
                Value::String(property_id.to_owned()),
            ),
        ])
    }
}

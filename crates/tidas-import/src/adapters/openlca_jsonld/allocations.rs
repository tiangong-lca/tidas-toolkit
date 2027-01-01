use std::collections::{BTreeMap, BTreeSet};
use std::str::FromStr;

use bigdecimal::BigDecimal;
use serde_json::{Map, Value};

use super::{canonical_entity_id, text};
use crate::util::{format_hamilton_allocations, parse_decimal as decimal};

struct AllocationExchangeIndex {
    by_internal_id: BTreeMap<String, usize>,
    coproduct_flows: BTreeMap<String, String>,
    coproduct_positions: BTreeSet<usize>,
}

fn index_exchanges_for_allocation(exchanges: &[Value]) -> AllocationExchangeIndex {
    let mut by_internal_id = BTreeMap::new();
    let mut coproduct_flows = BTreeMap::new();
    let mut coproduct_positions = BTreeSet::new();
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

pub(super) fn apply_allocations(process: &Map<String, Value>, exchanges: &mut [Value]) {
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
    let raw_sum: BigDecimal = positive.iter().map(|(_, value)| value).sum();
    // If raw factors represent a closed 100% vector (within 0.01%), adjust rounding
    // residuals at 0.001% precision (Hamilton largest-remainder) so the emitted
    // percentages sum to exactly 100.000% (required by strict TIDAS solver semantics).
    let low = BigDecimal::from_str("0.9999").expect("valid decimal");
    let high = BigDecimal::from_str("1.0001").expect("valid decimal");
    let adjust_to_100 = raw_sum >= low && raw_sum <= high;
    format_hamilton_allocations(positive, 100_000, adjust_to_100, true)
}

fn value_key(value: &Value) -> String {
    match value {
        Value::String(value) => value.clone(),
        other => other.to_string(),
    }
}

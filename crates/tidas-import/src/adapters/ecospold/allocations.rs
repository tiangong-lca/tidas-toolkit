use std::collections::BTreeMap;
use std::str::FromStr;

use bigdecimal::BigDecimal;
use serde_json::{Map, Value};

use super::declared;
use super::units::{canonical_technosphere_unit, format_scaled_decimal};
use crate::adapters::AdapterError;
use crate::adapters::xml_node::XmlNode;
use crate::report::{ImportIssue, IssueSeverity, IssueSink};
use crate::util::format_hamilton_allocations;

fn emit_invalid_allocation_issue(
    issues: &mut dyn IssueSink,
    entry_label: &str,
    process_id: &str,
    reason: &str,
    co_product: Option<&str>,
    target: Option<&str>,
    fraction: Option<&str>,
) -> Result<(), AdapterError> {
    let mut context = BTreeMap::from([
        (
            "process_id".to_owned(),
            Value::String(process_id.to_owned()),
        ),
        ("reason".to_owned(), Value::String(reason.to_owned())),
    ]);
    if let Some(value) = co_product {
        context.insert(
            "reference_to_co_product".to_owned(),
            Value::String(value.to_owned()),
        );
    }
    if let Some(value) = target {
        context.insert(
            "reference_to_input_output".to_owned(),
            Value::String(value.to_owned()),
        );
    }
    if let Some(value) = fraction {
        context.insert(
            "allocated_fraction".to_owned(),
            Value::String(value.to_owned()),
        );
    }
    issues.push(&ImportIssue {
        severity: IssueSeverity::Warning,
        code: "invalid_ecospold_allocation".to_owned(),
        message: format!("Skipped invalid EcoSpold 1 allocation ({reason})."),
        source_object: Some(entry_label.to_owned()),
        context,
    })?;
    Ok(())
}

#[allow(clippy::too_many_lines)]
pub(super) fn apply_ecospold1_allocations(
    dataset: &XmlNode,
    process_id: &str,
    entry_label: &str,
    exchanges: &mut [(Map<String, Value>, bool)],
    issues: &mut dyn IssueSink,
) -> Result<(), AdapterError> {
    let Some(flow_data) = dataset.first_descendant("flowData") else {
        return Ok(());
    };
    let allocation_nodes: Vec<&XmlNode> = flow_data
        .children
        .iter()
        .filter(|child| child.name == "allocation")
        .collect();
    if allocation_nodes.is_empty() {
        return Ok(());
    }

    // Map EcoSpold1 exchange `@number` -> unique `(vec_index, 1-based internalId, is_elementary)`.
    let mut by_number: BTreeMap<String, Option<(usize, String, bool)>> = BTreeMap::new();
    for (idx, (exchange, is_elementary)) in exchanges.iter().enumerate() {
        if let Some(number) = exchange
            .get("sourceExchangeNumber")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|value| !value.is_empty())
        {
            let internal_id = idx.saturating_add(1).to_string();
            by_number
                .entry(number.to_owned())
                .and_modify(|slot| *slot = None)
                .or_insert(Some((idx, internal_id, *is_elementary)));
        }
    }

    let zero = BigDecimal::from(0);
    let hundred = BigDecimal::from(100);
    let mut by_target: BTreeMap<usize, BTreeMap<usize, (String, BigDecimal)>> = BTreeMap::new();

    for node in allocation_nodes {
        let co_product_num = declared(node.attr("referenceToCoProduct"))
            .or_else(|| declared(node.child_text("referenceToCoProduct")));
        let fraction_raw = declared(node.attr("allocatedFraction"))
            .or_else(|| declared(node.attr("fraction")))
            .or_else(|| declared(node.child_text("allocatedFraction")))
            .or_else(|| declared(node.child_text("fraction")));
        let mut target_nums: Vec<&str> = node
            .children
            .iter()
            .filter(|child| child.name == "referenceToInputOutput")
            .filter_map(|child| declared(child.trimmed_text()))
            .collect();
        if let Some(attr_target) = declared(node.attr("referenceToInputOutput"))
            && !target_nums.contains(&attr_target)
        {
            target_nums.push(attr_target);
        }

        let (Some(co_num), Some(frac_str)) = (co_product_num, fraction_raw) else {
            emit_invalid_allocation_issue(
                issues,
                entry_label,
                process_id,
                "missing_allocation_attributes",
                co_product_num,
                target_nums.first().copied(),
                fraction_raw,
            )?;
            continue;
        };
        if target_nums.is_empty() {
            emit_invalid_allocation_issue(
                issues,
                entry_label,
                process_id,
                "missing_target_exchange",
                Some(co_num),
                None,
                Some(frac_str),
            )?;
            continue;
        }
        let Ok(pct) = BigDecimal::from_str(frac_str) else {
            emit_invalid_allocation_issue(
                issues,
                entry_label,
                process_id,
                "invalid_allocated_fraction",
                Some(co_num),
                target_nums.first().copied(),
                Some(frac_str),
            )?;
            continue;
        };
        if pct < zero || pct > hundred {
            emit_invalid_allocation_issue(
                issues,
                entry_label,
                process_id,
                "allocated_fraction_out_of_range",
                Some(co_num),
                target_nums.first().copied(),
                Some(frac_str),
            )?;
            continue;
        }
        let (_, co_internal_id, co_is_elementary) = match by_number.get(co_num) {
            Some(Some(entry)) => entry.clone(),
            Some(None) => {
                emit_invalid_allocation_issue(
                    issues,
                    entry_label,
                    process_id,
                    "ambiguous_co_product_number",
                    Some(co_num),
                    target_nums.first().copied(),
                    Some(frac_str),
                )?;
                continue;
            }
            None => {
                emit_invalid_allocation_issue(
                    issues,
                    entry_label,
                    process_id,
                    "unmatched_co_product_reference",
                    Some(co_num),
                    target_nums.first().copied(),
                    Some(frac_str),
                )?;
                continue;
            }
        };
        if co_is_elementary {
            emit_invalid_allocation_issue(
                issues,
                entry_label,
                process_id,
                "elementary_co_product_reference",
                Some(co_num),
                target_nums.first().copied(),
                Some(frac_str),
            )?;
            continue;
        }
        let co_sort_key = co_internal_id.parse::<usize>().unwrap_or(usize::MAX);
        for target_num in target_nums {
            let target_idx = match by_number.get(target_num) {
                Some(Some((idx, _, _))) => *idx,
                Some(None) => {
                    emit_invalid_allocation_issue(
                        issues,
                        entry_label,
                        process_id,
                        "ambiguous_target_exchange_number",
                        Some(co_num),
                        Some(target_num),
                        Some(frac_str),
                    )?;
                    continue;
                }
                None => {
                    emit_invalid_allocation_issue(
                        issues,
                        entry_label,
                        process_id,
                        "unmatched_target_exchange_reference",
                        Some(co_num),
                        Some(target_num),
                        Some(frac_str),
                    )?;
                    continue;
                }
            };
            let entry_map = by_target.entry(target_idx).or_default();
            if entry_map.contains_key(&co_sort_key) {
                emit_invalid_allocation_issue(
                    issues,
                    entry_label,
                    process_id,
                    "duplicate_co_product_allocation",
                    Some(co_num),
                    Some(target_num),
                    Some(frac_str),
                )?;
                continue;
            }
            entry_map.insert(co_sort_key, (co_internal_id.clone(), pct.clone()));
        }
    }

    let low = BigDecimal::from_str("99.99").expect("valid decimal");
    let high = BigDecimal::from_str("100.01").expect("valid decimal");
    for (target_idx, entries_map) in by_target {
        let raw_entries: Vec<(String, BigDecimal)> = entries_map.into_values().collect();
        let raw_sum: BigDecimal = raw_entries.iter().map(|(_, pct)| pct).sum();
        if raw_sum < low || raw_sum > high {
            let target_num = exchanges[target_idx]
                .0
                .get("sourceExchangeNumber")
                .and_then(Value::as_str)
                .map(ToOwned::to_owned);
            let sum_text = format_scaled_decimal(&raw_sum);
            emit_invalid_allocation_issue(
                issues,
                entry_label,
                process_id,
                "allocation_vector_sum_not_100",
                None,
                target_num.as_deref(),
                Some(&sum_text),
            )?;
            continue;
        }
        let formatted = format_hamilton_allocations(raw_entries, 1_000, true, false);
        if !formatted.is_empty() {
            exchanges[target_idx]
                .0
                .insert("allocations".to_owned(), Value::Array(formatted));
        }
    }
    Ok(())
}

pub(super) fn check_ecospold1_reference_function(
    dataset: &XmlNode,
    process_id: &str,
    entry_label: &str,
    exchanges: &[(Map<String, Value>, bool)],
    issues: &mut dyn IssueSink,
) -> Result<(), AdapterError> {
    let Some(reference) = dataset.first_descendant("referenceFunction") else {
        return Ok(());
    };
    let ref_amount_raw = declared(reference.attr("amount"));
    let ref_unit_raw = declared(reference.attr("unit"));
    if ref_amount_raw.is_none() && ref_unit_raw.is_none() {
        return Ok(());
    }
    let qref_exchange = exchanges.iter().find(|(exchange, _)| {
        exchange
            .get("isQuantitativeReference")
            .and_then(Value::as_bool)
            .unwrap_or(false)
    });
    let Some((qref, _)) = qref_exchange else {
        issues.push(&ImportIssue {
            severity: IssueSeverity::Warning,
            code: "ecospold_reference_function_mismatch".to_owned(),
            message: "EcoSpold 1 referenceFunction declares amount/unit but no outputGroup=\"0\" exchange was found.".to_owned(),
            source_object: Some(entry_label.to_owned()),
            context: BTreeMap::from([
                ("process_id".to_owned(), Value::String(process_id.to_owned())),
                ("reason".to_owned(), Value::String("missing_output_group_0".to_owned())),
            ]),
        })?;
        return Ok(());
    };

    let (ref_canon_unit, ref_factor) = match ref_unit_raw {
        Some(unit) => {
            let (canon, factor) = canonical_technosphere_unit(unit);
            (Some(canon), factor)
        }
        None => (None, None),
    };
    let ex_unit = qref.get("unitName").and_then(Value::as_str);
    if let (Some(ref_u), Some(ex_u)) = (ref_canon_unit, ex_unit)
        && ref_u != ex_u
    {
        issues.push(&ImportIssue {
            severity: IssueSeverity::Warning,
            code: "ecospold_reference_function_mismatch".to_owned(),
            message: format!(
                "EcoSpold 1 referenceFunction unit '{ref_u}' differs from outputGroup=\"0\" exchange unit '{ex_u}'."
            ),
            source_object: Some(entry_label.to_owned()),
            context: BTreeMap::from([
                ("process_id".to_owned(), Value::String(process_id.to_owned())),
                ("reason".to_owned(), Value::String("unit_mismatch".to_owned())),
                ("reference_unit".to_owned(), Value::String(ref_u.to_owned())),
                ("exchange_unit".to_owned(), Value::String(ex_u.to_owned())),
            ]),
        })?;
        return Ok(());
    }
    if let (Some(ref_amt_str), Some(ex_amt_str)) =
        (ref_amount_raw, qref.get("amount").and_then(Value::as_str))
        && let (Ok(mut ref_amt), Ok(ex_amt)) = (
            BigDecimal::from_str(ref_amt_str),
            BigDecimal::from_str(ex_amt_str),
        )
    {
        if let Some(factor_str) = ref_factor
            && let Ok(factor) = BigDecimal::from_str(factor_str)
        {
            ref_amt *= factor;
        }
        if ref_amt.normalized() != ex_amt.normalized() {
            issues.push(&ImportIssue {
                severity: IssueSeverity::Warning,
                code: "ecospold_reference_function_mismatch".to_owned(),
                message: format!(
                    "EcoSpold 1 referenceFunction amount '{ref_amt_str}' differs from outputGroup=\"0\" exchange amount '{ex_amt_str}'."
                ),
                source_object: Some(entry_label.to_owned()),
                context: BTreeMap::from([
                    ("process_id".to_owned(), Value::String(process_id.to_owned())),
                    ("reason".to_owned(), Value::String("amount_mismatch".to_owned())),
                    (
                        "reference_amount".to_owned(),
                        Value::String(ref_amt_str.to_owned()),
                    ),
                    (
                        "exchange_amount".to_owned(),
                        Value::String(ex_amt_str.to_owned()),
                    ),
                ]),
            })?;
        }
    }
    Ok(())
}

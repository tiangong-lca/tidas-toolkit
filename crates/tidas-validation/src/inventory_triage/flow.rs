//! Flow dimensional evidence and authored freight basis checks.

use serde_json::{Value, json};

use super::{exchange_preimages, finding, rows, scalar, string, trim};

fn non_count_tag(comment: &str) -> bool {
    let lower = comment.to_lowercase();
    let mut cursor = 0;
    while let Some(relative) = lower[cursor..].find("[tg_io_uom_tag") {
        let start = cursor + relative;
        let after = &lower[start + "[tg_io_uom_tag".len()..];
        let after = after.trim_start_matches(super::js_space);
        if !after.starts_with('=') {
            cursor = start + 1;
            continue;
        }
        let Some(close) = after.find(']') else {
            return false;
        };
        if !count_unit(trim(&after[1..close])) {
            return true;
        }
        cursor = lower.len() - after.len() + close + 1;
    }
    false
}

fn count_unit(unit: &str) -> bool {
    rx!(r"(?i)\A(?:item\(s\)|items?|p|units?|pieces?)\z").is_match(unit)
}

// For existence checks, include both boundaries in the expression. This
// allows overlapping candidates: in "1m2kg" the suffix invalidates "1m2"
// but "2kg" is itself a complete match under the SDK's numeric left guard.
fn dimension_comment(text: &str) -> bool {
    rx!(concat!(
        r"(?i)(?:\A|[^0-9.+-])[0-9]+(?:\.[0-9]+)?\s*",
        r"(?:m[³3]|m[²2]|cm[³3]|kg|mg|g|ml|l|litres?|liters?|mj|kwh|t|tonnes?)",
        r"(?:\z|[^\p{L}\p{N}/])"
    ))
    .is_match(text)
}

fn impact_property(property: &Value) -> bool {
    [string(&property["name"]), string(&property["unit"])]
        .into_iter()
        .any(|text| {
            matches_text!(
                r"\b(?:ctue|ctuh)\b|comparative\s+toxic|ecotoxicity|toxicity\s+equivalen|human\s+toxicity",
                text
            )
        })
}

fn isotope_mismatch(flow: &Value, comment: Option<&str>) -> Option<(&'static str, Value)> {
    let unit = trim(string(&flow["unit"]));
    let property = if comment.is_some() {
        &Value::Null
    } else {
        &flow["property"]
    };
    let name = trim(string(&property["name"]));
    let prop_unit = property.get("unit").map_or(unit, |v| trim(string(v)));
    let activity = rx!(r"(?i)\A(?:[kmgμu]?bq|[mμu]?ci)\z");
    let mass = rx!(r"(?i)\A(?:kg|g|mg|ug|μg|t|tonne|tonnes)\z");
    let prop_activity = matches_text!(
        r"\b(?:radioactiv|radionuclide|nuclide\s+activity|activity\s*\(\s*radioactiv)",
        name
    ) || activity.is_match(prop_unit);
    let prop_mass = matches_text!(r"^mass\b|\bmass\s*\(", name) || mass.is_match(prop_unit);
    let structured =
        || json!({"property": if name.is_empty() { prop_unit } else { name }, "unit": unit});
    if prop_activity && mass.is_match(unit) {
        return Some((
            "Radioactivity flow property is paired with a mass unit; confirm isotope activity vs mass basis without inventing a specific-activity factor.",
            structured(),
        ));
    }
    if prop_mass && activity.is_match(unit) {
        return Some((
            "Mass flow property is paired with a radioactivity unit; confirm isotope activity vs mass basis without inventing a specific-activity factor.",
            structured(),
        ));
    }
    let comment = comment?;
    let flow_name = string(&flow["name"]);
    let radionuclide = matches_text!(
        r"\b(?:radon|radium|uranium|thorium|cesium|caesium|strontium|tritium|carbon-14|cobalt-60|iodine-131|plutonium|americium|krypton-85|xenon-133|potassium-40|polonium|actinium|barium-140|ruthenium-106|radioactive|radionuclide)\b",
        flow_name
    ) || rx!(
        r"\b(?:(?:Ra|Rn|U|Th|Cs|Sr|Co|I|Pu|Am|Kr|Xe|Po|Ac|Ba|Ru|H|C|K)-(?:[1-9][0-9]{0,2}m?)|(?:[1-9][0-9]{0,2}m?)-(?:Ra|Rn|U|Th|Cs|Sr|Co|I|Pu|Am|Kr|Xe|Po|Ac|Ba|Ru|H|C|K))\b"
    ).is_match(flow_name);
    if radionuclide
        && mass.is_match(unit)
        && rx!(r"(?i)(?:\A|[^0-9.+-])[0-9]+(?:\.[0-9]+)?\s*(?:[kmgμu]?bq|[mμu]?ci)(?:\z|[^\p{L}\p{N}/])").is_match(comment)
    {
        return Some((
            "Radionuclide exchange comment specifies radioactivity units while the referenced flow is mass-based; verify specific-activity provenance before converting.",
            json!({"flow_name": flow_name, "unit": unit}),
        ));
    }
    if radionuclide
        && activity.is_match(unit)
        && rx!(r"(?i)(?:\A|[^0-9.+-])[0-9]+(?:\.[0-9]+)?\s*(?:kg|g|mg|t)(?:\z|[^\p{L}\p{N}*/·⋅×-])")
            .is_match(comment)
    {
        return Some((
            "Radionuclide exchange comment specifies mass units while the referenced flow is radioactivity-based; verify specific-activity provenance before converting.",
            json!({"flow_name": flow_name, "unit": unit}),
        ));
    }
    None
}

pub(super) fn check(
    input: &Value,
    flow: &Value,
    matching: &[&Value],
    other_uses: &[&Value],
    findings: &mut Vec<Value>,
) {
    let ids = || {
        matching
            .iter()
            .map(|row| string(&row["id"]))
            .collect::<Vec<_>>()
    };
    let property = &flow["property"];
    if string(&flow["type"]) != "Elementary" && property.is_object() && impact_property(property) {
        let conflict = flow["dimensionalConflict"] == true
            || matching.iter().chain(other_uses).any(|row| {
                let comment = string(&row["comment"]);
                let unit = trim(string(&row["flow"]["unit"]));
                row["flow"]["dimensionalConflict"] == true
                    || dimension_comment(comment)
                    || non_count_tag(comment)
                    || (!unit.is_empty() && !count_unit(unit))
            });
        let can_fix = count_unit(trim(string(&flow["unit"])))
            && input.get("numberOfItems").is_some()
            && property.get("pointer").is_some()
            && property.get("value").is_some()
            && !conflict;
        let (state, detail, operations, structured) = if can_fix {
            let mut operations = if input["subject"]["kind"] == "flow" {
                rows(&input["contextPreimages"]).to_vec()
            } else {
                Vec::new()
            };
            operations.extend_from_slice(rows(&property["contextPreimages"]));
            operations.push(
                json!({"op": "test", "path": property["pointer"], "value": property["value"]}),
            );
            operations.push(json!({"op": "replace", "path": property["pointer"], "value": input["numberOfItems"]}));
            (
                "deterministic_fix_hint",
                "Non-elementary count flow uses a toxicity impact property; replace with the exact Number of items property reference.",
                operations,
                json!({"flow_type": flow["type"], "unit": flow["unit"], "property": property["name"]}),
            )
        } else {
            (
                "review_required",
                if conflict {
                    "Non-elementary flow carries an impact property and conflicting dimensional evidence; confirm the physical reference property before editing."
                } else {
                    "Non-elementary flow carries an LCIA toxicity impact property; confirm the compatible physical reference property."
                },
                Vec::new(),
                json!({"flow_type": flow["type"], "unit": flow["unit"], "property": property["name"], "dimensional_conflict": conflict}),
            )
        };
        findings.push(finding(
            &flow["subject"],
            "technosphere_impact_property",
            state,
            ids(),
            detail,
            operations,
            json!({"structured": structured}),
        ));
    }
    let mismatch = isotope_mismatch(flow, None).or_else(|| {
        matching
            .iter()
            .filter_map(|row| row["comment"].as_str())
            .filter(|s| !s.is_empty())
            .find_map(|comment| isotope_mismatch(flow, Some(comment)))
    });
    if let Some((detail, structured)) = mismatch {
        findings.push(finding(
            &flow["subject"],
            "isotope_mass_mismatch",
            "review_required",
            ids(),
            detail,
            Vec::new(),
            json!({"structured": structured}),
        ));
    }
}

fn freight_basis(text: &str) -> (bool, bool, bool) {
    let normalized = rx!(r"\s+").replace_all(trim(text), " ");
    let kgkm = rx!(r"(?i)(?:\A|[^\p{L}])(?:kg(?: ?[*·⋅×-] ?| )km|kilogram[- ]kilomet(?:re|er)s?)(?:\z|[^\p{L}\p{N}/])")
        .is_match(&normalized);
    let mut mentions = false;
    let mut exact_one = false;
    let mut non_one = false;
    // Freight needs every match. Check adjacent characters without consuming
    // a delimiter that could also be a sign on the next quantity.
    let tokens = rx!(concat!(
        r"(?i)(?:([+-]?(?:[0-9]+(?:\.[0-9]+)?|\.[0-9]+)) ?|per )",
        r"(?:(?:t|tonnes?|metric tonnes?)(?: ?[*·⋅×-] ?| )km|tonne[- ]kilomet(?:re|er)s?)"
    ));
    for captures in tokens.captures_iter(&normalized) {
        let matched = captures.get(0).expect("full match");
        let prefix = normalized[..matched.start()].chars().next_back();
        if prefix.is_some_and(|c| c.is_ascii_digit() || matches!(c, '.' | '+' | '-'))
            || rx!(r"\A[\p{L}\p{N}/]").is_match(&normalized[matched.end()..])
        {
            continue;
        }
        mentions = true;
        if captures
            .get(1)
            .is_none_or(|number| super::water::is_one(&json!(number.as_str())))
        {
            exact_one = true;
        } else {
            non_one = true;
        }
    }
    (mentions, exact_one, kgkm || non_one)
}

pub(super) fn freight(input: &Value, reference: &Value) -> Option<Value> {
    let unit = rx!(r"\s+").replace_all(trim(string(&reference["flow"]["unit"])), " ");
    if !rx!(r"(?i)\Akg(?: ?[*·⋅×-] ?| )km\z").is_match(&unit) {
        return None;
    }
    let text = [
        input["authoredBasis"].as_str(),
        reference["comment"].as_str(),
    ]
    .into_iter()
    .flatten()
    .filter(|part| !part.is_empty())
    .collect::<Vec<_>>()
    .join(" ");
    let (mentions, exact_one, conflicting_basis) = freight_basis(&text);
    if !mentions {
        return None;
    }
    let any_one = super::water::is_one(&reference["resultingAmount"])
        || super::water::is_one(&reference["meanAmount"]);
    let amount_conflict = super::amount_conflict(reference);
    if !any_one || (!amount_conflict && !exact_one) {
        return None;
    }
    let amount = reference
        .get("resultingAmount")
        .filter(|v| !v.is_null())
        .unwrap_or(&reference["meanAmount"]);
    let extra = json!({
        "reference_exchange": reference["id"],
        "structured": {"amount": scalar(amount), "unit": "kg*km"},
        "authored": {"amount": "1", "unit": "t*km"}
    });
    let mut operations = Vec::new();
    let (state, detail) = if amount_conflict {
        (
            "review_required",
            "Reference exchange meanAmount and resultingAmount conflict; resolve quantity inconsistency before scaling.",
        )
    } else if super::water::consistent_amount_key(reference).is_some()
        && super::water::is_one(amount)
        && !conflicting_basis
    {
        operations.extend_from_slice(rows(&input["contextPreimages"]));
        operations.extend(exchange_preimages(reference));
        for field in ["meanAmount", "resultingAmount"] {
            if let Some(old) = reference.get(field) {
                operations.push(json!({
                    "op": "replace",
                    "path": format!("{}/{field}", string(&reference["pointer"])),
                    "value": if old.is_string() { json!("1000") } else { json!(1000) }
                }));
            }
        }
        (
            "deterministic_fix_hint",
            "One tonne-kilometre equals 1,000 kg·km.",
        )
    } else {
        (
            "review_required",
            if conflicting_basis {
                "Authored freight basis declares conflicting units or quantities."
            } else {
                "The authored basis conflicts with the reference amount fields or variable binding."
            },
        )
    };
    Some(finding(
        &input["subject"],
        "freight_reference_scale",
        state,
        vec![string(&reference["id"])],
        detail,
        operations,
        extra,
    ))
}

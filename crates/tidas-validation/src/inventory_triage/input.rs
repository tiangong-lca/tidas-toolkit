//! Validate the typed SDK boundary without conflating malformed arguments
//! with missing or conflicting evidence inside raw TIDAS documents.

use super::{rows, string};
use serde_json::Value;

type Checked = Result<(), String>;

fn required(v: &Value, field: &str, predicate: fn(&Value) -> bool) -> Checked {
    if v.get(field).is_some_and(predicate) {
        Ok(())
    } else {
        Err(format!("Missing or invalid inventory field '{field}'"))
    }
}

fn optional(v: &Value, fields: &[&str], predicate: fn(&Value) -> bool) -> Checked {
    for &field in fields {
        if v.get(field).is_some_and(|item| !predicate(item)) {
            return Err(format!("Invalid inventory field '{field}'"));
        }
    }
    Ok(())
}

fn choice(v: &Value, field: &str, allowed: &[&str]) -> Checked {
    if let Some(item) = v.get(field)
        && !allowed.contains(&string(item))
    {
        return Err(format!(
            "Invalid inventory field '{field}', expected {}",
            allowed.join(" or ")
        ));
    }
    Ok(())
}

fn preimages(v: &Value, field: &str) -> Checked {
    optional(v, &[field], Value::is_array)?;
    for op in rows(&v[field]) {
        required(op, "op", Value::is_string)?;
        choice(op, "op", &["test", "replace"])?;
        required(op, "path", Value::is_string)?;
        required(op, "value", |_| true)?;
    }
    Ok(())
}

fn subject(v: &Value) -> Checked {
    for field in ["kind", "id", "version"] {
        required(v, field, Value::is_string)?;
    }
    choice(v, "kind", &["process", "flow"])
}

fn direction(v: &Value) -> bool {
    matches!(v.as_str(), Some("Input" | "Output"))
}

fn flow(v: &Value) -> Checked {
    subject(&v["subject"])?;
    choice(&v["subject"], "kind", &["flow"])?;
    required(v, "unit", Value::is_string)?;
    required(v, "type", Value::is_string)?;
    choice(v, "type", &["Product", "Waste", "Elementary", "Other"])?;
    optional(v, &["name"], Value::is_string)?;
    optional(v, &["dimensionalConflict"], Value::is_boolean)?;
    optional(v, &["characterizedDirection"], direction)?;
    choice(
        v,
        "compartment",
        &[
            "upper_air",
            "standard_air",
            "indoor_air",
            "emission",
            "land_transformation",
            "resource",
        ],
    )?;
    choice(v, "particle", &["PM2.5", "PM10"])?;
    choice(v, "land", &["From", "To"])?;
    choice(
        v,
        "liquid",
        &["freshwater", "seawater", "brine", "effluent"],
    )?;
    if let Some(property) = v.get("property") {
        required(property, "name", Value::is_string)?;
        optional(property, &["unit", "pointer"], Value::is_string)?;
        optional(property, &["value"], Value::is_object)?;
        preimages(property, "contextPreimages")?;
    }
    Ok(())
}

fn exchange(v: &Value) -> Checked {
    required(v, "id", Value::is_string)?;
    required(v, "pointer", Value::is_string)?;
    required(v, "flowReference", Value::is_object)?;
    required(v, "direction", direction)?;
    optional(
        v,
        &["flowReferencePointer", "referenceToVariable", "comment"],
        Value::is_string,
    )?;
    optional(v, &["rawId", "meanAmount", "resultingAmount"], |v| {
        v.is_number() || v.is_string()
    })?;
    optional(v, &["rawAmountInvalid"], Value::is_boolean)?;
    choice(v, "roleConflict", &["reagent_on_emission"])?;
    choice(v, "releaseContext", &["ground_clear", "uncertain"])?;
    preimages(v, "contextPreimages")?;
    flow(&v["flow"])
}

fn shared(v: &Value) -> Checked {
    choice(v, "activity", &["ground", "aviation"])?;
    choice(
        v,
        "boundary",
        &[
            "seawater",
            "biological_growth",
            "brine",
            "concentration",
            "refining",
            "high_purity",
            "high_energy",
        ],
    )?;
    optional(v, &["otherFlowUses"], Value::is_array)?;
    for (i, row) in rows(&v["otherFlowUses"]).iter().enumerate() {
        exchange(row).map_err(|e| format!("otherFlowUses[{i}] {e}"))?;
    }
    Ok(())
}

pub(super) fn normalized(v: &Value) -> Checked {
    subject(&v["subject"])?;
    shared(v)?;
    optional(v, &["numberOfItems"], Value::is_object)?;
    preimages(v, "contextPreimages")?;
    if v["subject"]["kind"] == "flow" {
        return flow(&v["flow"]);
    }
    required(v, "referenceId", |v| v.is_null() || v.is_string())?;
    required(v, "exchanges", Value::is_array)?;
    choice(v, "referenceMode", &["non_flow", "reference_flows"])?;
    optional(
        v,
        &[
            "referenceAmbiguous",
            "hasUnresolvedExchanges",
            "waterClosurePreimageIncomplete",
        ],
        Value::is_boolean,
    )?;
    optional(v, &["authoredBasis", "processName"], Value::is_string)?;
    optional(
        v,
        &["duplicateExchangeIds", "occupiedOutputFlowKeys"],
        |v| v.as_array().is_some_and(|a| a.iter().all(Value::is_string)),
    )?;
    preimages(v, "waterClosurePreimages")?;
    for (i, row) in rows(&v["exchanges"]).iter().enumerate() {
        exchange(row).map_err(|e| format!("exchanges[{i}] {e}"))?;
    }
    optional(v, &["standardAir"], Value::is_array)?;
    for candidate in rows(&v["standardAir"]) {
        flow(&candidate["flow"])?;
        required(candidate, "reference", Value::is_object)?;
    }
    Ok(())
}

pub(super) fn options(v: &Value) -> Checked {
    required(v, "document", Value::is_object)?;
    optional(v, &["numberOfItemsReference"], Value::is_object)?;
    optional(
        v,
        &["referenceDocuments", "standardAirFlowDocuments"],
        Value::is_array,
    )?;
    optional(v, &["characterizedDirections"], |v| {
        v.as_object().is_some_and(|map| map.values().all(direction))
    })?;
    shared(v)
}

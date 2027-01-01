use std::str::FromStr;

use bigdecimal::{BigDecimal, RoundingMode};
use serde_json::{Map, Value, json};

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(super) enum UnitDimension {
    Mass,
    Energy,
    Volume,
    Length,
    Area,
    AreaTime,
    Time,
    Radioactivity,
    Count,
    FreightTransport,
    PassengerTransport,
    Other(String),
}

pub(super) fn canonical_physical_unit(raw_unit: &str) -> (&str, Option<&'static str>) {
    let trimmed = raw_unit.trim();
    // Case-sensitive SI prefixes first (`Mg` != `mg`, `MJ` != `mJ`, `MBq` != `mBq`).
    match trimmed {
        "MJ" => return ("MJ", None),
        "kWh" | "kwh" | "KWH" | "KWh" => return ("MJ", Some("3.6")),
        "MWh" | "MWH" => return ("MJ", Some("3600")),
        "Wh" => return ("MJ", Some("0.0036")),
        "GJ" => return ("MJ", Some("1000")),
        "kJ" | "KJ" => return ("MJ", Some("0.001")),
        "kg" => return ("kg", None),
        "t" | "Mg" => return ("kg", Some("1000")),
        "g" => return ("kg", Some("0.001")),
        "mg" => return ("kg", Some("0.000001")),
        "l" | "L" | "dm3" | "dm^3" | "dm³" => return ("m3", Some("0.001")),
        "m" => return ("m", None),
        "km" => return ("m", Some("1000")),
        "cm" => return ("m", Some("0.01")),
        "mm" => return ("m", Some("0.001")),
        "kBq" | "kbq" => return ("kBq", None),
        "Bq" | "bq" => return ("kBq", Some("0.001")),
        "MBq" => return ("kBq", Some("1000")),
        "GBq" => return ("kBq", Some("1000000")),
        "m2a" | "m2*a" | "tkm" | "pkm" => return (trimmed, None),
        _ => {}
    }
    match trimmed.to_ascii_lowercase().as_str() {
        "tonne" | "tonnes" => ("kg", Some("1000")),
        "nm3" | "nm^3" | "nm³" | "m3" | "m^3" | "m³" => ("m3", None),
        "liter" | "litre" | "liters" | "litres" | "dm3" | "dm^3" | "dm³" => ("m3", Some("0.001")),
        _ => (trimmed, None),
    }
}

pub(super) fn canonical_elementary_unit(raw_unit: &str) -> (&str, Option<&'static str>) {
    canonical_physical_unit(raw_unit)
}

pub(super) fn canonical_technosphere_unit(raw_unit: &str) -> (&str, Option<&'static str>) {
    let trimmed = raw_unit.trim();
    let (canon, factor) = canonical_physical_unit(trimmed);
    if factor.is_some() || canon != trimmed {
        return (canon, factor);
    }
    match trimmed.to_ascii_lowercase().as_str() {
        "p" | "unit" | "units" | "unit(s)" | "item" | "items" | "item(s)" | "piece" | "pieces"
        | "pcs" => ("p", None),
        _ => (trimmed, None),
    }
}

pub(super) fn format_scaled_decimal(value: &BigDecimal) -> String {
    let normalized = value.normalized();
    let plain = normalized.to_plain_string();
    if plain.len() <= 32 {
        plain
    } else {
        normalized.to_string()
    }
}

pub(super) fn rescale_exchange_for_canonical_unit(
    exchange: &mut Map<String, Value>,
    factor_str: &str,
    source_unit: &str,
    target_unit: &str,
    cross_property: bool,
) {
    let Ok(factor) = BigDecimal::from_str(factor_str) else {
        return;
    };
    let Some(raw_amount) = exchange
        .get("amount")
        .and_then(Value::as_str)
        .map(ToOwned::to_owned)
    else {
        return;
    };
    let Ok(parsed_amount) = BigDecimal::from_str(raw_amount.trim()) else {
        return;
    };
    exchange.insert("sourceAmount".to_owned(), Value::String(raw_amount));
    exchange.insert(
        "amount".to_owned(),
        Value::String(format_scaled_decimal(&(parsed_amount * &factor))),
    );
    if let Some(source_unit_id) = exchange.remove("unitId") {
        exchange.insert("sourceUnitId".to_owned(), source_unit_id);
    }
    for key in ["minimumAmount", "maximumAmount", "productionVolumeAmount"] {
        if let Some(raw_bound) = exchange.get(key).and_then(Value::as_str)
            && let Ok(parsed_bound) = BigDecimal::from_str(raw_bound.trim())
        {
            exchange.insert(
                key.to_owned(),
                Value::String(format_scaled_decimal(&(parsed_bound * &factor))),
            );
        }
    }
    // For ILCD normal distributions, `relativeStandardDeviation95In` stores `2*SD`
    // in the same physical unit as the mean and must scale linearly with the unit
    // conversion factor; log-normal `SDg^2` is dimensionless and must remain unchanged.
    if exchange
        .get("uncertaintyDistributionType")
        .and_then(Value::as_str)
        == Some("normal")
        && let Some(raw_sd95) = exchange
            .get("relativeStandardDeviation95In")
            .and_then(Value::as_str)
        && let Ok(parsed_sd95) = BigDecimal::from_str(raw_sd95.trim())
    {
        let scaled_sd95 = (parsed_sd95 * &factor)
            .with_scale_round(3, RoundingMode::HalfEven)
            .normalized()
            .to_plain_string();
        exchange.insert(
            "relativeStandardDeviation95In".to_owned(),
            Value::String(scaled_sd95),
        );
    }
    exchange.insert(
        "amountNormalization".to_owned(),
        json!({
            "factor": factor_str,
            "sourceUnit": source_unit,
            "targetUnit": target_unit,
            "crossProperty": cross_property,
        }),
    );
}

pub(super) fn unit_dimension(raw_unit: &str) -> Option<UnitDimension> {
    let trimmed = raw_unit.trim();
    if trimmed.is_empty() {
        return None;
    }
    let (canonical, _) = canonical_technosphere_unit(trimmed);
    let dim = match canonical {
        "kg" | "KG" | "Kg" | "ug" | "µg" | "μg" | "ng" | "lb" | "oz" => UnitDimension::Mass,
        "MJ" | "mJ" | "J" | "TJ" | "PJ" | "cal" | "kcal" | "BTU" | "btu" => UnitDimension::Energy,
        "m3" | "ml" | "mL" | "ML" | "cm3" | "cm^3" | "cm³" | "mm3" | "mm^3" | "mm³" | "ul"
        | "µl" | "μl" => UnitDimension::Volume,
        "m" | "dm" | "um" | "µm" | "μm" | "nm" => UnitDimension::Length,
        "m2" | "m^2" | "m²" | "km2" | "km^2" | "km²" | "cm2" | "cm^2" | "cm²" | "mm2" | "mm^2"
        | "mm²" | "ha" => UnitDimension::Area,
        "m2a" | "m2*a" | "m²a" | "m²*a" | "m2*year" => UnitDimension::AreaTime,
        "s" | "min" | "h" | "hr" | "d" | "day" | "a" | "yr" | "year" => UnitDimension::Time,
        "kBq" | "mBq" | "TBq" => UnitDimension::Radioactivity,
        "p" => UnitDimension::Count,
        "tkm" | "t*km" => UnitDimension::FreightTransport,
        "pkm" | "p*km" => UnitDimension::PassengerTransport,
        _ => UnitDimension::Other(canonical.to_owned()),
    };
    Some(dim)
}

pub(super) fn exchange_unit_dimension(exchange: &Map<String, Value>) -> Option<UnitDimension> {
    exchange
        .get("unitName")
        .and_then(Value::as_str)
        .and_then(unit_dimension)
}

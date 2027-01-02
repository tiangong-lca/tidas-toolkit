//! Decimal signatures for comparisons, and bounded exact arithmetic for water closure.

use std::{cmp::Ordering, sync::LazyLock};

use num_bigint::BigInt;
use regex::Regex;
use serde_json::{Value, json};

use super::{ancestor, exchange_preimages, finding, rows, scalar, string, trim};

static DECIMAL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\A([+-]?)([0-9]*)(?:\.([0-9]*))?(?:[eE]([+-]?[0-9]+))?\z")
        .expect("decimal expression is valid")
});
static KG: LazyLock<Regex> = LazyLock::new(|| regex(r"\Akg\z"));
static M3: LazyLock<Regex> = LazyLock::new(|| regex(r"\A(?:m3|m³|cubic met(?:re|er)s?)\z"));
static TONNE: LazyLock<Regex> = LazyLock::new(|| regex(r"\A(?:t|tonne|tonnes)\z"));
static LITER: LazyLock<Regex> = LazyLock::new(|| regex(r"\A(?:l|litres?|liters?)\z"));
static GRAM: LazyLock<Regex> = LazyLock::new(|| regex(r"\Ag\z"));
static ANCILLARY: LazyLock<Regex> = LazyLock::new(|| {
    regex(
        r"\A(?:[kmg]?j|[kmg]?wh|wh|btu|kcal|km|m|m(?:\^?2|²)(?: ?[*·⋅×-]? ?a)?|ha|s|min|hr?|d|a|yr|kg(?: ?[*·⋅×-] ?| )km|t(?: ?[*·⋅×-] ?| )km|item\(s\)|items?|p|unit|units|piece|pieces|[kmgμu]?bq|[mμu]?ci)\z",
    )
});
static UUID_PATH: LazyLock<Regex> = LazyLock::new(|| regex("(?:UUID|identity|id)"));
static VERSION_PATH: LazyLock<Regex> = LazyLock::new(|| regex("version"));
static REFERENCE_PATH: LazyLock<Regex> =
    LazyLock::new(|| regex("(?:quantitativeReference|referenceToReferenceFlow)"));

fn regex(pattern: &str) -> Regex {
    super::compile(&format!("(?i){pattern}"))
}

#[derive(PartialEq, Eq)]
struct Signature {
    coefficient: String,
    exponent: BigInt,
}

fn signature(value: &Value) -> Option<Signature> {
    if !value.is_string() && !value.is_number() {
        return None;
    }
    let token = scalar(value);
    let captures = DECIMAL.captures(trim(&token))?;
    let integer = &captures[2];
    let fraction = captures.get(3).map_or("", |part| part.as_str());
    if integer.is_empty() && fraction.is_empty() {
        return None;
    }
    let combined = format!("{integer}{fraction}");
    let digits = combined.trim_start_matches('0');
    if digits.is_empty() {
        return Some(Signature {
            coefficient: "0".to_owned(),
            exponent: BigInt::from(0),
        });
    }
    let significant = digits.trim_end_matches('0');
    let exponent: BigInt = captures
        .get(4)
        .map_or("0", |part| part.as_str())
        .parse()
        .ok()?;
    Some(Signature {
        coefficient: format!(
            "{}{significant}",
            if &captures[1] == "-" { "-" } else { "" }
        ),
        exponent: exponent + BigInt::from(digits.len() - significant.len())
            - BigInt::from(fraction.len()),
    })
}

fn positive(value: &Value) -> Option<Signature> {
    signature(value).filter(|sig| sig.coefficient != "0" && !sig.coefficient.starts_with('-'))
}

pub(super) fn is_one(value: &Value) -> bool {
    signature(value).is_some_and(|sig| sig.coefficient == "1" && sig.exponent == BigInt::from(0))
}

pub(super) fn consistent_amount_key(row: &Value) -> Option<String> {
    if row["rawAmountInvalid"] == true || !trim(string(&row["referenceToVariable"])).is_empty() {
        return None;
    }
    let sig = match (row.get("meanAmount"), row.get("resultingAmount")) {
        (Some(mean), Some(result)) => {
            positive(mean)?;
            if super::amount_conflict(row) {
                return None;
            }
            positive(result)?
        }
        (Some(value), None) | (None, Some(value)) => positive(value)?,
        (None, None) => return None,
    };
    Some(format!("{}e{}", sig.coefficient, sig.exponent))
}

#[derive(Clone)]
struct Decimal {
    coefficient: BigInt,
    exponent: i32,
}

impl Decimal {
    fn zero() -> Self {
        Self {
            coefficient: BigInt::from(0),
            exponent: 0,
        }
    }

    fn parse(value: &Value) -> Option<Self> {
        if let Some(number) = value.as_f64()
            && value.is_number()
            && !safe_number(number)
        {
            return None;
        }
        let sig = signature(value)?;
        let exponent = i32::try_from(sig.exponent).ok()?;
        if !(-100..=100).contains(&exponent) {
            return None;
        }
        Some(Self {
            coefficient: sig.coefficient.parse().ok()?,
            exponent,
        })
    }

    fn shifted(&self, amount: i32) -> Self {
        Self {
            coefficient: self.coefficient.clone(),
            exponent: self.exponent + amount,
        }
    }

    fn align(&self, other: &Self) -> (BigInt, BigInt, i32) {
        let exponent = self.exponent.min(other.exponent);
        let left = &self.coefficient
            * BigInt::from(10).pow(
                u32::try_from(self.exponent - exponent).expect("nonnegative exponent difference"),
            );
        let right = &other.coefficient
            * BigInt::from(10).pow(
                u32::try_from(other.exponent - exponent).expect("nonnegative exponent difference"),
            );
        (left, right, exponent)
    }

    fn add(&self, other: &Self) -> Self {
        let (left, right, exponent) = self.align(other);
        Self {
            coefficient: left + right,
            exponent,
        }
    }

    fn compare(&self, other: &Self) -> Ordering {
        let (left, right, _) = self.align(other);
        left.cmp(&right)
    }

    fn near(&self, other: &Self) -> bool {
        let (left, right, _) = self.align(other);
        let difference = abs(&left - &right);
        difference * BigInt::from(10_000_000_000_u64) <= abs(left).max(abs(right))
    }

    fn text(&self) -> String {
        if self.coefficient == BigInt::from(0) {
            return "0".to_owned();
        }
        let negative = self.coefficient < BigInt::from(0);
        let mut digits = abs(self.coefficient.clone()).to_string();
        let mut exponent = self.exponent;
        while digits.ends_with('0') && digits.len() > 1 {
            digits.pop();
            exponent += 1;
        }
        let text = if exponent >= 0 {
            format!(
                "{digits}{}",
                "0".repeat(usize::try_from(exponent).expect("nonnegative exponent"))
            )
        } else {
            let shift = usize::try_from(-exponent).expect("positive decimal shift");
            if shift >= digits.len() {
                format!("0.{}{digits}", "0".repeat(shift - digits.len()))
            } else {
                let (integer, fraction) = digits.split_at(digits.len() - shift);
                format!("{integer}.{fraction}")
            }
        };
        if negative { format!("-{text}") } else { text }
    }
}

fn abs(value: BigInt) -> BigInt {
    if value < BigInt::from(0) {
        -value
    } else {
        value
    }
}

fn safe_number(number: f64) -> bool {
    number.is_finite() && (number.fract() != 0.0 || number.abs() <= 9_007_199_254_740_991.0)
}

fn format_amount(original: &Value, decimal: &Decimal) -> Option<Value> {
    if decimal.coefficient <= BigInt::from(0) {
        return None;
    }
    let text = decimal.text();
    let value = if original.is_string() {
        Value::String(text)
    } else {
        if !safe_number(original.as_f64()?) {
            return None;
        }
        let number: f64 = text.parse().ok()?;
        if !safe_number(number) || number <= 0.0 {
            return None;
        }
        // Preserve the JSON representation of integral JavaScript numbers.
        if number.fract() == 0.0 {
            Value::from(text.parse::<u64>().ok()?)
        } else {
            Value::from(number)
        }
    };
    let parsed = Decimal::parse(&value)?;
    (parsed.coefficient > BigInt::from(0) && parsed.compare(decimal) == Ordering::Equal)
        .then_some(value)
}

// Negative, malformed and variable-bound quantities all prevent closure.
enum Amount {
    Positive(Decimal),
    Zero,
    Invalid,
}

fn classify(row: &Value) -> Amount {
    if row["rawAmountInvalid"] == true || !trim(string(&row["referenceToVariable"])).is_empty() {
        return Amount::Invalid;
    }
    let value = match (row.get("meanAmount"), row.get("resultingAmount")) {
        (Some(mean), Some(result)) => match (Decimal::parse(mean), Decimal::parse(result)) {
            (Some(a), Some(b)) if a.compare(&b) == Ordering::Equal => b,
            _ => return Amount::Invalid,
        },
        (Some(raw), None) | (None, Some(raw)) => {
            let Some(value) = Decimal::parse(raw) else {
                return Amount::Invalid;
            };
            value
        }
        (None, None) => return Amount::Invalid,
    };
    match value.coefficient.cmp(&BigInt::from(0)) {
        Ordering::Greater => Amount::Positive(value),
        Ordering::Equal => Amount::Zero,
        Ordering::Less => Amount::Invalid,
    }
}

fn to_kg(unit: &str, amount: &Decimal) -> Option<Decimal> {
    let unit = trim(unit);
    if KG.is_match(unit) || LITER.is_match(unit) {
        Some(amount.clone())
    } else if M3.is_match(unit) || TONNE.is_match(unit) {
        Some(amount.shifted(3))
    } else if GRAM.is_match(unit) {
        Some(amount.shifted(-3))
    } else {
        None
    }
}

struct Water<'a> {
    input: &'a Value,
    reference: &'a Value,
    freshwater: Vec<&'a Value>,
    invalid_liquid: Vec<&'a Value>,
    freshwater_sum: Decimal,
    other_material_in: bool,
    seawater_or_brine: bool,
    positive_outputs: Vec<(&'a Value, Decimal)>,
    invalid_other_output: bool,
}

impl<'a> Water<'a> {
    fn new(input: &'a Value, reference: &'a Value) -> Self {
        Self {
            input,
            reference,
            freshwater: Vec::new(),
            invalid_liquid: Vec::new(),
            freshwater_sum: Decimal::zero(),
            other_material_in: false,
            seawater_or_brine: false,
            positive_outputs: Vec::new(),
            invalid_other_output: false,
        }
    }

    fn scan(&mut self) {
        for row in rows(&self.input["exchanges"]) {
            if row["direction"] == "Input" {
                self.scan_input(row);
            }
        }
        // Evidence lists retain the source rule's inputs-before-outputs order.
        for row in rows(&self.input["exchanges"]) {
            if row["direction"] == "Output" && !std::ptr::eq(row, self.reference) {
                match classify(row) {
                    Amount::Positive(amount) => self.positive_outputs.push((row, amount)),
                    Amount::Zero => (),
                    Amount::Invalid => {
                        self.invalid_other_output = true;
                        if row["flow"].get("liquid").is_some() {
                            self.invalid_liquid.push(row);
                        }
                    }
                }
            }
        }
    }

    fn scan_input(&mut self, row: &'a Value) {
        let unit = trim(string(&row["flow"]["unit"]));
        let liquid = row["flow"]["liquid"].as_str();
        let freshwater = liquid == Some("freshwater") && M3.is_match(unit);
        if freshwater {
            self.freshwater.push(row);
        }
        match classify(row) {
            Amount::Zero => (),
            Amount::Invalid if liquid.is_some() => self.invalid_liquid.push(row),
            Amount::Positive(amount) if freshwater => {
                self.freshwater_sum = self.freshwater_sum.add(&amount);
            }
            Amount::Positive(amount) if liquid.is_some() => {
                self.other_material_in = true;
                if matches!(liquid, Some("seawater" | "brine")) && to_kg(unit, &amount).is_some() {
                    self.seawater_or_brine = true;
                }
            }
            _ => self.other_material_in |= !ANCILLARY.is_match(unit),
        }
    }

    fn report(
        &self,
        rule: &str,
        state: &str,
        affected: &[&Value],
        detail: &str,
        operations: Vec<Value>,
        extra: Value,
    ) -> Value {
        finding(
            &self.input["subject"],
            rule,
            state,
            affected.iter().map(|row| string(&row["id"])).collect(),
            detail,
            operations,
            extra,
        )
    }

    fn review(&self, affected: &[&Value], detail: &str) -> Value {
        self.report(
            "water_intake_unclosed",
            "review_required",
            affected,
            detail,
            vec![],
            json!({}),
        )
    }

    fn isolated(&self) -> bool {
        self.input["hasUnresolvedExchanges"] != true
            && self.freshwater.len() == 1
            && self.invalid_liquid.is_empty()
            && !self.other_material_in
            && !self.invalid_other_output
            && self.positive_outputs.len() == 1
            && self.positive_outputs[0].0["flow"]["type"] == "Waste"
            && KG.is_match(trim(string(&self.positive_outputs[0].0["flow"]["unit"])))
            && self.positive_outputs[0].0["flow"]["liquid"] == "effluent"
    }

    fn scale(&self, reference_amount: &Decimal, duplicate_ids: bool) -> Option<Value> {
        if !self.isolated() {
            return None;
        }
        let feed = self.freshwater[0];
        // Isolation guarantees a single inlet. The sum excludes zero rows.
        let amount = &self.freshwater_sum;
        if amount.coefficient == BigInt::from(0) {
            return None;
        }
        let (effluent, effluent_amount) = &self.positive_outputs[0];
        let output = reference_amount.add(effluent_amount);
        let exact = amount.compare(&output) == Ordering::Equal;
        let near = !exact && amount.near(&output) && !amount.shifted(3).near(&output);
        if !exact && !near {
            return None;
        }
        let scaled = amount.shifted(-3);
        let affected = [feed, self.reference, *effluent];
        if exact
            && !duplicate_ids
            && self.identity_ok(feed)
            && let Some(operations) = self.scale_operations(feed, &scaled)
        {
            Some(self.report("water_intake_scale", "deterministic_fix_hint", &affected,
                "The recorded freshwater intake closes in kg; scale to m³ at 1,000 kg/m³ density provenance.",
                operations, json!({"structured": {
                    "density_kg_per_m3": 1000,
                    "recorded_freshwater_m3": amount.text(),
                    "closure_kg": output.text(),
                    "proposed_freshwater_m3": scaled.text(),
                }})))
        } else {
            Some(self.report("water_intake_scale", "review_required", &affected,
                "Apparent 1,000-fold freshwater volume closure detected, but exact decimal closure, IDs, preimage context, or numeric precision prevent a safe repair.",
                vec![], json!({})))
        }
    }

    fn identity_ok(&self, feed: &Value) -> bool {
        let subject = &self.input["subject"];
        let context = rows(&self.input["contextPreimages"]);
        let test_matches = |pattern: &Regex| {
            context
                .iter()
                .any(|op| op["op"] == "test" && pattern.is_match(string(&op["path"])))
        };
        !trim(string(&subject["id"])).is_empty()
            && subject["id"] != "unknown"
            && !trim(string(&subject["version"])).is_empty()
            && subject["version"] != "unknown"
            && self.input["waterClosurePreimageIncomplete"] != true
            && rows(&self.input["waterClosurePreimages"]).iter().any(|op| {
                op["op"] == "test"
                    && op["path"] != feed["pointer"]
                    && ancestor(string(&op["path"]), string(&feed["pointer"]))
            })
            && test_matches(&UUID_PATH)
            && test_matches(&VERSION_PATH)
            && test_matches(&REFERENCE_PATH)
    }

    fn scale_operations(&self, feed: &Value, scaled: &Decimal) -> Option<Vec<Value>> {
        let mut operations = rows(&self.input["contextPreimages"]).to_vec();
        operations.extend_from_slice(rows(&self.input["waterClosurePreimages"]));
        for row in rows(&self.input["exchanges"]) {
            operations.extend(exchange_preimages(row));
        }
        let mut replaced = false;
        for field in ["meanAmount", "resultingAmount"] {
            if let Some(original) = feed.get(field) {
                let value = format_amount(original, scaled)?;
                replaced = true;
                operations.push(json!({"op": "replace", "path": format!("{}/{field}", string(&feed["pointer"])), "value": value}));
            }
        }
        replaced.then_some(operations)
    }

    fn boundary_exempt(&self) -> bool {
        if self.seawater_or_brine
            || matches!(
                string(&self.input["boundary"]),
                "seawater"
                    | "biological_growth"
                    | "brine"
                    | "concentration"
                    | "refining"
                    | "high_purity"
                    | "high_energy"
            )
        {
            return true;
        }
        let text = [
            &self.input["authoredBasis"],
            &self.input["processName"],
            &self.reference["flow"]["name"],
            &self.reference["comment"],
        ]
        .into_iter()
        .filter_map(Value::as_str)
        .filter(|text| !text.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
        matches_text!(
            r"\b(?:desalinat(?:ion|ed|ing|e)?|seawater|sea\s+water|biological\s+growth|microalgae|ferment(?:ation|ing|ed)?|cultivat(?:ion|ing|ed)?|brine|concentrat(?:ion|ing|ed|or)?|refin(?:ing|ery|eries)|high[- ]purity|ultrapure|ultra[- ]pure|semiconductor|high[- ]energy)\b",
            &text
        )
    }

    fn unclosed(&self, reference_amount: &Decimal, duplicate_ids: bool) -> Option<Value> {
        if !self.invalid_liquid.is_empty()
            || (!self.freshwater.is_empty() && self.invalid_other_output)
        {
            let affected = if self.invalid_liquid.is_empty() {
                &self.freshwater
            } else {
                &self.invalid_liquid
            };
            return Some(self.review(affected,
                "Water closure cannot be verified because one or more liquid inputs or outputs have invalid, negative, conflicting, or variable-bound quantities."));
        }
        if self.freshwater.is_empty() {
            return None;
        }
        if duplicate_ids {
            return Some(self.review(&self.freshwater,
                "Water closure cannot be verified because duplicate exchange internal IDs prevent unambiguous outlet aggregation."));
        }
        let mut outlets = Decimal::zero();
        for (row, amount) in &self.positive_outputs {
            if matches!(string(&row["flow"]["liquid"]), "effluent" | "freshwater") {
                let Some(converted) = to_kg(string(&row["flow"]["unit"]), amount) else {
                    return Some(self.review(&self.freshwater,
                        "Liquid outlet carries a non-mass/non-volume unit incompatible with unit-aware water mass closure."));
                };
                outlets = outlets.add(&converted);
            }
        }
        if !self.boundary_exempt()
            && self
                .freshwater_sum
                .shifted(3)
                .compare(&outlets.add(&reference_amount.shifted(3)))
                == Ordering::Greater
        {
            Some(self.report("water_intake_unclosed", "review_required", &self.freshwater,
                "Freshwater intake exceeds 1 m³/kg product above corroborating liquid outlets without a recognized boundary exemption.",
                vec![], json!({"structured": {
                    "freshwater_m3_total": self.freshwater_sum.text(),
                    "corroborated_liquid_outlets_kg": outlets.text(),
                    "reference_kg": reference_amount.text(),
                }})))
        } else {
            None
        }
    }
}

pub(super) fn check(input: &Value, reference: &Value, duplicate_ids: bool) -> Option<Value> {
    if reference["direction"] != "Output"
        || reference["flow"]["type"] != "Product"
        || !KG.is_match(trim(string(&reference["flow"]["unit"])))
    {
        return None;
    }
    let mut water = Water::new(input, reference);
    let Amount::Positive(amount) = classify(reference) else {
        return rows(&input["exchanges"]).iter().any(|row| row["flow"].get("liquid").is_some()).then(|| {
            water.review(&[reference],
                "Water closure cannot be verified because the reference product exchange has an invalid, non-positive, conflicting, or variable-bound quantity.")
        });
    };
    water.scan();
    water
        .scale(&amount, duplicate_ids)
        .or_else(|| water.unclosed(&amount, duplicate_ids))
}

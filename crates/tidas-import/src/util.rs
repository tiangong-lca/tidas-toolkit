use std::str::FromStr;

use bigdecimal::{BigDecimal, RoundingMode};
use serde_json::{Value, json};
use uuid::Uuid;

pub(crate) fn stable_id(seed: &str) -> String {
    Uuid::new_v5(&Uuid::NAMESPACE_URL, seed.as_bytes()).to_string()
}

pub(crate) fn valid_cas_number(raw: &str) -> Option<String> {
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

pub(crate) fn parse_decimal(value: Option<&Value>) -> Option<BigDecimal> {
    match value? {
        Value::String(value) => BigDecimal::from_str(value.trim()).ok(),
        Value::Number(value) => BigDecimal::from_str(&value.to_string()).ok(),
        _ => None,
    }
}

pub(crate) fn plain_decimal_text(value: &BigDecimal) -> String {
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

pub(crate) fn extract_year_str(text: &str) -> Option<u32> {
    text.split(|character: char| !character.is_ascii_digit())
        .find(|token| token.len() == 4)
        .and_then(|token| token.parse().ok())
}

pub(crate) fn extract_year_value(value: &Value) -> Option<u64> {
    match value {
        Value::String(text) => extract_year_str(text).map(u64::from),
        Value::Number(number) => number.as_u64(),
        _ => None,
    }
}

/// Convert raw allocation weights into TIDAS `allocation` entries at 0.001% precision,
/// optionally applying Hamilton largest-remainder rounding so a closed vector sums
/// to exactly `100.000%`.
pub(crate) fn format_hamilton_allocations(
    raw_entries: Vec<(String, BigDecimal)>,
    scale_to_milli_pct: i64,
    adjust_to_100_pct: bool,
    drop_zero_entries: bool,
) -> Vec<Value> {
    if raw_entries.is_empty() {
        return Vec::new();
    }
    let scale = BigDecimal::from(scale_to_milli_pct);
    let mut milli_pct: Vec<i64> = Vec::with_capacity(raw_entries.len());
    let mut remainders: Vec<(usize, BigDecimal)> = Vec::with_capacity(raw_entries.len());

    for (idx, (_, value)) in raw_entries.iter().enumerate() {
        let exact = value * &scale;
        let rounded = exact.with_scale_round(0, RoundingMode::HalfEven);
        let rounded_i64 = rounded
            .to_string()
            .parse::<i64>()
            .unwrap_or_default()
            .max(0);
        remainders.push((idx, exact - BigDecimal::from(rounded_i64)));
        milli_pct.push(rounded_i64);
    }

    if adjust_to_100_pct {
        let total: i64 = milli_pct.iter().sum();
        let diff = 100_000 - total;
        if diff > 0 {
            remainders.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
            for step in 0..usize::try_from(diff).unwrap_or(0) {
                let target = remainders[step % remainders.len()].0;
                milli_pct[target] += 1;
            }
        } else if diff < 0 {
            remainders.sort_by(|a, b| a.1.cmp(&b.1).then_with(|| a.0.cmp(&b.0)));
            for step in 0..usize::try_from(-diff).unwrap_or(0) {
                let target = remainders[step % remainders.len()].0;
                if milli_pct[target] > 0 {
                    milli_pct[target] -= 1;
                }
            }
        }
    }

    raw_entries
        .into_iter()
        .zip(milli_pct)
        .filter(|(_, milli)| !drop_zero_entries || *milli > 0)
        .map(|((coproduct, _), milli)| {
            let pct = (BigDecimal::from(milli) / BigDecimal::from(1000))
                .with_scale_round(3, RoundingMode::HalfEven)
                .normalized()
                .to_plain_string();
            json!({
                "internalReferenceToCoProduct": coproduct,
                "allocatedFraction": pct,
            })
        })
        .collect()
}

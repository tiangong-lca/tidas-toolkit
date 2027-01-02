//! Deterministic structural inventory triage for normalized evidence and raw TIDAS documents.
//! Findings describe possible repairs. Only explicit application produces a modified document.

use std::collections::{HashMap, HashSet};

use serde_json::{Value, json};

// Use ASCII boundaries inside the regex so a failed boundary does not
// consume a candidate that overlaps the next valid match. JS whitespace
// differs from Unicode White_Space by U+FEFF and U+0085.
fn compile(pattern: &str) -> regex::Regex {
    let pattern = pattern
        .replace(r"\b", r"(?-u:\b)")
        .replace(r"\s", r"[\s\u{feff}&&[^\u{85}]]");
    regex::Regex::new(&pattern).expect("constant inventory expression")
}

macro_rules! rx {
    ($pattern:expr) => {{
        static RE: std::sync::LazyLock<regex::Regex> =
            std::sync::LazyLock::new(|| $crate::inventory_triage::compile($pattern));
        &*RE
    }};
}

// ECMAScript /iu includes two additional word characters that case-fold
// to ASCII. Only use this normalization for case-insensitive predicates.
macro_rules! matches_text {
    ($pattern:literal, $text:expr) => {{
        let re = rx!(concat!("(?i)", $pattern));
        let text: &str = $text;
        if text.contains(['ſ', '\u{212a}']) {
            re.is_match(&text.replace('ſ', "s").replace('\u{212a}', "k"))
        } else {
            re.is_match(text)
        }
    }};
}

mod flow;
mod input;
mod operations;
mod tidas;
mod water;

pub use operations::apply_inventory_triage_operations;
use operations::{ancestor, dedupe, exchange_preimages, reference_path};
pub use tidas::analyze_tidas_inventory_triage;

/// Wire contract shared with the TypeScript SDK.
pub const INVENTORY_TRIAGE_CONTRACT: &str = "inventory_triage.v1";
const REVIEW: &str = "review_required";
const FIX: &str = "deterministic_fix_hint";
const ADVISORY: &str = "advisory_log";

fn js_space(c: char) -> bool {
    c == '\u{feff}' || (c.is_whitespace() && c != '\u{85}')
}

fn trim(s: &str) -> &str {
    s.trim_matches(js_space)
}

fn string(value: &Value) -> &str {
    value.as_str().unwrap_or_default()
}

fn rows(value: &Value) -> &[Value] {
    value.as_array().map_or(&[], Vec::as_slice)
}

// JSON numbers in the SDK have binary64 semantics. Use the serializer's
// shortest round-trip digits and ECMAScript's fixed/exponential cutoffs.
fn scalar(value: &Value) -> String {
    let Some(n) = value.as_f64() else {
        return string(value).to_owned();
    };
    if n == 0.0 {
        return "0".into();
    }
    let repr = Value::from(n).to_string();
    if let Some((mantissa, exponent)) = repr.split_once('e') {
        let exp = exponent.parse::<i32>().expect("serialized exponent");
        if !(-6..21).contains(&exp) {
            return format!("{mantissa}e{exp:+}");
        }
        let digits = mantissa.trim_start_matches('-').replace('.', "");
        let point = exp + 1;
        let sign = if n < 0.0 { "-" } else { "" };
        if point <= 0 {
            return format!(
                "{sign}0.{}{digits}",
                "0".repeat((-point).unsigned_abs() as usize)
            );
        }
        let point = point.unsigned_abs() as usize;
        if point >= digits.len() {
            return format!("{sign}{digits}{}", "0".repeat(point - digits.len()));
        }
        return format!("{sign}{}.{}", &digits[..point], &digits[point..]);
    }
    repr.strip_suffix(".0").unwrap_or(&repr).to_owned()
}

// The conflict helper expects untrimmed amounts. Apply the SDK's whitespace
// rule to the variable and its numeric spelling to JSON numbers first.
fn amount_conflict(row: &Value) -> bool {
    if !trim(string(&row["referenceToVariable"])).is_empty() {
        return false;
    }
    let (Some(mean), Some(result)) = (row.get("meanAmount"), row.get("resultingAmount")) else {
        return false;
    };
    let mean_number = mean.is_number().then(|| Value::String(scalar(mean)));
    let result_number = result.is_number().then(|| Value::String(scalar(result)));
    crate::flow_reference_name::find_process_exchange_amount_conflict(
        Some(mean_number.as_ref().unwrap_or(mean)),
        Some(result_number.as_ref().unwrap_or(result)),
        None,
    )
    .is_some()
}

fn key(id: &str, version: &str) -> String {
    format!("{}@{}", trim(id).to_lowercase(), trim(version))
}

fn flow_key(flow: &Value) -> String {
    key(
        string(&flow["subject"]["id"]),
        string(&flow["subject"]["version"]),
    )
}

fn finding(
    subject: &Value,
    rule: &str,
    state: &str,
    ids: Vec<&str>,
    detail: &str,
    ops: Vec<Value>,
    mut extra: Value,
) -> Value {
    extra["exchange_ids"] = Value::Array(ids.into_iter().map(Value::from).collect());
    extra["detail"] = Value::from(detail);
    let mut item = json!({"rule":rule,"state":state,"subject":subject});
    item["evidence"] = extra;
    item["operations"] = Value::Array(dedupe(ops));
    item
}

fn report(subject: &Value, findings: Vec<Value>) -> Value {
    let state = [REVIEW, FIX, ADVISORY]
        .into_iter()
        .find(|&s| findings.iter().any(|f| f["state"] == s))
        .unwrap_or("pass");
    let mut result = json!({"contract":INVENTORY_TRIAGE_CONTRACT,"subject":subject,"state":state});
    result["findings"] = Value::Array(findings);
    result
}

fn reference<'a>(input: &'a Value, findings: &mut Vec<Value>) -> Option<&'a Value> {
    if input["referenceMode"] == "non_flow" {
        return None;
    }
    let subject = &input["subject"];
    let refs: Vec<_> = rows(&input["exchanges"])
        .iter()
        .filter(|r| r["id"] == input["referenceId"])
        .collect();
    if input["referenceAmbiguous"] == true || refs.len() > 1 {
        findings.push(finding(
            subject,
            "reference_unresolved",
            REVIEW,
            refs.iter().map(|r| string(&r["id"])).collect(),
            "Multiple exchanges share the declared quantitative reference internal ID.",
            vec![],
            json!({}),
        ));
        return None;
    }
    let Some(&row) = refs.first() else {
        findings.push(finding(
            subject,
            "reference_unresolved",
            ADVISORY,
            vec![],
            "A unique quantitative reference exchange is required.",
            vec![],
            json!({}),
        ));
        return None;
    };
    let kind = string(&row["flow"]["type"]);
    let direction = string(&row["direction"]);
    let violation = match (kind, direction) {
        ("Elementary", _) => Some((
            "elementary_reference_policy",
            "An elementary quantitative reference requires an explicit modeling policy.",
        )),
        ("Product", "Input") | ("Waste", "Output") => Some((
            "reference_direction_conflict",
            "The reference exchange direction conflicts with the ordinary Product/Output or Waste/Input provider contract.",
        )),
        _ => None,
    };
    if let Some((rule, detail)) = violation {
        let evidence = json!({
            "reference_exchange": row["id"],
            "structured": {"flow_type": kind, "direction": direction}
        });
        findings.push(finding(
            subject,
            rule,
            REVIEW,
            vec![string(&row["id"])],
            detail,
            vec![],
            evidence,
        ));
    } else if let Some(f) = flow::freight(input, row) {
        findings.push(f);
    }
    Some(row)
}

fn reagent(subject: &Value, row: &Value) -> Option<Value> {
    let compartment = string(&row["flow"]["compartment"]);
    if row["direction"] == "Input"
        && matches!(
            compartment,
            "emission" | "upper_air" | "standard_air" | "indoor_air"
        )
        && (row["roleConflict"] == "reagent_on_emission"
            || matches_text!(
                r"\b(?:reagent|solvent|consumed\s+as|reactant|feedstock)\b",
                string(&row["comment"])
            ))
    {
        return Some(finding(
            subject,
            "reagent_on_emission_interface",
            REVIEW,
            vec![string(&row["id"])],
            "Exchange records reagent/solvent consumption on an elementary emission interface; retain Input direction until technosphere flow identity is resolved.",
            vec![],
            json!({"structured":{"direction":"Input","compartment":compartment}}),
        ));
    }
    None
}

fn clear_release(input: &Value, row: &Value) -> bool {
    let comment = string(&row["comment"]);
    row["releaseContext"] == "ground_clear"
        || (row["releaseContext"] != "uncertain"
            && input["activity"] == "ground"
            && matches_text!(
                r"\b(?:emission|emissions|released|stack|ground[- ]level)\b",
                comment
            )
            && !matches_text!(
                r"\b(?:collected\s+dust|unknown\s+medium|medium\s+unknown|uncertain|unknown|unverified|captured|possibly|maybe|not\s+released|no\s+emission|unspecified\s+compartment)\b",
                comment
            ))
}

fn particulate(
    input: &Value,
    candidates: Vec<&Value>,
    occupied: &HashSet<String>,
    findings: &mut Vec<Value>,
) {
    let mut targets: HashMap<&str, Vec<&Value>> = HashMap::new();
    for candidate in rows(&input["standardAir"]) {
        let flow = &candidate["flow"];
        if flow["type"] == "Elementary"
            && flow["compartment"] == "standard_air"
            && matches_text!(r"^kg$", trim(string(&flow["unit"])))
        {
            targets
                .entry(string(&flow["particle"]))
                .or_default()
                .push(candidate);
        }
    }
    let mut claims = HashMap::new();
    let mut proposals = Vec::new();
    for row in candidates {
        let particle = string(&row["flow"]["particle"]);
        let compatible = targets
            .get(particle)
            .filter(|_| matches_text!(r"^kg$", trim(string(&row["flow"]["unit"]))))
            .map_or(&[][..], Vec::as_slice);
        let target = if let [candidate] = compatible {
            let key = flow_key(&candidate["flow"]);
            *claims.entry(key.clone()).or_insert(0) += 1;
            Some((candidate, key))
        } else {
            None
        };
        proposals.push((row, particle, target, compatible.len()));
    }
    for (row, particle, target, count) in proposals {
        let clear = clear_release(input, row);
        let duplicate = target
            .as_ref()
            .is_some_and(|(_, key)| occupied.contains(key));
        let contended = target.as_ref().is_some_and(|(_, key)| claims[key] > 1);
        let ids = vec![string(&row["id"])];
        let rule = "ground_particulate_compartment";
        if let Some((candidate, _)) = target
            && clear
            && !duplicate
            && !contended
        {
            let mut ops = rows(&input["contextPreimages"]).to_vec();
            ops.extend(exchange_preimages(row));
            ops.push(
                json!({"op":"replace","path":reference_path(row),"value":candidate["reference"]}),
            );
            let detail = format!(
                "Remap upper-atmosphere {particle} emission to the unique compatible standard-air target."
            );
            let evidence = json!({"structured": {
                "particle": particle, "from_compartment": "upper_air",
                "to_flow": candidate["flow"]["subject"]
            }});
            findings.push(finding(
                &input["subject"],
                rule,
                FIX,
                ids,
                &detail,
                ops,
                evidence,
            ));
        } else {
            let detail = if duplicate || contended {
                "Compatible standard-air particulate flow is already occupied or claimed by multiple exchanges; confirm merge/retention manually."
            } else {
                "Confirm release compartment, particle size, and a unique unused standard-air target reference."
            };
            let evidence = json!({"structured": {
                "particle": particle, "compatible_candidates": count,
                "duplicate_target": duplicate, "target_contended": contended,
                "clear_ground_release": clear
            }});
            findings.push(finding(
                &input["subject"],
                rule,
                REVIEW,
                ids,
                detail,
                vec![],
                evidence,
            ));
        }
    }
}

#[derive(Default)]
struct Land<'a> {
    from: HashMap<String, Vec<&'a Value>>,
    to: HashMap<String, Vec<&'a Value>>,
    order: Vec<String>,
}

impl<'a> Land<'a> {
    fn collect(&mut self, row: &'a Value) {
        let flow = &row["flow"];
        if row["direction"] != "Input"
            || !matches_text!(r"^m(?:\^?2|²)$", trim(string(&flow["unit"])))
        {
            return;
        }
        let Some(area) = water::consistent_amount_key(row) else {
            return;
        };
        if flow["land"] == "From" {
            self.from.entry(area).or_default().push(row);
        } else if flow["land"] == "To" && flow["characterizedDirection"] == "Output" {
            if !self.to.contains_key(&area) {
                self.order.push(area.clone());
            }
            self.to.entry(area).or_default().push(row);
        }
    }

    fn resolve(&self, input: &Value, findings: &mut Vec<Value>) {
        for area in &self.order {
            let Some(from) = self.from.get(area) else {
                continue;
            };
            let to = &self.to[area];
            for row in to {
                let rule = "land_destination_direction";
                let mut ids = vec![string(&row["id"])];
                ids.extend(from.iter().map(|f| string(&f["id"])));
                if from.len() == 1 && to.len() == 1 {
                    let partner = from[0];
                    let mut ops = rows(&input["contextPreimages"]).to_vec();
                    ops.extend(exchange_preimages(partner));
                    ops.extend(exchange_preimages(row));
                    let path = format!("{}/exchangeDirection", string(&row["pointer"]));
                    ops.push(json!({"op":"replace","path":path,"value":"Output"}));
                    let detail = "A unique equal-area land transformation From input determines the characterized Output direction of the paired To exchange.";
                    let evidence = json!({"structured":{
                        "from_exchange":partner["id"], "to_exchange":row["id"],
                        "characterized_direction":"Output"
                    }});
                    findings.push(finding(
                        &input["subject"],
                        rule,
                        FIX,
                        ids,
                        detail,
                        ops,
                        evidence,
                    ));
                } else {
                    let detail = "Equal-area land transformation From/To pairing is not reciprocally one-to-one; review manually without writing.";
                    let evidence = json!({"structured":{
                        "matching_from_count":from.len(),"matching_to_count":to.len()
                    }});
                    findings.push(finding(
                        &input["subject"],
                        rule,
                        REVIEW,
                        ids,
                        detail,
                        vec![],
                        evidence,
                    ));
                }
            }
        }
    }
}

fn uses(exchanges: &[Value]) -> HashMap<String, Vec<&Value>> {
    let mut grouped = HashMap::<_, Vec<_>>::new();
    for row in exchanges {
        grouped.entry(flow_key(&row["flow"])).or_default().push(row);
    }
    grouped
}

fn analyze(input: &Value, extra: Vec<Value>) -> Value {
    let subject = &input["subject"];
    let mut findings = vec![];
    let other = uses(rows(&input["otherFlowUses"]));
    if subject["kind"] == "flow" {
        let flow = &input["flow"];
        flow::check(
            input,
            flow,
            &[],
            other.get(&flow_key(flow)).map_or(&[], Vec::as_slice),
            &mut findings,
        );
    } else {
        let reference = reference(input, &mut findings);
        let exchanges = rows(&input["exchanges"]);
        let grouped = uses(exchanges);
        let mut occupied: HashSet<_> = rows(&input["occupiedOutputFlowKeys"])
            .iter()
            .map(|k| string(k).to_lowercase())
            .collect();
        let mut ids = HashSet::new();
        let mut duplicate = !rows(&input["duplicateExchangeIds"]).is_empty();
        let mut pm = Vec::new();
        let mut land = Land::default();
        for row in exchanges {
            duplicate |= !ids.insert(string(&row["id"]));
            let flow = &row["flow"];
            let key = flow_key(flow);
            let matching = &grouped[&key];
            if std::ptr::eq(matching[0], row) {
                flow::check(
                    input,
                    flow,
                    matching,
                    other.get(&key).map_or(&[], Vec::as_slice),
                    &mut findings,
                );
            }
            if row["direction"] == "Output" {
                occupied.insert(key);
            }
            if reference.is_some_and(|r| std::ptr::eq(row, r)) || flow["type"] != "Elementary" {
                continue;
            }
            if let Some(f) = reagent(subject, row) {
                findings.push(f);
            } else if row["direction"] == "Output"
                && flow["compartment"] == "upper_air"
                && flow.get("particle").is_some()
                && input["activity"] != "aviation"
            {
                pm.push(row);
            } else if flow["compartment"] == "land_transformation" && matching.len() == 1 {
                land.collect(row);
            }
        }
        particulate(input, pm, &occupied, &mut findings);
        land.resolve(input, &mut findings);
        if let Some(r) = reference
            && let Some(f) = water::check(input, r, duplicate)
        {
            findings.push(f);
        }
    }
    findings.extend(extra);
    report(subject, findings)
}

/// Analyze a normalized process or flow. Malformed input returns a contract
/// error. Unresolved inventory evidence is represented in the report.
pub fn analyze_inventory_triage(input: &Value) -> Result<Value, String> {
    input::normalized(input)?;
    Ok(analyze(input, vec![]))
}

//! Pure allocation/reference consumer policy. No I/O and no authored-data mutation.
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

pub const PROCESS_SEMANTIC_PROFILE: &str = "tidas.process-allocation-reference.v1";
pub const ALLOCATION_SUM_TOLERANCE: f64 = 0.001_000_000_1;

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExactFlowEvidence {
    pub uuid: String,
    pub version: String,
    pub r#type: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub content_hash: Option<String>,
}

/// Pre-indexed flow evidence for O(1) allocation target lookups across many processes.
#[derive(Debug, Default)]
pub struct ExactFlowIndex<'a> {
    by_uuid_version: HashMap<(String, &'a str), Vec<&'a ExactFlowEvidence>>,
    uuids: HashSet<String>,
}

impl<'a> ExactFlowIndex<'a> {
    #[must_use]
    pub fn new(flows: &'a [ExactFlowEvidence]) -> Self {
        let mut by_uuid_version: HashMap<(String, &'a str), Vec<&'a ExactFlowEvidence>> =
            HashMap::with_capacity(flows.len());
        let mut uuids = HashSet::with_capacity(flows.len());
        for flow in flows {
            let uuid_lower = flow.uuid.to_ascii_lowercase();
            uuids.insert(uuid_lower.clone());
            by_uuid_version
                .entry((uuid_lower, flow.version.as_str()))
                .or_default()
                .push(flow);
        }
        Self {
            by_uuid_version,
            uuids,
        }
    }

    fn lookup(&self, uuid: &str, version: &str) -> (&'static str, &'static str) {
        let uuid_lower = uuid.to_ascii_lowercase();
        if let Some(found) = self.by_uuid_version.get(&(uuid_lower.clone(), version)) {
            if found.len() > 1 {
                ("unresolved", "allocation_flow_evidence_ambiguous")
            } else if let Some(flow) = found.first() {
                match flow.r#type.as_str() {
                    "Product flow" | "Waste flow" => ("passed", ""),
                    "Elementary flow" | "Other flow" => {
                        ("invalid", "allocation_target_flow_type_invalid")
                    }
                    _ => ("unresolved", "allocation_flow_evidence_invalid"),
                }
            } else {
                ("unresolved", "allocation_flow_evidence_unavailable")
            }
        } else if self.uuids.contains(&uuid_lower) {
            ("unresolved", "allocation_flow_version_mismatch")
        } else {
            ("unresolved", "allocation_flow_evidence_unavailable")
        }
    }
}

/// JSON-compatible analysis shared with the TypeScript SDK conformance contract.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProcessSemanticAnalysis {
    pub profile: &'static str,
    pub tolerance: f64,
    pub complete: bool,
    pub valid: bool,
    pub coverage: Vec<Value>,
    pub validation_issues: Vec<Value>,
    pub reference: Value,
    pub interpretations: Vec<Value>,
}
impl ProcessSemanticAnalysis {
    fn check(&mut self, name: &str, path: &[Value], status: &str, code: &str, params: Value) {
        self.coverage
            .push(json!({"check":name,"path":path,"status":status}));
        if status == "unresolved" {
            self.complete = false;
        }
        if status == "invalid" || status == "unresolved" {
            self.valid = false;
            let mut issue = json!({"code":code,"path":path,"severity":"error","message":code,"rawCode":"process_semantics"});
            issue
                .as_object_mut()
                .expect("issue is an object")
                .insert("params".to_owned(), params);
            self.validation_issues.push(issue);
        }
    }
}
fn path(base: &[Value], field: &str) -> Vec<Value> {
    let mut p = base.to_vec();
    p.push(json!(field));
    p
}
fn entries<'a>(value: &'a Value, base: &[Value]) -> Vec<(&'a Value, Vec<Value>)> {
    match value {
        Value::Null => vec![],
        Value::Array(a) => a
            .iter()
            .enumerate()
            .map(|(i, v)| {
                let mut p = base.to_vec();
                p.push(json!(i));
                (v, p)
            })
            .collect(),
        _ => vec![(value, base.to_vec())],
    }
}
fn id(value: &Value) -> Option<String> {
    if let Some(s) = value.as_str()
        && !s.is_empty()
        && s.len() <= 6
        && (s == "0" || !s.starts_with('0'))
        && s.bytes().all(|b| b.is_ascii_digit())
    {
        return Some(s.to_owned());
    }
    value
        .as_f64()
        .filter(|n| {
            n.is_finite()
                && (0.0..=999_999.0).contains(n)
                && n.fract().abs().to_bits() == 0.0_f64.to_bits()
        })
        .map(|n| format!("{:.0}", n.abs()))
}
fn decimal(s: &str) -> bool {
    let s = s.strip_prefix(['+', '-']).unwrap_or(s);
    let mut exp = s.split(['e', 'E']);
    let mantissa = exp.next().unwrap_or("");
    if let Some(e) = exp.next() {
        let e = e.strip_prefix(['+', '-']).unwrap_or(e);
        if e.is_empty() || !e.bytes().all(|b| b.is_ascii_digit()) {
            return false;
        }
    }
    if exp.next().is_some() {
        return false;
    }
    let mut dot = false;
    let mut digits = 0;
    for b in mantissa.bytes() {
        if b == b'.' && !dot {
            dot = true;
        } else if b.is_ascii_digit() {
            digits += 1;
        } else {
            return false;
        }
    }
    digits > 0
}
fn fraction(value: &Value) -> Option<f64> {
    let n = if let Some(n) = value.as_f64() {
        n
    } else {
        let s = value.as_str()?.trim();
        if !decimal(s) {
            return None;
        }
        s.parse::<f64>().ok()?
    };
    (n.is_finite() && (0.0..=100.0).contains(&n)).then_some(n)
}
fn legacy_fraction(value: &Value) -> Option<f64> {
    if let Some(text) = value.as_str() {
        let text = text.trim();
        fraction(&json!(text.strip_suffix('%').unwrap_or(text).trim()))
    } else {
        fraction(value)
    }
}
fn coefficients(ids: &[String], value: impl Fn(&str) -> f64) -> Value {
    json!(
        ids.iter()
            .map(|id| json!({"referenceId":id,"coefficient":value(id)}))
            .collect::<Vec<_>>()
    )
}

/// Caller supplies exact, bounded Flow evidence. Missing evidence never passes applicable checks.
#[must_use]
pub fn analyze_process_semantics(
    process: &Value,
    flows: &[ExactFlowEvidence],
) -> ProcessSemanticAnalysis {
    let index = ExactFlowIndex::new(flows);
    analyze_process_semantics_indexed(process, &index)
}

/// Variant of [`analyze_process_semantics`] reusing a pre-built [`ExactFlowIndex`] across processes.
#[must_use]
pub fn analyze_process_semantics_indexed(
    process: &Value,
    flow_index: &ExactFlowIndex<'_>,
) -> ProcessSemanticAnalysis {
    analyze_process_semantics_core(process, flow_index, true)
}

/// Validation-only variant that omits unused `interpretations` projections while
/// producing identical `complete`, `valid`, `coverage`, `validation_issues`, and `reference`.
#[must_use]
pub(crate) fn validate_process_semantics_indexed(
    process: &Value,
    flow_index: &ExactFlowIndex<'_>,
) -> ProcessSemanticAnalysis {
    analyze_process_semantics_core(process, flow_index, false)
}

struct LegacyAllocation {
    interpretation_index: usize,
    fraction: f64,
    path: Vec<Value>,
    direction: String,
    raw_fraction: Value,
}

fn analyze_process_semantics_core(
    process: &Value,
    flow_index: &ExactFlowIndex<'_>,
    include_interpretations: bool,
) -> ProcessSemanticAnalysis {
    let mut r = ProcessSemanticAnalysis {
        profile: PROCESS_SEMANTIC_PROFILE,
        tolerance: ALLOCATION_SUM_TOLERANCE,
        complete: true,
        valid: true,
        coverage: vec![],
        validation_issues: vec![],
        reference: json!({"type":"","ids":[],"calculationApplicability":"unsupported"}),
        interpretations: vec![],
    };
    let dataset = &process["processDataSet"];
    let ex_path = vec![
        json!("processDataSet"),
        json!("exchanges"),
        json!("exchange"),
    ];
    let exchanges = entries(&dataset["exchanges"]["exchange"], &ex_path);
    let indexed = index_exchanges(&exchanges, &mut r);
    let ids = validate_quantitative_reference(dataset, &indexed, &mut r);
    let (legacy, explicit_count) = validate_exchange_allocations(
        &exchanges,
        &indexed,
        &ids,
        flow_index,
        include_interpretations,
        &mut r,
    );
    if !legacy.is_empty() {
        validate_legacy_allocations(
            &legacy,
            explicit_count,
            &ids,
            include_interpretations,
            &mut r,
        );
    }
    if !r
        .coverage
        .iter()
        .any(|c| c["check"] == "allocation-target-type")
    {
        r.check(
            "allocation-target-type",
            &ex_path,
            "not-applicable",
            "",
            json!({}),
        );
    }
    r
}

fn index_exchanges(
    exchanges: &[(&Value, Vec<Value>)],
    r: &mut ProcessSemanticAnalysis,
) -> BTreeMap<String, Vec<usize>> {
    let mut indexed: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (i, (ex, p)) in exchanges.iter().enumerate() {
        if let Some(key) = id(&ex["@dataSetInternalID"]) {
            indexed.entry(key).or_default().push(i);
        } else {
            r.check(
                "exchange-identity",
                &path(p, "@dataSetInternalID"),
                "invalid",
                "exchange_internal_id_invalid",
                json!({}),
            );
        }
    }
    // Declaration order is shared with JS Map insertion order.
    let mut recorded = BTreeSet::new();
    for (ex, _) in exchanges {
        if let Some(key) = id(&ex["@dataSetInternalID"])
            && recorded.insert(key.clone())
        {
            let matches = &indexed[&key];
            for i in matches {
                r.check(
                    "exchange-identity",
                    &path(&exchanges[*i].1, "@dataSetInternalID"),
                    if matches.len() == 1 {
                        "passed"
                    } else {
                        "invalid"
                    },
                    "exchange_internal_id_ambiguous",
                    json!({"id":key}),
                );
            }
        }
    }
    indexed
}

fn validate_quantitative_reference(
    dataset: &Value,
    indexed: &BTreeMap<String, Vec<usize>>,
    r: &mut ProcessSemanticAnalysis,
) -> Vec<String> {
    let qr_path = vec![
        json!("processDataSet"),
        json!("processInformation"),
        json!("quantitativeReference"),
    ];
    let qr = &dataset["processInformation"]["quantitativeReference"];
    let qr_type = qr["@type"].as_str().unwrap_or("");
    r.reference["type"] = json!(qr_type);
    let mut ids = vec![];
    if qr_type == "Reference flow(s)" {
        let refs = entries(
            &qr["referenceToReferenceFlow"],
            &path(&qr_path, "referenceToReferenceFlow"),
        );
        let mut seen = BTreeSet::new();
        let mut valid = true;
        if refs.is_empty() {
            valid = false;
            r.check(
                "quantitative-reference",
                &path(&qr_path, "referenceToReferenceFlow"),
                "invalid",
                "quantitative_reference_missing",
                json!({}),
            );
        }
        for (v, p) in &refs {
            let key = id(v);
            let matches = key
                .as_ref()
                .and_then(|k| indexed.get(k))
                .map_or(0, Vec::len);
            let code = match key.as_ref() {
                None => "quantitative_reference_invalid",
                Some(k) if seen.contains(k) => "quantitative_reference_duplicate",
                _ if matches == 0 => "quantitative_reference_missing",
                _ if matches > 1 => "quantitative_reference_ambiguous",
                _ => "",
            };
            r.check(
                "quantitative-reference",
                p,
                if code.is_empty() {
                    "passed"
                } else {
                    valid = false;
                    "invalid"
                },
                code,
                json!({}),
            );
            if let Some(k) = key {
                seen.insert(k.clone());
                ids.push(k);
            }
        }
        if refs.len() == 1 && valid {
            r.reference["calculationApplicability"] = json!("single-reference");
        }
    } else if ["Functional unit", "Other parameter", "Production period"].contains(&qr_type) {
        let texts = entries(
            &qr["functionalUnitOrOther"],
            &path(&qr_path, "functionalUnitOrOther"),
        );
        let valid = !texts.is_empty()
            && texts.iter().all(|(v, _)| {
                v["@xml:lang"].as_str().is_some()
                    && v["#text"].as_str().is_some_and(|s| !s.trim().is_empty())
            });
        r.check(
            "quantitative-reference",
            &path(&qr_path, "functionalUnitOrOther"),
            if valid { "passed" } else { "invalid" },
            "quantitative_reference_basis_missing",
            json!({}),
        );
    } else {
        r.check(
            "quantitative-reference",
            &path(&qr_path, "@type"),
            "invalid",
            "quantitative_reference_type_invalid",
            json!({}),
        );
    }
    r.reference["ids"] = json!(ids);
    ids
}

fn validate_exchange_allocations(
    exchanges: &[(&Value, Vec<Value>)],
    indexed: &BTreeMap<String, Vec<usize>>,
    ids: &[String],
    flow_index: &ExactFlowIndex<'_>,
    include_interpretations: bool,
    r: &mut ProcessSemanticAnalysis,
) -> (Vec<LegacyAllocation>, usize) {
    let mut legacy = vec![];
    let mut explicit_count = 0;
    for (ex, p) in exchanges {
        let key = id(&ex["@dataSetInternalID"]).unwrap_or_default();
        let raw = &ex["allocations"]["allocation"];
        let ap = path(&path(p, "allocations"), "allocation");
        let mut interpretation = include_interpretations
            .then(|| json!({"exchangeId":key,"mode":"invalid","coefficients":[]}));
        if ex.get("allocations").is_none() || raw.as_object().is_some_and(serde_json::Map::is_empty)
        {
            if let Some(interp) = interpretation.as_mut() {
                interp["mode"] = json!(if ex.get("allocations").is_none() {
                    "undeclared"
                } else {
                    "legacy-scalar-empty"
                });
                interp["coefficients"] = coefficients(ids, |_| 1.0);
            }
            r.check("allocation-vector", &ap, "not-applicable", "", json!({}));
            if let Some(interp) = interpretation {
                r.interpretations.push(interp);
            }
            continue;
        }
        let allocations = entries(raw, &ap);
        if allocations.is_empty()
            || allocations
                .iter()
                .any(|(v, _)| v.as_object().is_none_or(serde_json::Map::is_empty))
        {
            r.check(
                "allocation-vector",
                &ap,
                "invalid",
                "allocation_vector_malformed",
                json!({}),
            );
            if let Some(interp) = interpretation {
                r.interpretations.push(interp);
            }
            continue;
        }
        let targeted = allocations
            .iter()
            .filter(|(v, _)| v.get("@internalReferenceToCoProduct").is_some())
            .count();
        if targeted > 0 && targeted != allocations.len() {
            r.check(
                "allocation-vector",
                &ap,
                "invalid",
                "allocation_mixed_modes",
                json!({}),
            );
            if let Some(interp) = interpretation {
                r.interpretations.push(interp);
            }
            continue;
        }
        if targeted == 0 {
            record_targetless_allocation(&allocations, &ap, ex, &mut legacy, r);
            if let Some(interp) = interpretation {
                r.interpretations.push(interp);
            }
            continue;
        }
        explicit_count += 1;
        validate_explicit_allocation_vector(
            &allocations,
            &ap,
            exchanges,
            indexed,
            ids,
            flow_index,
            interpretation.as_mut(),
            r,
        );
        if let Some(interp) = interpretation {
            r.interpretations.push(interp);
        }
    }
    (legacy, explicit_count)
}

fn record_targetless_allocation(
    allocations: &[(&Value, Vec<Value>)],
    ap: &[Value],
    ex: &Value,
    legacy: &mut Vec<LegacyAllocation>,
    r: &mut ProcessSemanticAnalysis,
) {
    if allocations.len() != 1 {
        r.check(
            "allocation-vector",
            ap,
            "invalid",
            "allocation_targetless_malformed",
            json!({}),
        );
    } else if let Some(n) = legacy_fraction(&allocations[0].0["@allocatedFraction"]) {
        legacy.push(LegacyAllocation {
            interpretation_index: r.interpretations.len(),
            fraction: n,
            path: ap.to_vec(),
            direction: ex["exchangeDirection"].as_str().unwrap_or("").to_owned(),
            raw_fraction: allocations[0].0["@allocatedFraction"].clone(),
        });
    } else {
        r.check(
            "allocation-fraction",
            &path(&allocations[0].1, "@allocatedFraction"),
            "invalid",
            "allocation_fraction_invalid",
            json!({}),
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn validate_explicit_allocation_vector(
    allocations: &[(&Value, Vec<Value>)],
    ap: &[Value],
    exchanges: &[(&Value, Vec<Value>)],
    indexed: &BTreeMap<String, Vec<usize>>,
    ids: &[String],
    flow_index: &ExactFlowIndex<'_>,
    interpretation: Option<&mut Value>,
    r: &mut ProcessSemanticAnalysis,
) {
    let mut seen = BTreeSet::new();
    let mut amounts = BTreeMap::new();
    let mut total = 0.0;
    let mut fractions_valid = true;
    let initial = r.validation_issues.len();
    for (a, p) in allocations {
        let target = id(&a["@internalReferenceToCoProduct"]);
        let tp = path(p, "@internalReferenceToCoProduct");
        let matches = target.as_ref().and_then(|t| indexed.get(t));
        let count = matches.map_or(0, Vec::len);
        let code = match target.as_ref() {
            None => "allocation_target_id_invalid",
            Some(t) if seen.contains(t) => "allocation_target_duplicate",
            _ if count == 0 => "allocation_coproduct_reference_missing",
            _ if count > 1 => "allocation_target_ambiguous",
            _ => "",
        };
        r.check(
            "allocation-target",
            &tp,
            if code.is_empty() { "passed" } else { "invalid" },
            code,
            json!({}),
        );
        if let Some(t) = &target {
            seen.insert(t.clone());
        }
        if count == 1 {
            let target_ex = exchanges[matches.unwrap()[0]].0;
            let direction = target_ex["exchangeDirection"].as_str().unwrap_or("");
            r.check(
                "allocation-target-direction",
                &tp,
                if ["Input", "Output"].contains(&direction) {
                    "passed"
                } else {
                    "invalid"
                },
                "allocation_target_direction_invalid",
                json!({}),
            );
            let reference = &target_ex["referenceToFlowDataSet"];
            let (status, code) = match (
                reference["@refObjectId"].as_str(),
                reference["@version"].as_str(),
            ) {
                (Some(uuid), Some(version)) if !uuid.is_empty() && !version.is_empty() => {
                    flow_index.lookup(uuid, version)
                }
                _ => ("unresolved", "allocation_flow_reference_inexact"),
            };
            r.check("allocation-target-type", &tp, status, code, json!({}));
        }
        let n = fraction(&a["@allocatedFraction"]);
        r.check(
            "allocation-fraction",
            &path(p, "@allocatedFraction"),
            if n.is_some() { "passed" } else { "invalid" },
            "allocation_fraction_invalid",
            json!({}),
        );
        if let Some(n) = n {
            total += n;
            if let Some(t) = target {
                amounts.insert(t, n / 100.0);
            }
        } else {
            fractions_valid = false;
        }
    }
    if fractions_valid {
        r.check(
            "allocation-vector",
            ap,
            if (total - 100.0).abs() <= ALLOCATION_SUM_TOLERANCE {
                "passed"
            } else {
                "invalid"
            },
            "allocation_vector_sum_invalid",
            json!({"sum":total}),
        );
    }
    if r.validation_issues.len() == initial
        && let Some(interp) = interpretation
    {
        interp["mode"] = json!("explicit-vector");
        interp["allocations"] = json!(
            allocations
                .iter()
                .map(|(a, _)| {
                    json!({
                        "targetId": id(&a["@internalReferenceToCoProduct"]).unwrap(),
                        "fraction": fraction(&a["@allocatedFraction"]).unwrap(),
                    })
                })
                .collect::<Vec<_>>()
        );
        interp["coefficients"] = coefficients(ids, |id| amounts.get(id).copied().unwrap_or(0.0));
    }
}

fn validate_legacy_allocations(
    legacy: &[LegacyAllocation],
    explicit_count: usize,
    ids: &[String],
    include_interpretations: bool,
    r: &mut ProcessSemanticAnalysis,
) {
    let output_shares = legacy.iter().any(|l| l.direction == "Output");
    let mixed =
        explicit_count > 0 || (output_shares && legacy.iter().any(|l| l.direction != "Output"));
    let sum = legacy.iter().map(|l| l.fraction).sum::<f64>();
    let shares = if include_interpretations {
        legacy
            .iter()
            .map(|l| {
                json!({
                    "targetId": r.interpretations[l.interpretation_index]["exchangeId"],
                    "fraction": l.fraction,
                })
            })
            .collect::<Vec<_>>()
    } else {
        Vec::new()
    };
    let mut accepted_process_mode = true;
    for entry in legacy {
        let unique_reference = r.reference["calculationApplicability"] == "single-reference";
        let full = entry.fraction.to_bits() == 100.0_f64.to_bits()
            && entry
                .raw_fraction
                .as_str()
                .is_none_or(|s| !s.contains('%') || s.trim() == "100%");
        let code = if mixed {
            "allocation_mixed_modes"
        } else if output_shares {
            if (sum - 100.0).abs() <= ALLOCATION_SUM_TOLERANCE {
                ""
            } else {
                "allocation_legacy_sum_invalid"
            }
        } else if !unique_reference {
            "allocation_legacy_reference_ambiguous"
        } else if !full {
            "allocation_legacy_full_invalid"
        } else {
            ""
        };
        let accepted = code.is_empty();
        accepted_process_mode &= accepted;
        r.check(
            "allocation-legacy",
            &entry.path,
            if accepted { "passed" } else { "invalid" },
            code,
            json!({"sum":if output_shares {sum} else {entry.fraction}}),
        );
        if include_interpretations && accepted && !output_shares {
            r.interpretations[entry.interpretation_index]["mode"] = json!("legacy-targetless-full");
            r.interpretations[entry.interpretation_index]["coefficients"] =
                coefficients(ids, |_| 1.0);
            r.interpretations[entry.interpretation_index]["allocations"] =
                json!([{"targetId":ids[0],"fraction":100}]);
        }
    }
    if include_interpretations && output_shares && accepted_process_mode {
        let share_by_target: HashMap<&str, f64> = shares
            .iter()
            .filter_map(|s| Some((s["targetId"].as_str()?, s["fraction"].as_f64()?)))
            .collect();
        for interpretation in &mut r.interpretations {
            interpretation["mode"] = json!("legacy-output-share");
            interpretation["allocations"] = json!(shares);
            interpretation["coefficients"] = coefficients(ids, |id| {
                share_by_target.get(id).copied().unwrap_or(100.0) / 100.0
            });
        }
    }
}

/// Conservative budget for dense coefficient and legacy-share projections.
/// Includes transient replacement/copying; linear parsing/findings need separate
/// input-size accounting. Returns `None` on unrepresentable cardinality.
#[must_use]
pub fn process_semantic_projection_memory_bytes(process: &Value) -> Option<u64> {
    let dataset = &process["processDataSet"];
    let exchanges = &dataset["exchanges"]["exchange"];
    let count = |value: &Value| match value {
        Value::Null => 0,
        Value::Array(rows) => rows.len(),
        _ => 1,
    };
    let exchange_count = u64::try_from(count(exchanges)).ok()?;
    let reference = &dataset["processInformation"]["quantitativeReference"];
    let reference_count = if reference["@type"] == "Reference flow(s)" {
        u64::try_from(count(&reference["referenceToReferenceFlow"])).ok()?
    } else {
        0
    };
    let mut legacy_count = 0_u64;
    let mut output_share = false;
    let mut inspect = |exchange: &Value| -> Option<()> {
        let raw = &exchange["allocations"]["allocation"];
        let declaration = match raw {
            Value::Object(_) => Some(raw),
            Value::Array(rows) if rows.len() == 1 => rows.first(),
            _ => None,
        };
        if let Some(value) = declaration
            && value.as_object().is_some_and(|v| !v.is_empty())
            && value.get("@internalReferenceToCoProduct").is_none()
        {
            legacy_count = legacy_count.checked_add(1)?;
            output_share |= exchange["exchangeDirection"] == "Output";
        }
        Some(())
    };
    match exchanges {
        Value::Array(rows) => {
            for row in rows {
                inspect(row)?;
            }
        }
        Value::Null => {}
        row => {
            inspect(row)?;
        }
    }
    let coefficients = exchange_count.checked_mul(reference_count)?;
    let shares = if output_share {
        exchange_count.checked_mul(legacy_count)?
    } else {
        0
    };
    // Each cell has two bounded keys, a six-digit ID and one numeric value.
    // 1024 bytes covers the JSON map/string/vector allocation; 2 covers copies
    // retained while replacing existing interpretation projections.
    coefficients.checked_add(shares)?.checked_mul(2048)
}

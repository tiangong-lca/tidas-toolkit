//! Pure Process Flow reference name analysis (`tidas.process-flow-reference-name.v1`),
//! shared exact exchange-amount comparison, localized language deduplication, and
//! JSON value equality matching `@tiangong-lca/tidas-sdk`.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::OnceLock;

use num_bigint::BigInt;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use tidas_assets::bundled_asset;
use unicode_normalization::UnicodeNormalization;

pub const PROCESS_FLOW_REFERENCE_NAME_PROFILE: &str = "tidas.process-flow-reference-name.v1";

const NAME_FIELDS: [&str; 4] = [
    "baseName",
    "treatmentStandardsRoutes",
    "mixAndLocationTypes",
    "flowProperties",
];
const MAX_DESCRIPTION_LENGTH: usize = 1000;
const DATA_TYPES_PATH: &str = "assets/tidas/schemas/tidas_data_types.json";

static SUPPORTED_LANGUAGES: OnceLock<HashSet<String>> = OnceLock::new();

#[must_use]
pub fn tidas_language_set() -> &'static HashSet<String> {
    SUPPORTED_LANGUAGES.get_or_init(|| {
        let mut set = HashSet::new();
        if let Some(asset) = bundled_asset(DATA_TYPES_PATH)
            && let Ok(doc) = serde_json::from_slice::<Value>(asset.bytes)
            && let Some(arr) = doc
                .pointer("/$defs/Languages/enum")
                .and_then(Value::as_array)
        {
            for item in arr {
                if let Some(code) = item.as_str() {
                    set.insert(code.to_owned());
                }
            }
        }
        set
    })
}

/// Structural JSON equality matching JS `jsonValuesEqual` (object key order insensitive,
/// `-0.0` distinct from `0.0` via `f64::to_bits` when floating-point, exact numeric equivalence
/// for integer/float representations of identical JSON numbers).
#[must_use]
pub fn json_values_equal(left: &Value, right: &Value) -> bool {
    match (left, right) {
        (Value::Null, Value::Null) => true,
        (Value::Bool(a), Value::Bool(b)) => a == b,
        (Value::String(a), Value::String(b)) => a == b,
        (Value::Number(a), Value::Number(b)) => match (a.as_f64(), b.as_f64()) {
            (Some(fa), Some(fb)) => fa.to_bits() == fb.to_bits(),
            _ => a == b,
        },
        (Value::Array(a), Value::Array(b)) => {
            a.len() == b.len() && a.iter().zip(b.iter()).all(|(x, y)| json_values_equal(x, y))
        }
        (Value::Object(a), Value::Object(b)) => {
            a.len() == b.len()
                && a.iter()
                    .all(|(k, v)| b.get(k).is_some_and(|bv| json_values_equal(v, bv)))
        }
        _ => false,
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DuplicateLanguageOccurrence {
    pub language: String,
    pub index: usize,
    pub first_index: usize,
}

/// Find repeated supported language codes within one declared localized array.
#[must_use]
pub fn duplicate_localized_languages(entries: &[Value]) -> Vec<DuplicateLanguageOccurrence> {
    let supported = tidas_language_set();
    let mut first_by_lang: HashMap<&str, usize> = HashMap::new();
    let mut duplicates = Vec::new();
    for (index, entry) in entries.iter().enumerate() {
        let Some(lang) = entry
            .as_object()
            .and_then(|obj| obj.get("@xml:lang"))
            .and_then(Value::as_str)
        else {
            continue;
        };
        if !supported.contains(lang) {
            continue;
        }
        if let Some(&first_index) = first_by_lang.get(lang) {
            duplicates.push(DuplicateLanguageOccurrence {
                language: lang.to_owned(),
                index,
                first_index,
            });
        } else {
            first_by_lang.insert(lang, index);
        }
    }
    duplicates
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProcessExchangeAmountConflict {
    pub code: &'static str,
    pub mean_amount: Value,
    pub resulting_amount: Value,
    pub message: String,
}

struct DecimalParts {
    original: Value,
    coefficient: String,
    exponent: BigInt,
}

fn decimal_parts(value: Option<&Value>) -> Option<DecimalParts> {
    let val = value?;
    let token = match val {
        Value::String(s) => s.clone(),
        Value::Number(n) => {
            let f = n.as_f64()?;
            if !f.is_finite() {
                return None;
            }
            js_number_string(n)
        }
        _ => return None,
    };
    let bytes = token.as_bytes();
    let mut pos = 0usize;
    let sign = if pos < bytes.len() && matches!(bytes[pos], b'+' | b'-') {
        let c = bytes[pos];
        pos += 1;
        c
    } else {
        b'+'
    };
    let int_start = pos;
    while pos < bytes.len() && bytes[pos].is_ascii_digit() {
        pos += 1;
    }
    let int_part = &token[int_start..pos];
    let frac_part = if pos < bytes.len() && bytes[pos] == b'.' {
        pos += 1;
        let frac_start = pos;
        while pos < bytes.len() && bytes[pos].is_ascii_digit() {
            pos += 1;
        }
        &token[frac_start..pos]
    } else {
        ""
    };
    if int_part.is_empty() && frac_part.is_empty() {
        return None;
    }
    let exp_part = if pos < bytes.len() && matches!(bytes[pos], b'e' | b'E') {
        pos += 1;
        let exp_start = pos;
        if pos < bytes.len() && matches!(bytes[pos], b'+' | b'-') {
            pos += 1;
        }
        let exp_digits_start = pos;
        while pos < bytes.len() && bytes[pos].is_ascii_digit() {
            pos += 1;
        }
        if pos == exp_digits_start {
            return None;
        }
        &token[exp_start..pos]
    } else {
        "0"
    };
    if pos != bytes.len() {
        return None;
    }
    let combined = format!("{int_part}{frac_part}");
    let digits = combined.trim_start_matches('0');
    if digits.is_empty() {
        return Some(DecimalParts {
            original: val.clone(),
            coefficient: "0".to_owned(),
            exponent: BigInt::from(0),
        });
    }
    let trimmed = digits.trim_end_matches('0');
    let trailing_zeros = digits.len() - trimmed.len();
    let parsed_exp: BigInt = exp_part.parse().ok()?;
    let exponent = parsed_exp + BigInt::from(trailing_zeros) - BigInt::from(frac_part.len());
    let coefficient = if sign == b'-' {
        format!("-{trimmed}")
    } else {
        trimmed.to_owned()
    };
    Some(DecimalParts {
        original: val.clone(),
        coefficient,
        exponent,
    })
}

fn format_ecma_f64(value: f64) -> String {
    if !value.is_finite() {
        return value.to_string();
    }
    if value == 0.0 {
        return "0".to_owned();
    }
    let negative = value.is_sign_negative();
    let abs = value.abs();
    let raw = serde_json::to_string(&abs).expect("finite f64 JSON serialization");
    let (mantissa, raw_exp) = match raw.split_once(['e', 'E']) {
        Some((m, e)) => (m, e.parse::<i32>().expect("exponent")),
        None => (raw.as_str(), 0),
    };
    let (int_part, frac_part) = match mantissa.split_once('.') {
        Some((i, f)) => (i, f),
        None => (mantissa, ""),
    };
    let combined = format!("{int_part}{frac_part}");
    let trimmed_leading = combined.trim_start_matches('0');
    let leading_zeros =
        i32::try_from(combined.len() - trimmed_leading.len()).expect("finite float length");
    let digits = trimmed_leading.trim_end_matches('0');
    let k = i32::try_from(digits.len()).expect("finite float digits");
    let int_len = i32::try_from(int_part.len()).expect("finite float int length");
    let n = raw_exp + int_len - leading_zeros;
    let mut out = String::new();
    if negative {
        out.push('-');
    }
    if k <= n && n <= 21 {
        out.push_str(digits);
        for _ in 0..(n - k) {
            out.push('0');
        }
    } else if 0 < n && n <= 21 {
        let split = usize::try_from(n).expect("positive decimal point position");
        out.push_str(&digits[..split]);
        out.push('.');
        out.push_str(&digits[split..]);
    } else if -6 < n && n <= 0 {
        out.push_str("0.");
        for _ in 0..(-n) {
            out.push('0');
        }
        out.push_str(digits);
    } else {
        let e = n - 1;
        if k == 1 {
            out.push_str(digits);
        } else {
            out.push_str(&digits[..1]);
            out.push('.');
            out.push_str(&digits[1..]);
        }
        out.push('e');
        if e >= 0 {
            out.push('+');
            out.push_str(&e.to_string());
        } else {
            out.push_str(&e.to_string());
        }
    }
    out
}

fn js_number_string(n: &serde_json::Number) -> String {
    if let Some(f) = n.as_f64() {
        return format_ecma_f64(f);
    }
    n.to_string()
}

fn scalar_display(val: &Value) -> String {
    match val {
        Value::String(s) => s.clone(),
        Value::Number(n) => js_number_string(n),
        other => other.to_string(),
    }
}

/// Compare `meanAmount` and `resultingAmount` using exact decimal representation when
/// `referenceToVariable` is absent or blank.
#[must_use]
pub fn find_process_exchange_amount_conflict(
    mean_amount: Option<&Value>,
    resulting_amount: Option<&Value>,
    reference_to_variable: Option<&Value>,
) -> Option<ProcessExchangeAmountConflict> {
    if let Some(var) = reference_to_variable
        && !var.is_null()
        && var.as_str().is_none_or(|s| !s.trim().is_empty())
    {
        return None;
    }
    let mean = decimal_parts(mean_amount)?;
    let result = decimal_parts(resulting_amount)?;
    if mean.coefficient == result.coefficient && mean.exponent == result.exponent {
        return None;
    }
    let message = format!(
        "Without a variable, resultingAmount ({}) must equal meanAmount ({}).",
        scalar_display(&result.original),
        scalar_display(&mean.original),
    );
    Some(ProcessExchangeAmountConflict {
        code: "process_exchange_amount_conflict",
        mean_amount: mean.original,
        resulting_amount: result.original,
        message,
    })
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct FlowNameText {
    #[serde(rename = "@xml:lang")]
    pub lang: String,
    #[serde(rename = "#text")]
    pub text: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExactFlowNameEvidence {
    pub uuid: String,
    pub version: String,
    pub document: Value,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FlowReferenceNameIssue {
    pub code: String,
    pub path: Vec<Value>,
    pub message: String,
    pub params: BTreeMap<String, Value>,
    pub severity: String,
    pub raw_code: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct ProcessFlowReference {
    pub path: Vec<Value>,
    pub uuid: String,
    pub version: String,
    pub description: Value,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProcessFlowReferenceNameCheck {
    pub path: Vec<Value>,
    pub uuid: String,
    pub version: String,
    pub status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expected_description: Option<Vec<FlowNameText>>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ComposedFlowName {
    pub description: Vec<FlowNameText>,
    pub issues: Vec<FlowReferenceNameIssue>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProcessFlowReferenceNameAnalysis {
    pub profile: &'static str,
    pub complete: bool,
    pub valid: bool,
    pub coverage: Vec<ProcessFlowReferenceNameCheck>,
    pub validation_issues: Vec<FlowReferenceNameIssue>,
}

fn is_lower_uuid(value: &str) -> bool {
    let bytes = value.as_bytes();
    if bytes.len() != 36 {
        return false;
    }
    for (idx, &b) in bytes.iter().enumerate() {
        if matches!(idx, 8 | 13 | 18 | 23) {
            if b != b'-' {
                return false;
            }
        } else if !matches!(b, b'0'..=b'9' | b'a'..=b'f') {
            return false;
        }
    }
    true
}

fn is_tidas_version(value: &str) -> bool {
    let bytes = value.as_bytes();
    match bytes.len() {
        5 => {
            bytes[0].is_ascii_digit()
                && bytes[1].is_ascii_digit()
                && bytes[2] == b'.'
                && bytes[3].is_ascii_digit()
                && bytes[4].is_ascii_digit()
        }
        9 => {
            bytes[0].is_ascii_digit()
                && bytes[1].is_ascii_digit()
                && bytes[2] == b'.'
                && bytes[3].is_ascii_digit()
                && bytes[4].is_ascii_digit()
                && bytes[5] == b'.'
                && bytes[6].is_ascii_digit()
                && bytes[7].is_ascii_digit()
                && bytes[8].is_ascii_digit()
        }
        _ => false,
    }
}

fn make_issue(
    code: &str,
    path: Vec<Value>,
    message: impl Into<String>,
    params: BTreeMap<String, Value>,
) -> FlowReferenceNameIssue {
    FlowReferenceNameIssue {
        code: code.to_owned(),
        path,
        message: message.into(),
        params,
        severity: "error".to_owned(),
        raw_code: "process_flow_reference_name".to_owned(),
    }
}

fn normalize_xml_text(text: &str) -> String {
    let trimmed = text.trim_matches(|c| matches!(c, ' ' | '\t' | '\r' | '\n'));
    trimmed.nfc().collect()
}

fn entries<'a>(value: Option<&'a Value>, base: &[Value]) -> Vec<(&'a Value, Vec<Value>)> {
    match value {
        None => Vec::new(),
        Some(Value::Array(items)) => items
            .iter()
            .enumerate()
            .map(|(index, item)| {
                let mut p = base.to_vec();
                p.push(json!(index));
                (item, p)
            })
            .collect(),
        Some(other) => vec![(other, base.to_vec())],
    }
}

fn read_localized(
    raw: Option<&Value>,
    base_path: &[Value],
    issues: &mut Vec<FlowReferenceNameIssue>,
) -> BTreeMap<String, String> {
    let supported = tidas_language_set();
    let mut result = BTreeMap::new();
    if let Some(Value::Array(arr)) = raw {
        for dup in duplicate_localized_languages(arr) {
            let mut path = base_path.to_vec();
            path.push(json!(dup.index));
            path.push(json!("@xml:lang"));
            let mut params = BTreeMap::new();
            params.insert("language".to_owned(), json!(dup.language));
            params.insert("firstIndex".to_owned(), json!(dup.first_index));
            issues.push(make_issue(
                "duplicate_language_entry",
                path,
                format!(
                    "Language {} already occurs at index {} in this field.",
                    dup.language, dup.first_index
                ),
                params,
            ));
        }
    }
    for (item, item_path) in entries(raw, base_path) {
        let obj = item.as_object();
        let lang = obj.and_then(|o| o.get("@xml:lang")).and_then(Value::as_str);
        let text = obj.and_then(|o| o.get("#text")).and_then(Value::as_str);
        let (Some(language), Some(raw_text)) = (lang, text) else {
            issues.push(make_issue(
                "flow_name_text_invalid",
                item_path,
                "A supported language and text are required.",
                BTreeMap::new(),
            ));
            continue;
        };
        if !supported.contains(language) {
            issues.push(make_issue(
                "flow_name_text_invalid",
                item_path,
                "A supported language and text are required.",
                BTreeMap::new(),
            ));
            continue;
        }
        result
            .entry(language.to_owned())
            .or_insert_with(|| normalize_xml_text(raw_text));
    }
    result
}

fn usable(text: Option<&String>) -> Option<&str> {
    let s = text?.as_str();
    (!s.is_empty() && s != "-").then_some(s)
}

/// Compose the four localized fields of a raw TIDAS Flow name without fallback.
#[must_use]
pub fn compose_flow_name(name: &Value) -> ComposedFlowName {
    let mut issues = Vec::new();
    let empty = Map::new();
    let data = name.as_object().unwrap_or(&empty);
    let mut maps: Vec<BTreeMap<String, String>> = NAME_FIELDS
        .iter()
        .map(|&field| read_localized(data.get(field), &[json!(field)], &mut issues))
        .collect();
    let qualifiers = maps.split_off(1);
    let base = maps.pop().unwrap_or_default();

    let mut languages: BTreeSet<String> = base.keys().cloned().collect();
    for qualifier in &qualifiers {
        for (lang, text) in qualifier {
            if usable(Some(text)).is_some() {
                languages.insert(lang.clone());
            }
        }
    }
    if languages.is_empty() {
        issues.push(make_issue(
            "flow_name_base_missing",
            vec![json!("baseName")],
            "A substantive Flow base name is required.",
            BTreeMap::new(),
        ));
    }

    let mut description = Vec::new();
    for language in &languages {
        let Some(base_text) = usable(base.get(language)) else {
            let mut params = BTreeMap::new();
            params.insert("language".to_owned(), json!(language));
            issues.push(make_issue(
                "flow_name_base_missing",
                vec![json!("baseName")],
                "Missing substantive Flow base name for this language.",
                params,
            ));
            continue;
        };
        let mut parts = vec![base_text];
        for (idx, qualifier) in qualifiers.iter().enumerate() {
            if let Some(text) = usable(qualifier.get(language)) {
                parts.push(text);
            } else if qualifier.values().any(|v| usable(Some(v)).is_some()) {
                let field = NAME_FIELDS[idx + 1];
                let mut params = BTreeMap::new();
                params.insert("language".to_owned(), json!(language));
                params.insert("field".to_owned(), json!(field));
                issues.push(make_issue(
                    "flow_name_translation_missing",
                    vec![json!(field)],
                    "A populated Flow name segment lacks this translation.",
                    params,
                ));
            }
        }
        let joined = parts.join("; ");
        let char_len = joined.chars().count();
        if char_len > MAX_DESCRIPTION_LENGTH {
            let mut params = BTreeMap::new();
            params.insert("language".to_owned(), json!(language));
            params.insert("length".to_owned(), json!(char_len));
            params.insert("maximum".to_owned(), json!(MAX_DESCRIPTION_LENGTH));
            issues.push(make_issue(
                "flow_name_too_long",
                Vec::new(),
                "The full Flow name exceeds the reference description limit.",
                params,
            ));
        }
        description.push(FlowNameText {
            lang: language.clone(),
            text: joined,
        });
    }
    if !issues.is_empty() {
        description.clear();
    }
    ComposedFlowName {
        description,
        issues,
    }
}

/// Enumerate every exchange Flow reference and its exact path, including invalid identities.
#[must_use]
pub fn collect_process_flow_references(process: &Value) -> Vec<ProcessFlowReference> {
    let collection_path = [
        json!("processDataSet"),
        json!("exchanges"),
        json!("exchange"),
    ];
    let exchanges = process
        .get("processDataSet")
        .and_then(Value::as_object)
        .and_then(|ds| ds.get("exchanges"))
        .and_then(Value::as_object)
        .and_then(|ex| ex.get("exchange"));
    let mut out = Vec::new();
    for (ex_val, ex_path) in entries(exchanges, &collection_path) {
        let mut ref_path = ex_path;
        ref_path.push(json!("referenceToFlowDataSet"));
        let raw_ref = ex_val
            .as_object()
            .and_then(|o| o.get("referenceToFlowDataSet"));
        let refs = entries(raw_ref, &ref_path);
        if refs.is_empty() {
            out.push(ProcessFlowReference {
                path: ref_path,
                uuid: String::new(),
                version: String::new(),
                description: Value::Null,
            });
            continue;
        }
        for (entry_val, entry_path) in refs {
            let ref_obj = entry_val.as_object();
            let uuid = ref_obj
                .and_then(|o| o.get("@refObjectId"))
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned();
            let version = ref_obj
                .and_then(|o| o.get("@version"))
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned();
            let description = ref_obj
                .and_then(|o| o.get("common:shortDescription"))
                .cloned()
                .unwrap_or(Value::Null);
            out.push(ProcessFlowReference {
                path: entry_path,
                uuid,
                version,
                description,
            });
        }
    }
    out
}

struct BoundEvidence<'a> {
    document: &'a Value,
    name: Option<ComposedFlowName>,
    error: Option<&'static str>,
}

fn bind_evidence(ev: &ExactFlowNameEvidence) -> BoundEvidence<'_> {
    let root = ev.document.get("flowDataSet").and_then(Value::as_object);
    let info = root
        .and_then(|r| r.get("flowInformation"))
        .and_then(Value::as_object)
        .and_then(|i| i.get("dataSetInformation"))
        .and_then(Value::as_object);
    let publication = root
        .and_then(|r| r.get("administrativeInformation"))
        .and_then(Value::as_object)
        .and_then(|a| a.get("publicationAndOwnership"))
        .and_then(Value::as_object);
    let doc_uuid = info
        .and_then(|i| i.get("common:UUID"))
        .and_then(Value::as_str);
    let doc_ver = publication
        .and_then(|p| p.get("common:dataSetVersion"))
        .and_then(Value::as_str);
    let (Some(doc_uuid), Some(doc_ver)) = (doc_uuid, doc_ver) else {
        return BoundEvidence {
            document: &ev.document,
            name: None,
            error: Some("flow_reference_evidence_invalid"),
        };
    };
    if doc_uuid != ev.uuid {
        return BoundEvidence {
            document: &ev.document,
            name: None,
            error: Some("flow_reference_evidence_invalid"),
        };
    }
    if doc_ver != ev.version {
        return BoundEvidence {
            document: &ev.document,
            name: None,
            error: Some("flow_reference_version_mismatch"),
        };
    }
    let name_val = info
        .and_then(|i| i.get("name"))
        .cloned()
        .unwrap_or(Value::Null);
    BoundEvidence {
        document: &ev.document,
        name: Some(compose_flow_name(&name_val)),
        error: None,
    }
}

fn evaluate_single_flow_reference(
    reference: ProcessFlowReference,
    by_identity: &HashMap<(&str, &str), BoundEvidence<'_>>,
    known_uuids: &HashSet<&str>,
    validation_issues: &mut Vec<FlowReferenceNameIssue>,
) -> ProcessFlowReferenceNameCheck {
    let mut identity_params = BTreeMap::new();
    identity_params.insert("uuid".to_owned(), json!(reference.uuid));
    identity_params.insert("version".to_owned(), json!(reference.version));

    if !is_lower_uuid(&reference.uuid) || !is_tidas_version(&reference.version) {
        validation_issues.push(make_issue(
            "flow_reference_inexact",
            reference.path.clone(),
            "Flow reference requires an exact UUID and version.",
            identity_params,
        ));
        return ProcessFlowReferenceNameCheck {
            path: reference.path,
            uuid: reference.uuid,
            version: reference.version,
            status: "invalid".to_owned(),
            expected_description: None,
        };
    }

    let Some(evidence) = by_identity.get(&(reference.uuid.as_str(), reference.version.as_str()))
    else {
        let code = if known_uuids.contains(reference.uuid.as_str()) {
            "flow_reference_version_mismatch"
        } else {
            "flow_reference_evidence_unavailable"
        };
        validation_issues.push(make_issue(
            code,
            reference.path.clone(),
            "Evidence for the selected Flow version was not supplied.",
            identity_params,
        ));
        return ProcessFlowReferenceNameCheck {
            path: reference.path,
            uuid: reference.uuid,
            version: reference.version,
            status: "unresolved".to_owned(),
            expected_description: None,
        };
    };

    if let Some(err_code) = evidence.error {
        validation_issues.push(make_issue(
            err_code,
            reference.path.clone(),
            "Supplied Flow evidence is invalid or conflicting for this reference.",
            identity_params,
        ));
        return ProcessFlowReferenceNameCheck {
            path: reference.path,
            uuid: reference.uuid,
            version: reference.version,
            status: "unresolved".to_owned(),
            expected_description: None,
        };
    }

    let composed = evidence.name.as_ref();
    if composed.is_none_or(|c| !c.issues.is_empty()) {
        if let Some(comp) = composed {
            for finding in &comp.issues {
                let mut merged_params = finding.params.clone();
                merged_params.insert("uuid".to_owned(), json!(reference.uuid));
                merged_params.insert("version".to_owned(), json!(reference.version));
                let flow_name_path = finding
                    .path
                    .iter()
                    .map(|seg| seg.as_str().map_or_else(|| seg.to_string(), str::to_owned))
                    .collect::<Vec<_>>()
                    .join(".");
                merged_params.insert("flowNamePath".to_owned(), json!(flow_name_path));
                validation_issues.push(FlowReferenceNameIssue {
                    code: finding.code.clone(),
                    path: reference.path.clone(),
                    message: finding.message.clone(),
                    params: merged_params,
                    severity: finding.severity.clone(),
                    raw_code: finding.raw_code.clone(),
                });
            }
        }
        return ProcessFlowReferenceNameCheck {
            path: reference.path,
            uuid: reference.uuid,
            version: reference.version,
            status: "unresolved".to_owned(),
            expected_description: None,
        };
    }

    let expected_description = composed.unwrap().description.clone();
    let has_findings =
        compare_flow_description(&reference, &expected_description, validation_issues);
    ProcessFlowReferenceNameCheck {
        path: reference.path,
        uuid: reference.uuid,
        version: reference.version,
        status: if has_findings { "invalid" } else { "passed" }.to_owned(),
        expected_description: Some(expected_description),
    }
}

fn compare_flow_description(
    reference: &ProcessFlowReference,
    expected_description: &[FlowNameText],
    validation_issues: &mut Vec<FlowReferenceNameIssue>,
) -> bool {
    let mut desc_path = reference.path.clone();
    desc_path.push(json!("common:shortDescription"));
    let mut findings = Vec::new();
    let raw_desc = if reference.description.is_null() {
        None
    } else {
        Some(&reference.description)
    };
    let actual = read_localized(raw_desc, &desc_path, &mut findings);
    let expected: BTreeMap<&str, &str> = expected_description
        .iter()
        .map(|item| (item.lang.as_str(), item.text.as_str()))
        .collect();

    if findings.is_empty() {
        let mut all_langs: BTreeSet<&str> = expected.keys().copied().collect();
        for k in actual.keys() {
            all_langs.insert(k.as_str());
        }
        for language in all_langs {
            let exp_val = expected.get(language).copied();
            let act_val = actual.get(language).map(String::as_str);
            if exp_val == act_val {
                continue;
            }
            let mut params = BTreeMap::new();
            params.insert("uuid".to_owned(), json!(reference.uuid));
            params.insert("version".to_owned(), json!(reference.version));
            params.insert("language".to_owned(), json!(language));
            params.insert("expected".to_owned(), json!(exp_val.unwrap_or("")));
            params.insert("actual".to_owned(), json!(act_val.unwrap_or("")));
            findings.push(make_issue(
                "flow_reference_description_mismatch",
                desc_path.clone(),
                "The exchange description differs from the selected Flow name.",
                params,
            ));
        }
    }

    let has_findings = !findings.is_empty();
    for mut finding in findings {
        finding
            .params
            .insert("uuid".to_owned(), json!(reference.uuid));
        finding
            .params
            .insert("version".to_owned(), json!(reference.version));
        validation_issues.push(finding);
    }
    has_findings
}

/// Compare each Process exchange Flow reference description against exact supplied Flow evidence.
#[must_use]
pub fn analyze_process_flow_references(
    process: &Value,
    flows: &[ExactFlowNameEvidence],
) -> ProcessFlowReferenceNameAnalysis {
    let mut by_identity: HashMap<(&str, &str), BoundEvidence<'_>> = HashMap::new();
    let mut known_uuids: HashSet<&str> = HashSet::new();
    for ev in flows {
        let key = (ev.uuid.as_str(), ev.version.as_str());
        if let Some(earlier) = by_identity.get_mut(&key) {
            if !json_values_equal(earlier.document, &ev.document) {
                earlier.name = None;
                earlier.error = Some("flow_reference_evidence_conflict");
            }
        } else {
            by_identity.insert(key, bind_evidence(ev));
        }
        known_uuids.insert(ev.uuid.as_str());
    }

    let mut validation_issues = Vec::new();
    let mut coverage: Vec<ProcessFlowReferenceNameCheck> = collect_process_flow_references(process)
        .into_iter()
        .map(|reference| {
            evaluate_single_flow_reference(
                reference,
                &by_identity,
                &known_uuids,
                &mut validation_issues,
            )
        })
        .collect();

    if coverage.is_empty() {
        coverage.push(ProcessFlowReferenceNameCheck {
            path: vec![
                json!("processDataSet"),
                json!("exchanges"),
                json!("exchange"),
            ],
            uuid: String::new(),
            version: String::new(),
            status: "not-applicable".to_owned(),
            expected_description: None,
        });
    }

    let complete = coverage.iter().all(|c| c.status != "unresolved");
    let valid = validation_issues.is_empty();
    ProcessFlowReferenceNameAnalysis {
        profile: PROCESS_FLOW_REFERENCE_NAME_PROFILE,
        complete,
        valid,
        coverage,
        validation_issues,
    }
}

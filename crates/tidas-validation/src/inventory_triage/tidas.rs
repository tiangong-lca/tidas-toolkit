//! Resolve raw TIDAS data by exact identity, preserving original JSON locations.

use std::collections::{HashMap, HashSet};

use serde_json::{Value, json};

use super::{
    ADVISORY, REVIEW, analyze, finding, input, key, operations::test, report, rows, scalar, string,
    trim,
};
use crate::flow_reference_name::{compose_flow_name, json_values_equal};

const VERSION: &str = "/administrativeInformation/publicationAndOwnership/common:dataSetVersion";
const EXCHANGES: &str = "/processDataSet/exchanges/exchange";
const PROPERTY: &str = "/flowDataSet/flowProperties/flowProperty";
const INTERNAL: &str = "@dataSetInternalID";

fn text(v: &Value) -> &str {
    trim(string(v))
}

fn localized(v: &Value) -> String {
    match v {
        Value::Array(items) => items
            .iter()
            .map(localized)
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(" ; "),
        Value::String(s) => trim(s).into(),
        _ => text(&v["#text"]).into(),
    }
}

fn english(v: &Value) -> String {
    rows(v)
        .iter()
        .find(|item| {
            string(&item["@xml:lang"]).to_lowercase().starts_with("en")
                && !text(&item["#text"]).is_empty()
        })
        .map_or_else(|| localized(v), |item| text(&item["#text"]).to_owned())
}

fn name(info: &Value, last: &str) -> String {
    let parts = &info["dataSetInformation"]["name"];
    [
        "baseName",
        "treatmentStandardsRoutes",
        "mixAndLocationTypes",
        last,
    ]
    .map(|k| english(&parts[k]))
    .into_iter()
    .filter(|s| !s.is_empty())
    .collect::<Vec<_>>()
    .join(", ")
}

fn scalar_id(v: &Value) -> Option<String> {
    let id = if v.is_number() {
        scalar(v)
    } else {
        text(v).to_owned()
    };
    (!id.is_empty()).then_some(id)
}

fn entries(raw: &Value) -> &[Value] {
    raw.as_array()
        .map_or_else(|| std::slice::from_ref(raw), Vec::as_slice)
}

fn path(base: &str, raw: &Value, i: usize) -> String {
    if raw.is_array() {
        format!("{base}/{i}")
    } else {
        base.into()
    }
}

#[derive(Clone, Copy)]
enum RefError {
    Missing,
    Ambiguous,
}

fn single(raw: &Value) -> Result<(&Value, &'static str), RefError> {
    match entries(raw) {
        [v] if v.is_object() => Ok((v, if raw.is_array() { "/0" } else { "" })),
        [_, _, ..] => Err(RefError::Ambiguous),
        _ => Err(RefError::Missing),
    }
}

fn identity<'a>(data: &'a Value, info: &str) -> Option<(&'a str, &'a str)> {
    let id = text(&data[info]["dataSetInformation"]["common:UUID"]);
    let version = text(data.pointer(VERSION)?);
    (!id.is_empty() && !version.is_empty()).then_some((id, version))
}

fn ref_id(reference: &Value) -> (&str, &str) {
    (
        text(&reference["@refObjectId"]),
        text(&reference["@version"]),
    )
}

fn identity_tests(kind: &str, id: &str, version: &str) -> Vec<Value> {
    vec![
        test(
            &format!("/{kind}DataSet/{kind}Information/dataSetInformation/common:UUID"),
            &json!(id),
        ),
        test(&format!("/{kind}DataSet{VERSION}"), &json!(version)),
    ]
}

struct Problem {
    state: &'static str,
    detail: String,
}

impl Problem {
    fn warning(detail: impl Into<String>) -> Self {
        Self {
            state: ADVISORY,
            detail: detail.into(),
        }
    }
    fn conflict(detail: impl Into<String>) -> Self {
        Self {
            state: REVIEW,
            detail: detail.into(),
        }
    }

    fn finding(&self, subject: &Value, id: Option<&str>, extra: Value) -> Value {
        finding(
            subject,
            "reference_evidence_unresolved",
            self.state,
            id.into_iter().collect(),
            &self.detail,
            vec![],
            extra,
        )
    }
}

// A present key with no document is permanently conflicted, even if a
// later duplicate would otherwise match one of the supplied documents.
type Index<'a> = HashMap<String, Option<&'a Value>>;

#[derive(Default)]
struct Documents<'a> {
    flows: Index<'a>,
    properties: Index<'a>,
    units: Index<'a>,
}

impl<'a> Documents<'a> {
    fn new(options: &'a Value) -> Self {
        let mut docs = Self::default();
        for doc in rows(&options["referenceDocuments"]) {
            let (data, info, index) = if doc["flowDataSet"].is_object() {
                (&doc["flowDataSet"], "flowInformation", &mut docs.flows)
            } else if doc["flowPropertyDataSet"].is_object() {
                (
                    &doc["flowPropertyDataSet"],
                    "flowPropertiesInformation",
                    &mut docs.properties,
                )
            } else {
                (
                    &doc["unitGroupDataSet"],
                    "unitGroupInformation",
                    &mut docs.units,
                )
            };
            if let Some((id, version)) = identity(data, info) {
                index
                    .entry(key(id, version))
                    .and_modify(|slot| {
                        if slot.is_some_and(|old| !json_values_equal(old, doc)) {
                            *slot = None;
                        }
                    })
                    .or_insert(Some(doc));
            }
        }
        docs
    }
}

fn lookup<'a>(
    index: &Index<'a>,
    kind: &str,
    id: &str,
    version: &str,
) -> Result<&'a Value, Problem> {
    match index.get(&key(id, version)) {
        Some(Some(doc)) => Ok(doc),
        Some(None) => Err(Problem::conflict(format!(
            "Conflicting {kind} reference documents supplied for {id}@{version}."
        ))),
        None => Err(Problem::warning(format!(
            "Exact {kind} document {id}@{version} was not supplied."
        ))),
    }
}

fn unit_group<'a>(info: &Value, docs: &Documents<'a>) -> Result<&'a str, Problem> {
    let (reference, _) = single(&info["quantitativeReference"]["referenceToReferenceUnitGroup"])
        .map_err(|e| {
            Problem::warning(match e {
                RefError::Missing => "FlowProperty referenceToReferenceUnitGroup is missing.",
                RefError::Ambiguous => {
                    "FlowProperty referenceToReferenceUnitGroup contains multiple entries."
                }
            })
        })?;
    let (id, version) = ref_id(reference);
    if id.is_empty() || version.is_empty() {
        return Err(Problem::warning(
            "FlowProperty referenceToReferenceUnitGroup lacks exact UUID/version.",
        ));
    }
    let group = &lookup(&docs.units, "UnitGroup", id, version)?["unitGroupDataSet"];
    let unit_id = scalar_id(
        &group["unitGroupInformation"]["quantitativeReference"]["referenceToReferenceUnit"],
    )
    .ok_or_else(|| Problem::warning("UnitGroup referenceToReferenceUnit is missing."))?;
    let mut matches = entries(&group["units"]["unit"])
        .iter()
        .filter(|u| scalar_id(&u[INTERNAL]).as_ref() == Some(&unit_id));
    let (Some(unit), None) = (matches.next(), matches.next()) else {
        return Err(Problem::warning(
            "UnitGroup reference unit internal ID is missing or ambiguous.",
        ));
    };
    let unit = text(&unit["name"]);
    if unit.is_empty() {
        return Err(Problem::warning("UnitGroup reference unit name is empty."));
    }
    Ok(unit)
}

fn resolve_property<'a>(
    docs: &Documents<'a>,
    reference: &Value,
    name: &mut String,
) -> Result<&'a str, Problem> {
    let (id, version) = ref_id(reference);
    if id.is_empty() || version.is_empty() {
        return Err(Problem::warning(
            "Flow referenceToFlowPropertyDataSet lacks exact UUID/version.",
        ));
    }
    let info = &lookup(&docs.properties, "FlowProperty", id, version)?["flowPropertyDataSet"]["flowPropertiesInformation"];
    let resolved = english(&info["dataSetInformation"]["common:name"]);
    if !resolved.is_empty() {
        *name = resolved;
    }
    unit_group(info, docs)
}

fn property(
    data: &Value,
    docs: &Documents,
    context: &[Value],
    flow: &mut Value,
) -> Result<(), Problem> {
    let raw_id =
        &data["flowInformation"]["quantitativeReference"]["referenceToReferenceFlowProperty"];
    let id = scalar_id(raw_id)
        .ok_or_else(|| Problem::warning("Flow referenceToReferenceFlowProperty is missing."))?;
    let props = &data["flowProperties"]["flowProperty"];
    let mut matches = entries(props)
        .iter()
        .enumerate()
        .filter(|(_, item)| scalar_id(&item[INTERNAL]).as_ref() == Some(&id));
    let (Some((i, item)), None) = (matches.next(), matches.next()) else {
        return Err(Problem::warning(
            "Flow referenceToReferenceFlowProperty internal ID is dangling or ambiguous.",
        ));
    };
    let (reference, suffix) = single(&item["referenceToFlowPropertyDataSet"]).map_err(|err| {
        Problem::warning(match err {
            RefError::Missing => "Flow referenceToFlowPropertyDataSet is missing.",
            RefError::Ambiguous => {
                "Flow referenceToFlowPropertyDataSet contains multiple references."
            }
        })
    })?;
    let item_path = path(PROPERTY, props, i);
    let mut tests = context.to_vec();
    tests.push(test(
        "/flowDataSet/flowInformation/quantitativeReference/referenceToReferenceFlowProperty",
        raw_id,
    ));
    tests.push(test(&item_path, item));
    // A missing unit does not discard the authored property name.
    let mut name = english(&reference["common:shortDescription"]);
    let resolved = resolve_property(docs, reference, &mut name);
    flow["property"] = json!({
        "name": name,
        "pointer": format!("{item_path}/referenceToFlowPropertyDataSet{suffix}"),
        "value": reference
    });
    flow["property"]["contextPreimages"] = Value::Array(tests);
    let unit = resolved?;
    flow["unit"] = json!(unit);
    flow["property"]["unit"] = json!(unit);
    Ok(())
}

fn categories(info: &Value) -> String {
    let cls = &info["dataSetInformation"]["classificationInformation"];
    let mut categories = Vec::new();
    for key in [
        "common:elementaryFlowCategorization",
        "common:classification",
    ] {
        for container in entries(&cls[key]) {
            let mut raw = &container["common:category"];
            if raw.is_null() {
                raw = &container["common:class"];
            }
            categories.extend(entries(raw).iter().map(localized).filter(|s| !s.is_empty()));
        }
    }
    categories.join(" / ").to_lowercase()
}

fn liquid(name: &str) -> Option<&'static str> {
    if !matches_text!(
        r"\b(?:water|freshwater|groundwater|seawater|rainwater|wastewater|brine|effluent|leachate|sewage)\b",
        name
    ) || matches_text!(
        r"\b(?:steam|vapou?r|vapor|gas(?:eous)?|solid|frozen|ice|snow|heavy\s+water|peroxide|waterborne|waterproof|water[- ]based|treatment|service|distribution|supply\s+network|infrastructure|pipeline|pump|heater|cooler|bottle|tank)\b",
        name
    ) {
        None
    } else if matches_text!(r"\b(?:brine|salt,\s*sole)\b", name) {
        Some("brine")
    } else if matches_text!(
        r"\b(?:seawater|sea\s+water|ocean\s+water|saline|saltwater|salt\s+water|salt|brackish|ocean|marine)\b",
        name
    ) {
        Some("seawater")
    } else if matches_text!(
        r"\b(?:wastewater|waste\s+water|effluent|leachate|sewage)\b",
        name
    ) {
        Some("effluent")
    } else if matches_text!(
        r"\b(?:fresh\s*water|ground\s*water|tap\s+water|drinking\s+water|potable\s+water|surface\s+water|river\s+water|lake\s+water|well\s+water|rain\s*water|deionis(?:ed)?\s+water|deionized\s+water|demineralis(?:ed)?\s+water|demineralized\s+water|distilled\s+water|ultrapure\s+water|cooling\s+water|process\s+water|municipal\s+water)\b|^water(?:\s*,\s*(?:river|lake|well|surface|ground|unspecified(?:\s+natural\s+origin)?|cooling|turbine|fresh|tap|drinking|potable|rain|deionis(?:ed)?|deionized|demineralis(?:ed)?|demineralized|distilled|ultrapure|process|municipal|in\s+ground|liquid)[^\r\n\u{2028}\u{2029}]*)?$",
        name
    ) {
        Some("freshwater")
    } else {
        None
    }
}

fn metadata(flow: &mut Value, name: &str, categories: &str) {
    let lower = name.to_lowercase();
    let contains = |options: &[&str]| options.iter().any(|s| categories.contains(s));
    let land = categories.contains("land")
        || lower.contains("transformation, from")
        || lower.contains("transformation, to");
    let compartment = if land
        && (lower.contains("transformation, from") || categories.contains("transformation, from"))
    {
        flow["land"] = json!("From");
        "land_transformation"
    } else if land
        && (lower.contains("transformation, to") || categories.contains("transformation, to"))
    {
        flow["land"] = json!("To");
        "land_transformation"
    } else if contains(&[
        "upper stratosphere",
        "lower stratosphere",
        "upper troposphere",
        "upper air",
    ]) {
        "upper_air"
    } else if categories.contains("indoor") {
        "indoor_air"
    } else if contains(&[
        "emissions to air",
        "emission to air",
        "lower troposphere",
        "urban air",
        "non-urban air",
    ]) {
        "standard_air"
    } else if categories.contains("emission") {
        "emission"
    } else if categories.contains("resource") {
        "resource"
    } else {
        ""
    };
    if !compartment.is_empty() {
        flow["compartment"] = json!(compartment);
    }
    if matches_text!(r"\bpm\s*2\.?5\b|particulates,\s*<\s*2\.5\s*um", name) {
        flow["particle"] = json!("PM2.5");
    } else if matches_text!(
        r"\bpm\s*10\b|particulates,\s*>\s*2\.5\s*um,\s*and\s*<\s*10\s*um",
        name
    ) {
        flow["particle"] = json!("PM10");
    }
    if let Some(kind) = liquid(trim(name)) {
        flow["liquid"] = json!(kind);
    }
}

struct Flow {
    evidence: Value,
    context: Vec<Value>,
    warning: Option<Problem>,
}

fn extract(doc: &Value, docs: &Documents, options: &Value) -> Result<Flow, Problem> {
    let data = &doc["flowDataSet"];
    let (id, version) = identity(data, "flowInformation").ok_or_else(|| {
        Problem::warning("Flow identity (UUID and version) could not be resolved.")
    })?;
    let info = &data["flowInformation"];
    let name = name(info, "flowProperties");
    let method = &data["modellingAndValidation"]["LCIMethod"];
    let kind = match text(&method["typeOfDataSet"]).to_lowercase().as_str() {
        "product flow" | "product" => "Product",
        "waste flow" | "waste" => "Waste",
        "elementary flow" | "elementary" => "Elementary",
        _ => "Other",
    };
    let mut context = identity_tests("flow", id, version);
    if let Some(raw) = method.get("typeOfDataSet") {
        context.push(test(
            "/flowDataSet/modellingAndValidation/LCIMethod/typeOfDataSet",
            raw,
        ));
    }
    let mut evidence =
        json!({"subject":{"kind":"flow","id":id,"version":version},"type":kind,"unit":""});
    let warning = match property(data, docs, &context, &mut evidence) {
        Err(p) if p.state == REVIEW => return Err(p),
        result => result.err(),
    };
    if !name.is_empty() {
        evidence["name"] = json!(name);
    }
    metadata(&mut evidence, &name, &categories(info));
    if let Some(direction) = options["characterizedDirections"].get(key(id, version)) {
        evidence["characterizedDirection"] = direction.clone();
    }
    Ok(Flow {
        evidence,
        context,
        warning,
    })
}

fn standard_air(doc: &Value, docs: &Documents, options: &Value) -> Option<Value> {
    let flow = extract(doc, docs, options).ok()?.evidence;
    let data = &doc["flowDataSet"];
    let composed = compose_flow_name(&data["flowInformation"]["dataSetInformation"]["name"]);
    if !composed.issues.is_empty()
        || composed.description.is_empty()
        || composed
            .description
            .iter()
            .any(|d| trim(&d.lang).is_empty() || trim(&d.text).is_empty())
    {
        return None;
    }
    let id = text(&flow["subject"]["id"]).to_lowercase();
    let version = text(&flow["subject"]["version"]);
    if !matches_text!(
        r"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$",
        &id
    ) || !matches_text!(r"^[0-9]{2}\.[0-9]{2}(?:\.[0-9]{3})?$", version)
    {
        return None;
    }
    let existing = text(
        &data["administrativeInformation"]["publicationAndOwnership"]["common:permanentDataSetURI"],
    );
    let uri = if existing.is_empty() {
        format!("../flows/{id}_{version}.xml")
    } else {
        existing.to_owned()
    };
    let mut candidate = json!({"reference":{
        "@type":"flow data set", "@refObjectId":id, "@version":version, "@uri":uri,
        "common:shortDescription":composed.description
    }});
    candidate["flow"] = flow;
    Some(candidate)
}

fn common_input(subject: &Value, options: &Value) -> Value {
    let mut input = json!({"subject":subject});
    if let Some(reference) = options.get("numberOfItemsReference") {
        input["numberOfItems"] = reference.clone();
    }
    for field in ["otherFlowUses", "activity", "boundary"] {
        if let Some(value) = options.get(field) {
            input[field] = value.clone();
        }
    }
    input
}

fn standalone(doc: &Value, docs: &Documents, options: &Value) -> Value {
    match extract(doc, docs, options) {
        Ok(flow) => {
            let subject = &flow.evidence["subject"];
            let mut input = common_input(subject, options);
            let extra = flow
                .warning
                .map(|p| p.finding(subject, None, json!({})))
                .into_iter()
                .collect();
            input["flow"] = flow.evidence;
            input["contextPreimages"] = Value::Array(flow.context);
            analyze(&input, extra)
        }
        Err(p) => {
            let (id, version) =
                identity(&doc["flowDataSet"], "flowInformation").unwrap_or(("unknown", "unknown"));
            let subject = json!({"kind":"flow","id":id,"version":version});
            report(&subject, vec![p.finding(&subject, None, json!({}))])
        }
    }
}

fn exchange(
    raw: &Value,
    pointer: &str,
    subject: &Value,
    docs: &Documents,
    options: &Value,
    extra: &mut Vec<Value>,
) -> Option<Value> {
    let id = scalar_id(&raw[INTERNAL]);
    let mut reject = |p: Problem, structured: Value| {
        extra.push(p.finding(subject, id.as_deref(), structured));
        None
    };
    if !raw.is_object() {
        return reject(
            Problem::conflict(format!("Malformed non-object exchange entry at {pointer}.")),
            json!({}),
        );
    }
    let Some(id) = id.as_deref() else {
        return reject(
            Problem::conflict(format!(
                "Exchange at {pointer} lacks a valid @dataSetInternalID."
            )),
            json!({}),
        );
    };
    let direction = text(&raw["exchangeDirection"]);
    if !matches!(direction, "Input" | "Output") {
        return reject(
            Problem::conflict(format!(
                "Exchange {id} has missing or invalid exchangeDirection; skipping direction-dependent checks."
            )),
            json!({}),
        );
    }
    let (reference, suffix) = match single(&raw["referenceToFlowDataSet"]) {
        Ok(pair) => pair,
        Err(RefError::Ambiguous) => {
            return reject(
                Problem::conflict(format!("Exchange {id} declares multiple Flow references.")),
                json!({}),
            );
        }
        Err(RefError::Missing) => {
            return reject(
                Problem::warning(format!(
                    "Exchange {id} lacks a valid referenceToFlowDataSet."
                )),
                json!({}),
            );
        }
    };
    let (uuid, version) = ref_id(reference);
    let doc = match lookup(&docs.flows, "Flow", uuid, version) {
        Ok(doc) if !uuid.is_empty() && !version.is_empty() => doc,
        Err(p) if p.state == REVIEW => {
            return reject(
                p,
                json!({"structured":{"flow_id":uuid,"flow_version":version}}),
            );
        }
        _ => {
            return reject(
                Problem::warning(
                    "Exact Flow reference document was not supplied; structural triage skipped this exchange without guessing.",
                ),
                json!({"structured":{"flow_id":(!uuid.is_empty()).then_some(uuid),"flow_version":(!version.is_empty()).then_some(version)}}),
            );
        }
    };
    let flow = match extract(doc, docs, options) {
        Ok(flow) => flow,
        Err(p) => return reject(p, json!({})),
    };
    if let Some(warning) = flow.warning {
        extra.push(warning.finding(subject, Some(id), json!({})));
    }
    let mut row = json!({
        "id": id, "rawId": raw[INTERNAL], "pointer": pointer,
        "flowReferencePointer": format!("{pointer}/referenceToFlowDataSet{suffix}"),
        "flowReference": reference, "direction": direction
    });
    row["contextPreimages"] = Value::Array(vec![test(pointer, raw)]);
    row["flow"] = flow.evidence;
    let comment = localized(&raw["generalComment"]);
    if !comment.is_empty() {
        row["comment"] = Value::String(comment);
    }
    for field in ["meanAmount", "resultingAmount", "referenceToVariable"] {
        if let Some(value) = raw.get(field) {
            if value.is_string() || (field != "referenceToVariable" && value.is_number()) {
                row[field] = value.clone();
            } else {
                row["rawAmountInvalid"] = Value::Bool(true);
            }
        }
    }
    Some(row)
}

fn process(data: &Value, docs: &Documents, options: &Value) -> Value {
    let (id, version) = identity(data, "processInformation").unwrap_or(("unknown", "unknown"));
    let subject = json!({"kind":"process","id":id,"version":version});
    let info = &data["processInformation"];
    let qr = &info["quantitativeReference"];
    let mode = text(&qr["@type"]);
    let non_flow = !matches!(mode, "" | "Reference flow(s)");
    let raw_refs = entries(&qr["referenceToReferenceFlow"]);
    let reference = match raw_refs {
        [only] if !non_flow => scalar_id(only),
        _ => None,
    };
    let mut context = Vec::new();
    let known = id != "unknown" && version != "unknown";
    if known {
        context = identity_tests("process", id, version);
    }
    if qr.is_object() {
        context.push(test(
            "/processDataSet/processInformation/quantitativeReference",
            qr,
        ));
    }

    // Preserve the distinction between an absent exchange and a malformed
    // singleton (including null). Record occupancy before resolving evidence.
    let raw = data["exchanges"].get("exchange");
    let mut seen = HashSet::new();
    let mut duplicates = HashSet::new();
    let mut occupied = Vec::new();
    let mut resolved = Vec::new();
    let mut extra = Vec::new();
    let mut closure = Vec::new();
    if let Some(collection) = raw {
        closure.push(test(EXCHANGES, collection));
        for (i, item) in entries(collection).iter().enumerate() {
            if let Some(id) = scalar_id(&item[INTERNAL])
                && !seen.insert(id.clone())
            {
                duplicates.insert(id);
            }
            if text(&item["exchangeDirection"]) == "Output"
                && let Ok((r, _)) = single(&item["referenceToFlowDataSet"])
            {
                let (uuid, version) = ref_id(r);
                if !uuid.is_empty() && !version.is_empty() {
                    occupied.push(key(uuid, version));
                }
            }
            if let Some(row) = exchange(
                item,
                &path(EXCHANGES, collection, i),
                &subject,
                docs,
                options,
                &mut extra,
            ) {
                resolved.push(row);
            }
        }
    }
    let mut input = common_input(&subject, options);
    input["referenceMode"] = if non_flow {
        json!("non_flow")
    } else {
        json!("reference_flows")
    };
    input["referenceAmbiguous"] =
        json!(raw_refs.len() > 1 || reference.as_ref().is_some_and(|r| duplicates.contains(r)));
    input["referenceId"] = json!(reference);
    input["contextPreimages"] = Value::Array(context);
    input["waterClosurePreimages"] = Value::Array(closure);
    input["waterClosurePreimageIncomplete"] =
        json!(!known || mode != "Reference flow(s)" || raw.is_none());
    input["hasUnresolvedExchanges"] = json!(!extra.is_empty());
    input["authoredBasis"] = json!(localized(&qr["functionalUnitOrOther"]));
    input["processName"] = json!(name(info, "functionalUnitFlowProperties"));
    input["exchanges"] = Value::Array(resolved);
    input["occupiedOutputFlowKeys"] = json!(occupied);
    input["duplicateExchangeIds"] = json!(duplicates);
    input["standardAir"] = Value::Array(
        rows(&options["standardAirFlowDocuments"])
            .iter()
            .filter_map(|doc| standard_air(doc, docs, options))
            .collect(),
    );
    analyze(&input, extra)
}

/// Analyze a raw TIDAS process or flow using only the exact reference
/// documents supplied by the caller. Unresolved references produce findings.
pub fn analyze_tidas_inventory_triage(options: &Value) -> Result<Value, String> {
    input::options(options)?;
    let docs = Documents::new(options);
    let doc = &options["document"];
    Ok(if doc["flowDataSet"].is_object() {
        standalone(doc, &docs, options)
    } else {
        process(&doc["processDataSet"], &docs, options)
    })
}

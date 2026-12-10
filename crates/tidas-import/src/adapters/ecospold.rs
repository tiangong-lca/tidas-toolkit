use std::collections::{BTreeMap, BTreeSet};
use std::str::FromStr;

use bigdecimal::{BigDecimal, RoundingMode};
use serde_json::{Map, Value, json};
use uuid::Uuid;

use super::xml_node::XmlNode;
use super::{AdapterContext, AdapterError, SourceAdapter};
use crate::detect::SourceFormat;
use crate::model::CanonicalEntity;
use crate::report::{ImportIssue, IssueSeverity, IssueSink};
use crate::source::{SourceReadRequest, visit_source_entries};
use crate::store::CanonicalStore;

pub struct EcoSpold1Adapter;
pub struct EcoSpold2Adapter;

impl SourceAdapter for EcoSpold1Adapter {
    fn format(&self) -> SourceFormat {
        SourceFormat::Ecospold1
    }

    fn read(
        &self,
        context: &AdapterContext<'_>,
        store: &mut CanonicalStore,
        issues: &mut dyn IssueSink,
    ) -> Result<(), AdapterError> {
        read_ecospold(context, store, issues, EcoSpoldVersion::One)
    }
}

impl SourceAdapter for EcoSpold2Adapter {
    fn format(&self) -> SourceFormat {
        SourceFormat::Ecospold2
    }

    fn read(
        &self,
        context: &AdapterContext<'_>,
        store: &mut CanonicalStore,
        issues: &mut dyn IssueSink,
    ) -> Result<(), AdapterError> {
        read_ecospold(context, store, issues, EcoSpoldVersion::Two)
    }
}

#[derive(Clone, Copy)]
enum EcoSpoldVersion {
    One,
    Two,
}

impl EcoSpoldVersion {
    fn format(self) -> &'static str {
        match self {
            Self::One => "ecospold1",
            Self::Two => "ecospold2",
        }
    }
}

fn read_ecospold(
    context: &AdapterContext<'_>,
    store: &mut CanonicalStore,
    issues: &mut dyn IssueSink,
    version: EcoSpoldVersion,
) -> Result<(), AdapterError> {
    let request = SourceReadRequest {
        source: context.source,
        allowed_extensions: &["spold", "xml"],
        max_entry_bytes: context.max_entry_bytes,
        cancellation: context.cancellation,
        memory_budget: context.memory_budget,
    };
    let mut process_count = 0_u64;
    let mut used_process_ids = BTreeSet::new();
    visit_source_entries(&request, |entry| {
        let _structured_reservation = context.reserve_structured_expansion(entry.bytes.len(), 6)?;
        let root = match XmlNode::parse(entry.bytes) {
            Ok(root) => root,
            Err(error) => {
                issues.push(&ImportIssue {
                    severity: IssueSeverity::Error,
                    code: "invalid_ecospold_xml".to_owned(),
                    message: format!("Skipped invalid EcoSpold XML: {error}"),
                    source_object: Some(entry.label.clone()),
                    context: BTreeMap::new(),
                })?;
                return Ok::<(), AdapterError>(());
            }
        };
        let datasets = datasets(&root, version);
        for (index, dataset) in datasets.iter().enumerate() {
            for source in source_entities(dataset, version) {
                store.add(&source)?;
            }
            let process = process_entity(
                dataset,
                &root,
                &entry.stable_key,
                index,
                version,
                &mut used_process_ids,
            );
            let process_location = process
                .raw
                .get("location")
                .and_then(Value::as_str)
                .map(ToOwned::to_owned);
            store.begin_process_exchanges(&process.internal_id)?;
            for (exchange_index, element) in exchange_nodes(dataset, version).enumerate() {
                let mut flow = flow_entity(
                    element,
                    &entry.stable_key,
                    exchange_index,
                    version,
                    process_location.as_deref(),
                );
                if let Some(existing) = store.get("flows", &flow.internal_id)? {
                    if let (Some(Value::Object(existing_name)), Some(Value::Object(current_name))) =
                        (existing.raw.get("flowName"), flow.raw.get_mut("flowName"))
                    {
                        for (key, value) in existing_name {
                            current_name
                                .entry(key.clone())
                                .or_insert_with(|| value.clone());
                        }
                    }
                    for field in ["flowName", "synonyms", "CASNumber", "sumFormula"] {
                        if !flow.raw.contains_key(field)
                            && let Some(value) = existing.raw.get(field).cloned()
                        {
                            flow.raw.insert(field.to_owned(), value);
                        }
                    }
                }
                super::generated_units::add_for_flow(store, &flow)?;
                store.add(&flow)?;
                let exchange = exchange_value(element, &flow, exchange_index, version);
                store.add_process_exchange(&process.internal_id, &exchange)?;
            }
            store.add(&process)?;
            process_count = process_count.saturating_add(1);
            issues.push(&ImportIssue {
                severity: IssueSeverity::Warning,
                code: format!("{}_mapping_with_trace", version.format()),
                message: format!("Mapped native {} activity dataset.", version.format()),
                source_object: Some(entry.label.clone()),
                context: BTreeMap::from([(
                    "process_id".to_owned(),
                    Value::String(process.internal_id),
                )]),
            })?;
        }
        Ok::<(), AdapterError>(())
    })?;
    if process_count == 0 {
        issues.push(&ImportIssue {
            severity: IssueSeverity::Error,
            code: format!("no_{}_datasets", version.format()),
            message: format!("No {} datasets were found.", version.format()),
            source_object: None,
            context: BTreeMap::new(),
        })?;
    }
    Ok(())
}

fn datasets(root: &XmlNode, version: EcoSpoldVersion) -> Vec<&XmlNode> {
    let names: &[&str] = match version {
        EcoSpoldVersion::One => &["dataset", "dataSet"],
        EcoSpoldVersion::Two => &["activityDataset", "childActivityDataset"],
    };
    let mut result = names
        .iter()
        .flat_map(|name| root.descendants_named(name))
        .collect::<Vec<_>>();
    if result.is_empty() && names.contains(&root.name.as_str()) {
        result.push(root);
    }
    result
}

fn source_entities(dataset: &XmlNode, version: EcoSpoldVersion) -> Vec<CanonicalEntity> {
    if let EcoSpoldVersion::Two = version {
        return Vec::new();
    }
    dataset
        .descendants_named("source")
        .map(|source| {
            let source_number = source.attr("sourceNumber");
            let title = source.attr("title");
            let author = source.attr("firstAuthor");
            let year = source.attr("year");
            let text = source.attr("text");
            let name = title
                .or(author)
                .or(source_number)
                .unwrap_or("EcoSpold 1 source");
            let seed = [source_number, title, author, year, text]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .join("\u{1f}");
            let citation = [author, title, year]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .join(", ");
            let mut raw = Map::from_iter([
                ("shortName".to_owned(), Value::String(name.to_owned())),
                (
                    "sourceCitation".to_owned(),
                    Value::String(if citation.is_empty() {
                        text.unwrap_or(name).to_owned()
                    } else {
                        citation
                    }),
                ),
                (
                    "sourceTrace".to_owned(),
                    json!({
                        "format": "ecospold1",
                        "sourceObject": "source",
                        "source": source.trace(&[])
                    }),
                ),
            ]);
            if let Some(description) = text {
                raw.insert(
                    "description".to_owned(),
                    Value::String(description.to_owned()),
                );
            }
            CanonicalEntity {
                entity_type: "sources".to_owned(),
                internal_id: stable_id(&format!("ecospold1/source/{seed}")),
                external_id: source_number.map(ToOwned::to_owned),
                name: Some(name.to_owned()),
                category_path: Vec::new(),
                raw,
            }
        })
        .collect()
}

fn exchange_nodes<'a>(
    dataset: &'a XmlNode,
    version: EcoSpoldVersion,
) -> Box<dyn Iterator<Item = &'a XmlNode> + 'a> {
    match version {
        EcoSpoldVersion::One => Box::new(dataset.descendants_named("exchange")),
        EcoSpoldVersion::Two => Box::new(
            dataset
                .descendants_named("intermediateExchange")
                .chain(dataset.descendants_named("elementaryExchange")),
        ),
    }
}

fn process_entity(
    dataset: &XmlNode,
    root: &XmlNode,
    label: &str,
    index: usize,
    version: EcoSpoldVersion,
    used_process_ids: &mut BTreeSet<String>,
) -> CanonicalEntity {
    let activity = dataset.first_descendant("activity");
    let reference = dataset.first_descendant("referenceFunction");
    let name = match version {
        EcoSpoldVersion::One => reference
            .and_then(|node| node.attr("name"))
            .or_else(|| dataset.attr("name")),
        EcoSpoldVersion::Two => activity
            .and_then(|node| node.child_text("activityName"))
            .or_else(|| activity.and_then(|node| node.attr("name"))),
    }
    .map_or_else(
        || format!("{} process {}", version.format(), index.saturating_add(1)),
        ToOwned::to_owned,
    );
    let declared_id = activity
        .and_then(|node| node.attr("id"))
        .filter(|value| Uuid::parse_str(value).is_ok())
        .or_else(|| uuid_in_label(label));
    let preferred_id = declared_id.map_or_else(
        || {
            stable_id(&format!(
                "{}/process/{label}/{index}/{name}",
                version.format()
            ))
        },
        ToOwned::to_owned,
    );
    let internal_id = unique_process_id(&preferred_id, label, index, &name, used_process_ids);
    let mut raw = Map::from_iter([(
        "description".to_owned(),
        Value::String(format!(
            "Imported from {} source {label}.",
            version.format()
        )),
    )]);
    if let Some(location) = dataset
        .first_descendant("geography")
        .and_then(|node| node.attr("location"))
        .or_else(|| {
            dataset
                .first_descendant("geography")
                .and_then(|node| node.child_text("shortname"))
        })
    {
        raw.insert("location".to_owned(), Value::String(location.to_owned()));
    }
    if let Some(year) = dataset
        .first_descendant("timePeriod")
        .and_then(|node| {
            node.attr("startDate")
                .or_else(|| node.child_text("startDate"))
        })
        .and_then(year)
    {
        raw.insert("referenceYear".to_owned(), json!(year));
    }
    apply_process_semantics(dataset, root, label, version, &mut raw, &internal_id);
    CanonicalEntity {
        entity_type: "processes".to_owned(),
        internal_id,
        external_id: declared_id.map(ToOwned::to_owned),
        name: Some(name),
        category_path: Vec::new(),
        raw,
    }
}

fn unique_process_id(
    preferred: &str,
    label: &str,
    index: usize,
    name: &str,
    used: &mut BTreeSet<String>,
) -> String {
    if used.insert(preferred.to_owned()) {
        return preferred.to_owned();
    }
    let mut suffix = 1_u64;
    loop {
        let candidate = stable_id(&format!(
            "ecospold2/process/{label}/{index}/{name}/{suffix}"
        ));
        if used.insert(candidate.clone()) {
            return candidate;
        }
        suffix = suffix.saturating_add(1);
    }
}

fn apply_process_semantics(
    dataset: &XmlNode,
    root: &XmlNode,
    label: &str,
    version: EcoSpoldVersion,
    raw: &mut Map<String, Value>,
    process_id: &str,
) {
    raw.insert(
        "sourceFormat".to_owned(),
        Value::String(version.format().to_owned()),
    );
    raw.insert("sourceLabel".to_owned(), Value::String(label.to_owned()));
    let time = dataset.first_descendant("timePeriod");
    let geography = dataset.first_descendant("geography");
    let technology = dataset.first_descendant("technology");
    let reference = dataset.first_descendant("referenceFunction");
    let source_classification = process_classification(dataset, version);
    if let Some(year) = time
        .and_then(|node| {
            node.attr("endDate")
                .or_else(|| node.child_text("endDate"))
                .or_else(|| node.attr("endYear"))
                .or_else(|| node.child_text("endYear"))
        })
        .and_then(year)
    {
        raw.insert("dataSetValidUntil".to_owned(), json!(year));
    }
    if let Some(description) = time_description(time) {
        raw.insert(
            "timeDescription".to_owned(),
            Value::String(description.clone()),
        );
        raw.insert(
            "dataCollectionPeriod".to_owned(),
            Value::String(description),
        );
    }
    if let Some(description) = node_description(geography) {
        raw.insert("locationDescription".to_owned(), Value::String(description));
    }
    if let Some(description) = node_description(technology).or_else(|| {
        reference
            .and_then(|node| declared(node.attr("includedProcesses")))
            .map(ToOwned::to_owned)
    }) {
        raw.insert(
            "technologyDescription".to_owned(),
            Value::String(description),
        );
    }
    if let Some(reference) = reference {
        copy_declared_attr(
            reference,
            "includedProcesses",
            raw,
            "dataCutOffAndCompletenessPrinciples",
        );
    }
    if let Some(representativeness) = dataset.first_descendant("representativeness") {
        for (source, target) in [
            ("productionVolume", "productionVolume"),
            ("samplingProcedure", "samplingProcedure"),
            ("uncertaintyAdjustments", "uncertaintyAdjustments"),
            ("extrapolations", "useAdviceForDataSet"),
        ] {
            copy_declared_attr(representativeness, source, raw, target);
        }
    }
    raw.insert(
        "sourceClassification".to_owned(),
        source_classification.clone(),
    );
    raw.insert(
        "sourceTrace".to_owned(),
        json!({
            "format": version.format(),
            "sourceObject": label,
            "sourceIdentifiers": {
                "activityId": dataset.first_descendant("activity").and_then(|node| node.attr("id")),
                "selectedProcessId": process_id
            },
            "sourceClassification": source_classification,
            "rootAttributes": root.trace(&["activityDataset", "childActivityDataset", "dataset", "dataSet"]),
            "dataset": dataset.trace(&["flowData"])
        }),
    );
}

fn process_classification(dataset: &XmlNode, version: EcoSpoldVersion) -> Value {
    match version {
        EcoSpoldVersion::One => {
            let reference = dataset.first_descendant("referenceFunction");
            json!({
                "category": reference.and_then(|node| node.attr("category")),
                "subCategory": reference.and_then(|node| node.attr("subCategory")),
                "localCategory": reference.and_then(|node| node.attr("localCategory")),
                "localSubCategory": reference.and_then(|node| node.attr("localSubCategory"))
            })
        }
        EcoSpoldVersion::Two => Value::Array(
            dataset
                .first_descendant("activityDescription")
                .into_iter()
                .flat_map(|description| &description.children)
                .filter(|child| child.name == "classification")
                .map(classification_trace)
                .collect(),
        ),
    }
}

fn classification_trace(classification: &XmlNode) -> Value {
    json!({
        "classificationId": classification.attr("classificationId"),
        "classificationSystem": classification
            .descendants_named("classificationSystem")
            .filter_map(XmlNode::trimmed_text)
            .collect::<Vec<_>>(),
        "classificationValue": classification
            .descendants_named("classificationValue")
            .filter_map(XmlNode::trimmed_text)
            .collect::<Vec<_>>()
    })
}

fn node_description(node: Option<&XmlNode>) -> Option<String> {
    let node = node?;
    if let Some(value) = declared(node.attr("text")) {
        return Some(value.to_owned());
    }
    node.descendants_named("comment")
        .find_map(first_nested_text)
        .or_else(|| first_nested_text(node))
}

fn first_nested_text(node: &XmlNode) -> Option<String> {
    node.descendants_named("text")
        .find_map(XmlNode::trimmed_text)
        .or_else(|| node.trimmed_text())
        .map(ToOwned::to_owned)
}

fn time_description(node: Option<&XmlNode>) -> Option<String> {
    let node = node?;
    if let Some(text) = node.trimmed_text() {
        return Some(text.to_owned());
    }
    let start = node
        .attr("startDate")
        .or_else(|| node.child_text("startDate"))
        .or_else(|| node.attr("startYear"))
        .or_else(|| node.child_text("startYear"));
    let end = node
        .attr("endDate")
        .or_else(|| node.child_text("endDate"))
        .or_else(|| node.attr("endYear"))
        .or_else(|| node.child_text("endYear"));
    let comment = node
        .descendants_named("comment")
        .find_map(first_nested_text);
    let mut parts = Vec::new();
    match (start, end) {
        (Some(start), Some(end)) => parts.push(format!("{start} - {end}")),
        (Some(start), None) => parts.push(start.to_owned()),
        (None, Some(end)) => parts.push(end.to_owned()),
        (None, None) => {}
    }
    if let Some(comment) = comment {
        parts.push(comment);
    }
    (!parts.is_empty()).then(|| parts.join("; "))
}

fn declared(value: Option<&str>) -> Option<&str> {
    value.map(str::trim).filter(|value| {
        !value.is_empty()
            && !matches!(
                value.to_ascii_lowercase().as_str(),
                "<null>" | "null" | "na" | "n/a"
            )
    })
}

fn copy_declared_attr(node: &XmlNode, source: &str, raw: &mut Map<String, Value>, target: &str) {
    if let Some(value) = declared(node.attr(source)) {
        raw.insert(target.to_owned(), Value::String(value.to_owned()));
    }
}

#[allow(clippy::too_many_lines)]
fn flow_entity(
    element: &XmlNode,
    _label: &str,
    index: usize,
    version: EcoSpoldVersion,
    process_location: Option<&str>,
) -> CanonicalEntity {
    let name = element
        .attr("name")
        .or_else(|| element.child_text("name"))
        .map_or_else(
            || format!("{} exchange {}", version.format(), index.saturating_add(1)),
            ToOwned::to_owned,
        );
    let declared_id = element
        .attr("id")
        .filter(|value| Uuid::parse_str(value).is_ok());
    let flow_type = classify_flow_type(element);
    let location = declared(
        element
            .attr("location")
            .or_else(|| element.child_text("location")),
    );
    let sub_category = declared(element.attr("subCategory"));
    let mut raw = Map::from_iter([("flowType".to_owned(), Value::String(flow_type.to_owned()))]);
    if let Some(location) = location {
        raw.insert("location".to_owned(), Value::String(location.to_owned()));
    }
    let raw_unit = element
        .attr("unit")
        .or_else(|| element.child_text("unitName"));
    let canonicalize_tech_unit = matches!(version, EcoSpoldVersion::One)
        && flow_type != "ELEMENTARY_FLOW"
        && declared_id.is_none();
    let canonical_unit = raw_unit.map(|unit| {
        if canonicalize_tech_unit {
            canonical_technosphere_unit(unit).0
        } else {
            unit
        }
    });
    if let Some(unit) = canonical_unit {
        raw.insert("unitName".to_owned(), Value::String(unit.to_owned()));
    }
    if let Some(cas) = element
        .attr("CASNumber")
        .or_else(|| element.child_text("CASNumber"))
        .and_then(super::openlca_jsonld::valid_cas_number)
    {
        raw.insert("CASNumber".to_owned(), Value::String(cas));
    }
    if let Some(formula) = element
        .attr("formula")
        .or_else(|| element.child_text("sumFormula"))
    {
        raw.insert("sumFormula".to_owned(), Value::String(formula.to_owned()));
    }
    if let Some(synonyms) = declared(element.attr("localName")) {
        raw.insert("synonyms".to_owned(), Value::String(synonyms.to_owned()));
    }
    if flow_type != "ELEMENTARY_FLOW"
        && let Some(flow_name) = flow_name_facts(element, version, &name, process_location)
    {
        raw.insert("flowName".to_owned(), flow_name);
    }
    if flow_type == "ELEMENTARY_FLOW" && matches!(version, EcoSpoldVersion::One) {
        insert_ecospold1_elementary_categorization(
            element.attr("category"),
            sub_category,
            &name,
            &mut raw,
        );
    }
    let source_classification = exchange_classification(element);
    raw.insert(
        "sourceClassification".to_owned(),
        source_classification.clone(),
    );
    raw.insert(
        "sourceTrace".to_owned(),
        json!({
            "format": version.format(),
            "sourceObject": "exchange",
            "sourceIdentifiers": exchange_identifiers(element),
            "sourceClassification": source_classification,
            "exchange": element.trace(&[])
        }),
    );
    let stable_seed = flow_stable_seed(
        element,
        version,
        flow_type,
        &name,
        sub_category,
        location,
        canonical_unit.unwrap_or_default(),
    );
    CanonicalEntity {
        entity_type: "flows".to_owned(),
        internal_id: declared_id.map_or_else(|| stable_id(&stable_seed), ToOwned::to_owned),
        external_id: declared_id.map(ToOwned::to_owned),
        name: Some(name),
        category_path: element
            .attr("category")
            .into_iter()
            .chain(element.attr("subCategory"))
            .map(ToOwned::to_owned)
            .collect(),
        raw,
    }
}

fn canonical_technosphere_unit(raw_unit: &str) -> (&str, Option<&'static str>) {
    let trimmed = raw_unit.trim();
    match trimmed {
        "MJ" => return ("MJ", None),
        "kWh" | "kwh" | "KWH" | "KWh" => return ("MJ", Some("3.6")),
        "MWh" | "MWH" => return ("MJ", Some("3600")),
        "Wh" => return ("MJ", Some("0.0036")),
        "GJ" => return ("MJ", Some("1000")),
        "kJ" | "KJ" => return ("MJ", Some("0.001")),
        _ => {}
    }
    match trimmed.to_ascii_lowercase().as_str() {
        "nm3" | "nm^3" | "nm³" | "m3" | "m^3" | "m³" => ("m3", None),
        "p" | "unit" | "units" | "unit(s)" | "item" | "items" | "item(s)" | "piece" | "pieces"
        | "pcs" => ("p", None),
        _ => (trimmed, None),
    }
}

fn flow_stable_seed(
    element: &XmlNode,
    version: EcoSpoldVersion,
    flow_type: &str,
    name: &str,
    sub_category: Option<&str>,
    location: Option<&str>,
    canonical_unit: &str,
) -> String {
    let cas = element.attr("CASNumber").unwrap_or_default();
    let formula = element
        .attr("formula")
        .or_else(|| element.child_text("sumFormula"))
        .unwrap_or_default();
    if flow_type == "ELEMENTARY_FLOW" || !matches!(version, EcoSpoldVersion::One) {
        let mut stable_seed = format!(
            "{}/flow/{flow_type}/{name}/{cas}/{formula}/{}/{canonical_unit}",
            version.format(),
            element.attr("category").unwrap_or_default(),
        );
        if let Some(sub_category) = sub_category {
            stable_seed.push_str("|sub=");
            stable_seed.push_str(sub_category);
        }
        if let Some(location) = location {
            stable_seed.push_str("|loc=");
            stable_seed.push_str(location);
        }
        return stable_seed;
    }
    // Product/Waste technosphere identity ignores drifting consumer/provider
    // `category`/`subCategory` strings and uses the canonicalized unit so
    // aliases (`Nm3`/`m3`, `p`/`unit`, `kWh`/`MJ`) share one stable UUIDv5.
    let mut stable_seed = format!(
        "{}/flow/{flow_type}/{}/{cas}/{formula}/{canonical_unit}",
        version.format(),
        name.trim(),
    );
    if let Some(location) = location {
        stable_seed.push_str("|loc=");
        stable_seed.push_str(location);
    }
    stable_seed
}

fn insert_ecospold1_elementary_categorization(
    category: Option<&str>,
    sub_category: Option<&str>,
    flow_name: &str,
    raw: &mut Map<String, Value>,
) {
    if let Some(labels) = ecospold1_elementary_categorization(category, sub_category, flow_name) {
        raw.insert(
            "elementaryCategorization".to_owned(),
            Value::Array(
                labels
                    .into_iter()
                    .enumerate()
                    .map(|(level, text)| json!({"level": level.to_string(), "text": text}))
                    .collect(),
            ),
        );
    }
}

fn classify_flow_type(element: &XmlNode) -> &'static str {
    if element.name == "elementaryExchange" {
        return "ELEMENTARY_FLOW";
    }
    if element.name == "intermediateExchange" {
        return "PRODUCT_FLOW";
    }
    let input_group = declared(
        element
            .attr("inputGroup")
            .or_else(|| element.child_text("inputGroup")),
    );
    let output_group = declared(
        element
            .attr("outputGroup")
            .or_else(|| element.child_text("outputGroup")),
    );
    if input_group == Some("4") || output_group == Some("4") {
        return "ELEMENTARY_FLOW";
    }
    if input_group.is_some() || output_group.is_some() {
        return "PRODUCT_FLOW";
    }
    if element
        .attr("category")
        .is_some_and(is_elementary_category_fallback)
    {
        "ELEMENTARY_FLOW"
    } else {
        "PRODUCT_FLOW"
    }
}

fn is_elementary_category_fallback(category: &str) -> bool {
    let category = category.trim().to_ascii_lowercase();
    matches!(
        category.as_str(),
        "air" | "water" | "soil" | "resource" | "resources"
    ) || category.starts_with("emissions to ")
        || category.starts_with("resources ")
        || category.starts_with("resource ")
}

fn ecospold1_elementary_categorization(
    category: Option<&str>,
    sub_category: Option<&str>,
    flow_name: &str,
) -> Option<Vec<&'static str>> {
    let category = declared(category)?.to_ascii_lowercase();
    let sub = sub_category.unwrap_or_default().to_ascii_lowercase();
    if category == "air" || category == "emissions to air" {
        let leaf = if sub.contains("indoor") {
            "Emissions to air, indoor"
        } else if sub.contains("long-term") {
            "Emissions to air, unspecified (long-term)"
        } else if sub.contains("stratosphere") {
            "Emissions to lower stratosphere and upper troposphere"
        } else if sub.contains("high. pop") || sub.contains("urban") {
            "Emissions to urban air close to ground"
        } else if sub.contains("low. pop") || sub.contains("non-urban") {
            "Emissions to non-urban air or from high stacks"
        } else {
            "Emissions to air, unspecified"
        };
        return Some(vec!["Emissions", "Emissions to air", leaf]);
    }
    if category == "water" || category == "emissions to water" {
        let leaf = if sub.contains("long-term") {
            "Emissions to water, unspecified (long-term)"
        } else if sub.contains("ocean") || sub.contains("sea") {
            "Emissions to sea water"
        } else if sub.contains("river")
            || sub.contains("lake")
            || sub.contains("groundwater")
            || sub.contains("fossilwater")
            || sub.contains("fresh")
            || sub.contains("surface")
        {
            "Emissions to fresh water"
        } else {
            "Emissions to water, unspecified"
        };
        return Some(vec!["Emissions", "Emissions to water", leaf]);
    }
    if category == "soil" || category == "emissions to soil" {
        if sub.contains("industrial") {
            return Some(vec![
                "Emissions",
                "Emissions to industrial soil",
                "Other emissions to industrial soil",
            ]);
        }
        let leaf = if sub.contains("long-term") {
            "Emissions to soil, unspecified (long-term)"
        } else if sub.contains("non-agricultural") || sub.contains("forestry") {
            "Emissions to non-agricultural soil"
        } else if sub.contains("agricultural") {
            "Emissions to agricultural soil"
        } else {
            "Emissions to soil, unspecified"
        };
        return Some(vec!["Emissions", "Emissions to soil", leaf]);
    }
    if category == "resource" || category == "resources" {
        if sub.contains("land") {
            let lower_name = flow_name.trim().to_ascii_lowercase();
            if lower_name.starts_with("occupation") {
                return Some(vec!["Land use", "Land occupation"]);
            }
            if lower_name.starts_with("transformation") {
                return Some(vec!["Land use", "Land transformation"]);
            }
            return Some(vec!["Land use"]);
        }
        if sub.contains("ground") {
            return Some(vec!["Resources", "Resources from ground"]);
        }
        if sub.contains("water") {
            return Some(vec!["Resources", "Resources from water"]);
        }
        if sub.contains("air") {
            return Some(vec!["Resources", "Resources from air"]);
        }
        if sub.contains("biotic") || sub.contains("biosphere") {
            return Some(vec!["Resources", "Resources from biosphere"]);
        }
        return Some(vec!["Resources"]);
    }
    if category == "non material emissions" || category == "economic issues" {
        return Some(vec!["Other elementary flows"]);
    }
    None
}

fn flow_name_facts(
    element: &XmlNode,
    version: EcoSpoldVersion,
    flow_name: &str,
    process_location: Option<&str>,
) -> Option<Value> {
    let is_reference_output = declared(
        element
            .attr("outputGroup")
            .or_else(|| element.child_text("outputGroup")),
    ) == Some("0");
    let route = declared_non_dash(
        element
            .attr("treatmentStandardsRoutes")
            .or_else(|| element.child_text("treatmentStandardsRoutes")),
    )
    .map(ToOwned::to_owned)
    .or_else(|| ecospold_route_fact(element, version, flow_name));
    let mix = declared_non_dash(
        element
            .attr("mixAndLocationTypes")
            .or_else(|| element.child_text("mixAndLocationTypes")),
    )
    .map(ToOwned::to_owned)
    .or_else(|| {
        declared_non_dash(
            element
                .attr("location")
                .or_else(|| element.child_text("location")),
        )
        .map(ToOwned::to_owned)
    })
    .or_else(|| ecospold_name_mix_fact(flow_name))
    .or_else(|| {
        is_reference_output
            .then(|| declared_non_dash(process_location).map(ToOwned::to_owned))
            .flatten()
    });

    let mut parts = Map::new();
    if let Some(route) = route {
        parts.insert("treatmentStandardsRoutes".to_owned(), Value::String(route));
    }
    if let Some(mix) = mix {
        parts.insert("mixAndLocationTypes".to_owned(), Value::String(mix));
    }
    (!parts.is_empty()).then_some(Value::Object(parts))
}

fn declared_non_dash(value: Option<&str>) -> Option<&str> {
    declared(value).filter(|value| *value != "-")
}

fn ecospold_route_fact(
    element: &XmlNode,
    version: EcoSpoldVersion,
    flow_name: &str,
) -> Option<String> {
    if matches!(version, EcoSpoldVersion::Two)
        && let Some(value) = element
            .descendants_named("classificationValue")
            .filter_map(XmlNode::trimmed_text)
            .find_map(|value| declared_non_dash(Some(value)))
    {
        return Some(value.to_owned());
    }
    // Keep global (category, subCategory) and local (localCategory, localSubCategory)
    // taxonomy pairs atomic so fields from different namespaces are never mixed.
    let global_cat = declared_non_dash(element.attr("category"));
    let global_sub = declared_non_dash(element.attr("subCategory"));
    let (category, sub_category) = if global_cat.is_some() || global_sub.is_some() {
        (global_cat, global_sub)
    } else {
        (
            declared_non_dash(element.attr("localCategory")),
            declared_non_dash(element.attr("localSubCategory")),
        )
    };
    match (category, sub_category) {
        (Some(cat), Some(sub))
            if !sub.eq_ignore_ascii_case("unspecified") && !sub.eq_ignore_ascii_case(cat) =>
        {
            Some(format!("{cat} / {sub}"))
        }
        (Some(cat), _) => Some(cat.to_owned()),
        (None, Some(sub)) => Some(sub.to_owned()),
        (None, None) => {
            let segments: Vec<&str> = flow_name
                .split(';')
                .map(str::trim)
                .filter(|segment| declared_non_dash(Some(segment)).is_some())
                .collect();
            if segments.len() > 1 {
                let route_segments: Vec<&str> = segments[1..]
                    .iter()
                    .copied()
                    .filter(|segment| !is_ecospold_mix_segment(segment))
                    .collect();
                if !route_segments.is_empty() {
                    return Some(route_segments.join("; "));
                }
            }
            None
        }
    }
}

fn ecospold_name_mix_fact(flow_name: &str) -> Option<String> {
    let delimiter = if flow_name.contains(';') { ';' } else { ',' };
    let segments: Vec<&str> = flow_name
        .split(delimiter)
        .map(str::trim)
        .filter(|segment| declared_non_dash(Some(segment)).is_some())
        .collect();
    if segments.len() <= 1 {
        return None;
    }
    let mix_segments: Vec<&str> = segments[1..]
        .iter()
        .copied()
        .filter(|segment| is_ecospold_mix_segment(segment))
        .collect();
    (!mix_segments.is_empty()).then(|| mix_segments.join("; "))
}

fn is_ecospold_mix_segment(segment: &str) -> bool {
    let lower = segment.trim().to_ascii_lowercase();
    lower.starts_with("at ")
        || [
            "production mix",
            "supply mix",
            "consumption mix",
            "grid mix",
            "electricity mix",
            "market for",
            "market group",
        ]
        .iter()
        .any(|needle| lower.contains(needle))
}

fn exchange_value(
    element: &XmlNode,
    flow: &CanonicalEntity,
    index: usize,
    version: EcoSpoldVersion,
) -> Map<String, Value> {
    let has_input_group = declared(
        element
            .attr("inputGroup")
            .or_else(|| element.child_text("inputGroup")),
    )
    .is_some();
    let has_output_group = declared(
        element
            .attr("outputGroup")
            .or_else(|| element.child_text("outputGroup")),
    )
    .is_some();
    let is_input = has_input_group
        || (!has_output_group
            && element.attr("category").is_some_and(|category| {
                let category = category.trim().to_ascii_lowercase();
                category == "resource"
                    || category == "resources"
                    || category.starts_with("resources ")
                    || category.starts_with("resource ")
            }));
    let amount = element
        .attr("amount")
        .or_else(|| element.attr("meanValue"))
        .or_else(|| element.child_text("amount"))
        .unwrap_or("0");
    let raw_unit = element
        .attr("unit")
        .or_else(|| element.child_text("unitName"));
    let canonicalize_tech_unit = matches!(version, EcoSpoldVersion::One)
        && flow
            .raw
            .get("flowType")
            .and_then(Value::as_str)
            .is_some_and(|flow_type| flow_type != "ELEMENTARY_FLOW")
        && flow.external_id.is_none();
    let (canonical_unit, unit_scale_factor) = match raw_unit {
        Some(unit) if canonicalize_tech_unit => {
            let (canon, factor) = canonical_technosphere_unit(unit);
            (Some(canon), factor)
        }
        Some(unit) => (Some(unit), None),
        None => (None, None),
    };
    let mut value = Map::from_iter([
        ("internalId".to_owned(), json!(index.saturating_add(1))),
        (
            "flow".to_owned(),
            json!({"@id": flow.internal_id, "name": flow.name}),
        ),
        (
            "flowRefId".to_owned(),
            Value::String(flow.internal_id.clone()),
        ),
        (
            "flowName".to_owned(),
            Value::String(flow.name.clone().unwrap_or_else(|| "Flow".to_owned())),
        ),
        ("isInput".to_owned(), Value::Bool(is_input)),
        ("amount".to_owned(), Value::String(amount.to_owned())),
        (
            "sourceFormat".to_owned(),
            Value::String(version.format().to_owned()),
        ),
    ]);
    if let Some(unit) = canonical_unit {
        value.insert("unitName".to_owned(), Value::String(unit.to_owned()));
        if let Some(raw) = raw_unit.map(str::trim)
            && raw != unit
        {
            value.insert("sourceUnitName".to_owned(), Value::String(raw.to_owned()));
        }
    }
    if let Some(location) = declared(
        element
            .attr("location")
            .or_else(|| element.child_text("location")),
    ) {
        value.insert("location".to_owned(), Value::String(location.to_owned()));
    }
    apply_exchange_semantics(element, version, &mut value);
    if let (Some(factor_str), Some(raw), Some(canon)) =
        (unit_scale_factor, raw_unit.map(str::trim), canonical_unit)
    {
        rescale_exchange_for_canonical_unit(&mut value, factor_str, raw, canon);
    }
    value
}

fn rescale_exchange_for_canonical_unit(
    exchange: &mut Map<String, Value>,
    factor_str: &str,
    source_unit: &str,
    target_unit: &str,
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
        Value::String((parsed_amount * &factor).normalized().to_string()),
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
                Value::String((parsed_bound * &factor).normalized().to_string()),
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
            "crossProperty": false,
        }),
    );
}

fn apply_exchange_semantics(
    element: &XmlNode,
    version: EcoSpoldVersion,
    value: &mut Map<String, Value>,
) {
    for (source, target) in [
        ("minValue", "minimumAmount"),
        ("minAmount", "minimumAmount"),
        ("maxValue", "maximumAmount"),
        ("maxAmount", "maximumAmount"),
        ("standardDeviation95", "relativeStandardDeviation95In"),
        ("activityLinkId", "activityLinkId"),
        ("productionVolumeAmount", "productionVolumeAmount"),
        ("unitId", "unitId"),
    ] {
        if !value.contains_key(target)
            && let Some(field) = declared(element.attr(source))
        {
            value.insert(target.to_owned(), Value::String(field.to_owned()));
        }
    }
    let source_id = match version {
        EcoSpoldVersion::One => element.attr("number"),
        EcoSpoldVersion::Two => element
            .attr("id")
            .or_else(|| element.attr("intermediateExchangeId"))
            .or_else(|| element.attr("elementaryExchangeId")),
    };
    if let Some(source_id) = source_id {
        value.insert(
            match version {
                EcoSpoldVersion::One => "sourceExchangeNumber",
                EcoSpoldVersion::Two => "sourceExchangeId",
            }
            .to_owned(),
            Value::String(source_id.to_owned()),
        );
    }
    if element
        .attr("isCalculatedAmount")
        .is_some_and(|value| value.eq_ignore_ascii_case("true"))
    {
        value.insert(
            "dataDerivationTypeStatus".to_owned(),
            Value::String("Calculated".to_owned()),
        );
    }
    if let Some(kind) = uncertainty_type(element, version) {
        value.insert(
            "uncertaintyDistributionType".to_owned(),
            Value::String(kind.to_owned()),
        );
    }
    if let Some(comment) = element
        .attr("generalComment")
        .and_then(|value| declared(Some(value)))
        .map(ToOwned::to_owned)
        .or_else(|| {
            element
                .descendants_named("comment")
                .find_map(first_nested_text)
        })
    {
        value.insert("generalComment".to_owned(), Value::String(comment));
    }
    let source_classification = exchange_classification(element);
    value.insert(
        "sourceTrace".to_owned(),
        json!({
            "format": version.format(),
            "sourceObject": "exchange",
            "sourceIdentifiers": exchange_identifiers(element),
            "sourceClassification": source_classification,
            "exchange": element.trace(&[])
        }),
    );
}

fn uncertainty_type(element: &XmlNode, version: EcoSpoldVersion) -> Option<&'static str> {
    if let EcoSpoldVersion::One = version {
        return element.attr("uncertaintyType").and_then(|value| {
            match value.trim().to_ascii_lowercase().as_str() {
                "0" | "undefined" => Some("undefined"),
                "1" | "lognormal" | "log-normal" => Some("log-normal"),
                "2" | "normal" => Some("normal"),
                "3" | "triangular" => Some("triangular"),
                "4" | "uniform" => Some("uniform"),
                _ => None,
            }
        });
    }
    let uncertainty = element.child("uncertainty")?;
    for child in &uncertainty.children {
        match child.name.to_ascii_lowercase().as_str() {
            "lognormal" => return Some("log-normal"),
            "normal" => return Some("normal"),
            "triangular" => return Some("triangular"),
            "uniform" => return Some("uniform"),
            _ => {}
        }
    }
    None
}

fn exchange_identifiers(element: &XmlNode) -> Value {
    json!({
        "id": element.attr("id"),
        "intermediateExchangeId": element.attr("intermediateExchangeId"),
        "elementaryExchangeId": element.attr("elementaryExchangeId"),
        "activityLinkId": element.attr("activityLinkId"),
        "unitId": element.attr("unitId")
    })
}

fn exchange_classification(element: &XmlNode) -> Value {
    let classifications = element
        .descendants_named("classification")
        .map(classification_trace)
        .collect::<Vec<_>>();
    json!({
        "category": element.attr("category"),
        "subCategory": element.attr("subCategory"),
        "localCategory": element.attr("localCategory"),
        "localSubCategory": element.attr("localSubCategory"),
        "classifications": classifications
    })
}

fn year(value: &str) -> Option<u32> {
    value
        .split(|character: char| !character.is_ascii_digit())
        .find(|part| part.len() == 4)
        .and_then(|part| part.parse().ok())
}

fn uuid_in_label(label: &str) -> Option<&str> {
    label
        .split(|character: char| !(character.is_ascii_hexdigit() || character == '-'))
        .find(|part| Uuid::parse_str(part).is_ok())
}

fn stable_id(seed: &str) -> String {
    Uuid::new_v5(&Uuid::NAMESPACE_URL, seed.as_bytes()).to_string()
}

#[cfg(test)]
mod tests {
    use tempfile::tempdir;
    use tidas_runtime::{CancellationToken, MemoryBudget};
    use tidas_validation::{ValidationRequest, validate_tidas_package};

    use super::*;
    use crate::report::IssueSpool;
    use crate::writers::{TidasWriteRequest, write_tidas_package};

    const ECOSPOLD1_RICH: &str = r#"<ecoSpold><dataset><metaInformation><processInformation>
      <referenceFunction name="steel" generalComment="note" category="metals" localCategory="local metals" includedProcesses="gate to gate"/>
      <geography location="CH" text="Swiss boundary"/>
      <technology text="electric arc"/>
      <timePeriod startDate="2020-01-01" endDate="2023-12-31">survey period</timePeriod>
      </processInformation><modellingAndValidation><representativeness productionVolume="123 kg" samplingProcedure="survey" uncertaintyAdjustments="pedigree" extrapolations="Swiss use"/>
      </modellingAndValidation><sources><source sourceNumber="10" firstAuthor="A. Author" year="2021" title="Steel source"/></sources></metaInformation>
      <flowData><exchange number="1" name="steel" unit="kg" amount="1" outputGroup="0"/>
      <exchange number="2" name="carbon dioxide" CASNumber="124-38-9" formula="CO2" localName="CO2 local" unit="kg" amount="2.5000000000000001" outputGroup="4" category="air" localCategory="local air" minValue="1.2" maxValue="3.4" uncertaintyType="1" standardDeviation95="12.3456" generalComment="measured"/>
      </flowData></dataset></ecoSpold>"#;

    const ECOSPOLD2_RICH: &str = r#"<ecoSpold><activityDataset><activityDescription>
      <activity id="22222222-2222-4222-8222-222222222222"><activityName>steel</activityName><generalComment><text>activity note</text></generalComment></activity>
      <classification classificationId="activity-class"><classificationSystem>activity classes</classificationSystem><classificationValue>energy systems</classificationValue></classification>
      <timePeriod><startDate>2024-01-01</startDate><endDate>2025-12-31</endDate><comment>temporal note</comment></timePeriod>
      <geography><shortname>CH</shortname><comment>Swiss geography</comment></geography>
      <technology><comment>heat pump route</comment></technology></activityDescription><flowData>
      <intermediateExchange id="11111111-1111-4111-8111-111111111111" intermediateExchangeId="11111111-1111-4111-8111-111111111111" amount="1" productionVolumeAmount="42" isCalculatedAmount="true"><name>steel</name><unitName>kg</unitName><outputGroup>0</outputGroup></intermediateExchange>
      <intermediateExchange id="33333333-3333-4333-8333-333333333333" amount="0.2" activityLinkId="aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa" isCalculatedAmount="true"><name>linked input</name><unitName>kg</unitName><classification classificationId="input-class"><classificationValue>linked class</classificationValue></classification><comment>linked comment</comment><uncertainty><lognormal variance="0.12"/></uncertainty><inputGroup>5</inputGroup></intermediateExchange>
      </flowData></activityDataset></ecoSpold>"#;

    #[test]
    fn both_ecospold_versions_write_valid_tidas() {
        for (version, file_name, xml) in [
            (
                EcoSpoldVersion::One,
                "one.xml",
                r#"<ecoSpold><dataset><metaInformation><processInformation><referenceFunction name="steel"/></processInformation></metaInformation><flowData><exchange number="1" name="steel" unit="kg" amount="1" outputGroup="0" treatmentStandardsRoutes="production route" mixAndLocationTypes="GLO"/><exchange number="2" name="carbon dioxide" unit="kg" amount="2.5" outputGroup="4" category="air"/></flowData></dataset></ecoSpold>"#,
            ),
            (
                EcoSpoldVersion::Two,
                "two.spold",
                r#"<ecoSpold><activityDataset><activityDescription><activity id="22222222-2222-4222-8222-222222222222"><activityName>steel</activityName></activity></activityDescription><flowData><intermediateExchange id="11111111-1111-4111-8111-111111111111" amount="1" treatmentStandardsRoutes="production route" mixAndLocationTypes="GLO"><name>steel</name><unitName>kg</unitName><outputGroup>0</outputGroup></intermediateExchange><elementaryExchange id="44444444-4444-4444-8444-444444444444" amount="2.5"><name>carbon dioxide</name><unitName>kg</unitName><outputGroup>4</outputGroup></elementaryExchange></flowData></activityDataset></ecoSpold>"#,
            ),
        ] {
            let directory = tempdir().unwrap();
            let source = directory.path().join(file_name);
            std::fs::write(&source, xml).unwrap();
            let cancellation = CancellationToken::default();
            let memory_budget = MemoryBudget::new(16 * 1024 * 1024);
            let mut store = CanonicalStore::create(Some(directory.path())).unwrap();
            let mut issues = IssueSpool::new(Vec::new(), 64 * 1024);
            read_ecospold(
                &AdapterContext {
                    source: &source,
                    cancellation: &cancellation,
                    memory_budget: &memory_budget,
                    max_entry_bytes: 1024 * 1024,
                },
                &mut store,
                &mut issues,
                version,
            )
            .unwrap();
            issues.finish().unwrap();
            assert_eq!(store.counts()["processes"], 1);
            assert_eq!(store.counts()["flows"], 2);
            let output = directory.path().join("tidas");
            write_tidas_package(&TidasWriteRequest {
                store: &store,
                output_dir: &output,
                cancellation: &cancellation,
                memory_budget: &memory_budget,
            })
            .unwrap();
            let validation_issues = directory.path().join("validation-issues.jsonl");
            let validation = validate_tidas_package(&ValidationRequest {
                input_dir: output,
                issue_spool: Some(validation_issues.clone()),
                cancellation: cancellation.clone(),
                memory_budget: memory_budget.clone(),
                queue_capacity: 2,
                progress: None,
            })
            .unwrap();
            assert!(
                validation.summary.ok,
                "{:?}\n{}",
                validation.summary,
                std::fs::read_to_string(validation_issues).unwrap()
            );
        }
    }

    #[test]
    fn ecospold1_semantics_are_preserved_in_the_disk_store() {
        let directory = tempdir().unwrap();
        let source = directory
            .path()
            .join("process_64e926e8-dd48-3704-b902-daaf546087c4.xml");
        std::fs::write(&source, ECOSPOLD1_RICH).unwrap();
        let cancellation = CancellationToken::default();
        let memory_budget = MemoryBudget::new(16 * 1024 * 1024);
        let mut store = CanonicalStore::create(Some(directory.path())).unwrap();
        let mut issues = IssueSpool::new(Vec::new(), 64 * 1024);
        read_ecospold(
            &AdapterContext {
                source: &source,
                cancellation: &cancellation,
                memory_budget: &memory_budget,
                max_entry_bytes: 1024 * 1024,
            },
            &mut store,
            &mut issues,
            EcoSpoldVersion::One,
        )
        .unwrap();
        let process = store
            .iter_type("processes")
            .unwrap()
            .next()
            .unwrap()
            .unwrap();
        assert_eq!(process.internal_id, "64e926e8-dd48-3704-b902-daaf546087c4");
        assert_eq!(process.raw["dataSetValidUntil"], 2023);
        assert_eq!(process.raw["technologyDescription"], "electric arc");
        assert_eq!(process.raw["productionVolume"], "123 kg");
        assert_eq!(
            process.raw["sourceClassification"]["localCategory"],
            "local metals"
        );
        assert_eq!(store.counts()["sources"], 1);
        let exchanges = store
            .iter_process_exchanges(&process.internal_id)
            .unwrap()
            .collect::<Result<Vec<_>, _>>()
            .unwrap();
        assert_eq!(exchanges[1]["minimumAmount"], "1.2");
        assert_eq!(exchanges[1]["uncertaintyDistributionType"], "log-normal");
        assert_eq!(exchanges[1]["sourceExchangeNumber"], "2");
        let flow = store
            .iter_type("flows")
            .unwrap()
            .filter_map(Result::ok)
            .find(|flow| flow.name.as_deref() == Some("carbon dioxide"))
            .unwrap();
        assert_eq!(flow.raw["sumFormula"], "CO2");
        assert_eq!(flow.raw["synonyms"], "CO2 local");
    }

    #[test]
    fn ecospold2_semantics_are_preserved_in_the_disk_store() {
        let directory = tempdir().unwrap();
        let source = directory.path().join("rich.spold");
        std::fs::write(&source, ECOSPOLD2_RICH).unwrap();
        let cancellation = CancellationToken::default();
        let memory_budget = MemoryBudget::new(16 * 1024 * 1024);
        let mut store = CanonicalStore::create(Some(directory.path())).unwrap();
        let mut issues = IssueSpool::new(Vec::new(), 64 * 1024);
        read_ecospold(
            &AdapterContext {
                source: &source,
                cancellation: &cancellation,
                memory_budget: &memory_budget,
                max_entry_bytes: 1024 * 1024,
            },
            &mut store,
            &mut issues,
            EcoSpoldVersion::Two,
        )
        .unwrap();
        let process = store
            .iter_type("processes")
            .unwrap()
            .next()
            .unwrap()
            .unwrap();
        assert_eq!(process.internal_id, "22222222-2222-4222-8222-222222222222");
        assert_eq!(process.raw["referenceYear"], 2024);
        assert_eq!(process.raw["dataSetValidUntil"], 2025);
        assert_eq!(process.raw["locationDescription"], "Swiss geography");
        assert_eq!(process.raw["technologyDescription"], "heat pump route");
        assert_eq!(
            process.raw["sourceClassification"][0]["classificationValue"][0],
            "energy systems"
        );
        let exchanges = store
            .iter_process_exchanges(&process.internal_id)
            .unwrap()
            .collect::<Result<Vec<_>, _>>()
            .unwrap();
        assert_eq!(exchanges[1]["dataDerivationTypeStatus"], "Calculated");
        assert_eq!(exchanges[1]["uncertaintyDistributionType"], "log-normal");
        assert_eq!(
            exchanges[1]["sourceTrace"]["sourceIdentifiers"]["activityLinkId"],
            "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa"
        );
    }

    fn import_ecospold1_fixture(xml: &str) -> (tempfile::TempDir, Value, Vec<Value>) {
        let directory = tempdir().unwrap();
        let source = directory.path().join("ecospold1_fixture.xml");
        std::fs::write(&source, xml).unwrap();
        let output = directory.path().join("output");
        let report = crate::run_import(&crate::ImportRequest {
            source,
            requested_format: Some(SourceFormat::Ecospold1),
            output_dir: output.clone(),
            target: crate::ImportTarget::Both,
            write_mapping: false,
            write_process_bundles: false,
            cancellation: CancellationToken::default(),
            memory_budget: MemoryBudget::new(32 * 1024 * 1024),
            queue_capacity: 2,
            max_entry_bytes: 1024 * 1024,
            max_issue_bytes: 64 * 1024,
        })
        .unwrap();
        assert_eq!(report.error_count, 0);
        assert_eq!(report.tidas_validation_issue_count, 0);
        assert_eq!(report.ilcd_validation_issue_count, Some(0));
        let process_file = std::fs::read_dir(output.join("tidas/processes"))
            .unwrap()
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .find(|path| path.extension().is_some_and(|ext| ext == "json"))
            .unwrap();
        let process_doc: Value =
            serde_json::from_slice(&std::fs::read(process_file).unwrap()).unwrap();
        let exchanges = process_doc["processDataSet"]["exchanges"]["exchange"]
            .as_array()
            .unwrap()
            .clone();
        let flows = exchanges
            .iter()
            .map(|exchange| {
                let flow_id = exchange["referenceToFlowDataSet"]["@refObjectId"]
                    .as_str()
                    .unwrap();
                serde_json::from_slice(
                    &std::fs::read(output.join("tidas/flows").join(format!("{flow_id}.json")))
                        .unwrap(),
                )
                .unwrap()
            })
            .collect();
        (directory, process_doc, flows)
    }

    #[test]
    fn ecospold1_preserves_geo_product_identity_and_group_types() {
        let xml = r#"<ecoSpold xmlns="http://www.EcoInvent.org/EcoSpold01">
          <dataset>
            <metaInformation>
              <processInformation>
                <referenceFunction name="steel fabrication" category="metals" subCategory="steel"/>
                <geography location="CH"/>
              </processInformation>
            </metaInformation>
            <flowData>
              <exchange number="1" name="steel fabrication" category="metals" subCategory="steel" location="CH" unit="kg" meanValue="1" outputGroup="0" treatmentStandardsRoutes="fabrication route"/>
              <exchange number="2" name="electricity, medium voltage" category="electricity" subCategory="production mix" location="CH" unit="kWh" meanValue="0.6" inputGroup="5" treatmentStandardsRoutes="grid mix"/>
              <exchange number="3" name="electricity, medium voltage" category="electricity" subCategory="production mix" location="DE" unit="kWh" meanValue="0.4" inputGroup="5" treatmentStandardsRoutes="grid mix"/>
              <exchange number="4" name="Tap water, at user" category="water supply" subCategory="production" location="CH" unit="kg" meanValue="5.0" inputGroup="5" treatmentStandardsRoutes="municipal supply"/>
              <exchange number="5" name="Treatment, sewage, unpolluted" category="wastewater treatment" subCategory="unspecified" location="CH" unit="m3" meanValue="0.005" inputGroup="5" treatmentStandardsRoutes="treatment service"/>
              <exchange number="6" name="Compressed air" category="compressed air" subCategory="unspecified" location="RER" unit="m3" meanValue="0.2" inputGroup="5" treatmentStandardsRoutes="industrial supply"/>
              <exchange number="7" name="recovered material" category="resource management" subCategory="recycling" location="CH" unit="kg" meanValue="0.1" outputGroup="2" treatmentStandardsRoutes="secondary route"/>
            </flowData>
          </dataset>
        </ecoSpold>"#;

        let (_dir, process_doc, flows) = import_ecospold1_fixture(xml);
        let exchanges = process_doc["processDataSet"]["exchanges"]["exchange"]
            .as_array()
            .unwrap();
        assert_eq!(exchanges.len(), 7);
        assert_eq!(exchanges[1]["location"], "CH");
        assert_eq!(exchanges[2]["location"], "DE");
        assert_ne!(
            exchanges[1]["referenceToFlowDataSet"]["@refObjectId"],
            exchanges[2]["referenceToFlowDataSet"]["@refObjectId"]
        );
        assert_eq!(
            flows[1]["flowDataSet"]["flowInformation"]["dataSetInformation"]["name"]["mixAndLocationTypes"]
                ["#text"],
            "CH"
        );
        assert_eq!(
            flows[2]["flowDataSet"]["flowInformation"]["dataSetInformation"]["name"]["mixAndLocationTypes"]
                ["#text"],
            "DE"
        );
        for idx in [3_usize, 4, 5] {
            assert_eq!(
                flows[idx]["flowDataSet"]["modellingAndValidation"]["LCIMethod"]["typeOfDataSet"],
                "Product flow"
            );
            assert_eq!(exchanges[idx]["exchangeDirection"], "Input");
        }
        assert_eq!(exchanges[6]["exchangeDirection"], "Output");
        assert_eq!(
            flows[6]["flowDataSet"]["modellingAndValidation"]["LCIMethod"]["typeOfDataSet"],
            "Product flow"
        );
    }

    #[test]
    fn ecospold1_preserves_elementary_subcompartments_and_categories() {
        let xml = r#"<ecoSpold xmlns="http://www.EcoInvent.org/EcoSpold01">
          <dataset>
            <metaInformation>
              <processInformation>
                <referenceFunction name="steel fabrication" category="metals" subCategory="steel"/>
                <geography location="CH"/>
              </processInformation>
            </metaInformation>
            <flowData>
              <exchange number="1" name="steel fabrication" category="metals" subCategory="steel" location="CH" unit="kg" meanValue="1" outputGroup="0" treatmentStandardsRoutes="fabrication route"/>
              <exchange number="2" name="Carbon dioxide" CASNumber="124-38-9" formula="CO2" category="emissions to air" subCategory="high. pop." unit="kg" meanValue="1.1" outputGroup="4"/>
              <exchange number="3" name="Carbon dioxide" CASNumber="124-38-9" formula="CO2" category="emissions to air" subCategory="low. pop." unit="kg" meanValue="0.9" outputGroup="4"/>
              <exchange number="4" name="Nitrate" category="emissions to water" subCategory="river" unit="kg" meanValue="0.02" outputGroup="4"/>
              <exchange number="5" name="Zinc" category="emissions to soil" subCategory="agricultural" unit="kg" meanValue="0.001" outputGroup="4"/>
              <exchange number="6" name="Iron" category="resources" subCategory="in ground" unit="kg" meanValue="1.2" inputGroup="4"/>
              <exchange number="7" name="Occupation, industrial area" category="resources" subCategory="land" unit="m2a" meanValue="0.5" inputGroup="4"/>
              <exchange number="8" name="Heat, waste" category="non material emissions" subCategory="unspecified" unit="MJ" meanValue="0.3" outputGroup="4"/>
            </flowData>
          </dataset>
        </ecoSpold>"#;

        let (_dir, process_doc, flows) = import_ecospold1_fixture(xml);
        let exchanges = process_doc["processDataSet"]["exchanges"]["exchange"]
            .as_array()
            .unwrap();
        assert_ne!(
            exchanges[1]["referenceToFlowDataSet"]["@refObjectId"],
            exchanges[2]["referenceToFlowDataSet"]["@refObjectId"]
        );
        let leaf_cat = |idx: usize| -> String {
            assert_eq!(
                flows[idx]["flowDataSet"]["modellingAndValidation"]["LCIMethod"]["typeOfDataSet"],
                "Elementary flow"
            );
            flows[idx]["flowDataSet"]["flowInformation"]["dataSetInformation"]
                ["classificationInformation"]["common:elementaryFlowCategorization"]
                ["common:category"]
                .as_array()
                .unwrap()
                .last()
                .unwrap()["#text"]
                .as_str()
                .unwrap()
                .to_owned()
        };
        assert_eq!(leaf_cat(1), "Emissions to urban air close to ground");
        assert_eq!(
            leaf_cat(2),
            "Emissions to non-urban air or from high stacks"
        );
        assert_eq!(leaf_cat(3), "Emissions to fresh water");
        assert_eq!(leaf_cat(4), "Emissions to agricultural soil");
        assert_eq!(exchanges[5]["exchangeDirection"], "Input");
        assert_eq!(leaf_cat(5), "Resources from ground");
        assert_eq!(exchanges[6]["exchangeDirection"], "Input");
        assert_eq!(leaf_cat(6), "Land occupation");
        assert_eq!(leaf_cat(7), "Other elementary flows");
    }

    #[test]
    fn ecospold2_preserves_xml_entities_and_character_references() {
        let xml = r#"<ecoSpold xmlns="http://www.EcoInvent.org/EcoSpold02">
          <childActivityDataset>
            <activityDescription>
              <activity id="33333333-3333-4333-8333-333333333333">
                <activityName>Oil &amp; gas R&#38;D extraction</activityName>
              </activity>
              <geography><shortname>GLO</shortname></geography>
            </activityDescription>
            <flowData>
              <intermediateExchange id="1" intermediateExchangeId="44444444-4444-4444-8444-444444444444" amount="1" unitId="kg">
                <name>Oil &amp; gas product</name>
                <unitName>kg</unitName>
                <outputGroup>0</outputGroup>
              </intermediateExchange>
              <elementaryExchange id="2" elementaryExchangeId="55555555-5555-4555-8555-555555555555" amount="0.01" unitId="kg">
                <name>Particulates, &lt; 2.5 um</name>
                <unitName>kg</unitName>
                <compartment><compartment>air</compartment><subcompartment>unspecified</subcompartment></compartment>
                <outputGroup>4</outputGroup>
              </elementaryExchange>
            </flowData>
          </childActivityDataset>
        </ecoSpold>"#;
        let directory = tempdir().unwrap();
        let source = directory.path().join("entities.spold");
        std::fs::write(&source, xml).unwrap();
        let cancellation = CancellationToken::default();
        let memory_budget = MemoryBudget::new(16 * 1024 * 1024);
        let mut store = CanonicalStore::create(Some(directory.path())).unwrap();
        let mut issues = IssueSpool::new(Vec::new(), 64 * 1024);
        read_ecospold(
            &AdapterContext {
                source: &source,
                cancellation: &cancellation,
                memory_budget: &memory_budget,
                max_entry_bytes: 1024 * 1024,
            },
            &mut store,
            &mut issues,
            EcoSpoldVersion::Two,
        )
        .unwrap();
        let process = store
            .iter_type("processes")
            .unwrap()
            .next()
            .unwrap()
            .unwrap();
        assert_eq!(process.name.as_deref(), Some("Oil & gas R&D extraction"));
        let flow_names: Vec<String> = store
            .iter_type("flows")
            .unwrap()
            .map(|flow| flow.unwrap().name.unwrap())
            .collect();
        assert!(
            flow_names.iter().any(|name| name == "Oil & gas product"),
            "unexpected flow names: {flow_names:?}"
        );
        assert!(
            flow_names
                .iter()
                .any(|name| name == "Particulates, < 2.5 um"),
            "unexpected flow names: {flow_names:?}"
        );
    }

    #[test]
    fn ecospold1_canonicalizes_technosphere_unit_aliases_energy_and_drifting_categories() {
        let xml = r#"<ecoSpold xmlns="http://www.EcoInvent.org/EcoSpold01">
          <dataset>
            <metaInformation>
              <processInformation>
                <referenceFunction name="Natural gas, at production" category="natural gas" subCategory="production"/>
                <geography location="DZ"/>
              </processInformation>
            </metaInformation>
            <flowData>
              <exchange number="1" name="Natural gas, at production" category="natural gas" subCategory="production" location="DZ" unit="Nm3" meanValue="1" outputGroup="0" treatmentStandardsRoutes="extraction route"/>
              <exchange number="2" name="Borehole heat exchanger, 300m" category="heating systems" subCategory="infrastructure" location="CH" unit="p" meanValue="1" outputGroup="2" treatmentStandardsRoutes="infrastructure route"/>
              <exchange number="3" name="Electricity, natural gas, at power plant" category="electricity by fuel" subCategory="gas" location="FI" unit="MJ" meanValue="1" outputGroup="2" treatmentStandardsRoutes="power plant"/>
            </flowData>
          </dataset>
          <dataset>
            <metaInformation>
              <processInformation>
                <referenceFunction name="Downstream consumer" category="energy" subCategory="mix"/>
                <geography location="RER"/>
              </processInformation>
            </metaInformation>
            <flowData>
              <exchange number="1" name="Downstream consumer" category="energy" subCategory="mix" location="RER" unit="kg" meanValue="1" outputGroup="0" treatmentStandardsRoutes="consumer route"/>
              <exchange number="2" name="Natural gas, at production" category="fuels" subCategory="imported gas" location="DZ" unit="m3" meanValue="2.5" inputGroup="5"/>
              <exchange number="3" name="Borehole heat exchanger, 300m" category="geothermal" subCategory="unspecified" location="CH" unit="unit" meanValue="0.01" inputGroup="5"/>
              <exchange number="4" name="Borehole heat exchanger, 300m" category="" subCategory="" location="CH" unit="piece" meanValue="0.02" inputGroup="5"/>
              <exchange number="5" name="Electricity, natural gas, at power plant" category="electricity" subCategory="unspecified" location="FI" unit="kWh" meanValue="0.0156738333179065" minValue="0.01" maxValue="0.02" inputGroup="5"/>
            </flowData>
          </dataset>
        </ecoSpold>"#;

        let directory = tempdir().unwrap();
        let source = directory.path().join("bafu_unit_splits.xml");
        std::fs::write(&source, xml).unwrap();
        let cancellation = CancellationToken::default();
        let memory_budget = MemoryBudget::new(16 * 1024 * 1024);
        let mut store = CanonicalStore::create(Some(directory.path())).unwrap();
        let mut issues = IssueSpool::new(Vec::new(), 64 * 1024);
        read_ecospold(
            &AdapterContext {
                source: &source,
                cancellation: &cancellation,
                memory_budget: &memory_budget,
                max_entry_bytes: 1024 * 1024,
            },
            &mut store,
            &mut issues,
            EcoSpoldVersion::One,
        )
        .unwrap();

        let processes: Vec<CanonicalEntity> = store
            .iter_type("processes")
            .unwrap()
            .collect::<Result<Vec<_>, _>>()
            .unwrap();
        assert_eq!(processes.len(), 2);
        let provider_ex: Vec<Map<String, Value>> = store
            .iter_process_exchanges(&processes[0].internal_id)
            .unwrap()
            .collect::<Result<Vec<_>, _>>()
            .unwrap();
        let consumer_ex: Vec<Map<String, Value>> = store
            .iter_process_exchanges(&processes[1].internal_id)
            .unwrap()
            .collect::<Result<Vec<_>, _>>()
            .unwrap();

        // Nm3 vs m3 + drifting category/subCategory -> identical flow UUID
        assert_eq!(provider_ex[0]["flowRefId"], consumer_ex[1]["flowRefId"]);
        assert_eq!(provider_ex[0]["unitName"], "m3");
        assert_eq!(provider_ex[0]["sourceUnitName"], "Nm3");
        assert_eq!(consumer_ex[1]["unitName"], "m3");
        assert_eq!(consumer_ex[1]["amount"], "2.5");

        // p vs unit vs piece + drifting/empty category -> identical flow UUID
        assert_eq!(provider_ex[1]["flowRefId"], consumer_ex[2]["flowRefId"]);
        assert_eq!(provider_ex[1]["flowRefId"], consumer_ex[3]["flowRefId"]);
        assert_eq!(provider_ex[1]["unitName"], "p");
        assert_eq!(consumer_ex[2]["unitName"], "p");
        assert_eq!(consumer_ex[2]["sourceUnitName"], "unit");
        assert_eq!(consumer_ex[3]["sourceUnitName"], "piece");

        // MJ vs kWh -> identical flow UUID + exact 3.6 MJ/kWh scaling on amount and bounds
        assert_eq!(provider_ex[2]["flowRefId"], consumer_ex[4]["flowRefId"]);
        assert_eq!(provider_ex[2]["unitName"], "MJ");
        assert_eq!(provider_ex[2]["amount"], "1");
        assert_eq!(consumer_ex[4]["unitName"], "MJ");
        assert_eq!(consumer_ex[4]["sourceUnitName"], "kWh");
        assert_eq!(consumer_ex[4]["sourceAmount"], "0.0156738333179065");
        assert_eq!(consumer_ex[4]["amount"], "0.0564257999444634");
        assert_eq!(consumer_ex[4]["minimumAmount"], "0.036");
        assert_eq!(consumer_ex[4]["maximumAmount"], "0.072");

        // Millijoule must NOT be confused with megajoule
        assert_eq!(canonical_technosphere_unit("mJ"), ("mJ", None));
        assert_eq!(canonical_technosphere_unit("MJ"), ("MJ", None));
    }

    #[test]
    fn ecospold2_non_uuid_exchange_keeps_source_units_and_ecospold1_preserves_metadata_and_normal_sd95()
     {
        let es2_xml = r#"<ecoSpold xmlns="http://www.EcoInvent.org/EcoSpold02">
          <childActivityDataset>
            <activityDescription>
              <activity id="33333333-3333-4333-8333-333333333333"><activityName>Power</activityName></activity>
              <geography><shortname>CH</shortname></geography>
            </activityDescription>
            <flowData>
              <intermediateExchange id="1" intermediateExchangeId="44444444-4444-4444-8444-444444444444" amount="10" unitId="77777777-7777-4777-8777-777777777777" treatmentStandardsRoutes="grid" mixAndLocationTypes="CH">
                <name>Electricity</name><unitName>kWh</unitName><outputGroup>0</outputGroup>
              </intermediateExchange>
            </flowData>
          </childActivityDataset>
        </ecoSpold>"#;
        let dir = tempdir().unwrap();
        let es2_path = dir.path().join("es2.spold");
        std::fs::write(&es2_path, es2_xml).unwrap();
        let cancellation = CancellationToken::default();
        let memory_budget = MemoryBudget::new(16 * 1024 * 1024);
        let mut es2_store = CanonicalStore::create(Some(dir.path())).unwrap();
        let mut es2_issues = IssueSpool::new(Vec::new(), 64 * 1024);
        read_ecospold(
            &AdapterContext {
                source: &es2_path,
                cancellation: &cancellation,
                memory_budget: &memory_budget,
                max_entry_bytes: 1024 * 1024,
            },
            &mut es2_store,
            &mut es2_issues,
            EcoSpoldVersion::Two,
        )
        .unwrap();
        let es2_ex = es2_store
            .iter_process_exchanges("33333333-3333-4333-8333-333333333333")
            .unwrap()
            .next()
            .unwrap()
            .unwrap();
        assert_eq!(es2_ex["amount"], "10");
        assert_eq!(es2_ex["unitName"], "kWh");
        assert_eq!(es2_ex["unitId"], "77777777-7777-4777-8777-777777777777");
        assert!(es2_ex.get("sourceUnitName").is_none());

        let es1_xml = r#"<ecoSpold xmlns="http://www.EcoInvent.org/EcoSpold01">
          <dataset>
            <metaInformation><processInformation><referenceFunction name="Elec"/><geography location="FI"/></processInformation></metaInformation>
            <flowData>
              <exchange number="1" name="Elec" location="FI" unit="MJ" meanValue="1" localName="Strom lokal" outputGroup="0" treatmentStandardsRoutes="grid"/>
            </flowData>
          </dataset>
          <dataset>
            <metaInformation><processInformation><referenceFunction name="Use"/><geography location="FI"/></processInformation></metaInformation>
            <flowData>
              <exchange number="1" name="Use" location="FI" unit="kg" meanValue="1" outputGroup="0" treatmentStandardsRoutes="use"/>
              <exchange number="2" name="Elec" location="FI" unit="kWh" meanValue="10" uncertaintyType="2" standardDeviation95="1.5" inputGroup="5"/>
              <exchange number="3" name="Elec" location="FI" unit="kWh" meanValue="10" uncertaintyType="1" standardDeviation95="1.25" inputGroup="5"/>
              <exchange number="4" name="Elec" location="FI" unit="GJ" meanValue="1" uncertaintyType="2" standardDeviation95="0.01" inputGroup="5"/>
            </flowData>
          </dataset>
        </ecoSpold>"#;
        let es1_path = dir.path().join("es1.xml");
        std::fs::write(&es1_path, es1_xml).unwrap();
        let mut es1_store = CanonicalStore::create(Some(dir.path())).unwrap();
        let mut es1_issues = IssueSpool::new(Vec::new(), 64 * 1024);
        read_ecospold(
            &AdapterContext {
                source: &es1_path,
                cancellation: &cancellation,
                memory_budget: &memory_budget,
                max_entry_bytes: 1024 * 1024,
            },
            &mut es1_store,
            &mut es1_issues,
            EcoSpoldVersion::One,
        )
        .unwrap();
        let elec_flow = es1_store
            .iter_type("flows")
            .unwrap()
            .filter_map(Result::ok)
            .find(|flow| flow.name.as_deref() == Some("Elec"))
            .unwrap();
        assert_eq!(elec_flow.raw["synonyms"], "Strom lokal");
        assert!(elec_flow.raw.contains_key("flowName"));

        let processes: Vec<CanonicalEntity> = es1_store
            .iter_type("processes")
            .unwrap()
            .collect::<Result<Vec<_>, _>>()
            .unwrap();
        let use_ex: Vec<Map<String, Value>> = es1_store
            .iter_process_exchanges(&processes[1].internal_id)
            .unwrap()
            .collect::<Result<Vec<_>, _>>()
            .unwrap();
        // Normal uncertainty 2*SD rescales linearly (1.5 kWh -> 5.4 MJ)
        assert_eq!(use_ex[1]["amount"], "36");
        assert_eq!(use_ex[1]["relativeStandardDeviation95In"], "5.4");
        // Log-normal uncertainty SDg^2 is dimensionless and stays unchanged
        assert_eq!(use_ex[2]["amount"], "36");
        assert_eq!(use_ex[2]["relativeStandardDeviation95In"], "1.25");
        // GJ normal uncertainty 0.01 * 1000 formats as plain decimal "10" (valid Perc, not "1E+1")
        assert_eq!(use_ex[3]["relativeStandardDeviation95In"], "10");
    }

    const REAL_ECOSPOLD1_FIXTURE: &str = r#"<ecoSpold xmlns="http://www.EcoInvent.org/EcoSpold01">
      <dataset number="1001">
        <metaInformation>
          <processInformation>
            <referenceFunction name="Electricity, medium voltage, at grid"/>
            <geography location="CH"/>
          </processInformation>
          <modellingAndValidation>
            <representativeness productionVolume="not known"/>
          </modellingAndValidation>
        </metaInformation>
        <flowData>
          <exchange number="1" name="Electricity, medium voltage, at grid" category="electricity" subCategory="supply mix" location="CH" unit="kWh" meanValue="1.0">
            <outputGroup>0</outputGroup>
          </exchange>
          <exchange number="2" name="Radioactive waste, in final repository" category="nuclear waste" localCategory="other" localSubCategory="foreign-sub" location="CH" unit="m3" meanValue="0.001">
            <inputGroup>5</inputGroup>
          </exchange>
          <exchange number="3" name="Electricity, production mix" category="electricity" subCategory="production mix" location="" unit="MJ" meanValue="3.6">
            <inputGroup>5</inputGroup>
          </exchange>
          <exchange number="4" name="Natural gas, at grid" category="natural gas" subCategory="supply" location="CH" unit="Nm3" meanValue="0.2">
            <inputGroup>5</inputGroup>
          </exchange>
          <exchange number="5" name="Waste mass, total, placed in landfill" category="resources" subCategory="in ground" unit="kg" meanValue="0.05" CASNumber="2025884">
            <inputGroup>4</inputGroup>
          </exchange>
        </flowData>
      </dataset>
      <dataset number="1002">
        <metaInformation>
          <processInformation>
            <referenceFunction name="Natural gas, at grid"/>
            <geography location="CH"/>
          </processInformation>
        </metaInformation>
        <flowData>
          <exchange number="1" name="Natural gas, at grid" category="natural gas" subCategory="supply" location="CH" unit="m3" meanValue="1.0">
            <outputGroup>0</outputGroup>
          </exchange>
        </flowData>
      </dataset>
    </ecoSpold>"#;

    #[test]
    fn real_ecospold1_derives_source_backed_flow_name_facts_and_filters_dirty_cas() {
        let es1_xml = REAL_ECOSPOLD1_FIXTURE;

        let dir = tempdir().unwrap();
        let es1_path = dir.path().join("bafu_real_shape.xml");
        std::fs::write(&es1_path, es1_xml).unwrap();
        let out_es1 = dir.path().join("out_es1");
        let cancellation = CancellationToken::default();
        let memory_budget = MemoryBudget::new(32 * 1024 * 1024);
        let mut store = CanonicalStore::create(Some(dir.path())).unwrap();
        let mut issues = IssueSpool::new(Vec::new(), 64 * 1024);
        read_ecospold(
            &AdapterContext {
                source: &es1_path,
                cancellation: &cancellation,
                memory_budget: &memory_budget,
                max_entry_bytes: 1024 * 1024,
            },
            &mut store,
            &mut issues,
            EcoSpoldVersion::One,
        )
        .unwrap();
        issues.finish().unwrap();

        let flows: Vec<CanonicalEntity> = store
            .iter_type("flows")
            .unwrap()
            .collect::<Result<Vec<_>, _>>()
            .unwrap();
        let gas_flows: Vec<&CanonicalEntity> = flows
            .iter()
            .filter(|f| f.name.as_deref() == Some("Natural gas, at grid"))
            .collect();
        assert_eq!(gas_flows.len(), 1);
        assert_eq!(
            gas_flows[0].raw["flowName"]["treatmentStandardsRoutes"],
            "natural gas / supply"
        );
        assert_eq!(gas_flows[0].raw["flowName"]["mixAndLocationTypes"], "CH");

        let rad_flow = flows
            .iter()
            .find(|f| f.name.as_deref() == Some("Radioactive waste, in final repository"))
            .unwrap();
        // Global category must not mix with localSubCategory from another taxonomy namespace.
        assert_eq!(
            rad_flow.raw["flowName"]["treatmentStandardsRoutes"],
            "nuclear waste"
        );
        assert_eq!(rad_flow.raw["flowName"]["mixAndLocationTypes"], "CH");

        let prod_mix_flow = flows
            .iter()
            .find(|f| f.name.as_deref() == Some("Electricity, production mix"))
            .unwrap();
        assert_eq!(
            prod_mix_flow.raw["flowName"]["mixAndLocationTypes"],
            "production mix"
        );
        assert!(prod_mix_flow.raw.get("location").is_none());

        let landfill_elem = flows
            .iter()
            .find(|f| f.name.as_deref() == Some("Waste mass, total, placed in landfill"))
            .unwrap();
        assert_eq!(landfill_elem.raw["flowType"], "ELEMENTARY_FLOW");
        assert!(landfill_elem.raw.get("flowName").is_none());
        // Malformed EcoSpold1 CASNumber "2025884" is omitted from canonical CASNumber (kept in sourceTrace).
        assert!(landfill_elem.raw.get("CASNumber").is_none());

        crate::writers::write_tidas_package(&crate::writers::TidasWriteRequest {
            store: &store,
            output_dir: &out_es1,
            cancellation: &cancellation,
            memory_budget: &memory_budget,
        })
        .unwrap();
        // Validate generated package against live TIDAS schemas (including non-numeric productionVolume "not known").
        let report =
            tidas_validation::validate_tidas_package(&tidas_validation::ValidationRequest {
                input_dir: out_es1.clone(),
                issue_spool: None,
                cancellation: cancellation.clone(),
                memory_budget: memory_budget.clone(),
                queue_capacity: 64,
                progress: None,
            })
            .unwrap();
        assert_eq!(report.summary.error_count, 0);
    }

    #[test]
    fn real_ecospold2_derives_flow_name_facts_and_missing_route_fails_closed() {
        let dir = tempdir().unwrap();
        let cancellation = CancellationToken::default();
        let memory_budget = MemoryBudget::new(32 * 1024 * 1024);

        let es2_xml = r#"<ecoSpold xmlns="http://www.EcoInvent.org/EcoSpold02">
          <activityDataset>
            <activityDescription>
              <activity id="99999999-9999-4999-8999-999999999999">
                <activityName>steel production</activityName>
              </activity>
              <geography><shortname>GLO</shortname></geography>
            </activityDescription>
            <flowData>
              <intermediateExchange id="88888888-8888-4888-8888-888888888888" amount="1">
                <name>steel, unalloyed</name>
                <unitName>kg</unitName>
                <classification><classificationValue>412:Basic iron and steel</classificationValue></classification>
                <outputGroup>0</outputGroup>
              </intermediateExchange>
            </flowData>
          </activityDataset>
        </ecoSpold>"#;
        let es2_path = dir.path().join("real_es2.spold");
        std::fs::write(&es2_path, es2_xml).unwrap();
        let out_es2 = dir.path().join("out_es2");
        let mut es2_store = CanonicalStore::create(Some(dir.path())).unwrap();
        let mut es2_issues = IssueSpool::new(Vec::new(), 64 * 1024);
        read_ecospold(
            &AdapterContext {
                source: &es2_path,
                cancellation: &cancellation,
                memory_budget: &memory_budget,
                max_entry_bytes: 1024 * 1024,
            },
            &mut es2_store,
            &mut es2_issues,
            EcoSpoldVersion::Two,
        )
        .unwrap();
        es2_issues.finish().unwrap();
        crate::writers::write_tidas_package(&crate::writers::TidasWriteRequest {
            store: &es2_store,
            output_dir: &out_es2,
            cancellation: &cancellation,
            memory_budget: &memory_budget,
        })
        .unwrap();

        let missing_route_xml = r#"<ecoSpold xmlns="http://www.EcoInvent.org/EcoSpold01">
          <dataset>
            <metaInformation>
              <processInformation>
                <referenceFunction name="mystery"/>
                <geography location="GLO"/>
              </processInformation>
            </metaInformation>
            <flowData>
              <exchange number="1" name="mystery" location="GLO" unit="kg" meanValue="1" outputGroup="0"/>
            </flowData>
          </dataset>
        </ecoSpold>"#;
        let bad_path = dir.path().join("missing_route.xml");
        std::fs::write(&bad_path, missing_route_xml).unwrap();
        let mut bad_store = CanonicalStore::create(Some(dir.path())).unwrap();
        let mut bad_issues = IssueSpool::new(Vec::new(), 64 * 1024);
        read_ecospold(
            &AdapterContext {
                source: &bad_path,
                cancellation: &cancellation,
                memory_budget: &memory_budget,
                max_entry_bytes: 1024 * 1024,
            },
            &mut bad_store,
            &mut bad_issues,
            EcoSpoldVersion::One,
        )
        .unwrap();
        bad_issues.finish().unwrap();
        let err = crate::writers::write_tidas_package(&crate::writers::TidasWriteRequest {
            store: &bad_store,
            output_dir: &dir.path().join("out_bad"),
            cancellation: &cancellation,
            memory_budget: &memory_budget,
        })
        .unwrap_err();
        assert!(
            err.to_string()
                .contains("CanonicalFlow.name.treatmentStandardsRoutes")
        );
    }

    #[test]
    fn unlocated_non_reference_ecospold1_input_fails_closed() {
        let dir = tempdir().unwrap();
        let cancellation = CancellationToken::default();
        let memory_budget = MemoryBudget::new(32 * 1024 * 1024);

        // Non-reference input without exchange location or name mix qualifier must not inherit
        // the consuming dataset's geography and must fail closed on mixAndLocationTypes.
        let unlocated_input_xml = r#"<ecoSpold xmlns="http://www.EcoInvent.org/EcoSpold01">
          <dataset>
            <metaInformation>
              <processInformation>
                <referenceFunction name="steel product"/>
                <geography location="CH"/>
              </processInformation>
            </metaInformation>
            <flowData>
              <exchange number="1" name="steel product" category="metals" subCategory="extraction" unit="kg" meanValue="1" outputGroup="0"/>
              <exchange number="2" name="mystery alloy" category="metals" subCategory="alloys" unit="kg" meanValue="0.5" inputGroup="5"/>
            </flowData>
          </dataset>
        </ecoSpold>"#;
        let bad_mix_path = dir.path().join("unlocated_input.xml");
        std::fs::write(&bad_mix_path, unlocated_input_xml).unwrap();
        let mut bad_mix_store = CanonicalStore::create(Some(dir.path())).unwrap();
        let mut bad_mix_issues = IssueSpool::new(Vec::new(), 64 * 1024);
        read_ecospold(
            &AdapterContext {
                source: &bad_mix_path,
                cancellation: &cancellation,
                memory_budget: &memory_budget,
                max_entry_bytes: 1024 * 1024,
            },
            &mut bad_mix_store,
            &mut bad_mix_issues,
            EcoSpoldVersion::One,
        )
        .unwrap();
        bad_mix_issues.finish().unwrap();
        let mix_err = crate::writers::write_tidas_package(&crate::writers::TidasWriteRequest {
            store: &bad_mix_store,
            output_dir: &dir.path().join("out_bad_mix"),
            cancellation: &cancellation,
            memory_budget: &memory_budget,
        })
        .unwrap_err();
        assert!(
            mix_err
                .to_string()
                .contains("CanonicalFlow.name.mixAndLocationTypes")
        );
    }
}

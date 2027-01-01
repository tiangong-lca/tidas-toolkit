use std::collections::{BTreeMap, BTreeSet};
use std::str::FromStr;

use bigdecimal::{BigDecimal, RoundingMode};
use serde_json::{Map, Value, json};
use uuid::Uuid;

use super::xml_node::XmlNode;
use super::{AdapterContext, AdapterError, SourceAdapter};
use crate::detect::SourceFormat;
use crate::model::CanonicalEntity;
use crate::normalization::ecospold_ef31_crosswalk::{
    self, CROSSWALK_VERSION, CrosswalkMatch, LookupOutcome,
};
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

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
enum UnitDimension {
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

#[derive(Clone, Debug)]
struct DatasetProvider {
    process_id: String,
    name: String,
    output_flow_ids: BTreeSet<String>,
    output_flow_name_dimensions: BTreeMap<String, BTreeSet<UnitDimension>>,
}

struct FlowResolution {
    flow: CanonicalEntity,
    canonical_unit: Option<String>,
    unit_scale_factor: Option<&'static str>,
    cross_property: bool,
    crosswalk: Option<CrosswalkMatch>,
    unmapped_elementary: bool,
    crosswalk_conflict: bool,
}

struct MissingAmountInfo {
    exchange_number: String,
    flow_id: String,
    flow_name: String,
    raw_amount: Option<String>,
}

#[allow(clippy::too_many_lines)]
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
    let mut dataset_providers: BTreeMap<String, Option<DatasetProvider>> = BTreeMap::new();
    let mut provider_link_candidates: Vec<String> = Vec::new();
    let mut emitted_unmapped_flows = BTreeSet::new();
    let mut emitted_crosswalk_conflicts = BTreeSet::new();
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
            context.cancellation.check()?;
            for source in source_entities(dataset, version) {
                context.cancellation.check()?;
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
            let reference_fn = dataset.first_descendant("referenceFunction");
            let mut exchange_writer = store.open_process_exchange_writer(&process.internal_id)?;
            let mut es1_exchanges: Vec<(Map<String, Value>, bool)> = Vec::new();
            let mut has_provider_candidate = false;
            for (exchange_index, element) in exchange_nodes(dataset, version).enumerate() {
                context.cancellation.check()?;
                let mut resolved = resolve_flow_entity(
                    element,
                    &entry.stable_key,
                    exchange_index,
                    version,
                    process_location.as_deref(),
                    reference_fn,
                );
                let is_elementary = resolved.flow.raw.get("flowType").and_then(Value::as_str)
                    == Some("ELEMENTARY_FLOW");
                if resolved.crosswalk_conflict {
                    if emitted_crosswalk_conflicts.insert(resolved.flow.internal_id.clone()) {
                        emit_crosswalk_conflict_issue(
                            issues,
                            &entry.label,
                            element,
                            &resolved.flow,
                        )?;
                    }
                } else if resolved.unmapped_elementary
                    && emitted_unmapped_flows.insert(resolved.flow.internal_id.clone())
                {
                    emit_unmapped_elementary_issue(issues, &entry.label, element, &resolved.flow)?;
                }
                if let Some(existing) = store.get("flows", &resolved.flow.internal_id)? {
                    if let (Some(Value::Object(existing_name)), Some(Value::Object(current_name))) = (
                        existing.raw.get("flowName"),
                        resolved.flow.raw.get_mut("flowName"),
                    ) {
                        for (key, value) in existing_name {
                            current_name
                                .entry(key.clone())
                                .or_insert_with(|| value.clone());
                        }
                    }
                    for field in ["flowName", "synonyms", "CASNumber", "sumFormula"] {
                        if !resolved.flow.raw.contains_key(field)
                            && let Some(value) = existing.raw.get(field).cloned()
                        {
                            resolved.flow.raw.insert(field.to_owned(), value);
                        }
                    }
                }
                super::generated_units::add_for_flow(store, &resolved.flow)?;
                store.add(&resolved.flow)?;
                let (exchange, missing_amount) =
                    exchange_value(element, &resolved, exchange_index, version);
                if let Some(missing) = missing_amount {
                    emit_missing_amount_issue(
                        issues,
                        &entry.label,
                        &process.internal_id,
                        &missing,
                    )?;
                }
                match version {
                    EcoSpoldVersion::One => {
                        if !is_elementary
                            && exchange
                                .get("isInput")
                                .and_then(Value::as_bool)
                                .unwrap_or(false)
                            && exchange.contains_key("sourceExchangeNumber")
                        {
                            has_provider_candidate = true;
                        }
                        es1_exchanges.push((exchange, is_elementary));
                    }
                    EcoSpoldVersion::Two => {
                        exchange_writer.push(&exchange)?;
                    }
                }
            }
            if matches!(version, EcoSpoldVersion::One) {
                apply_ecospold1_allocations(
                    dataset,
                    &process.internal_id,
                    &entry.label,
                    &mut es1_exchanges,
                    issues,
                )?;
                check_ecospold1_reference_function(
                    dataset,
                    &process.internal_id,
                    &entry.label,
                    &es1_exchanges,
                    issues,
                )?;
                if let Some(dataset_number) = process
                    .raw
                    .get("sourceDatasetNumber")
                    .and_then(Value::as_str)
                {
                    register_dataset_provider(
                        &mut dataset_providers,
                        dataset_number,
                        &process,
                        &es1_exchanges,
                    );
                }
                if has_provider_candidate {
                    provider_link_candidates.push(process.internal_id.clone());
                }
                for (exchange, _) in &es1_exchanges {
                    context.cancellation.check()?;
                    exchange_writer.push(exchange)?;
                }
            }
            exchange_writer.finish()?;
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
    if matches!(version, EcoSpoldVersion::One)
        && !dataset_providers.is_empty()
        && !provider_link_candidates.is_empty()
    {
        link_ecospold1_providers(
            context,
            store,
            &dataset_providers,
            &provider_link_candidates,
        )?;
    }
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
        .and_then(|value| Uuid::parse_str(value).ok())
        .map(|uuid| uuid.to_string())
        .or_else(|| uuid_in_label(label).map(str::to_ascii_lowercase));
    let preferred_id = declared_id.clone().unwrap_or_else(|| {
        stable_id(&format!(
            "{}/process/{label}/{index}/{name}",
            version.format()
        ))
    });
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
        external_id: declared_id,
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

fn apply_ecospold1_dataset_provenance<'a>(
    dataset: &'a XmlNode,
    version: EcoSpoldVersion,
    raw: &mut Map<String, Value>,
) -> (Option<&'a str>, Option<&'a str>) {
    if !matches!(version, EcoSpoldVersion::One) {
        return (None, None);
    }
    let dataset_number = declared(dataset.attr("number")).or_else(|| {
        dataset
            .first_descendant("dataSetInformation")
            .and_then(|node| declared(node.attr("number")))
    });
    if let Some(number) = dataset_number {
        raw.insert(
            "sourceDatasetNumber".to_owned(),
            Value::String(number.to_owned()),
        );
    }
    let dataset_type = dataset
        .first_descendant("dataSetInformation")
        .and_then(|node| declared(node.attr("type")));
    if let Some(code) = dataset_type {
        raw.insert(
            "sourceDatasetType".to_owned(),
            Value::String(code.to_owned()),
        );
        if let Some((process_type, tidas_type)) = ecospold1_dataset_type(code) {
            raw.insert(
                "sourceProcessType".to_owned(),
                Value::String(process_type.to_owned()),
            );
            raw.insert(
                "typeOfDataSet".to_owned(),
                Value::String(tidas_type.to_owned()),
            );
        }
    }
    (dataset_number, dataset_type)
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
    let (dataset_number, dataset_type) = apply_ecospold1_dataset_provenance(dataset, version, raw);
    raw.insert(
        "sourceClassification".to_owned(),
        source_classification.clone(),
    );
    let source_reference_function = matches!(version, EcoSpoldVersion::One)
        .then(|| {
            reference.map(|node| {
                json!({
                    "name": node.attr("name"),
                    "amount": node.attr("amount"),
                    "unit": node.attr("unit"),
                })
            })
        })
        .flatten();
    raw.insert(
        "sourceTrace".to_owned(),
        json!({
            "format": version.format(),
            "sourceObject": label,
            "sourceIdentifiers": {
                "activityId": dataset.first_descendant("activity").and_then(|node| node.attr("id")),
                "datasetNumber": dataset_number,
                "datasetType": dataset_type,
                "selectedProcessId": process_id
            },
            "sourceReferenceFunction": source_reference_function,
            "sourceClassification": source_classification,
            "rootAttributes": root.trace(&["activityDataset", "childActivityDataset", "dataset", "dataSet"]),
            "dataset": dataset.trace(&["flowData"])
        }),
    );
}

fn ecospold1_dataset_type(code: &str) -> Option<(&'static str, &'static str)> {
    match code.trim().to_ascii_lowercase().as_str() {
        "1" | "unitprocess" | "unit_process" | "unit process, single operation" => {
            Some(("UNIT_PROCESS", "Unit process, single operation"))
        }
        "2" | "systemprocess" | "lci_result" | "lci result" => Some(("LCI_RESULT", "LCI result")),
        "3" | "partly_terminated_system" | "partly terminated system" => {
            Some(("PARTLY_TERMINATED_SYSTEM", "Partly terminated system"))
        }
        "5" | "blackbox" | "unit_process_black_box" | "unit process, black box" => {
            Some(("UNIT_PROCESS_BLACK_BOX", "Unit process, black box"))
        }
        _ => None,
    }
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
fn resolve_flow_entity(
    element: &XmlNode,
    _label: &str,
    index: usize,
    version: EcoSpoldVersion,
    process_location: Option<&str>,
    reference_function: Option<&XmlNode>,
) -> FlowResolution {
    let name = element
        .attr("name")
        .or_else(|| element.child_text("name"))
        .map_or_else(
            || format!("{} exchange {}", version.format(), index.saturating_add(1)),
            ToOwned::to_owned,
        );
    let declared_id = match version {
        EcoSpoldVersion::Two => element
            .attr("intermediateExchangeId")
            .or_else(|| element.attr("elementaryExchangeId"))
            .or_else(|| element.attr("id")),
        EcoSpoldVersion::One => element.attr("id"),
    }
    .and_then(|value| Uuid::parse_str(value).ok())
    .map(|uuid| uuid.to_string());
    let flow_type = classify_flow_type(element);
    let is_input = exchange_is_input(element);
    let location = declared(
        element
            .attr("location")
            .or_else(|| element.child_text("location")),
    );
    let es2_compartment = if matches!(version, EcoSpoldVersion::Two) {
        element.child("compartment").map(|node| {
            (
                declared(node.child_text("compartment")),
                declared(node.child_text("subcompartment")),
            )
        })
    } else {
        None
    };
    let sub_category =
        declared(element.attr("subCategory")).or_else(|| es2_compartment.and_then(|(_, sub)| sub));
    let mut raw = Map::from_iter([("flowType".to_owned(), Value::String(flow_type.to_owned()))]);
    if let Some(location) = location {
        raw.insert("location".to_owned(), Value::String(location.to_owned()));
    }
    let cas = element
        .attr("CASNumber")
        .or_else(|| element.child_text("CASNumber"))
        .and_then(super::openlca_jsonld::valid_cas_number);
    if let Some(cas_value) = &cas {
        raw.insert("CASNumber".to_owned(), Value::String(cas_value.clone()));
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
        && let Some(flow_name) = flow_name_facts(
            element,
            version,
            &name,
            process_location,
            reference_function,
        )
    {
        raw.insert("flowName".to_owned(), flow_name);
    }

    let raw_unit = element
        .attr("unit")
        .or_else(|| element.child_text("unitName"));
    let mut crosswalk = None;
    let mut unmapped_elementary = false;
    let mut crosswalk_conflict = false;
    let mut cross_property = false;

    let elementary_labels =
        if flow_type == "ELEMENTARY_FLOW" && matches!(version, EcoSpoldVersion::One) {
            let labels =
                ecospold1_elementary_categorization(element.attr("category"), sub_category, &name);
            if let Some(labels) = &labels {
                raw.insert(
                    "elementaryCategorization".to_owned(),
                    Value::Array(
                        labels
                            .iter()
                            .enumerate()
                            .map(|(level, text)| json!({"level": level.to_string(), "text": text}))
                            .collect(),
                    ),
                );
            }
            labels
        } else {
            None
        };

    let (canonical_unit, unit_scale_factor) = if matches!(version, EcoSpoldVersion::One)
        && flow_type == "ELEMENTARY_FLOW"
        && declared_id.is_none()
    {
        let leaf_label = elementary_labels
            .as_deref()
            .and_then(|labels| labels.last().copied())
            .unwrap_or("");
        let outcome =
            ecospold_ef31_crosswalk::lookup(&name, cas.as_deref(), leaf_label, is_input, raw_unit);
        match outcome {
            LookupOutcome::Matched(matched) => {
                // Synchronize the canonical elementary categorization with the matched EF 3.1
                // target compartment (for example biosphere CO2 uptake -> Resources from air,
                // industrial soil -> Emissions to non-agricultural soil). The original EcoSpold1
                // category/subCategory remain preserved in `sourceClassification` / `sourceTrace`.
                raw.insert(
                    "elementaryCategorization".to_owned(),
                    Value::Array(
                        matched
                            .target_category_path
                            .iter()
                            .enumerate()
                            .map(|(level, text)| json!({"level": level.to_string(), "text": text}))
                            .collect(),
                    ),
                );
                crosswalk = Some(matched);
                cross_property = matched.cross_property;
                (
                    Some(matched.target_unit.to_owned()),
                    matched.unit_scale_factor,
                )
            }
            LookupOutcome::Conflict => {
                crosswalk_conflict = true;
                unmapped_elementary = true;
                match raw_unit {
                    Some(unit) => {
                        let (canon, factor) = canonical_elementary_unit(unit);
                        (Some(canon.to_owned()), factor)
                    }
                    None => (None, None),
                }
            }
            LookupOutcome::Unmatched => {
                unmapped_elementary = true;
                match raw_unit {
                    Some(unit) => {
                        let (canon, factor) = canonical_elementary_unit(unit);
                        (Some(canon.to_owned()), factor)
                    }
                    None => (None, None),
                }
            }
        }
    } else if matches!(version, EcoSpoldVersion::One)
        && flow_type != "ELEMENTARY_FLOW"
        && declared_id.is_none()
    {
        match raw_unit {
            Some(unit) => {
                let (canon, factor) = canonical_technosphere_unit(unit);
                (Some(canon.to_owned()), factor)
            }
            None => (None, None),
        }
    } else {
        (raw_unit.map(ToOwned::to_owned), None)
    };

    if let Some(unit) = &canonical_unit {
        raw.insert("unitName".to_owned(), Value::String(unit.clone()));
    }
    let source_classification = exchange_classification(element);
    raw.insert(
        "sourceClassification".to_owned(),
        source_classification.clone(),
    );
    let mut source_trace = Map::from_iter([
        (
            "format".to_owned(),
            Value::String(version.format().to_owned()),
        ),
        (
            "sourceObject".to_owned(),
            Value::String("exchange".to_owned()),
        ),
        (
            "sourceIdentifiers".to_owned(),
            exchange_identifiers(element),
        ),
        ("sourceClassification".to_owned(), source_classification),
        ("exchange".to_owned(), element.trace(&[])),
    ]);
    if let Some(matched) = crosswalk {
        source_trace.insert("crosswalkMatched".to_owned(), Value::Bool(true));
        source_trace.insert(
            "crosswalkVersion".to_owned(),
            Value::String(CROSSWALK_VERSION.to_owned()),
        );
        source_trace.insert(
            "crosswalkTargetName".to_owned(),
            Value::String(matched.ef31_name.to_owned()),
        );
        source_trace.insert(
            "crosswalkTargetUnit".to_owned(),
            Value::String(matched.target_unit.to_owned()),
        );
        source_trace.insert(
            "crosswalkMatchBasis".to_owned(),
            Value::String(matched.match_basis.to_owned()),
        );
    } else if unmapped_elementary {
        source_trace.insert("crosswalkMatched".to_owned(), Value::Bool(false));
        source_trace.insert(
            "crosswalkVersion".to_owned(),
            Value::String(CROSSWALK_VERSION.to_owned()),
        );
        if crosswalk_conflict {
            source_trace.insert("crosswalkConflict".to_owned(), Value::Bool(true));
        }
    }
    raw.insert("sourceTrace".to_owned(), Value::Object(source_trace));
    let stable_seed = flow_stable_seed(
        element,
        version,
        flow_type,
        &name,
        sub_category,
        location,
        canonical_unit.as_deref().unwrap_or_default(),
    );
    let internal_id = if let Some(id) = &declared_id {
        id.clone()
    } else if let Some(matched) = crosswalk {
        matched.ef31_uuid.to_owned()
    } else {
        stable_id(&stable_seed)
    };
    let category_path = if let Some((compartment, subcompartment)) = es2_compartment {
        compartment
            .into_iter()
            .chain(subcompartment)
            .map(ToOwned::to_owned)
            .collect()
    } else {
        element
            .attr("category")
            .into_iter()
            .chain(element.attr("subCategory"))
            .map(ToOwned::to_owned)
            .collect()
    };
    let flow = CanonicalEntity {
        entity_type: "flows".to_owned(),
        internal_id,
        external_id: declared_id,
        name: Some(name),
        category_path,
        raw,
    };
    FlowResolution {
        flow,
        canonical_unit,
        unit_scale_factor,
        cross_property,
        crosswalk,
        unmapped_elementary,
        crosswalk_conflict,
    }
}

fn canonical_physical_unit(raw_unit: &str) -> (&str, Option<&'static str>) {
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

fn canonical_elementary_unit(raw_unit: &str) -> (&str, Option<&'static str>) {
    canonical_physical_unit(raw_unit)
}

fn canonical_technosphere_unit(raw_unit: &str) -> (&str, Option<&'static str>) {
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
        "air"
            | "water"
            | "soil"
            | "resource"
            | "resources"
            | "waste"
            | "immaterial emission"
            | "immaterial emissions"
            | "non material emissions"
            | "non-material emissions"
    ) || category.starts_with("emissions to ")
        || category.starts_with("emission to ")
        || category.starts_with("resources ")
        || category.starts_with("resource ")
        || category.starts_with("waste /")
        || category.starts_with("waste to ")
}

fn ecospold1_resource_categorization(sub: &str, flow_name: &str) -> Vec<&'static str> {
    if sub.contains("land") {
        let lower_name = flow_name.trim().to_ascii_lowercase();
        if lower_name.starts_with("occupation") {
            return vec!["Land use", "Land occupation"];
        }
        if lower_name.starts_with("transformation") {
            return vec!["Land use", "Land transformation"];
        }
        return vec!["Land use"];
    }
    if sub.contains("ground") {
        return vec!["Resources", "Resources from ground"];
    }
    if sub.contains("water") {
        return vec!["Resources", "Resources from water"];
    }
    if sub.contains("air") {
        return vec!["Resources", "Resources from air"];
    }
    if sub.contains("biotic") || sub.contains("biosphere") {
        return vec!["Resources", "Resources from biosphere"];
    }
    vec!["Resources"]
}

fn ecospold1_elementary_categorization(
    category: Option<&str>,
    sub_category: Option<&str>,
    flow_name: &str,
) -> Option<Vec<&'static str>> {
    let category = declared(category)?.to_ascii_lowercase();
    let sub = sub_category.unwrap_or_default().to_ascii_lowercase();
    if category == "air" || category == "emission to air" || category == "emissions to air" {
        let leaf = if sub.contains("indoor") {
            "Emissions to air, indoor"
        } else if sub.contains("long-term") || sub.contains("long term") {
            "Emissions to air, unspecified (long-term)"
        } else if sub.contains("stratosphere") {
            "Emissions to lower stratosphere and upper troposphere"
        } else if sub.contains("low. pop")
            || sub.contains("low population")
            || sub.contains("non-urban")
            || sub.contains("non urban")
            || sub.contains("high stack")
            || sub.contains("high-stack")
            || sub.contains("rural")
        {
            "Emissions to non-urban air or from high stacks"
        } else if sub.contains("high. pop")
            || sub.contains("high population")
            || sub.contains("urban")
        {
            "Emissions to urban air close to ground"
        } else {
            "Emissions to air, unspecified"
        };
        return Some(vec!["Emissions", "Emissions to air", leaf]);
    }
    if category == "water" || category == "emission to water" || category == "emissions to water" {
        let leaf = if sub.contains("long-term") || sub.contains("long term") {
            "Emissions to water, unspecified (long-term)"
        } else if sub.contains("ocean")
            || sub.contains("sea")
            || sub.contains("saline")
            || sub.contains("marine")
        {
            "Emissions to sea water"
        } else if sub.contains("river")
            || sub.contains("lake")
            || sub.contains("groundwater")
            || sub.contains("ground water")
            || sub.contains("fossilwater")
            || sub.contains("fossil water")
            || sub.contains("fresh")
            || sub.contains("surface")
        {
            "Emissions to fresh water"
        } else {
            "Emissions to water, unspecified"
        };
        return Some(vec!["Emissions", "Emissions to water", leaf]);
    }
    if category == "soil" || category == "emission to soil" || category == "emissions to soil" {
        if sub.contains("industrial") {
            return Some(vec![
                "Emissions",
                "Emissions to industrial soil",
                "Other emissions to industrial soil",
            ]);
        }
        let leaf = if sub.contains("long-term") || sub.contains("long term") {
            "Emissions to soil, unspecified (long-term)"
        } else if sub.contains("non-agricultural")
            || sub.contains("non agricultural")
            || sub.contains("forestry")
        {
            "Emissions to non-agricultural soil"
        } else if sub.contains("agricultural") {
            "Emissions to agricultural soil"
        } else {
            "Emissions to soil, unspecified"
        };
        return Some(vec!["Emissions", "Emissions to soil", leaf]);
    }
    if category == "resource"
        || category == "resources"
        || category.starts_with("resource ")
        || category.starts_with("resources ")
    {
        return Some(ecospold1_resource_categorization(&sub, flow_name));
    }
    if matches!(
        category.as_str(),
        "non material emissions"
            | "non-material emissions"
            | "immaterial emission"
            | "immaterial emissions"
            | "economic issues"
            | "social issues"
            | "waste"
    ) || category.starts_with("waste /")
        || category.starts_with("waste to ")
    {
        return Some(vec!["Other elementary flows"]);
    }
    None
}

fn flow_name_facts(
    element: &XmlNode,
    version: EcoSpoldVersion,
    flow_name: &str,
    process_location: Option<&str>,
    reference_function: Option<&XmlNode>,
) -> Option<Value> {
    let output_group = declared(
        element
            .attr("outputGroup")
            .or_else(|| element.child_text("outputGroup")),
    );
    let is_reference_output = output_group == Some("0");
    let is_process_output = matches!(output_group, Some("0" | "2"));
    let route = declared_non_dash(
        element
            .attr("treatmentStandardsRoutes")
            .or_else(|| element.child_text("treatmentStandardsRoutes")),
    )
    .map(ToOwned::to_owned)
    .or_else(|| {
        ecospold_route_fact(
            element,
            version,
            flow_name,
            is_reference_output.then_some(reference_function).flatten(),
        )
    });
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
        is_process_output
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

fn category_pair_route(node: &XmlNode) -> Option<String> {
    // Keep global (category, subCategory) and local (localCategory, localSubCategory)
    // taxonomy pairs atomic so fields from different namespaces are never mixed.
    let global_cat = declared_non_dash(node.attr("category"));
    let global_sub = declared_non_dash(node.attr("subCategory"));
    let (category, sub_category) = if global_cat.is_some() || global_sub.is_some() {
        (global_cat, global_sub)
    } else {
        (
            declared_non_dash(node.attr("localCategory")),
            declared_non_dash(node.attr("localSubCategory")),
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
        (None, None) => None,
    }
}

fn ecospold_route_fact(
    element: &XmlNode,
    version: EcoSpoldVersion,
    flow_name: &str,
    reference_function: Option<&XmlNode>,
) -> Option<String> {
    if matches!(version, EcoSpoldVersion::Two)
        && let Some(value) = element
            .descendants_named("classificationValue")
            .filter_map(XmlNode::trimmed_text)
            .find_map(|value| declared_non_dash(Some(value)))
    {
        return Some(value.to_owned());
    }
    if let Some(route) = category_pair_route(element) {
        return Some(route);
    }
    if let Some(route) = reference_function.and_then(category_pair_route) {
        return Some(route);
    }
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
        || lower.starts_with("import from ")
        || matches!(
            lower.as_str(),
            "ch" | "rer" | "glo" | "row" | "ucte" | "entso-e" | "europe without switzerland"
        )
        || [
            "production mix",
            "supply mix",
            "consumption mix",
            "grid mix",
            "electricity mix",
            "market for",
            "market group",
            "regional storage",
        ]
        .iter()
        .any(|needle| lower.contains(needle))
}

fn exchange_is_input(element: &XmlNode) -> bool {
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
    has_input_group
        || (!has_output_group
            && element.attr("category").is_some_and(|category| {
                let category = category.trim().to_ascii_lowercase();
                category == "resource"
                    || category == "resources"
                    || category.starts_with("resources ")
                    || category.starts_with("resource ")
            }))
}

fn exchange_value(
    element: &XmlNode,
    resolved: &FlowResolution,
    index: usize,
    version: EcoSpoldVersion,
) -> (Map<String, Value>, Option<MissingAmountInfo>) {
    let flow = &resolved.flow;
    let output_group = declared(
        element
            .attr("outputGroup")
            .or_else(|| element.child_text("outputGroup")),
    );
    let is_input = exchange_is_input(element);
    let raw_amount = declared(
        element
            .attr("amount")
            .or_else(|| element.attr("meanValue"))
            .or_else(|| element.child_text("amount")),
    );
    let parsed_amount = raw_amount.filter(|text| BigDecimal::from_str(text).is_ok());
    let raw_unit = element
        .attr("unit")
        .or_else(|| element.child_text("unitName"));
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
        (
            "sourceFormat".to_owned(),
            Value::String(version.format().to_owned()),
        ),
    ]);
    if output_group == Some("0") {
        value.insert("isQuantitativeReference".to_owned(), Value::Bool(true));
    }
    let missing_info = if let Some(amount) = parsed_amount {
        value.insert("amount".to_owned(), Value::String(amount.to_owned()));
        None
    } else {
        value.insert("amountMissing".to_owned(), Value::Bool(true));
        value.insert(
            "dataDerivationTypeStatus".to_owned(),
            Value::String("Unknown derivation".to_owned()),
        );
        if let Some(raw) = raw_amount {
            value.insert("rawInvalidAmount".to_owned(), Value::String(raw.to_owned()));
        }
        let exchange_number = element
            .attr("number")
            .or_else(|| element.attr("id"))
            .map_or_else(|| index.saturating_add(1).to_string(), ToOwned::to_owned);
        Some(MissingAmountInfo {
            exchange_number,
            flow_id: flow.internal_id.clone(),
            flow_name: flow.name.clone().unwrap_or_else(|| "Flow".to_owned()),
            raw_amount: raw_amount.map(ToOwned::to_owned),
        })
    };
    if let Some(unit) = resolved.canonical_unit.as_deref() {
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
    apply_exchange_semantics(element, version, resolved, &mut value);
    if let (Some(factor_str), Some(raw), Some(canon)) = (
        resolved.unit_scale_factor,
        raw_unit.map(str::trim),
        resolved.canonical_unit.as_deref(),
    ) {
        rescale_exchange_for_canonical_unit(
            &mut value,
            factor_str,
            raw,
            canon,
            resolved.cross_property,
        );
    }
    (value, missing_info)
}

fn format_scaled_decimal(value: &BigDecimal) -> String {
    let normalized = value.normalized();
    let plain = normalized.to_plain_string();
    if plain.len() <= 32 {
        plain
    } else {
        normalized.to_string()
    }
}

fn rescale_exchange_for_canonical_unit(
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

fn apply_exchange_semantics(
    element: &XmlNode,
    version: EcoSpoldVersion,
    resolved: &FlowResolution,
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
    if !value.contains_key("amountMissing")
        && element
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
    let mut trace = Map::from_iter([
        (
            "format".to_owned(),
            Value::String(version.format().to_owned()),
        ),
        (
            "sourceObject".to_owned(),
            Value::String("exchange".to_owned()),
        ),
        (
            "sourceIdentifiers".to_owned(),
            exchange_identifiers(element),
        ),
        ("sourceClassification".to_owned(), source_classification),
        ("exchange".to_owned(), element.trace(&[])),
    ]);
    attach_crosswalk_trace(resolved, value, &mut trace);
    value.insert("sourceTrace".to_owned(), Value::Object(trace));
}

fn attach_crosswalk_trace(
    resolved: &FlowResolution,
    value: &mut Map<String, Value>,
    trace: &mut Map<String, Value>,
) {
    if let Some(matched) = resolved.crosswalk {
        value.insert("crosswalkMatched".to_owned(), Value::Bool(true));
        value.insert(
            "crosswalkVersion".to_owned(),
            Value::String(CROSSWALK_VERSION.to_owned()),
        );
        trace.insert("crosswalkMatched".to_owned(), Value::Bool(true));
        trace.insert(
            "crosswalkVersion".to_owned(),
            Value::String(CROSSWALK_VERSION.to_owned()),
        );
        trace.insert(
            "crosswalkTargetName".to_owned(),
            Value::String(matched.ef31_name.to_owned()),
        );
        trace.insert(
            "crosswalkTargetUnit".to_owned(),
            Value::String(matched.target_unit.to_owned()),
        );
        trace.insert(
            "crosswalkMatchBasis".to_owned(),
            Value::String(matched.match_basis.to_owned()),
        );
    } else if resolved.unmapped_elementary {
        value.insert("crosswalkMatched".to_owned(), Value::Bool(false));
        value.insert(
            "crosswalkVersion".to_owned(),
            Value::String(CROSSWALK_VERSION.to_owned()),
        );
        trace.insert("crosswalkMatched".to_owned(), Value::Bool(false));
        trace.insert(
            "crosswalkVersion".to_owned(),
            Value::String(CROSSWALK_VERSION.to_owned()),
        );
        if resolved.crosswalk_conflict {
            trace.insert("crosswalkConflict".to_owned(), Value::Bool(true));
        }
    }
}

fn emit_missing_amount_issue(
    issues: &mut dyn IssueSink,
    entry_label: &str,
    process_id: &str,
    missing: &MissingAmountInfo,
) -> Result<(), AdapterError> {
    let mut context = BTreeMap::from([
        (
            "process_id".to_owned(),
            Value::String(process_id.to_owned()),
        ),
        (
            "exchange_number".to_owned(),
            Value::String(missing.exchange_number.clone()),
        ),
        ("flow_id".to_owned(), Value::String(missing.flow_id.clone())),
        (
            "flow_name".to_owned(),
            Value::String(missing.flow_name.clone()),
        ),
    ]);
    if let Some(raw) = &missing.raw_amount {
        context.insert("raw_amount".to_owned(), Value::String(raw.clone()));
    }
    issues.push(&ImportIssue {
        severity: IssueSeverity::Warning,
        code: "missing_exchange_amount".to_owned(),
        message: format!(
            "Exchange {} ('{}') is missing a valid numeric amount; marked amountMissing=true with Unknown derivation.",
            missing.exchange_number, missing.flow_name
        ),
        source_object: Some(entry_label.to_owned()),
        context,
    })?;
    Ok(())
}

fn elementary_crosswalk_issue_context<'a>(
    element: &XmlNode,
    flow: &'a CanonicalEntity,
) -> (&'a str, BTreeMap<String, Value>) {
    let name = flow.name.as_deref().unwrap_or("Flow");
    let mut context = BTreeMap::from([
        (
            "flow_id".to_owned(),
            Value::String(flow.internal_id.clone()),
        ),
        ("flow_name".to_owned(), Value::String(name.to_owned())),
        (
            "crosswalk_version".to_owned(),
            Value::String(CROSSWALK_VERSION.to_owned()),
        ),
    ]);
    if let Some(cat) = declared(element.attr("category")) {
        context.insert("category".to_owned(), Value::String(cat.to_owned()));
    }
    if let Some(sub) = declared(element.attr("subCategory")) {
        context.insert("sub_category".to_owned(), Value::String(sub.to_owned()));
    }
    if let Some(unit) = element
        .attr("unit")
        .or_else(|| element.child_text("unitName"))
        .and_then(|value| declared(Some(value)))
    {
        context.insert("unit".to_owned(), Value::String(unit.to_owned()));
    }
    if let Some(cas) = declared(
        element
            .attr("CASNumber")
            .or_else(|| element.child_text("CASNumber")),
    ) {
        context.insert("cas_number".to_owned(), Value::String(cas.to_owned()));
    }
    (name, context)
}

fn emit_unmapped_elementary_issue(
    issues: &mut dyn IssueSink,
    entry_label: &str,
    element: &XmlNode,
    flow: &CanonicalEntity,
) -> Result<(), AdapterError> {
    let (name, context) = elementary_crosswalk_issue_context(element, flow);
    issues.push(&ImportIssue {
        severity: IssueSeverity::Warning,
        code: "unmapped_elementary_flow".to_owned(),
        message: format!(
            "EcoSpold 1 elementary flow '{name}' did not match EF 3.1 crosswalk; retained deterministic UUIDv5."
        ),
        source_object: Some(entry_label.to_owned()),
        context,
    })?;
    Ok(())
}

fn emit_crosswalk_conflict_issue(
    issues: &mut dyn IssueSink,
    entry_label: &str,
    element: &XmlNode,
    flow: &CanonicalEntity,
) -> Result<(), AdapterError> {
    let (name, context) = elementary_crosswalk_issue_context(element, flow);
    issues.push(&ImportIssue {
        severity: IssueSeverity::Warning,
        code: "crosswalk_identifier_conflict".to_owned(),
        message: format!(
            "EcoSpold 1 elementary flow '{name}' has conflicting recognized name and CAS identifiers in EF 3.1 crosswalk; retained deterministic UUIDv5."
        ),
        source_object: Some(entry_label.to_owned()),
        context,
    })?;
    Ok(())
}

fn emit_invalid_allocation_issue(
    issues: &mut dyn IssueSink,
    entry_label: &str,
    process_id: &str,
    reason: &str,
    co_product: Option<&str>,
    target: Option<&str>,
    fraction: Option<&str>,
) -> Result<(), AdapterError> {
    let mut context = BTreeMap::from([
        (
            "process_id".to_owned(),
            Value::String(process_id.to_owned()),
        ),
        ("reason".to_owned(), Value::String(reason.to_owned())),
    ]);
    if let Some(value) = co_product {
        context.insert(
            "reference_to_co_product".to_owned(),
            Value::String(value.to_owned()),
        );
    }
    if let Some(value) = target {
        context.insert(
            "reference_to_input_output".to_owned(),
            Value::String(value.to_owned()),
        );
    }
    if let Some(value) = fraction {
        context.insert(
            "allocated_fraction".to_owned(),
            Value::String(value.to_owned()),
        );
    }
    issues.push(&ImportIssue {
        severity: IssueSeverity::Warning,
        code: "invalid_ecospold_allocation".to_owned(),
        message: format!("Skipped invalid EcoSpold 1 allocation ({reason})."),
        source_object: Some(entry_label.to_owned()),
        context,
    })?;
    Ok(())
}

#[allow(clippy::too_many_lines)]
fn apply_ecospold1_allocations(
    dataset: &XmlNode,
    process_id: &str,
    entry_label: &str,
    exchanges: &mut [(Map<String, Value>, bool)],
    issues: &mut dyn IssueSink,
) -> Result<(), AdapterError> {
    let Some(flow_data) = dataset.first_descendant("flowData") else {
        return Ok(());
    };
    let allocation_nodes: Vec<&XmlNode> = flow_data
        .children
        .iter()
        .filter(|child| child.name == "allocation")
        .collect();
    if allocation_nodes.is_empty() {
        return Ok(());
    }

    // Map EcoSpold1 exchange `@number` -> unique `(vec_index, 1-based internalId, is_elementary)`.
    let mut by_number: BTreeMap<String, Option<(usize, String, bool)>> = BTreeMap::new();
    for (idx, (exchange, is_elementary)) in exchanges.iter().enumerate() {
        if let Some(number) = exchange
            .get("sourceExchangeNumber")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|value| !value.is_empty())
        {
            let internal_id = idx.saturating_add(1).to_string();
            by_number
                .entry(number.to_owned())
                .and_modify(|slot| *slot = None)
                .or_insert(Some((idx, internal_id, *is_elementary)));
        }
    }

    let zero = BigDecimal::from(0);
    let hundred = BigDecimal::from(100);
    let mut by_target: BTreeMap<usize, BTreeMap<usize, (String, BigDecimal)>> = BTreeMap::new();

    for node in allocation_nodes {
        let co_product_num = declared(node.attr("referenceToCoProduct"))
            .or_else(|| declared(node.child_text("referenceToCoProduct")));
        let fraction_raw = declared(node.attr("allocatedFraction"))
            .or_else(|| declared(node.attr("fraction")))
            .or_else(|| declared(node.child_text("allocatedFraction")))
            .or_else(|| declared(node.child_text("fraction")));
        let mut target_nums: Vec<&str> = node
            .children
            .iter()
            .filter(|child| child.name == "referenceToInputOutput")
            .filter_map(|child| declared(child.trimmed_text()))
            .collect();
        if let Some(attr_target) = declared(node.attr("referenceToInputOutput"))
            && !target_nums.contains(&attr_target)
        {
            target_nums.push(attr_target);
        }

        let (Some(co_num), Some(frac_str)) = (co_product_num, fraction_raw) else {
            emit_invalid_allocation_issue(
                issues,
                entry_label,
                process_id,
                "missing_allocation_attributes",
                co_product_num,
                target_nums.first().copied(),
                fraction_raw,
            )?;
            continue;
        };
        if target_nums.is_empty() {
            emit_invalid_allocation_issue(
                issues,
                entry_label,
                process_id,
                "missing_target_exchange",
                Some(co_num),
                None,
                Some(frac_str),
            )?;
            continue;
        }
        let Ok(pct) = BigDecimal::from_str(frac_str) else {
            emit_invalid_allocation_issue(
                issues,
                entry_label,
                process_id,
                "invalid_allocated_fraction",
                Some(co_num),
                target_nums.first().copied(),
                Some(frac_str),
            )?;
            continue;
        };
        if pct < zero || pct > hundred {
            emit_invalid_allocation_issue(
                issues,
                entry_label,
                process_id,
                "allocated_fraction_out_of_range",
                Some(co_num),
                target_nums.first().copied(),
                Some(frac_str),
            )?;
            continue;
        }
        let (_, co_internal_id, co_is_elementary) = match by_number.get(co_num) {
            Some(Some(entry)) => entry.clone(),
            Some(None) => {
                emit_invalid_allocation_issue(
                    issues,
                    entry_label,
                    process_id,
                    "ambiguous_co_product_number",
                    Some(co_num),
                    target_nums.first().copied(),
                    Some(frac_str),
                )?;
                continue;
            }
            None => {
                emit_invalid_allocation_issue(
                    issues,
                    entry_label,
                    process_id,
                    "unmatched_co_product_reference",
                    Some(co_num),
                    target_nums.first().copied(),
                    Some(frac_str),
                )?;
                continue;
            }
        };
        if co_is_elementary {
            emit_invalid_allocation_issue(
                issues,
                entry_label,
                process_id,
                "elementary_co_product_reference",
                Some(co_num),
                target_nums.first().copied(),
                Some(frac_str),
            )?;
            continue;
        }
        let co_sort_key = co_internal_id.parse::<usize>().unwrap_or(usize::MAX);
        for target_num in target_nums {
            let target_idx = match by_number.get(target_num) {
                Some(Some((idx, _, _))) => *idx,
                Some(None) => {
                    emit_invalid_allocation_issue(
                        issues,
                        entry_label,
                        process_id,
                        "ambiguous_target_exchange_number",
                        Some(co_num),
                        Some(target_num),
                        Some(frac_str),
                    )?;
                    continue;
                }
                None => {
                    emit_invalid_allocation_issue(
                        issues,
                        entry_label,
                        process_id,
                        "unmatched_target_exchange_reference",
                        Some(co_num),
                        Some(target_num),
                        Some(frac_str),
                    )?;
                    continue;
                }
            };
            let entry_map = by_target.entry(target_idx).or_default();
            if entry_map.contains_key(&co_sort_key) {
                emit_invalid_allocation_issue(
                    issues,
                    entry_label,
                    process_id,
                    "duplicate_co_product_allocation",
                    Some(co_num),
                    Some(target_num),
                    Some(frac_str),
                )?;
                continue;
            }
            entry_map.insert(co_sort_key, (co_internal_id.clone(), pct.clone()));
        }
    }

    let low = BigDecimal::from_str("99.99").expect("valid decimal");
    let high = BigDecimal::from_str("100.01").expect("valid decimal");
    for (target_idx, entries_map) in by_target {
        let raw_entries: Vec<(String, BigDecimal)> = entries_map.into_values().collect();
        let raw_sum: BigDecimal = raw_entries.iter().map(|(_, pct)| pct).sum();
        if raw_sum < low || raw_sum > high {
            let target_num = exchanges[target_idx]
                .0
                .get("sourceExchangeNumber")
                .and_then(Value::as_str)
                .map(ToOwned::to_owned);
            let sum_text = format_scaled_decimal(&raw_sum);
            emit_invalid_allocation_issue(
                issues,
                entry_label,
                process_id,
                "allocation_vector_sum_not_100",
                None,
                target_num.as_deref(),
                Some(&sum_text),
            )?;
            continue;
        }
        let formatted = format_ecospold1_allocations(raw_entries);
        if !formatted.is_empty() {
            exchanges[target_idx]
                .0
                .insert("allocations".to_owned(), Value::Array(formatted));
        }
    }
    Ok(())
}

fn format_ecospold1_allocations(raw_entries: Vec<(String, BigDecimal)>) -> Vec<Value> {
    let scale = BigDecimal::from(1000);
    let mut milli_pct: Vec<i64> = Vec::with_capacity(raw_entries.len());
    let mut remainders: Vec<(usize, BigDecimal)> = Vec::with_capacity(raw_entries.len());
    for (idx, (_, pct)) in raw_entries.iter().enumerate() {
        let exact = pct * &scale;
        let rounded = exact.with_scale_round(0, RoundingMode::HalfEven);
        let rounded_i64 = rounded
            .to_string()
            .parse::<i64>()
            .unwrap_or_default()
            .max(0);
        remainders.push((idx, exact - BigDecimal::from(rounded_i64)));
        milli_pct.push(rounded_i64);
    }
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
    raw_entries
        .into_iter()
        .zip(milli_pct)
        .map(|((co_product, _), milli)| {
            let pct = (BigDecimal::from(milli) / BigDecimal::from(1000))
                .with_scale_round(3, RoundingMode::HalfEven)
                .normalized()
                .to_plain_string();
            json!({
                "internalReferenceToCoProduct": co_product,
                "allocatedFraction": pct,
            })
        })
        .collect()
}

fn check_ecospold1_reference_function(
    dataset: &XmlNode,
    process_id: &str,
    entry_label: &str,
    exchanges: &[(Map<String, Value>, bool)],
    issues: &mut dyn IssueSink,
) -> Result<(), AdapterError> {
    let Some(reference) = dataset.first_descendant("referenceFunction") else {
        return Ok(());
    };
    let ref_amount_raw = declared(reference.attr("amount"));
    let ref_unit_raw = declared(reference.attr("unit"));
    if ref_amount_raw.is_none() && ref_unit_raw.is_none() {
        return Ok(());
    }
    let qref_exchange = exchanges.iter().find(|(exchange, _)| {
        exchange
            .get("isQuantitativeReference")
            .and_then(Value::as_bool)
            .unwrap_or(false)
    });
    let Some((qref, _)) = qref_exchange else {
        issues.push(&ImportIssue {
            severity: IssueSeverity::Warning,
            code: "ecospold_reference_function_mismatch".to_owned(),
            message: "EcoSpold 1 referenceFunction declares amount/unit but no outputGroup=\"0\" exchange was found.".to_owned(),
            source_object: Some(entry_label.to_owned()),
            context: BTreeMap::from([
                ("process_id".to_owned(), Value::String(process_id.to_owned())),
                ("reason".to_owned(), Value::String("missing_output_group_0".to_owned())),
            ]),
        })?;
        return Ok(());
    };

    let (ref_canon_unit, ref_factor) = match ref_unit_raw {
        Some(unit) => {
            let (canon, factor) = canonical_technosphere_unit(unit);
            (Some(canon), factor)
        }
        None => (None, None),
    };
    let ex_unit = qref.get("unitName").and_then(Value::as_str);
    if let (Some(ref_u), Some(ex_u)) = (ref_canon_unit, ex_unit)
        && ref_u != ex_u
    {
        issues.push(&ImportIssue {
            severity: IssueSeverity::Warning,
            code: "ecospold_reference_function_mismatch".to_owned(),
            message: format!(
                "EcoSpold 1 referenceFunction unit '{ref_u}' differs from outputGroup=\"0\" exchange unit '{ex_u}'."
            ),
            source_object: Some(entry_label.to_owned()),
            context: BTreeMap::from([
                ("process_id".to_owned(), Value::String(process_id.to_owned())),
                ("reason".to_owned(), Value::String("unit_mismatch".to_owned())),
                ("reference_unit".to_owned(), Value::String(ref_u.to_owned())),
                ("exchange_unit".to_owned(), Value::String(ex_u.to_owned())),
            ]),
        })?;
        return Ok(());
    }
    if let (Some(ref_amt_str), Some(ex_amt_str)) =
        (ref_amount_raw, qref.get("amount").and_then(Value::as_str))
        && let (Ok(mut ref_amt), Ok(ex_amt)) = (
            BigDecimal::from_str(ref_amt_str),
            BigDecimal::from_str(ex_amt_str),
        )
    {
        if let Some(factor_str) = ref_factor
            && let Ok(factor) = BigDecimal::from_str(factor_str)
        {
            ref_amt *= factor;
        }
        if ref_amt.normalized() != ex_amt.normalized() {
            issues.push(&ImportIssue {
                severity: IssueSeverity::Warning,
                code: "ecospold_reference_function_mismatch".to_owned(),
                message: format!(
                    "EcoSpold 1 referenceFunction amount '{ref_amt_str}' differs from outputGroup=\"0\" exchange amount '{ex_amt_str}'."
                ),
                source_object: Some(entry_label.to_owned()),
                context: BTreeMap::from([
                    ("process_id".to_owned(), Value::String(process_id.to_owned())),
                    ("reason".to_owned(), Value::String("amount_mismatch".to_owned())),
                    (
                        "reference_amount".to_owned(),
                        Value::String(ref_amt_str.to_owned()),
                    ),
                    (
                        "exchange_amount".to_owned(),
                        Value::String(ex_amt_str.to_owned()),
                    ),
                ]),
            })?;
        }
    }
    Ok(())
}

fn unit_dimension(raw_unit: &str) -> Option<UnitDimension> {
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

fn exchange_unit_dimension(exchange: &Map<String, Value>) -> Option<UnitDimension> {
    exchange
        .get("unitName")
        .and_then(Value::as_str)
        .and_then(unit_dimension)
}

fn register_dataset_provider(
    providers: &mut BTreeMap<String, Option<DatasetProvider>>,
    dataset_number: &str,
    process: &CanonicalEntity,
    exchanges: &[(Map<String, Value>, bool)],
) {
    let mut output_flow_ids = BTreeSet::new();
    let mut output_flow_name_dimensions: BTreeMap<String, BTreeSet<UnitDimension>> =
        BTreeMap::new();
    let mut qref_unit_dim: Option<UnitDimension> = None;
    let mut all_output_dims: BTreeSet<UnitDimension> = BTreeSet::new();
    for (exchange, is_elementary) in exchanges {
        if *is_elementary
            || exchange
                .get("isInput")
                .and_then(Value::as_bool)
                .unwrap_or(false)
        {
            continue;
        }
        if let Some(flow_id) = exchange.get("flowRefId").and_then(Value::as_str) {
            output_flow_ids.insert(flow_id.to_owned());
        }
        let unit_dim = exchange_unit_dimension(exchange);
        if let Some(dim) = &unit_dim {
            all_output_dims.insert(dim.clone());
            if qref_unit_dim.is_none()
                && exchange
                    .get("isQuantitativeReference")
                    .and_then(Value::as_bool)
                    .unwrap_or(false)
            {
                qref_unit_dim = Some(dim.clone());
            }
        }
        if let (Some(flow_name), Some(dim)) = (
            exchange
                .get("flowName")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|name| !name.is_empty()),
            unit_dim,
        ) {
            output_flow_name_dimensions
                .entry(flow_name.to_ascii_lowercase())
                .or_default()
                .insert(dim);
        }
    }
    let process_ref_dim = qref_unit_dim
        .or_else(|| {
            process
                .raw
                .get("sourceTrace")
                .and_then(|trace| trace.get("sourceReferenceFunction"))
                .and_then(|rf| rf.get("unit"))
                .and_then(Value::as_str)
                .and_then(unit_dimension)
        })
        .or_else(|| {
            (all_output_dims.len() == 1)
                .then(|| all_output_dims.into_iter().next())
                .flatten()
        });
    if let (Some(name), Some(dim)) = (
        process
            .name
            .as_deref()
            .map(str::trim)
            .filter(|name| !name.is_empty()),
        process_ref_dim,
    ) {
        output_flow_name_dimensions
            .entry(name.to_ascii_lowercase())
            .or_default()
            .insert(dim);
    }
    let summary = DatasetProvider {
        process_id: process.internal_id.clone(),
        name: process.name.clone().unwrap_or_default(),
        output_flow_ids,
        output_flow_name_dimensions,
    };
    providers
        .entry(dataset_number.to_owned())
        .and_modify(|slot| {
            if slot
                .as_ref()
                .is_some_and(|existing| existing.process_id != summary.process_id)
            {
                *slot = None;
            }
        })
        .or_insert(Some(summary));
}

fn match_ecospold1_provider<'a>(
    store: &CanonicalStore,
    providers: &'a BTreeMap<String, Option<DatasetProvider>>,
    process_id: &str,
    exchange: &Map<String, Value>,
) -> Result<Option<(&'a str, &'a DatasetProvider)>, AdapterError> {
    if !exchange
        .get("isInput")
        .and_then(Value::as_bool)
        .unwrap_or(false)
    {
        return Ok(None);
    }
    let Some(ex_num) = exchange
        .get("sourceExchangeNumber")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
    else {
        return Ok(None);
    };
    let Some((provider_num, Some(provider))) = providers.get_key_value(ex_num) else {
        return Ok(None);
    };
    if provider.process_id == process_id {
        return Ok(None);
    }
    let Some(flow_id) = exchange.get("flowRefId").and_then(Value::as_str) else {
        return Ok(None);
    };
    let flow = store.get("flows", flow_id)?;
    if flow
        .as_ref()
        .and_then(|flow| flow.raw.get("flowType").and_then(Value::as_str))
        == Some("ELEMENTARY_FLOW")
    {
        return Ok(None);
    }
    let consumer_unit_dim = exchange_unit_dimension(exchange).or_else(|| {
        flow.as_ref()
            .and_then(|flow| flow.raw.get("unitName").and_then(Value::as_str))
            .and_then(unit_dimension)
    });
    let flow_name_match = match (
        exchange
            .get("flowName")
            .and_then(Value::as_str)
            .map(|name| name.trim().to_ascii_lowercase())
            .filter(|name| !name.is_empty()),
        consumer_unit_dim,
    ) {
        (Some(name), Some(dim)) => provider
            .output_flow_name_dimensions
            .get(&name)
            .is_some_and(|dims| dims.contains(&dim)),
        _ => false,
    };
    if !provider.output_flow_ids.contains(flow_id) && !flow_name_match {
        return Ok(None);
    }
    Ok(Some((provider_num.as_str(), provider)))
}

fn link_ecospold1_providers(
    context: &AdapterContext<'_>,
    store: &CanonicalStore,
    providers: &BTreeMap<String, Option<DatasetProvider>>,
    candidate_processes: &[String],
) -> Result<(), AdapterError> {
    for process_id in candidate_processes {
        context.cancellation.check()?;
        store.rewrite_process_exchanges_if_modified::<AdapterError>(process_id, |exchange| {
            context.cancellation.check()?;
            if let Some((provider_num, provider)) =
                match_ecospold1_provider(store, providers, process_id, exchange)?
            {
                exchange.insert(
                    "sourceProviderDatasetNumber".to_owned(),
                    Value::String(provider_num.to_owned()),
                );
                exchange.insert(
                    "providerRefId".to_owned(),
                    Value::String(provider.process_id.clone()),
                );
                if !provider.name.is_empty() {
                    exchange.insert(
                        "providerName".to_owned(),
                        Value::String(provider.name.clone()),
                    );
                }
                if let Some(trace) = exchange
                    .get_mut("sourceTrace")
                    .and_then(Value::as_object_mut)
                {
                    trace.insert(
                        "sourceProviderDatasetNumber".to_owned(),
                        Value::String(provider_num.to_owned()),
                    );
                    if let Some(ids) = trace
                        .get_mut("sourceIdentifiers")
                        .and_then(Value::as_object_mut)
                    {
                        ids.insert(
                            "providerDatasetNumber".to_owned(),
                            Value::String(provider_num.to_owned()),
                        );
                        ids.insert(
                            "providerProcessId".to_owned(),
                            Value::String(provider.process_id.clone()),
                        );
                    }
                }
                return Ok(true);
            }
            Ok(false)
        })?;
    }
    Ok(())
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
        "number": element.attr("number"),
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
        assert_eq!(leaf_cat(5), "Non-renewable element resources from ground");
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

    #[test]
    fn ecospold_v1_and_v2_qref_mismatch_and_unit_table_edge_cases() {
        // Unit conversion table edge cases (case sensitivity and preserved composite units)
        assert_eq!(canonical_technosphere_unit("t"), ("kg", Some("1000")));
        assert_eq!(canonical_technosphere_unit("tonne"), ("kg", Some("1000")));
        assert_eq!(canonical_technosphere_unit("tonnes"), ("kg", Some("1000")));
        assert_eq!(canonical_technosphere_unit("Mg"), ("kg", Some("1000")));
        assert_eq!(canonical_technosphere_unit("g"), ("kg", Some("0.001")));
        assert_eq!(canonical_technosphere_unit("mg"), ("kg", Some("0.000001")));
        assert_eq!(canonical_technosphere_unit("l"), ("m3", Some("0.001")));
        assert_eq!(canonical_technosphere_unit("L"), ("m3", Some("0.001")));
        assert_eq!(canonical_technosphere_unit("liter"), ("m3", Some("0.001")));
        assert_eq!(canonical_technosphere_unit("litre"), ("m3", Some("0.001")));
        assert_eq!(canonical_technosphere_unit("dm3"), ("m3", Some("0.001")));
        assert_eq!(canonical_technosphere_unit("km"), ("m", Some("1000")));
        assert_eq!(canonical_technosphere_unit("cm"), ("m", Some("0.01")));
        assert_eq!(canonical_technosphere_unit("mm"), ("m", Some("0.001")));
        assert_eq!(canonical_technosphere_unit("Bq"), ("kBq", Some("0.001")));
        assert_eq!(canonical_technosphere_unit("MBq"), ("kBq", Some("1000")));
        assert_eq!(canonical_technosphere_unit("m2a"), ("m2a", None));
        assert_eq!(canonical_technosphere_unit("m2*a"), ("m2*a", None));
        assert_eq!(canonical_technosphere_unit("tkm"), ("tkm", None));
        assert_eq!(canonical_technosphere_unit("pkm"), ("pkm", None));

        // EcoSpold v1 referenceFunction amount mismatch emits explicit warning
        let dir = tempdir().unwrap();
        let mismatch_xml = r#"<ecoSpold xmlns="http://www.EcoInvent.org/EcoSpold01">
          <dataset number="5050">
            <metaInformation>
              <processInformation>
                <referenceFunction name="steel" amount="2" unit="kg" category="metals" subCategory="steel"/>
                <geography location="CH"/>
              </processInformation>
            </metaInformation>
            <flowData>
              <exchange number="1" name="steel" location="CH" unit="kg" meanValue="1" outputGroup="0"/>
            </flowData>
          </dataset>
        </ecoSpold>"#;
        let path = dir.path().join("mismatch.xml");
        std::fs::write(&path, mismatch_xml).unwrap();
        let cancellation = CancellationToken::default();
        let memory_budget = MemoryBudget::new(16 * 1024 * 1024);
        let mut store = CanonicalStore::create(Some(dir.path())).unwrap();
        let mut issues = IssueSpool::new(Vec::new(), 64 * 1024);
        read_ecospold(
            &AdapterContext {
                source: &path,
                cancellation: &cancellation,
                memory_budget: &memory_budget,
                max_entry_bytes: 1024 * 1024,
            },
            &mut store,
            &mut issues,
            EcoSpoldVersion::One,
        )
        .unwrap();
        let (buf, _) = issues.finish().unwrap();
        let issues_text = String::from_utf8(buf).unwrap();
        assert!(issues_text.contains("ecospold_reference_function_mismatch"));

        // EcoSpold v2 sets isQuantitativeReference on <outputGroup>0</outputGroup> even when 2nd
        let es2_xml = r#"<ecoSpold xmlns="http://www.EcoInvent.org/EcoSpold02">
          <activityDataset>
            <activityDescription>
              <activity id="aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa"><activityName>Widget</activityName></activity>
              <geography><shortname>GLO</shortname></geography>
            </activityDescription>
            <flowData>
              <intermediateExchange id="bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb" amount="0.5" treatmentStandardsRoutes="byproduct" mixAndLocationTypes="GLO"><name>Scrap</name><unitName>kg</unitName><outputGroup>2</outputGroup></intermediateExchange>
              <intermediateExchange id="cccccccc-cccc-4ccc-8ccc-cccccccccccc" amount="1" treatmentStandardsRoutes="route" mixAndLocationTypes="GLO"><name>Widget</name><unitName>kg</unitName><outputGroup>0</outputGroup></intermediateExchange>
            </flowData>
          </activityDataset>
        </ecoSpold>"#;
        let es2_path = dir.path().join("es2_qref.spold");
        std::fs::write(&es2_path, es2_xml).unwrap();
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
        let es2_out = dir.path().join("es2_tidas");
        write_tidas_package(&TidasWriteRequest {
            store: &es2_store,
            output_dir: &es2_out,
            cancellation: &cancellation,
            memory_budget: &memory_budget,
        })
        .unwrap();
        let proc_doc: Value = serde_json::from_slice(
            &std::fs::read(es2_out.join("processes/aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa.json"))
                .unwrap(),
        )
        .unwrap();
        assert_eq!(
            proc_doc["processDataSet"]["processInformation"]["quantitativeReference"]["referenceToReferenceFlow"],
            "2"
        );
    }

    #[test]
    fn ecospold1_non_urban_air_subcompartments_map_to_non_urban_ef31_identity() {
        let xml = r#"<ecoSpold xmlns="http://www.EcoInvent.org/EcoSpold01">
          <dataset>
            <metaInformation>
              <processInformation>
                <referenceFunction name="boiler" category="energy" subCategory="heat"/>
                <geography location="CH"/>
              </processInformation>
            </metaInformation>
            <flowData>
              <exchange number="1" name="boiler" category="energy" subCategory="heat" location="CH" unit="MJ" meanValue="1" outputGroup="0"/>
              <exchange number="2" name="Carbon dioxide, fossil" CASNumber="124-38-9" category="Emission to air" subCategory="low population density" unit="kg" meanValue="0.1" outputGroup="4"/>
              <exchange number="3" name="Carbon dioxide, fossil" CASNumber="124-38-9" category="Emission to air" subCategory="non-urban air" unit="kg" meanValue="0.2" outputGroup="4"/>
              <exchange number="4" name="Carbon dioxide, fossil" CASNumber="124-38-9" category="Emission to air" subCategory="non urban air" unit="kg" meanValue="0.3" outputGroup="4"/>
              <exchange number="5" name="Carbon dioxide, fossil" CASNumber="124-38-9" category="Emission to air" subCategory="from high stacks" unit="kg" meanValue="0.4" outputGroup="4"/>
              <exchange number="6" name="Carbon dioxide, fossil" CASNumber="124-38-9" category="Emission to air" subCategory="high population density" unit="kg" meanValue="0.5" outputGroup="4"/>
              <exchange number="7" name="Carbon dioxide, fossil" CASNumber="124-38-9" category="Emission to air" subCategory="urban air" unit="kg" meanValue="0.6" outputGroup="4"/>
            </flowData>
          </dataset>
        </ecoSpold>"#;

        let (_dir, process_doc, flows) = import_ecospold1_fixture(xml);
        let exchanges = process_doc["processDataSet"]["exchanges"]["exchange"]
            .as_array()
            .unwrap();
        let leaf_cat = |idx: usize| -> String {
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

        for idx in [1_usize, 2, 3, 4] {
            assert_eq!(
                leaf_cat(idx),
                "Emissions to non-urban air or from high stacks",
                "exchange index {idx}"
            );
            assert_eq!(
                exchanges[idx]["referenceToFlowDataSet"]["@refObjectId"],
                "08a91e70-3ddc-11dd-9c13-0050c2490048",
                "exchange index {idx}"
            );
        }
        for idx in [5_usize, 6] {
            assert_eq!(
                leaf_cat(idx),
                "Emissions to urban air close to ground",
                "exchange index {idx}"
            );
            assert_eq!(
                exchanges[idx]["referenceToFlowDataSet"]["@refObjectId"],
                "08a91e70-3ddc-11dd-9c12-0050c2490048",
                "exchange index {idx}"
            );
        }
    }

    #[test]
    fn ecospold1_crosswalk_identifier_conflict_retains_uuidv5_and_emits_warning() {
        let xml = r#"<ecoSpold xmlns="http://www.EcoInvent.org/EcoSpold01">
          <dataset>
            <metaInformation>
              <processInformation>
                <referenceFunction name="refining" category="chemicals" subCategory="petrochemicals"/>
                <geography location="CH"/>
              </processInformation>
            </metaInformation>
            <flowData>
              <exchange number="1" name="refining" category="chemicals" subCategory="petrochemicals" location="CH" unit="kg" meanValue="1" outputGroup="0"/>
              <exchange number="2" name="Benzene" CASNumber="7439-97-6" category="Emission to air" subCategory="unspecified" unit="kg" meanValue="0.01" outputGroup="4"/>
              <exchange number="3" name="Carbon dioxide, fossil" CASNumber="124-38-9" category="Emission to air" subCategory="unspecified" unit="kg" meanValue="1.2" outputGroup="4"/>
              <exchange number="4" name="Carbon dioxide, biogenic" CASNumber="124-38-9" category="Emission to air" subCategory="unspecified" unit="kg" meanValue="0.8" outputGroup="4"/>
              <exchange number="5" name="Methane, biogenic" CASNumber="74-82-8" category="Emission to air" subCategory="unspecified" unit="kg" meanValue="0.05" outputGroup="4"/>
              <exchange number="6" name="Carbon monoxide, biogenic" CASNumber="630-08-0" category="Emission to air" subCategory="unspecified" unit="kg" meanValue="0.02" outputGroup="4"/>
            </flowData>
          </dataset>
        </ecoSpold>"#;

        let dir = tempdir().unwrap();
        let path = dir.path().join("conflict.xml");
        std::fs::write(&path, xml).unwrap();
        let cancellation = CancellationToken::default();
        let memory_budget = MemoryBudget::new(16 * 1024 * 1024);
        let mut store = CanonicalStore::create(Some(dir.path())).unwrap();
        let mut issues = IssueSpool::new(Vec::new(), 64 * 1024);
        read_ecospold(
            &AdapterContext {
                source: &path,
                cancellation: &cancellation,
                memory_budget: &memory_budget,
                max_entry_bytes: 1024 * 1024,
            },
            &mut store,
            &mut issues,
            EcoSpoldVersion::One,
        )
        .unwrap();
        let (buf, _) = issues.finish().unwrap();
        let events: Vec<Value> = String::from_utf8(buf)
            .unwrap()
            .lines()
            .filter(|line| !line.trim().is_empty())
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();

        let process = store
            .iter_type("processes")
            .unwrap()
            .next()
            .unwrap()
            .unwrap();
        let exchanges: Vec<Map<String, Value>> = store
            .iter_process_exchanges(&process.internal_id)
            .unwrap()
            .collect::<Result<Vec<_>, _>>()
            .unwrap();

        // Benzene + Mercury CAS must NOT bind to Benzene EF 3.1 UUID or Mercury EF 3.1 UUID.
        let conflict_flow_id = exchanges[1]["flowRefId"].as_str().unwrap();
        assert_ne!(conflict_flow_id, "08a91e70-3ddc-11dd-9202-0050c2490048");
        assert_ne!(conflict_flow_id, "08a91e70-3ddc-11dd-9337-0050c2490048");
        assert_eq!(exchanges[1]["crosswalkMatched"], false);
        assert_eq!(exchanges[1]["sourceTrace"]["crosswalkConflict"], true);

        let conflict_issues: Vec<&Value> = events
            .iter()
            .filter(|event| event["code"] == "crosswalk_identifier_conflict")
            .collect();
        assert_eq!(conflict_issues.len(), 1);
        assert_eq!(conflict_issues[0]["severity"], "warning");
        assert_eq!(conflict_issues[0]["context"]["flow_name"], "Benzene");
        assert_eq!(conflict_issues[0]["context"]["cas_number"], "7439-97-6");
        assert!(
            !events
                .iter()
                .any(|event| event["code"] == "unmapped_elementary_flow")
        );

        // Shared-CAS origin variants must still match cleanly.
        assert_eq!(
            exchanges[2]["flowRefId"],
            "08a91e70-3ddc-11dd-923d-0050c2490048"
        );
        assert_eq!(
            exchanges[3]["flowRefId"],
            "08a91e70-3ddc-11dd-9c15-0050c2490048"
        );
        assert_eq!(
            exchanges[4]["flowRefId"],
            "fe0acd60-3ddc-11dd-a8e8-0050c2490048"
        );
        assert_eq!(
            exchanges[5]["flowRefId"],
            "8a313a02-e251-11e6-bf01-fe55135034f3"
        );
    }

    #[test]
    fn ecospold1_missing_or_unknown_category_still_emits_crosswalk_identifier_conflict() {
        let xml = r#"<ecoSpold xmlns="http://www.EcoInvent.org/EcoSpold01">
          <dataset>
            <metaInformation>
              <processInformation>
                <referenceFunction name="refining" category="chemicals" subCategory="petrochemicals"/>
                <geography location="CH"/>
              </processInformation>
            </metaInformation>
            <flowData>
              <exchange number="1" name="refining" category="chemicals" subCategory="petrochemicals" location="CH" unit="kg" meanValue="1" outputGroup="0"/>
              <exchange number="2" name="FC 14" CASNumber="74-82-8" unit="kg" meanValue="1" outputGroup="4"/>
              <exchange number="3" name="HFC-227ea" CASNumber="67-66-3" category="mystery" subCategory="unknown" unit="kg" meanValue="1" outputGroup="4"/>
            </flowData>
          </dataset>
        </ecoSpold>"#;

        let dir = tempdir().unwrap();
        let path = dir.path().join("missing_cat_conflict.xml");
        std::fs::write(&path, xml).unwrap();
        let cancellation = CancellationToken::default();
        let memory_budget = MemoryBudget::new(16 * 1024 * 1024);
        let mut store = CanonicalStore::create(Some(dir.path())).unwrap();
        let mut issues = IssueSpool::new(Vec::new(), 64 * 1024);
        read_ecospold(
            &AdapterContext {
                source: &path,
                cancellation: &cancellation,
                memory_budget: &memory_budget,
                max_entry_bytes: 1024 * 1024,
            },
            &mut store,
            &mut issues,
            EcoSpoldVersion::One,
        )
        .unwrap();
        let (buf, _) = issues.finish().unwrap();
        let events: Vec<Value> = String::from_utf8(buf)
            .unwrap()
            .lines()
            .filter(|line| !line.trim().is_empty())
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();

        let conflict_names: Vec<&str> = events
            .iter()
            .filter(|event| event["code"] == "crosswalk_identifier_conflict")
            .filter_map(|event| event["context"]["flow_name"].as_str())
            .collect();
        assert_eq!(conflict_names, vec!["FC 14", "HFC-227ea"]);
        assert!(
            !events
                .iter()
                .any(|event| event["code"] == "unmapped_elementary_flow")
        );
    }

    #[test]
    fn ecospold1_provider_name_fallback_enforces_unit_dimension_compatibility() {
        const XML: &str = r#"<ecoSpold xmlns="http://www.EcoInvent.org/EcoSpold01">
          <dataset number="7001">
            <metaInformation><processInformation>
              <referenceFunction name="Fuel" amount="1" unit="MJ" category="energy" subCategory="fuels"/>
              <geography location="CH"/>
            </processInformation></metaInformation>
            <flowData>
              <exchange number="1" name="Fuel" category="energy" subCategory="fuels" location="CH" unit="MJ" meanValue="1" outputGroup="0"/>
            </flowData>
          </dataset>
          <dataset number="7002">
            <metaInformation><processInformation>
              <referenceFunction name="Fuel, solid" amount="1" unit="kg" category="energy" subCategory="fuels"/>
              <geography location="CH"/>
            </processInformation></metaInformation>
            <flowData>
              <exchange number="1" name="Fuel, solid" category="energy" subCategory="fuels" location="CH" unit="kg" meanValue="1" outputGroup="0"/>
            </flowData>
          </dataset>
          <dataset number="7010">
            <metaInformation><processInformation>
              <referenceFunction name="Consumer" amount="1" unit="kg" category="energy" subCategory="use"/>
              <geography location="RER"/>
            </processInformation></metaInformation>
            <flowData>
              <exchange number="1" name="Consumer" category="energy" subCategory="use" location="RER" unit="kg" meanValue="1" outputGroup="0"/>
              <exchange number="7001" name="Fuel" category="energy" subCategory="fuels" location="RER" unit="kg" meanValue="2" inputGroup="5"/>
              <exchange number="7001" name="Fuel" category="energy" subCategory="fuels" location="RER" unit="kWh" meanValue="3" inputGroup="5"/>
              <exchange number="7002" name="Fuel, solid" category="energy" subCategory="fuels" location="RER" unit="kg" meanValue="4" inputGroup="5"/>
              <exchange number="7002" name="Fuel, solid" category="energy" subCategory="fuels" location="DE" unit="g" meanValue="500" inputGroup="5"/>
              <exchange number="7002" name="Fuel, solid" category="energy" subCategory="fuels" location="RER" unit="MJ" meanValue="10" inputGroup="5"/>
            </flowData>
          </dataset>
        </ecoSpold>"#;

        let dir = tempdir().unwrap();
        let path = dir.path().join("provider_units.xml");
        std::fs::write(&path, XML).unwrap();
        let cancellation = CancellationToken::default();
        let memory_budget = MemoryBudget::new(16 * 1024 * 1024);
        let mut store = CanonicalStore::create(Some(dir.path())).unwrap();
        let mut issues = IssueSpool::new(Vec::new(), 64 * 1024);
        read_ecospold(
            &AdapterContext {
                source: &path,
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
        let by_name = |name: &str| {
            processes
                .iter()
                .find(|p| p.name.as_deref() == Some(name))
                .unwrap()
        };
        let exchanges_of = |process_id: &str| -> Vec<Map<String, Value>> {
            store
                .iter_process_exchanges(process_id)
                .unwrap()
                .collect::<Result<Vec<_>, _>>()
                .unwrap()
        };
        let provider_mj = by_name("Fuel");
        let provider_kg = by_name("Fuel, solid");
        let provider_mj_ex = exchanges_of(&provider_mj.internal_id);
        let provider_kg_ex = exchanges_of(&provider_kg.internal_id);
        let exchanges = exchanges_of(&by_name("Consumer").internal_id);

        // kg Fuel must NOT fall back to MJ Fuel provider 7001
        assert!(exchanges[1].get("providerRefId").is_none());
        assert!(exchanges[1].get("sourceProviderDatasetNumber").is_none());

        // kWh Fuel MUST fall back by name (distinct flowRefId) to MJ Fuel provider 7001
        assert_ne!(exchanges[2]["flowRefId"], provider_mj_ex[0]["flowRefId"]);
        assert_eq!(exchanges[2]["providerRefId"], provider_mj.internal_id);
        assert_eq!(exchanges[2]["sourceProviderDatasetNumber"], "7001");

        // kg and g Fuel, solid MUST fall back by name (distinct flowRefId) to kg provider 7002
        for idx in [3_usize, 4] {
            assert_ne!(exchanges[idx]["flowRefId"], provider_kg_ex[0]["flowRefId"]);
            assert_eq!(exchanges[idx]["providerRefId"], provider_kg.internal_id);
            assert_eq!(exchanges[idx]["sourceProviderDatasetNumber"], "7002");
        }

        // MJ Fuel, solid must NOT fall back to kg provider 7002
        assert!(exchanges[5].get("providerRefId").is_none());
        assert!(exchanges[5].get("sourceProviderDatasetNumber").is_none());
    }

    #[test]
    fn ecospold2_uses_exchange_flow_uuids_and_nested_compartment_elements() {
        let xml = r#"<ecoSpold xmlns="http://www.EcoInvent.org/EcoSpold02">
          <activityDataset>
            <activityDescription>
              <activity id="AAAAAAAA-AAAA-4AAA-8AAA-AAAAAAAAAAAA"><activityName>Producer</activityName></activity>
              <geography><shortname>GLO</shortname></geography>
            </activityDescription>
            <flowData>
              <intermediateExchange id="11111111-1111-4111-8111-111111111111" intermediateExchangeId="44444444-4444-4444-8444-444444444444" amount="1" treatmentStandardsRoutes="route" mixAndLocationTypes="GLO">
                <name>Steel</name><unitName>kg</unitName><outputGroup>0</outputGroup>
              </intermediateExchange>
              <elementaryExchange id="22222222-2222-4222-8222-222222222222" elementaryExchangeId="55555555-5555-4555-8555-555555555555" amount="2.5">
                <name>Carbon dioxide, fossil</name><unitName>kg</unitName>
                <compartment><compartment>air</compartment><subcompartment>urban air close to ground</subcompartment></compartment>
                <outputGroup>4</outputGroup>
              </elementaryExchange>
            </flowData>
          </activityDataset>
          <activityDataset>
            <activityDescription>
              <activity id="BBBBBBBB-BBBB-4BBB-8BBB-BBBBBBBBBBBB"><activityName>Consumer</activityName></activity>
              <geography><shortname>GLO</shortname></geography>
            </activityDescription>
            <flowData>
              <intermediateExchange id="33333333-3333-4333-8333-333333333333" intermediateExchangeId="44444444-4444-4444-8444-444444444444" amount="0.5" treatmentStandardsRoutes="route" mixAndLocationTypes="GLO">
                <name>Steel</name><unitName>kg</unitName><inputGroup>5</inputGroup>
              </intermediateExchange>
            </flowData>
          </activityDataset>
        </ecoSpold>"#;
        let dir = tempdir().unwrap();
        let path = dir.path().join("es2_flow_ids.spold");
        std::fs::write(&path, xml).unwrap();
        let cancellation = CancellationToken::default();
        let memory_budget = MemoryBudget::new(16 * 1024 * 1024);
        let mut store = CanonicalStore::create(Some(dir.path())).unwrap();
        let mut issues = IssueSpool::new(Vec::new(), 64 * 1024);
        read_ecospold(
            &AdapterContext {
                source: &path,
                cancellation: &cancellation,
                memory_budget: &memory_budget,
                max_entry_bytes: 1024 * 1024,
            },
            &mut store,
            &mut issues,
            EcoSpoldVersion::Two,
        )
        .unwrap();
        // Both processes share intermediateExchangeId 44444444-... despite different exchange `id` attributes.
        assert_eq!(store.counts()["flows"], 2);
        let steel = store
            .get("flows", "44444444-4444-4444-8444-444444444444")
            .unwrap()
            .unwrap();
        assert_eq!(steel.name.as_deref(), Some("Steel"));
        let co2 = store
            .get("flows", "55555555-5555-4555-8555-555555555555")
            .unwrap()
            .unwrap();
        assert_eq!(co2.category_path, vec!["air", "urban air close to ground"]);
        let normalized_co2 = crate::normalization::normalize_flow(&co2).unwrap();
        assert!(
            !normalized_co2
                .classification
                .match_kind
                .starts_with("fallback-"),
            "unexpected fallback classification: {:?}",
            normalized_co2.classification
        );
        // Process UUIDs normalized to lowercase.
        assert!(
            store
                .get("processes", "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa")
                .unwrap()
                .is_some()
        );
    }
}

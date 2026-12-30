use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

use serde::Deserialize;
use serde_json::{Value, json};
use tidas_runtime::sha256_hex;

use crate::model::CanonicalEntity;

use super::{FlowDatasetType, FlowNormalizationError};

const BASE_TAXONOMY_ID: &str = "ilcd-flow-categorization";
const BASE_TAXONOMY_VERSION: &str = "1.1";

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CanonicalCategory {
    pub level: String,
    pub category_id: String,
    pub label: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CanonicalClassification {
    pub categories: Vec<CanonicalCategory>,
    pub taxonomy_id: String,
    pub taxonomy_version: String,
    pub extension_node_id: Option<String>,
    pub source_path: Vec<String>,
    pub source_evidence: Value,
    pub match_kind: String,
}

pub(super) fn normalize(
    entity: &CanonicalEntity,
    dataset_type: FlowDatasetType,
    source_object: &str,
) -> Result<CanonicalClassification, FlowNormalizationError> {
    if dataset_type != FlowDatasetType::Elementary {
        return Ok(CanonicalClassification {
            categories: Vec::new(),
            taxonomy_id: "cpc".to_owned(),
            taxonomy_version: "2.1".to_owned(),
            extension_node_id: None,
            source_path: entity.category_path.clone(),
            source_evidence: json!({"categoryPath": entity.category_path}),
            match_kind: "non-elementary".to_owned(),
        });
    }
    let source_evidence = entity
        .raw
        .get("elementaryCategorization")
        .cloned()
        .unwrap_or_else(|| json!({"categoryPath": entity.category_path}));
    let source_categories = source_categories_for(entity);
    if let Some((categories, match_kind)) =
        classify_elementary_path(&source_categories, entity.name.as_deref())
    {
        return Ok(classification_from_categories(
            categories,
            source_categories,
            source_evidence,
            match_kind,
        ));
    }
    if has_non_air_medium_indicator(&source_categories) {
        return Err(FlowNormalizationError::UnmappedElementaryTaxonomy {
            flow_id: entity.internal_id.clone(),
            source_object: source_object.to_owned(),
            source_path: source_categories,
            reason: "source path contains non-air compartment/resource/land indicators and cannot fall back to air-unspecified",
        });
    }
    Ok(CanonicalClassification {
        categories: categories(&[
            "Emissions",
            "Emissions to air",
            "Emissions to air, unspecified",
        ]),
        taxonomy_id: BASE_TAXONOMY_ID.to_owned(),
        taxonomy_version: BASE_TAXONOMY_VERSION.to_owned(),
        extension_node_id: None,
        source_path: source_categories,
        source_evidence,
        match_kind: "fallback-air-unspecified".to_owned(),
    })
}

pub(super) fn elementary_root_category(entity: &CanonicalEntity) -> Option<String> {
    let source_categories = source_categories_for(entity);
    elementary_root_for_path(&source_categories, entity.name.as_deref())
}

pub(crate) fn elementary_root_for_path(
    source_categories: &[String],
    flow_name: Option<&str>,
) -> Option<String> {
    classify_elementary_path(source_categories, flow_name)
        .and_then(|(categories, _)| categories.first().map(|cat| cat.category_id.clone()))
}

fn source_categories_for(entity: &CanonicalEntity) -> Vec<String> {
    entity
        .raw
        .get("elementaryCategorization")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| item.get("text").and_then(Value::as_str))
                .map(ToOwned::to_owned)
                .collect::<Vec<_>>()
        })
        .filter(|items| !items.is_empty())
        .unwrap_or_else(|| entity.category_path.clone())
}

fn classification_from_categories(
    categories: Vec<CanonicalCategory>,
    source_path: Vec<String>,
    source_evidence: Value,
    match_kind: &str,
) -> CanonicalClassification {
    let extension = extension_ids();
    let extension_node_id = categories
        .iter()
        .rev()
        .find(|category| extension.contains(&category.category_id))
        .map(|category| category.category_id.clone());
    CanonicalClassification {
        categories,
        taxonomy_id: if extension_node_id.is_some() {
            extension_registry().taxonomy_id.clone()
        } else {
            BASE_TAXONOMY_ID.to_owned()
        },
        taxonomy_version: if extension_node_id.is_some() {
            extension_registry().taxonomy_version.to_string()
        } else {
            BASE_TAXONOMY_VERSION.to_owned()
        },
        extension_node_id,
        source_path,
        source_evidence,
        match_kind: match_kind.to_owned(),
    }
}

fn classify_elementary_path(
    source_categories: &[String],
    flow_name: Option<&str>,
) -> Option<(Vec<CanonicalCategory>, &'static str)> {
    if let Some(categories) = exact_path(source_categories) {
        return Some((categories, "exact-path"));
    }
    if let Some(categories) = deterministic_compartment_match(source_categories, flow_name) {
        return Some((categories, "deterministic-compartment"));
    }
    let allow_legacy_extension_match = !has_non_air_medium_indicator(source_categories)
        || (source_categories
            .join(" ")
            .to_ascii_lowercase()
            .contains("industrial soil")
            && !source_categories.iter().any(|segment| {
                let lower = segment.to_ascii_lowercase();
                lower.contains("resource") || lower.contains("water") || lower.contains("land")
            }));
    if allow_legacy_extension_match && let Some(categories) = deterministic_match(source_categories)
    {
        return Some((categories, "deterministic-compartment"));
    }
    None
}

fn exact_path(source: &[String]) -> Option<Vec<CanonicalCategory>> {
    if source.is_empty() {
        return None;
    }
    if let Some(category_id) = extension_source_path_index().get(source) {
        return category_ancestors(category_id);
    }
    let stripped = strip_elementary_wrapper(source);
    if stripped.is_empty() {
        return None;
    }
    if stripped.len() != source.len()
        && let Some(category_id) = extension_source_path_index().get(stripped)
    {
        return category_ancestors(category_id);
    }
    let index = category_lower_index();
    let matched = stripped
        .iter()
        .map(|label| index.get(&label.trim().to_ascii_lowercase()).cloned())
        .collect::<Option<Vec<_>>>()?;
    if !is_ancestor_chain(&matched) {
        return None;
    }
    let leaf = matched.last()?;
    category_ancestors(&leaf.category_id)
}

fn strip_elementary_wrapper(source: &[String]) -> &[String] {
    match source
        .first()
        .map(|value| value.trim().to_ascii_lowercase())
    {
        Some(ref first) if first == "elementary flows" || first == "elementary flow" => {
            &source[1..]
        }
        _ => source,
    }
}

fn is_ancestor_chain(categories: &[CanonicalCategory]) -> bool {
    categories.windows(2).all(|pair| {
        let parent = &pair[0].category_id;
        let child = &pair[1].category_id;
        child.starts_with(parent.as_str())
            && child
                .as_bytes()
                .get(parent.len())
                .is_some_and(|byte| *byte == b'.')
    })
}

fn category_ancestors(category_id: &str) -> Option<Vec<CanonicalCategory>> {
    let by_id = category_id_index();
    category_id
        .split('.')
        .scan(String::new(), |prefix, segment| {
            if !prefix.is_empty() {
                prefix.push('.');
            }
            prefix.push_str(segment);
            Some(prefix.clone())
        })
        .map(|category_id| by_id.get(&category_id).cloned())
        .collect::<Option<Vec<_>>>()
}

fn deterministic_match(source: &[String]) -> Option<Vec<CanonicalCategory>> {
    let text = source.join(" ").to_ascii_lowercase();
    let leaf = if text.contains("industrial soil") {
        "Other emissions to industrial soil"
    } else if text.contains("indoor") {
        "Emissions to air, indoor"
    } else if text.contains("non-urban") && text.contains("very high stack") {
        "Emissions to non-urban air very high stack"
    } else if text.contains("non-urban") && text.contains("high stack") {
        "Emissions to non-urban air high stack"
    } else if text.contains("non-urban") && text.contains("low stack") {
        "Emissions to non-urban air low stack"
    } else if text.contains("non-urban") && text.contains("close to ground") {
        "Emissions to non-urban air close to ground"
    } else if text.contains("urban") && text.contains("very high stack") {
        "Emissions to urban air very high stack"
    } else if text.contains("urban") && text.contains("high stack") {
        "Emissions to urban air high stack"
    } else if text.contains("urban") && text.contains("low stack") {
        "Emissions to urban air low stack"
    } else {
        return None;
    };
    let path: &[&str] = if leaf == "Other emissions to industrial soil" {
        &["Emissions", "Emissions to industrial soil", leaf]
    } else {
        &["Emissions", "Emissions to air", leaf]
    };
    Some(categories(path))
}

fn deterministic_compartment_match(
    source: &[String],
    flow_name: Option<&str>,
) -> Option<Vec<CanonicalCategory>> {
    let segments: Vec<String> = source
        .iter()
        .map(|segment| segment.trim().to_ascii_lowercase())
        .filter(|segment| !segment.is_empty())
        .collect();
    let body = match segments.first().map(String::as_str) {
        Some("elementary flows" | "elementary flow") => &segments[1..],
        Some(_) => &segments[..],
        None => return None,
    };
    let head = body.first()?.as_str();
    let tail = &body[1..];
    if matches!(
        head,
        "ecosystem services" | "land use" | "land occupation" | "land transformation" | "land"
    ) {
        return Some(classify_land(body, flow_name));
    }
    if matches!(
        head,
        "economic issues"
            | "social issues"
            | "non material emissions"
            | "non-material emissions"
            | "immaterial emission"
            | "immaterial emissions"
            | "other elementary flows"
            | "economic"
            | "social"
            | "waste"
    ) || head.starts_with("waste /")
        || head.starts_with("waste to ")
    {
        return Some(categories(&["Other elementary flows"]));
    }
    if head == "resource"
        || head == "resources"
        || head.starts_with("resource ")
        || head.starts_with("resources ")
    {
        return classify_resource(head, tail, flow_name);
    }
    classify_emission(head, tail)
}

fn strip_non_fedefl(segments: &[String]) -> &[String] {
    match segments.first().map(String::as_str) {
        Some("non-fedefl" | "non fedefl") => &segments[1..],
        _ => segments,
    }
}

fn strip_leading_unspecified(segments: &[String]) -> &[String] {
    if segments.len() > 1 && segments[0] == "unspecified" {
        &segments[1..]
    } else {
        segments
    }
}

fn is_land_flow(segments: &[String], flow_name: Option<&str>) -> bool {
    let segment_is_land = segments.iter().any(|segment| {
        matches!(
            segment.as_str(),
            "land" | "in land" | "land use" | "land occupation" | "land transformation"
        ) || segment.starts_with("land ")
    });
    if segment_is_land {
        return true;
    }
    let Some(name) = flow_name.map(|value| value.trim().to_ascii_lowercase()) else {
        return false;
    };
    name == "land use"
        || name.starts_with("land use,")
        || name.starts_with("land use ")
        || name.starts_with("occupation,")
        || name.starts_with("occupation ")
        || name.starts_with("transformation,")
        || name.starts_with("transformation ")
        || name.contains("land occupation")
        || name.contains("land transformation")
}

fn classify_land(segments: &[String], flow_name: Option<&str>) -> Vec<CanonicalCategory> {
    let path_text = segments.join(" ");
    let name_text = flow_name.map_or_else(String::new, |value| value.trim().to_ascii_lowercase());
    if path_text.contains("occupation")
        || name_text.starts_with("occupation")
        || name_text.contains("land occupation")
    {
        categories(&["Land use", "Land occupation"])
    } else if path_text.contains("transformation")
        || name_text.starts_with("transformation")
        || name_text.contains("land transformation")
    {
        categories(&["Land use", "Land transformation"])
    } else {
        categories(&["Land use"])
    }
}

fn classify_resource(
    head: &str,
    tail: &[String],
    flow_name: Option<&str>,
) -> Option<Vec<CanonicalCategory>> {
    let rest = strip_leading_unspecified(strip_non_fedefl(tail));
    if is_land_flow(rest, flow_name) {
        return Some(classify_land(rest, flow_name));
    }
    if rest.is_empty() || (rest.len() == 1 && rest[0] == "unspecified") {
        return Some(categories(resource_path_from_text(head)));
    }
    let medium = rest[0].as_str();
    let sub = &rest[1..];
    let path: &[&str] = match medium {
        "water"
        | "in water"
        | "from water"
        | "resource from water"
        | "resources from water"
        | "water body"
        | "fresh water"
        | "freshwater"
        | "fresh water body"
        | "saline water"
        | "saline water body"
        | "brackish water"
        | "brackish water body"
        | "sea water"
        | "seawater"
        | "ocean"
        | "surface water"
        | "ground water"
        | "groundwater" => &["Resources", "Resources from water"],
        "air" | "in air" | "from air" | "resource from air" | "resources from air"
        | "atmosphere" | "troposphere" => {
            // FEDEFL classifies underground gas reservoirs (e.g., natural gas, shale gas,
            // methane, helium) under `resource/air/subterranean`; in ILCD these originate
            // from ground rather than atmospheric air.
            if sub
                .iter()
                .any(|segment| matches!(segment.as_str(), "subterranean" | "ground" | "in ground"))
            {
                &["Resources", "Resources from ground"]
            } else {
                &["Resources", "Resources from air"]
            }
        }
        "biotic"
        | "biosphere"
        | "in biosphere"
        | "from biosphere"
        | "resource from biosphere"
        | "resources from biosphere"
        | "biomass" => &["Resources", "Resources from biosphere"],
        "ground"
        | "in ground"
        | "from ground"
        | "resource from ground"
        | "resources from ground"
        | "soil"
        | "in soil"
        | "subsoil"
        | "subterranean"
        | "terrestrial"
        | "human-dominated"
        | "abiotic"
        | "mineral"
        | "minerals"
        | "fossil"
        | "fossil fuel"
        | "fossil fuels" => &["Resources", "Resources from ground"],
        "renewable" | "non-renewable" | "non renewable" | "energy" | "material" | "element"
        | "other" => {
            let sub_text = sub.join(" ");
            let from_sub = resource_path_from_text(&sub_text);
            if from_sub.len() > 1 {
                from_sub
            } else {
                resource_path_from_text(head)
            }
        }
        _ => return None,
    };
    Some(categories(path))
}

fn resource_path_from_text(text: &str) -> &'static [&'static str] {
    if text.contains("water") || text.contains("ocean") || text.contains("sea") {
        &["Resources", "Resources from water"]
    } else if text.contains("air") || text.contains("atmosphere") || text.contains("troposphere") {
        if text.contains("subterranean") || text.contains("ground") {
            &["Resources", "Resources from ground"]
        } else {
            &["Resources", "Resources from air"]
        }
    } else if text.contains("biotic") || text.contains("biosphere") || text.contains("biomass") {
        &["Resources", "Resources from biosphere"]
    } else if text.contains("ground")
        || text.contains("soil")
        || text.contains("subterranean")
        || text.contains("mineral")
        || text.contains("fossil")
    {
        &["Resources", "Resources from ground"]
    } else {
        &["Resources"]
    }
}

fn classify_emission(head: &str, tail: &[String]) -> Option<Vec<CanonicalCategory>> {
    let (medium, sub) = if matches!(head, "emission" | "emissions") {
        let rest = strip_non_fedefl(tail);
        let Some(first) = rest.first().map(String::as_str) else {
            return Some(categories(&["Emissions"]));
        };
        if matches!(
            first,
            "economic" | "social" | "non-material" | "non material"
        ) {
            return Some(categories(&["Other elementary flows"]));
        }
        let medium = emission_medium_from_segment(first)?;
        (medium, &rest[1..])
    } else if let Some(rest_head) = head
        .strip_prefix("emissions to ")
        .or_else(|| head.strip_prefix("emission to "))
    {
        let medium = emission_medium_from_segment(rest_head)?;
        (medium, tail)
    } else {
        let medium = emission_medium_from_segment(head)?;
        (medium, tail)
    };
    match medium {
        EmissionMedium::Air => Some(classify_air_emission(sub)),
        EmissionMedium::Water => Some(classify_water_emission(sub)),
        EmissionMedium::Soil => Some(classify_soil_emission(sub)),
        EmissionMedium::IndustrialSoil => Some(categories(&[
            "Emissions",
            "Emissions to industrial soil",
            "Other emissions to industrial soil",
        ])),
    }
}

#[derive(Clone, Copy)]
enum EmissionMedium {
    Air,
    Water,
    Soil,
    IndustrialSoil,
}

fn emission_medium_from_segment(segment: &str) -> Option<EmissionMedium> {
    match segment {
        "air" | "emission to air" | "emissions to air" => Some(EmissionMedium::Air),
        "water" | "emission to water" | "emissions to water" => Some(EmissionMedium::Water),
        "soil"
        | "ground"
        | "emission to soil"
        | "emissions to soil"
        | "emission to ground"
        | "emissions to ground" => Some(EmissionMedium::Soil),
        "industrial soil" => Some(EmissionMedium::IndustrialSoil),
        _ => None,
    }
}

fn classify_air_emission(sub: &[String]) -> Vec<CanonicalCategory> {
    let text = sub.join(" ");
    let leaf = if text.contains("indoor") {
        "Emissions to air, indoor"
    } else if text.contains("stratosphere") || text.contains("upper troposphere") {
        "Emissions to lower stratosphere and upper troposphere"
    } else if text.contains("long-term") || text.contains("long term") {
        "Emissions to air, unspecified (long-term)"
    } else if text.contains("rural") || text.contains("non-urban") || text.contains("non urban") {
        if text.contains("or from high stacks") {
            "Emissions to non-urban air or from high stacks"
        } else if text.contains("very high") {
            "Emissions to non-urban air very high stack"
        } else if text.contains("high")
            && !text.contains("high. pop")
            && !text.contains("high population")
        {
            "Emissions to non-urban air high stack"
        } else if text.contains("low")
            && !text.contains("low. pop")
            && !text.contains("low population")
        {
            "Emissions to non-urban air low stack"
        } else if text.contains("ground-level") || text.contains("close to ground") {
            "Emissions to non-urban air close to ground"
        } else {
            "Emissions to non-urban air or from high stacks"
        }
    } else if text.contains("urban") {
        if text.contains("very high") {
            "Emissions to urban air very high stack"
        } else if text.contains("high")
            && !text.contains("high. pop")
            && !text.contains("high population")
        {
            "Emissions to urban air high stack"
        } else if text.contains("low")
            && !text.contains("low. pop")
            && !text.contains("low population")
        {
            "Emissions to urban air low stack"
        } else {
            "Emissions to urban air close to ground"
        }
    } else if text.contains("high. pop") || text.contains("high population") {
        "Emissions to urban air close to ground"
    } else if text.contains("low. pop")
        || text.contains("low population")
        || text.contains("very high")
        || text.contains("high")
    {
        "Emissions to non-urban air or from high stacks"
    } else {
        "Emissions to air, unspecified"
    };
    categories(&["Emissions", "Emissions to air", leaf])
}

fn classify_water_emission(sub: &[String]) -> Vec<CanonicalCategory> {
    let text = sub.join(" ");
    let leaf = if text.contains("long-term") || text.contains("long term") {
        "Emissions to water, unspecified (long-term)"
    } else if text.contains("ocean")
        || text.contains("sea")
        || text.contains("saline")
        || text.contains("salt")
        || text.contains("marine")
    {
        "Emissions to sea water"
    } else if text.contains("brackish") {
        "Emissions to water, unspecified"
    } else if text.contains("fresh")
        || text.contains("river")
        || text.contains("lake")
        || text.contains("surface")
        || text.contains("groundwater")
        || text.contains("ground water")
        || text.contains("aquifer")
        || text.contains("fossilwater")
        || text.contains("fossil water")
    {
        "Emissions to fresh water"
    } else {
        "Emissions to water, unspecified"
    };
    categories(&["Emissions", "Emissions to water", leaf])
}

fn classify_soil_emission(sub: &[String]) -> Vec<CanonicalCategory> {
    let text = sub.join(" ");
    if text.contains("industrial") {
        return categories(&[
            "Emissions",
            "Emissions to industrial soil",
            "Other emissions to industrial soil",
        ]);
    }
    let leaf = if text.contains("long-term") || text.contains("long term") {
        "Emissions to soil, unspecified (long-term)"
    } else if text.contains("non-agricultural")
        || text.contains("non agricultural")
        || text.contains("forestry")
        || text.contains("forest")
        || text.contains("terrestrial")
    {
        "Emissions to non-agricultural soil"
    } else if text.contains("agricultural") {
        "Emissions to agricultural soil"
    } else {
        "Emissions to soil, unspecified"
    };
    categories(&["Emissions", "Emissions to soil", leaf])
}

fn has_non_air_medium_indicator(source: &[String]) -> bool {
    const INDICATORS: &[&str] = &[
        "water",
        "ground",
        "soil",
        "resource",
        "land",
        "ocean",
        "sea",
        "river",
        "lake",
        "aquifer",
        "saline",
        "brackish",
        "freshwater",
        "fresh water",
        "fresh-water",
        "groundwater",
        "saltwater",
        "salt water",
        "salt-water",
        "seawater",
        "sea water",
        "marine",
        "coastal",
        "estuary",
        "aquatic",
        "biotic",
        "biosphere",
        "biomass",
        "abiotic",
        "forest",
        "agricult",
        "arable",
        "cropland",
        "terrestrial",
        "subterranean",
        "subsoil",
        "mineral",
        "fossil",
        "ecosystem",
        "sediment",
        "sewage",
        "leachate",
        "economic",
        "social",
    ];
    let text = source.join(" ").to_ascii_lowercase();
    INDICATORS.iter().any(|indicator| text.contains(indicator))
}

fn categories(labels: &[&str]) -> Vec<CanonicalCategory> {
    let index = category_index();
    labels
        .iter()
        .map(|label| {
            index
                .get(*label)
                .unwrap_or_else(|| panic!("locked taxonomy is missing {label}"))
                .clone()
        })
        .collect()
}

fn category_index() -> &'static BTreeMap<String, CanonicalCategory> {
    static INDEX: OnceLock<BTreeMap<String, CanonicalCategory>> = OnceLock::new();
    INDEX.get_or_init(|| {
        let asset = tidas_assets::bundled_asset(
            "assets/tidas/schemas/tidas_flows_elementary_category.json",
        )
        .expect("elementary category schema is a locked executable asset");
        let schema: Value =
            serde_json::from_slice(asset.bytes).expect("locked elementary schema is valid JSON");
        schema["oneOf"]
            .as_array()
            .expect("elementary schema declares oneOf")
            .iter()
            .filter_map(|entry| {
                let properties = entry.get("properties")?;
                let label = properties.get("#text")?.get("const")?.as_str()?;
                Some((
                    label.to_owned(),
                    CanonicalCategory {
                        level: properties.get("@level")?.get("const")?.as_str()?.to_owned(),
                        category_id: properties.get("@catId")?.get("const")?.as_str()?.to_owned(),
                        label: label.to_owned(),
                    },
                ))
            })
            .collect()
    })
}

fn category_lower_index() -> &'static BTreeMap<String, CanonicalCategory> {
    static INDEX: OnceLock<BTreeMap<String, CanonicalCategory>> = OnceLock::new();
    INDEX.get_or_init(|| {
        category_index()
            .iter()
            .map(|(label, category)| (label.to_ascii_lowercase(), category.clone()))
            .collect()
    })
}

fn category_id_index() -> &'static BTreeMap<String, CanonicalCategory> {
    static INDEX: OnceLock<BTreeMap<String, CanonicalCategory>> = OnceLock::new();
    INDEX.get_or_init(|| {
        category_index()
            .values()
            .map(|category| (category.category_id.clone(), category.clone()))
            .collect()
    })
}

fn extension_ids() -> &'static BTreeSet<String> {
    static IDS: OnceLock<BTreeSet<String>> = OnceLock::new();
    IDS.get_or_init(|| {
        extension_registry()
            .nodes
            .iter()
            .map(|node| node.cat_id.clone())
            .collect()
    })
}

fn extension_source_path_index() -> &'static BTreeMap<Vec<String>, String> {
    static INDEX: OnceLock<BTreeMap<Vec<String>, String>> = OnceLock::new();
    INDEX.get_or_init(|| {
        extension_registry()
            .nodes
            .iter()
            .flat_map(|node| {
                node.source_paths
                    .iter()
                    .map(move |path| (path.clone(), node.cat_id.clone()))
            })
            .collect()
    })
}

#[derive(Debug, Deserialize)]
struct ExtensionRegistry {
    taxonomy_id: String,
    taxonomy_version: u64,
    base_taxonomy: BaseTaxonomy,
    nodes: Vec<ExtensionNode>,
}

#[derive(Debug, Deserialize)]
struct ExtensionNode {
    cat_id: String,
    source_paths: Vec<Vec<String>>,
}

#[derive(Debug, Deserialize)]
struct BaseTaxonomy {
    node_count: usize,
    sha256: String,
}

fn extension_registry() -> &'static ExtensionRegistry {
    static REGISTRY: OnceLock<ExtensionRegistry> = OnceLock::new();
    REGISTRY.get_or_init(|| {
        let asset = tidas_assets::bundled_asset(
            "assets/tidas/methodologies/elementary_flow_taxonomy_extension.v1.json",
        )
        .expect("elementary taxonomy extension is a locked executable asset");
        let registry: ExtensionRegistry = serde_json::from_slice(asset.bytes)
            .expect("elementary taxonomy extension is valid JSON");
        let official = tidas_assets::bundled_asset(
            "assets/eilcd/stylesheets/ILCDFlowCategorization_Reference.xml",
        )
        .expect("official ILCD taxonomy is a locked executable asset");
        let official_sha256 = sha256_hex(official.bytes);
        assert_eq!(
            official_sha256, registry.base_taxonomy.sha256,
            "official ILCD taxonomy changed without an extension base-version decision"
        );
        assert_eq!(
            category_index().len(),
            registry.base_taxonomy.node_count + registry.nodes.len(),
            "effective taxonomy is not base plus the versioned extension"
        );
        registry
    })
}

pub(crate) fn trace(classification: &CanonicalClassification, source_type: &str) -> Value {
    json!({
        "sourceFlowType": source_type,
        "taxonomyId": classification.taxonomy_id,
        "taxonomyVersion": classification.taxonomy_version,
        "extensionNodeId": classification.extension_node_id,
        "sourcePath": classification.source_path,
        "sourceClassification": classification.source_evidence,
        "mappingKind": classification.match_kind,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn specific_compartment_matching_orders_non_urban_and_very_high_first() {
        let non_urban = deterministic_match(&["non-urban air high stack".to_owned()]).unwrap();
        assert_eq!(non_urban.last().unwrap().category_id, "1.3.12");
        let very_high = deterministic_match(&["urban air very high stack".to_owned()]).unwrap();
        assert_eq!(very_high.last().unwrap().category_id, "1.3.9");
        let indoor = deterministic_match(&["indoor air".to_owned()]).unwrap();
        assert_eq!(indoor.last().unwrap().category_id, "1.3.6");
        assert!(deterministic_match(&["agricultural soil".to_owned()]).is_none());
    }

    #[test]
    fn extension_registry_has_ten_unique_nodes() {
        assert_eq!(extension_registry().nodes.len(), 10);
        assert_eq!(extension_ids().len(), 10);
        assert_eq!(extension_registry().base_taxonomy.node_count, 55);
        assert_eq!(category_index().len(), 65);
    }

    #[test]
    fn nine_declared_source_paths_resolve_exactly_to_the_versioned_extension() {
        let registry = extension_registry();
        let source_paths = registry
            .nodes
            .iter()
            .flat_map(|node| {
                node.source_paths
                    .iter()
                    .map(move |path| (node.cat_id.as_str(), path))
            })
            .collect::<Vec<_>>();
        assert_eq!(source_paths.len(), 9);
        for (expected_id, path) in source_paths {
            let categories = exact_path(path).unwrap();
            assert_eq!(categories.first().unwrap().category_id, "1");
            assert_eq!(categories.last().unwrap().category_id, expected_id);
            assert!(extension_ids().contains(expected_id));
        }
    }

    #[test]
    fn official_ilcd_taxonomy_bytes_remain_immutable() {
        let asset = tidas_assets::bundled_asset(
            "assets/eilcd/stylesheets/ILCDFlowCategorization_Reference.xml",
        )
        .unwrap();
        let digest = sha256_hex(asset.bytes);
        assert_eq!(digest, extension_registry().base_taxonomy.sha256);
        let official = std::str::from_utf8(asset.bytes).unwrap();
        for extension_id in extension_ids() {
            assert!(
                !official.contains(&format!("id=\"{extension_id}\"")),
                "official-only taxonomy unexpectedly contains {extension_id}"
            );
        }
    }

    fn elem_entity(name: &str, category_path: &[&str]) -> CanonicalEntity {
        CanonicalEntity {
            entity_type: "flows".to_owned(),
            internal_id: "11111111-1111-4111-8111-111111111111".to_owned(),
            external_id: None,
            name: Some(name.to_owned()),
            category_path: category_path.iter().map(|s| (*s).to_owned()).collect(),
            raw: serde_json::Map::from_iter([(
                "flowType".to_owned(),
                Value::String("ELEMENTARY_FLOW".to_owned()),
            )]),
        }
    }

    struct CompartmentCase {
        flow_name: &'static str,
        path: &'static [&'static str],
        expected_cat: &'static str,
        expected_tax: &'static str,
        expected_ext: Option<&'static str>,
    }

    const FEDEFL_CASES: &[CompartmentCase] = &[
        CompartmentCase {
            flow_name: "Carbon dioxide",
            path: &["Elementary flows", "emission", "air"],
            expected_cat: "1.3.4",
            expected_tax: BASE_TAXONOMY_ID,
            expected_ext: None,
        },
        CompartmentCase {
            flow_name: "Radon",
            path: &["Elementary flows", "emission", "air", "indoor"],
            expected_cat: "1.3.6",
            expected_tax: "tidas-ef-extension",
            expected_ext: Some("1.3.6"),
        },
        CompartmentCase {
            flow_name: "NOx",
            path: &["Elementary flows", "emission", "air", "stratosphere"],
            expected_cat: "1.3.3",
            expected_tax: BASE_TAXONOMY_ID,
            expected_ext: None,
        },
        CompartmentCase {
            flow_name: "SO2",
            path: &["Elementary flows", "emission", "air", "troposphere", "high"],
            expected_cat: "1.3.2",
            expected_tax: BASE_TAXONOMY_ID,
            expected_ext: None,
        },
        CompartmentCase {
            flow_name: "SO2",
            path: &[
                "Elementary flows",
                "emission",
                "air",
                "troposphere",
                "very high",
            ],
            expected_cat: "1.3.2",
            expected_tax: BASE_TAXONOMY_ID,
            expected_ext: None,
        },
        CompartmentCase {
            flow_name: "PM2.5",
            path: &[
                "Elementary flows",
                "emission",
                "air",
                "troposphere",
                "rural",
            ],
            expected_cat: "1.3.2",
            expected_tax: BASE_TAXONOMY_ID,
            expected_ext: None,
        },
        CompartmentCase {
            flow_name: "Methyl bromide",
            path: &[
                "Elementary flows",
                "emission",
                "air",
                "troposphere",
                "rural",
                "ground-level",
            ],
            expected_cat: "1.3.10",
            expected_tax: "tidas-ef-extension",
            expected_ext: Some("1.3.10"),
        },
        CompartmentCase {
            flow_name: "Mercaptans",
            path: &[
                "Elementary flows",
                "emission",
                "air",
                "troposphere",
                "rural",
                "low",
            ],
            expected_cat: "1.3.11",
            expected_tax: "tidas-ef-extension",
            expected_ext: Some("1.3.11"),
        },
        CompartmentCase {
            flow_name: "PM2.5",
            path: &[
                "Elementary flows",
                "emission",
                "air",
                "troposphere",
                "urban",
            ],
            expected_cat: "1.3.1",
            expected_tax: BASE_TAXONOMY_ID,
            expected_ext: None,
        },
        CompartmentCase {
            flow_name: "Isobutene",
            path: &[
                "Elementary flows",
                "emission",
                "air",
                "troposphere",
                "urban",
                "low",
            ],
            expected_cat: "1.3.7",
            expected_tax: "tidas-ef-extension",
            expected_ext: Some("1.3.7"),
        },
        CompartmentCase {
            flow_name: "CO2",
            path: &[
                "Elementary flows",
                "Emission to air",
                "low population density, long-term",
            ],
            expected_cat: "1.3.5",
            expected_tax: BASE_TAXONOMY_ID,
            expected_ext: None,
        },
        CompartmentCase {
            flow_name: "Nitrate",
            path: &["Elementary flows", "emission", "water"],
            expected_cat: "1.1.3",
            expected_tax: BASE_TAXONOMY_ID,
            expected_ext: None,
        },
        CompartmentCase {
            flow_name: "Nitrate",
            path: &["Elementary flows", "emission", "water", "fresh water body"],
            expected_cat: "1.1.1",
            expected_tax: BASE_TAXONOMY_ID,
            expected_ext: None,
        },
        CompartmentCase {
            flow_name: "Nitrate",
            path: &[
                "Elementary flows",
                "emission",
                "water",
                "fresh water body",
                "lake",
                "urban",
            ],
            expected_cat: "1.1.1",
            expected_tax: BASE_TAXONOMY_ID,
            expected_ext: None,
        },
        CompartmentCase {
            flow_name: "Chloride",
            path: &[
                "Elementary flows",
                "emission",
                "water",
                "saline water body",
                "ocean",
            ],
            expected_cat: "1.1.2",
            expected_tax: BASE_TAXONOMY_ID,
            expected_ext: None,
        },
        CompartmentCase {
            flow_name: "Crude oil",
            path: &[
                "Elementary flows",
                "emission",
                "water",
                "brackish water body",
            ],
            expected_cat: "1.1.3",
            expected_tax: BASE_TAXONOMY_ID,
            expected_ext: None,
        },
        CompartmentCase {
            flow_name: "Arsenic",
            path: &["Elementary flows", "emission", "water", "subterranean"],
            expected_cat: "1.1.3",
            expected_tax: BASE_TAXONOMY_ID,
            expected_ext: None,
        },
        CompartmentCase {
            flow_name: "Arsenic",
            path: &[
                "Elementary flows",
                "emission",
                "water",
                "subterranean",
                "fresh water body",
                "unconfined aquifer",
            ],
            expected_cat: "1.1.1",
            expected_tax: BASE_TAXONOMY_ID,
            expected_ext: None,
        },
        CompartmentCase {
            flow_name: "Chromium",
            path: &[
                "Elementary flows",
                "Emission to water",
                "ground water, long-term",
            ],
            expected_cat: "1.1.4",
            expected_tax: BASE_TAXONOMY_ID,
            expected_ext: None,
        },
        CompartmentCase {
            flow_name: "Zinc",
            path: &["Elementary flows", "emission", "ground"],
            expected_cat: "1.2.3",
            expected_tax: BASE_TAXONOMY_ID,
            expected_ext: None,
        },
        CompartmentCase {
            flow_name: "Atrazine",
            path: &[
                "Elementary flows",
                "emission",
                "ground",
                "human-dominated",
                "agricultural",
            ],
            expected_cat: "1.2.1",
            expected_tax: BASE_TAXONOMY_ID,
            expected_ext: None,
        },
        CompartmentCase {
            flow_name: "Lead",
            path: &[
                "Elementary flows",
                "emission",
                "ground",
                "human-dominated",
                "industrial",
            ],
            expected_cat: "1.4.1",
            expected_tax: "tidas-ef-extension",
            expected_ext: Some("1.4.1"),
        },
        CompartmentCase {
            flow_name: "Glyphosate",
            path: &[
                "Elementary flows",
                "emission",
                "ground",
                "terrestrial",
                "forest",
            ],
            expected_cat: "1.2.2",
            expected_tax: BASE_TAXONOMY_ID,
            expected_ext: None,
        },
        CompartmentCase {
            flow_name: "Coal",
            path: &["Elementary flows", "resource", "ground", "subterranean"],
            expected_cat: "2.1",
            expected_tax: BASE_TAXONOMY_ID,
            expected_ext: None,
        },
        CompartmentCase {
            flow_name: "Natural gas",
            path: &["Elementary flows", "resource", "air", "subterranean"],
            expected_cat: "2.1",
            expected_tax: BASE_TAXONOMY_ID,
            expected_ext: None,
        },
        CompartmentCase {
            flow_name: "Carbon dioxide",
            path: &["Elementary flows", "resource", "air", "troposphere"],
            expected_cat: "2.3",
            expected_tax: BASE_TAXONOMY_ID,
            expected_ext: None,
        },
        CompartmentCase {
            flow_name: "Water",
            path: &[
                "Elementary flows",
                "resource",
                "water",
                "subterranean",
                "fresh water body",
            ],
            expected_cat: "2.2",
            expected_tax: BASE_TAXONOMY_ID,
            expected_ext: None,
        },
        CompartmentCase {
            flow_name: "Wood",
            path: &["Elementary flows", "resource", "biotic"],
            expected_cat: "2.4",
            expected_tax: BASE_TAXONOMY_ID,
            expected_ext: None,
        },
        CompartmentCase {
            flow_name: "Land use",
            path: &[
                "Elementary flows",
                "resource",
                "ground",
                "human-dominated",
                "industrial",
                "urban",
            ],
            expected_cat: "3",
            expected_tax: BASE_TAXONOMY_ID,
            expected_ext: None,
        },
        CompartmentCase {
            flow_name: "Land Transformation",
            path: &["Elementary flows", "resource", "non-FEDEFL"],
            expected_cat: "3.2",
            expected_tax: BASE_TAXONOMY_ID,
            expected_ext: None,
        },
        CompartmentCase {
            flow_name: "Transformation, from agriculture",
            path: &["Ecosystem Services"],
            expected_cat: "3.2",
            expected_tax: BASE_TAXONOMY_ID,
            expected_ext: None,
        },
        CompartmentCase {
            flow_name: "Occupation, forest",
            path: &["Elementary flows", "Resource", "land"],
            expected_cat: "3.1",
            expected_tax: BASE_TAXONOMY_ID,
            expected_ext: None,
        },
        CompartmentCase {
            flow_name: "Wages",
            path: &["Elementary flows", "emission", "non-FEDEFL", "economic"],
            expected_cat: "4",
            expected_tax: BASE_TAXONOMY_ID,
            expected_ext: None,
        },
        CompartmentCase {
            flow_name: "Steam",
            path: &["Elementary flows", "emission", "non-FEDEFL"],
            expected_cat: "1",
            expected_tax: BASE_TAXONOMY_ID,
            expected_ext: None,
        },
        CompartmentCase {
            flow_name: "Coal",
            path: &[
                "Elementary flows",
                "Resources",
                "Resources from ground",
                "Non-renewable energy resources from ground",
            ],
            expected_cat: "2.1.3",
            expected_tax: BASE_TAXONOMY_ID,
            expected_ext: None,
        },
        CompartmentCase {
            flow_name: "Water",
            path: &[
                "Elementary flows",
                "Resources",
                "Resources from water",
                "Renewable material resources from water",
            ],
            expected_cat: "2.2.6",
            expected_tax: BASE_TAXONOMY_ID,
            expected_ext: None,
        },
        CompartmentCase {
            flow_name: "CO2",
            path: &[
                "Elementary flows",
                "Resources",
                "Resources from air",
                "Renewable element resources from air",
            ],
            expected_cat: "2.3.4",
            expected_tax: BASE_TAXONOMY_ID,
            expected_ext: None,
        },
        CompartmentCase {
            flow_name: "Wood",
            path: &[
                "Elementary flows",
                "Resources",
                "Resources from biosphere",
                "Renewable material resources from biosphere",
            ],
            expected_cat: "2.4.3",
            expected_tax: BASE_TAXONOMY_ID,
            expected_ext: None,
        },
        CompartmentCase {
            flow_name: "SO2",
            path: &[
                "Elementary flows",
                "Emissions",
                "Emissions to air",
                "Emissions to non-urban air or from high stacks",
            ],
            expected_cat: "1.3.2",
            expected_tax: BASE_TAXONOMY_ID,
            expected_ext: None,
        },
        CompartmentCase {
            flow_name: "SO2",
            path: &[
                "Elementary flows",
                "Emission to air",
                "non-urban air or from high stacks",
            ],
            expected_cat: "1.3.2",
            expected_tax: BASE_TAXONOMY_ID,
            expected_ext: None,
        },
        CompartmentCase {
            flow_name: "PM10",
            path: &[
                "Elementary flows",
                "Emission to air",
                "urban air, low population density",
            ],
            expected_cat: "1.3.1",
            expected_tax: BASE_TAXONOMY_ID,
            expected_ext: None,
        },
        CompartmentCase {
            flow_name: "Water",
            path: &["Elementary flows", "Resource", "fresh water body"],
            expected_cat: "2.2",
            expected_tax: BASE_TAXONOMY_ID,
            expected_ext: None,
        },
        CompartmentCase {
            flow_name: "Seawater",
            path: &["Elementary flows", "Resource", "saline water body"],
            expected_cat: "2.2",
            expected_tax: BASE_TAXONOMY_ID,
            expected_ext: None,
        },
        CompartmentCase {
            flow_name: "Iron ore",
            path: &["Elementary flows", "Resource", "unspecified", "in ground"],
            expected_cat: "2.1",
            expected_tax: BASE_TAXONOMY_ID,
            expected_ext: None,
        },
        CompartmentCase {
            flow_name: "Solar energy",
            path: &["Elementary flows", "Resource", "renewable"],
            expected_cat: "2",
            expected_tax: BASE_TAXONOMY_ID,
            expected_ext: None,
        },
        CompartmentCase {
            flow_name: "Carbon dioxide",
            path: &["Emission to air", "high. pop."],
            expected_cat: "1.3.1",
            expected_tax: BASE_TAXONOMY_ID,
            expected_ext: None,
        },
        CompartmentCase {
            flow_name: "Nitrate",
            path: &["Emission to water", "river"],
            expected_cat: "1.1.1",
            expected_tax: BASE_TAXONOMY_ID,
            expected_ext: None,
        },
        CompartmentCase {
            flow_name: "Zinc",
            path: &["Emission to soil", "agricultural"],
            expected_cat: "1.2.1",
            expected_tax: BASE_TAXONOMY_ID,
            expected_ext: None,
        },
        CompartmentCase {
            flow_name: "Waste, radioactive",
            path: &["Waste / ecopoints 97", "unspecified"],
            expected_cat: "4",
            expected_tax: BASE_TAXONOMY_ID,
            expected_ext: None,
        },
        CompartmentCase {
            flow_name: "Waste, landfill",
            path: &["Waste to landfill", "ground"],
            expected_cat: "4",
            expected_tax: BASE_TAXONOMY_ID,
            expected_ext: None,
        },
        CompartmentCase {
            flow_name: "Noise",
            path: &["Immaterial emission", "unspecified"],
            expected_cat: "4",
            expected_tax: BASE_TAXONOMY_ID,
            expected_ext: None,
        },
    ];

    #[test]
    fn fedefl_and_openlca_compartments_map_deterministically_with_exact_taxonomy_attribution() {
        for case in FEDEFL_CASES {
            let entity = elem_entity(case.flow_name, case.path);
            let result = normalize(&entity, FlowDatasetType::Elementary, "test").unwrap();
            assert_eq!(
                result.categories.last().unwrap().category_id,
                case.expected_cat,
                "path={:?} flow={}",
                case.path,
                case.flow_name
            );
            assert_eq!(
                result.taxonomy_id, case.expected_tax,
                "path={:?} flow={}",
                case.path, case.flow_name
            );
            assert_eq!(
                result.extension_node_id.as_deref(),
                case.expected_ext,
                "path={:?} flow={}",
                case.path,
                case.flow_name
            );
            assert_ne!(
                result.match_kind, "fallback-air-unspecified",
                "path={:?} unexpectedly hit air fallback",
                case.path
            );
        }
    }

    #[test]
    fn unrecognized_non_air_paths_fail_closed_while_empty_paths_keep_air_fallback() {
        for bad_path in [
            &["Custom schema", "water-discharge"][..],
            &["Legacy", "soil-emissions"][..],
            &["Unknown", "ground-compartment"][..],
            &["Elementary flows", "resource", "extraterrestrial"][..],
            &["Custom", "land-cover"][..],
            &["Custom", "water", "indoor"][..],
            &["Custom", "ocean-outfall"][..],
            &["Custom", "marine-outfall"][..],
            &["Custom", "coastal-discharge"][..],
            &["Custom", "estuary-discharge"][..],
            &["Custom", "mineral-extraction"][..],
            &["Custom", "fossil-reserve"][..],
            &["Custom", "arable-zone"][..],
            &["Custom", "abiotic-depletion"][..],
            &["Custom", "aquatic-zone"][..],
            &["Custom", "sewage-sludge"][..],
        ] {
            let entity = elem_entity("Pollutant", bad_path);
            let err = normalize(&entity, FlowDatasetType::Elementary, "test").unwrap_err();
            assert!(
                matches!(
                    err,
                    FlowNormalizationError::UnmappedElementaryTaxonomy { .. }
                ),
                "expected fail-closed error for {bad_path:?}, got {err:?}"
            );
        }

        let empty = elem_entity("Carbon dioxide", &[]);
        let fallback = normalize(&empty, FlowDatasetType::Elementary, "test").unwrap();
        assert_eq!(fallback.match_kind, "fallback-air-unspecified");
        assert_eq!(fallback.categories.last().unwrap().category_id, "1.3.4");
    }
}

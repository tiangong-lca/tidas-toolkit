use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::io::Write as _;
use std::path::Path;
use std::str::FromStr as _;

use bigdecimal::BigDecimal;
use serde_json::{Value, json};
use tempfile::tempdir;
use tidas_import::{
    ImportExecutionReportV1, ImportRequest, ImportTarget, SourceFormat, run_import,
};
use tidas_runtime::{CancellationToken, MemoryBudget};
use tidas_validation::{ValidationRequest, validate_tidas_package};
use zip::write::SimpleFileOptions;

const UG_MASS_ID: &str = "10000000-0000-4000-8000-000000000001";
const UG_ENERGY_ID: &str = "10000000-0000-4000-8000-000000000002";
const UG_VOLUME_ID: &str = "10000000-0000-4000-8000-000000000003";
const FP_MASS_ID: &str = "20000000-0000-4000-8000-000000000001";
const FP_ENERGY_ID: &str = "20000000-0000-4000-8000-000000000002";
const FP_VOLUME_ID: &str = "20000000-0000-4000-8000-000000000003";

const LOC_US_ID: &str = "30000000-0000-4000-8000-000000000001";
const LOC_US_CA_ID: &str = "30000000-0000-4000-8000-000000000002";
const LOC_NERC_ID: &str = "30000000-0000-4000-8000-000000000003";

const ACTOR_DIRTY_ID: &str = "40000000-0000-4000-8000-000000000001";
const ACTOR_CLEAN_ID: &str = "40000000-0000-4000-8000-000000000002";
const SOURCE_DOI_ID: &str = "50000000-0000-4000-8000-000000000001";
const SOURCE_NAN_ID: &str = "50000000-0000-4000-8000-000000000002";
const SOURCE_VALID_ID: &str = "50000000-0000-4000-8000-000000000003";

const FLOW_ELEC_2SEG_ID: &str = "60000000-0000-4000-8000-000000000001";
const FLOW_STEEL_3SEG_ID: &str = "60000000-0000-4000-8000-000000000002";
const FLOW_WASTE_4SEG_ID: &str = "60000000-0000-4000-8000-000000000003";
const FLOW_LUMBER_5SEG_ID: &str = "60000000-0000-4000-8000-000000000004";
const FLOW_CHIPS_ID: &str = "60000000-0000-4000-8000-000000000005";
const FLOW_SAWDUST_ID: &str = "60000000-0000-4000-8000-000000000006";
const FLOW_SLAG_BARE_ID: &str = "60000000-0000-4000-8000-000000000007";
const FLOW_TIMBER_ID: &str = "60000000-0000-4000-8000-000000000008";
const FLOW_CO2_ELEM_ID: &str = "60000000-0000-4000-8000-000000000009";

const PROC_PHYSICAL_ID: &str = "70000000-0000-4000-8000-000000000001";
const PROC_ECONOMIC_ID: &str = "70000000-0000-4000-8000-000000000002";
const PROC_CAUSAL_ID: &str = "70000000-0000-4000-8000-000000000003";
const PROC_NO_ALLOC_ID: &str = "70000000-0000-4000-8000-000000000004";

fn write_zip(path: &Path, entries: &[(&str, String)]) {
    let mut archive = zip::ZipWriter::new(File::create(path).unwrap());
    let options = SimpleFileOptions::default();
    for (name, content) in entries {
        archive.start_file(*name, options).unwrap();
        archive.write_all(content.as_bytes()).unwrap();
    }
    archive.finish().unwrap();
}

fn import_both_with_artifacts(
    source: &Path,
    output: &Path,
    format: SourceFormat,
) -> ImportExecutionReportV1 {
    run_import(&ImportRequest {
        source: source.to_path_buf(),
        requested_format: Some(format),
        output_dir: output.to_path_buf(),
        target: ImportTarget::Both,
        write_mapping: true,
        write_process_bundles: true,
        cancellation: CancellationToken::default(),
        memory_budget: MemoryBudget::new(64 * 1024 * 1024),
        queue_capacity: 4,
        max_entry_bytes: 4 * 1024 * 1024,
        max_issue_bytes: 64 * 1024,
    })
    .unwrap()
}

fn read_json(path: &Path) -> Value {
    serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
}

fn load_category_json(tidas_dir: &Path, category: &str) -> BTreeMap<String, Value> {
    let mut docs = BTreeMap::new();
    let dir = tidas_dir.join(category);
    if !dir.is_dir() {
        return docs;
    }
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|ext| ext == "json") {
            let id = path.file_stem().unwrap().to_string_lossy().into_owned();
            docs.insert(id, read_json(&path));
        }
    }
    docs
}

fn assert_tidas_validation_clean(tidas_dir: &Path, expected_processes: u64) {
    let issue_dir = tempdir().unwrap();
    let issue_spool = issue_dir.path().join("validation-issues.jsonl");
    let validation = validate_tidas_package(&ValidationRequest {
        input_dir: tidas_dir.to_path_buf(),
        issue_spool: Some(issue_spool.clone()),
        cancellation: CancellationToken::default(),
        memory_budget: MemoryBudget::new(64 * 1024 * 1024),
        queue_capacity: 4,
        progress: None,
    })
    .unwrap();
    assert!(
        validation.summary.ok && validation.summary.issue_count == 0,
        "TIDAS validation failed: {:?}\n{}",
        validation.summary,
        fs::read_to_string(&issue_spool).unwrap_or_default()
    );
    let coverage = validation.summary.semantic_coverage.as_ref().unwrap();
    assert!(coverage.complete, "semantic coverage incomplete");
    assert_eq!(coverage.process_count, expected_processes);
    for (check_name, counts) in &coverage.checks {
        assert_eq!(counts.invalid, 0, "semantic check `{check_name}` invalid");
        assert_eq!(
            counts.unresolved, 0,
            "semantic check `{check_name}` unresolved"
        );
    }
}

fn assert_determinism(
    first_dir: &Path,
    second_dir: &Path,
    first_report: &ImportExecutionReportV1,
    second_report: &ImportExecutionReportV1,
) {
    assert_eq!(
        first_report.tidas_package.output_tree_sha256,
        second_report.tidas_package.output_tree_sha256
    );
    assert_eq!(
        first_report
            .ilcd_conversion
            .as_ref()
            .unwrap()
            .output_tree_sha256,
        second_report
            .ilcd_conversion
            .as_ref()
            .unwrap()
            .output_tree_sha256
    );
    assert_eq!(
        first_report.mapping.as_ref().unwrap().output_sha256,
        second_report.mapping.as_ref().unwrap().output_sha256
    );
    assert_eq!(
        fs::read(first_dir.join("process-bundles/index.json")).unwrap(),
        fs::read(second_dir.join("process-bundles/index.json")).unwrap()
    );
    assert_eq!(
        fs::read(first_dir.join("issues.jsonl")).unwrap(),
        fs::read(second_dir.join("issues.jsonl")).unwrap()
    );
}

fn ecospold1_dataset_ch() -> String {
    r#"<ecoSpold xmlns="http://www.EcoInvent.org/EcoSpold01">
  <dataset>
    <metaInformation>
      <processInformation>
        <referenceFunction name="steel component fabrication" category="metals" subCategory="steel" includedProcesses="machining and heat treatment"/>
        <geography location="CH" text="Swiss industrial production"/>
        <technology text="CNC machining line"/>
        <timePeriod startDate="2022-01-01" endDate="2025-12-31">2022-2025</timePeriod>
      </processInformation>
      <sources>
        <source sourceNumber="1" firstAuthor="Synthetic Author" year="2024" title="EcoSpold1 Multi-Dataset Regression"/>
      </sources>
    </metaInformation>
    <flowData>
      <exchange number="1" name="steel component fabrication" category="metals" subCategory="steel" location="CH" unit="kg" meanValue="1" outputGroup="0" treatmentStandardsRoutes="fabrication route"/>
      <exchange number="2" name="electricity, medium voltage" category="electricity" subCategory="production mix" location="CH" unit="kWh" meanValue="0.5" inputGroup="5" treatmentStandardsRoutes="grid supply"/>
      <exchange number="3" name="electricity, medium voltage" category="electricity" subCategory="production mix" location="DE" unit="kWh" meanValue="0.3" inputGroup="5" treatmentStandardsRoutes="grid supply"/>
      <exchange number="4" name="electricity, medium voltage" category="electricity" subCategory="production mix" location="RER" unit="kWh" meanValue="0.2" inputGroup="5" treatmentStandardsRoutes="grid supply"/>
      <exchange number="5" name="treatment, municipal wastewater" category="wastewater treatment" subCategory="unspecified" location="CH" unit="m3" meanValue="0.01" inputGroup="5" treatmentStandardsRoutes="wastewater treatment"/>
      <exchange number="6" name="secondary steel scrap" category="resource management" subCategory="recycling" location="CH" unit="kg" meanValue="0.08" outputGroup="2" treatmentStandardsRoutes="secondary recovery"/>
      <exchange number="7" name="Carbon dioxide" CASNumber="124-38-9" formula="CO2" category="air" subCategory="high. pop." unit="kg" meanValue="1.25" outputGroup="4"/>
      <exchange number="8" name="Carbon dioxide" CASNumber="124-38-9" formula="CO2" category="air" subCategory="low. pop." unit="kg" meanValue="0.75" outputGroup="4"/>
      <exchange number="9" name="Nitrate" category="water" subCategory="river" unit="kg" meanValue="0.004" outputGroup="4"/>
      <exchange number="10" name="Nitrate" category="water" subCategory="ground-" unit="kg" meanValue="0.002" outputGroup="4"/>
      <exchange number="11" name="Zinc" category="soil" subCategory="agricultural" unit="kg" meanValue="0.0005" outputGroup="4"/>
    </flowData>
  </dataset>
</ecoSpold>"#
        .to_owned()
}

fn ecospold1_dataset_de() -> String {
    r#"<ecoSpold xmlns="http://www.EcoInvent.org/EcoSpold01">
  <dataset>
    <metaInformation>
      <processInformation>
        <referenceFunction name="steel rolling" category="metals" subCategory="steel" includedProcesses="hot rolling"/>
        <geography location="DE" text="German rolling mill"/>
        <technology text="continuous hot strip mill"/>
        <timePeriod startDate="2022-01-01" endDate="2025-12-31">2022-2025</timePeriod>
      </processInformation>
    </metaInformation>
    <flowData>
      <exchange number="1" name="steel rolling" category="metals" subCategory="steel" location="DE" unit="kg" meanValue="1" outputGroup="0" treatmentStandardsRoutes="rolling route"/>
      <exchange number="2" name="electricity, medium voltage" category="electricity" subCategory="production mix" location="DE" unit="kWh" meanValue="0.9" inputGroup="5" treatmentStandardsRoutes="grid supply"/>
      <exchange number="3" name="treatment, municipal wastewater" category="wastewater treatment" subCategory="unspecified" location="DE" unit="m3" meanValue="0.02" inputGroup="5" treatmentStandardsRoutes="wastewater treatment"/>
      <exchange number="4" name="secondary steel scrap" category="resource management" subCategory="recycling" location="DE" unit="kg" meanValue="0.05" outputGroup="2" treatmentStandardsRoutes="secondary recovery"/>
      <exchange number="5" name="Iron" category="resources" subCategory="in ground" unit="kg" meanValue="1.1" inputGroup="4"/>
      <exchange number="6" name="Wood, soft, standing" category="resources" subCategory="biotic" unit="m3" meanValue="0.003" inputGroup="4"/>
      <exchange number="7" name="Occupation, industrial area" category="resources" subCategory="land" unit="m2a" meanValue="0.4" inputGroup="4"/>
      <exchange number="8" name="Transformation, from forest" category="resources" subCategory="land" unit="m2" meanValue="0.02" inputGroup="4"/>
      <exchange number="9" name="Heat, waste" category="non material emissions" subCategory="unspecified" unit="MJ" meanValue="0.35" outputGroup="4"/>
    </flowData>
  </dataset>
</ecoSpold>"#
        .to_owned()
}

fn ecospold1_dataset_rer() -> String {
    r#"<ecoSpold xmlns="http://www.EcoInvent.org/EcoSpold01">
  <dataset>
    <metaInformation>
      <processInformation>
        <referenceFunction name="steel coating" category="metals" subCategory="steel" includedProcesses="surface coating"/>
        <geography location="RER" text="European coating plant"/>
        <technology text="automated coating line"/>
        <timePeriod startDate="2022-01-01" endDate="2025-12-31">2022-2025</timePeriod>
      </processInformation>
    </metaInformation>
    <flowData>
      <exchange number="1" name="steel coating" category="metals" subCategory="steel" location="RER" unit="kg" meanValue="1" outputGroup="0" treatmentStandardsRoutes="coating route"/>
      <exchange number="2" name="electricity, medium voltage" category="electricity" subCategory="production mix" location="RER" unit="kWh" meanValue="0.6" inputGroup="5" treatmentStandardsRoutes="grid supply"/>
      <exchange number="3" name="electricity, medium voltage" category="electricity" subCategory="production mix" location="CH" unit="kWh" meanValue="0.4" inputGroup="5" treatmentStandardsRoutes="grid supply"/>
      <exchange number="4" name="treatment, municipal wastewater" category="wastewater treatment" subCategory="unspecified" location="RER" unit="m3" meanValue="0.015" inputGroup="5" treatmentStandardsRoutes="wastewater treatment"/>
      <exchange number="5" name="Carbon dioxide" CASNumber="124-38-9" formula="CO2" category="air" subCategory="high. pop." unit="kg" meanValue="0.8" outputGroup="4"/>
    </flowData>
  </dataset>
</ecoSpold>"#
        .to_owned()
}

fn elementary_leaf_category(flow_doc: &Value) -> String {
    flow_doc["flowDataSet"]["flowInformation"]["dataSetInformation"]["classificationInformation"]
        ["common:elementaryFlowCategorization"]["common:category"]
        .as_array()
        .unwrap()
        .last()
        .unwrap()["#text"]
        .as_str()
        .unwrap()
        .to_owned()
}

struct EcoSpold1Collected {
    elec_ids_by_geo: BTreeMap<String, BTreeSet<String>>,
    waste_ids_by_geo: BTreeMap<String, BTreeSet<String>>,
    scrap_ids_by_geo: BTreeMap<String, BTreeSet<String>>,
    elem_leaves_by_name: BTreeMap<String, BTreeMap<String, String>>,
}

fn collect_ecospold1_exchanges(tidas_dir: &Path) -> EcoSpold1Collected {
    let flows = load_category_json(tidas_dir, "flows");
    let processes = load_category_json(tidas_dir, "processes");
    assert_eq!(processes.len(), 3);

    let mut collected = EcoSpold1Collected {
        elec_ids_by_geo: BTreeMap::new(),
        waste_ids_by_geo: BTreeMap::new(),
        scrap_ids_by_geo: BTreeMap::new(),
        elem_leaves_by_name: BTreeMap::new(),
    };

    for process in processes.values() {
        let exchanges = process["processDataSet"]["exchanges"]["exchange"]
            .as_array()
            .unwrap();
        for exchange in exchanges {
            let flow_id = exchange["referenceToFlowDataSet"]["@refObjectId"]
                .as_str()
                .unwrap();
            let flow = &flows[flow_id];
            let base_name = flow["flowDataSet"]["flowInformation"]["dataSetInformation"]["name"]
                ["baseName"]["#text"]
                .as_str()
                .unwrap();
            let flow_type =
                flow["flowDataSet"]["modellingAndValidation"]["LCIMethod"]["typeOfDataSet"]
                    .as_str()
                    .unwrap();
            let direction = exchange["exchangeDirection"].as_str().unwrap();

            match base_name {
                "electricity, medium voltage" => {
                    assert_eq!(flow_type, "Product flow");
                    assert_eq!(direction, "Input");
                    let loc = exchange["location"].as_str().unwrap().to_owned();
                    let mix = flow["flowDataSet"]["flowInformation"]["dataSetInformation"]["name"]
                        ["mixAndLocationTypes"]["#text"]
                        .as_str()
                        .unwrap();
                    assert_eq!(mix, loc);
                    collected
                        .elec_ids_by_geo
                        .entry(loc)
                        .or_default()
                        .insert(flow_id.to_owned());
                }
                "treatment, municipal wastewater" => {
                    assert_eq!(flow_type, "Product flow");
                    assert_eq!(direction, "Input");
                    let loc = exchange["location"].as_str().unwrap().to_owned();
                    collected
                        .waste_ids_by_geo
                        .entry(loc)
                        .or_default()
                        .insert(flow_id.to_owned());
                }
                "secondary steel scrap" => {
                    assert_eq!(flow_type, "Product flow");
                    assert_eq!(direction, "Output");
                    let loc = exchange["location"].as_str().unwrap().to_owned();
                    collected
                        .scrap_ids_by_geo
                        .entry(loc)
                        .or_default()
                        .insert(flow_id.to_owned());
                }
                "Carbon dioxide"
                | "Nitrate"
                | "Zinc"
                | "Iron"
                | "Wood, soft, standing"
                | "Occupation, industrial area"
                | "Transformation, from forest"
                | "Heat, waste" => {
                    assert_eq!(flow_type, "Elementary flow");
                    let leaf = elementary_leaf_category(flow);
                    if matches!(
                        base_name,
                        "Iron"
                            | "Wood, soft, standing"
                            | "Occupation, industrial area"
                            | "Transformation, from forest"
                    ) {
                        assert_eq!(direction, "Input", "{base_name}");
                    } else {
                        assert_eq!(direction, "Output", "{base_name}");
                    }
                    collected
                        .elem_leaves_by_name
                        .entry(base_name.to_owned())
                        .or_default()
                        .insert(leaf, flow_id.to_owned());
                }
                _ => {}
            }
        }
    }
    collected
}

fn assert_ecospold1_flow_semantics(tidas_dir: &Path) {
    let collected = collect_ecospold1_exchanges(tidas_dir);

    // Identical names across CH / DE / RER map to one deterministic UUID per geo, distinct across geos.
    assert_eq!(
        collected
            .elec_ids_by_geo
            .keys()
            .cloned()
            .collect::<Vec<_>>(),
        vec!["CH", "DE", "RER"]
    );
    assert!(collected.elec_ids_by_geo.values().all(|ids| ids.len() == 1));
    let distinct_elec: BTreeSet<&String> = collected.elec_ids_by_geo.values().flatten().collect();
    assert_eq!(distinct_elec.len(), 3);

    assert_eq!(
        collected
            .waste_ids_by_geo
            .keys()
            .cloned()
            .collect::<Vec<_>>(),
        vec!["CH", "DE", "RER"]
    );
    let distinct_waste: BTreeSet<&String> = collected.waste_ids_by_geo.values().flatten().collect();
    assert_eq!(distinct_waste.len(), 3);

    assert_eq!(
        collected
            .scrap_ids_by_geo
            .keys()
            .cloned()
            .collect::<Vec<_>>(),
        vec!["CH", "DE"]
    );
    let distinct_scrap: BTreeSet<&String> = collected.scrap_ids_by_geo.values().flatten().collect();
    assert_eq!(distinct_scrap.len(), 2);

    // Distinct UUIDs across air high/low pop and water river/ground- subcompartments.
    let co2_leaves = &collected.elem_leaves_by_name["Carbon dioxide"];
    assert_eq!(co2_leaves.len(), 2);
    assert_ne!(
        co2_leaves["Emissions to urban air close to ground"],
        co2_leaves["Emissions to non-urban air or from high stacks"]
    );
    let nitrate_leaves = &collected.elem_leaves_by_name["Nitrate"];
    assert_eq!(nitrate_leaves.len(), 2);
    assert_ne!(
        nitrate_leaves["Emissions to fresh water"],
        nitrate_leaves["Emissions to water, unspecified"]
    );
    assert!(collected.elem_leaves_by_name["Zinc"].contains_key("Emissions to agricultural soil"));
    assert!(
        collected.elem_leaves_by_name["Iron"]
            .contains_key("Non-renewable element resources from ground")
    );
    assert!(
        collected.elem_leaves_by_name["Wood, soft, standing"]
            .contains_key("Resources from biosphere")
    );
    assert!(
        collected.elem_leaves_by_name["Occupation, industrial area"]
            .contains_key("Land occupation")
    );
    assert!(
        collected.elem_leaves_by_name["Transformation, from forest"]
            .contains_key("Land transformation")
    );
    assert!(collected.elem_leaves_by_name["Heat, waste"].contains_key("Other elementary flows"));
}

#[test]
fn ecospold1_multi_dataset_package_regression_307() {
    let dir = tempdir().unwrap();
    let zip_path = dir.path().join("ecospold1_multi_dataset.zip");
    write_zip(
        &zip_path,
        &[
            ("datasets/dataset_ch.xml", ecospold1_dataset_ch()),
            ("datasets/dataset_de.xml", ecospold1_dataset_de()),
            ("datasets/dataset_rer.xml", ecospold1_dataset_rer()),
        ],
    );

    let out_a = dir.path().join("out_a");
    let out_b = dir.path().join("out_b");
    let report_a = import_both_with_artifacts(&zip_path, &out_a, SourceFormat::Ecospold1);
    let report_b = import_both_with_artifacts(&zip_path, &out_b, SourceFormat::Ecospold1);

    assert_eq!(report_a.detected_format, SourceFormat::Ecospold1);
    assert_eq!(report_a.error_count, 0);
    assert_eq!(report_a.tidas_validation_issue_count, 0);
    assert_eq!(report_a.ilcd_validation_issue_count, Some(0));

    let bundles = report_a.process_bundles.as_ref().unwrap();
    assert_eq!(bundles.process_count, 3);
    assert_eq!(bundles.unresolved_reference_count, 0);
    assert!(report_a.mapping.as_ref().unwrap().row_count > 0);

    assert_tidas_validation_clean(&out_a.join("tidas"), 3);
    assert_ecospold1_flow_semantics(&out_a.join("tidas"));

    let index = read_json(&out_a.join("process-bundles/index.json"));
    assert_eq!(index["bundles"].as_array().unwrap().len(), 3);
    assert_eq!(index["unresolved_references"], json!([]));
    for bundle in index["bundles"].as_array().unwrap() {
        let bundle_tidas = out_a
            .join("process-bundles")
            .join(bundle["tidas_dir"].as_str().unwrap());
        assert_tidas_validation_clean(&bundle_tidas, 1);
    }

    assert_determinism(&out_a, &out_b, &report_a, &report_b);
}

fn openlca_unit_and_property_entries() -> Vec<(&'static str, String)> {
    vec![
        (
            "context.jsonld",
            json!({"@context": "https://greendelta.github.io/olca-schema/context.jsonld"})
                .to_string(),
        ),
        (
            "unit_groups/mass.json",
            json!({
                "@type": "UnitGroup",
                "@id": UG_MASS_ID,
                "name": "Units of mass",
                "units": [{"@id": "u-kg", "name": "kg", "conversionFactor": 1.0, "referenceUnit": true}]
            })
            .to_string(),
        ),
        (
            "unit_groups/energy.json",
            json!({
                "@type": "UnitGroup",
                "@id": UG_ENERGY_ID,
                "name": "Units of energy",
                "units": [{"@id": "u-mj", "name": "MJ", "conversionFactor": 1.0, "referenceUnit": true}]
            })
            .to_string(),
        ),
        (
            "unit_groups/volume.json",
            json!({
                "@type": "UnitGroup",
                "@id": UG_VOLUME_ID,
                "name": "Units of volume",
                "units": [{"@id": "u-m3", "name": "m3", "conversionFactor": 1.0, "referenceUnit": true}]
            })
            .to_string(),
        ),
        (
            "flow_properties/mass.json",
            json!({
                "@type": "FlowProperty",
                "@id": FP_MASS_ID,
                "name": "Mass",
                "unitGroup": {"@type": "UnitGroup", "@id": UG_MASS_ID, "name": "Units of mass"}
            })
            .to_string(),
        ),
        (
            "flow_properties/energy.json",
            json!({
                "@type": "FlowProperty",
                "@id": FP_ENERGY_ID,
                "name": "Energy",
                "unitGroup": {"@type": "UnitGroup", "@id": UG_ENERGY_ID, "name": "Units of energy"}
            })
            .to_string(),
        ),
        (
            "flow_properties/volume.json",
            json!({
                "@type": "FlowProperty",
                "@id": FP_VOLUME_ID,
                "name": "Volume",
                "unitGroup": {"@type": "UnitGroup", "@id": UG_VOLUME_ID, "name": "Units of volume"}
            })
            .to_string(),
        ),
    ]
}

fn openlca_location_actor_source_entries() -> Vec<(&'static str, String)> {
    vec![
        (
            "locations/us.json",
            json!({"@type": "Location", "@id": LOC_US_ID, "name": "United States", "code": "US"})
                .to_string(),
        ),
        (
            "locations/us_ca.json",
            json!({"@type": "Location", "@id": LOC_US_CA_ID, "name": "California", "code": "US-CA"})
                .to_string(),
        ),
        (
            "locations/nerc.json",
            json!({"@type": "Location", "@id": LOC_NERC_ID, "name": "NERC Grid", "code": "NERC"})
                .to_string(),
        ),
        (
            "actors/dirty.json",
            json!({"@type": "Actor", "@id": ACTOR_DIRTY_ID, "name": "Synthetic Lab", "email": "NULL"})
                .to_string(),
        ),
        (
            "actors/clean.json",
            json!({"@type": "Actor", "@id": ACTOR_CLEAN_ID, "name": "LCA Team", "email": "team@example.invalid"})
                .to_string(),
        ),
        (
            "sources/doi.json",
            json!({"@type": "Source", "@id": SOURCE_DOI_ID, "name": "DOI Only Study", "url": "10.2527/jas2013-6506"})
                .to_string(),
        ),
        (
            "sources/nan.json",
            json!({"@type": "Source", "@id": SOURCE_NAN_ID, "name": "Missing URL Study", "url": "NaN"})
                .to_string(),
        ),
        (
            "sources/valid.json",
            json!({"@type": "Source", "@id": SOURCE_VALID_ID, "name": "Published Study", "url": "https://example.invalid/study"})
                .to_string(),
        ),
    ]
}

fn openlca_metadata_entries() -> Vec<(&'static str, String)> {
    let mut entries = openlca_unit_and_property_entries();
    entries.extend(openlca_location_actor_source_entries());
    entries
}

fn flow_prop_ref(id: &str, name: &str) -> Value {
    json!([{
        "flowProperty": {"@type": "FlowProperty", "@id": id, "name": name},
        "conversionFactor": 1.0,
        "isRefFlowProperty": true
    }])
}

struct FlowSpec {
    path: &'static str,
    id: &'static str,
    name: &'static str,
    flow_type: &'static str,
    category: &'static str,
    ref_unit: &'static str,
    prop: (&'static str, &'static str),
    cas: Option<&'static str>,
    formula: Option<&'static str>,
}

fn build_flow_entry(spec: &FlowSpec) -> (&'static str, String) {
    let mut obj = json!({
        "@type": "Flow",
        "@id": spec.id,
        "name": spec.name,
        "flowType": spec.flow_type,
        "category": spec.category,
        "refUnit": spec.ref_unit,
        "flowProperties": flow_prop_ref(spec.prop.0, spec.prop.1)
    });
    if let Some(cas) = spec.cas {
        obj["cas"] = Value::String(cas.to_owned());
    }
    if let Some(formula) = spec.formula {
        obj["formula"] = Value::String(formula.to_owned());
    }
    (spec.path, obj.to_string())
}

const PROP_MASS: (&str, &str) = (FP_MASS_ID, "Mass");
const PROP_ENERGY: (&str, &str) = (FP_ENERGY_ID, "Energy");
const PROP_VOLUME: (&str, &str) = (FP_VOLUME_ID, "Volume");

const OPENLCA_FLOW_SPECS: &[FlowSpec] = &[
    FlowSpec {
        path: "flows/elec_2seg.json",
        id: FLOW_ELEC_2SEG_ID,
        name: "Electricity; at grid",
        flow_type: "PRODUCT_FLOW",
        category: "Technosphere flows/Utilities",
        ref_unit: "MJ",
        prop: PROP_ENERGY,
        cas: Some("NaN"),
        formula: None,
    },
    FlowSpec {
        path: "flows/steel_3seg.json",
        id: FLOW_STEEL_3SEG_ID,
        name: "Hot rolled steel; electric arc furnace; consumption mix",
        flow_type: "PRODUCT_FLOW",
        category: "Technosphere flows/Metals",
        ref_unit: "kg",
        prop: PROP_MASS,
        cas: Some("NULL"),
        formula: None,
    },
    FlowSpec {
        path: "flows/waste_4seg.json",
        id: FLOW_WASTE_4SEG_ID,
        name: "Scrap wood; shredded; untreated; at collection point",
        flow_type: "WASTE_FLOW",
        category: "Technosphere flows/Wood waste",
        ref_unit: "kg",
        prop: PROP_MASS,
        cas: None,
        formula: None,
    },
    FlowSpec {
        path: "flows/lumber_5seg.json",
        id: FLOW_LUMBER_5SEG_ID,
        name: "Sawn lumber; hardwood; rough; kiln dried; at kiln",
        flow_type: "PRODUCT_FLOW",
        category: "Technosphere flows/3211: Sawmills",
        ref_unit: "m3",
        prop: PROP_VOLUME,
        cas: None,
        formula: None,
    },
    FlowSpec {
        path: "flows/chips.json",
        id: FLOW_CHIPS_ID,
        name: "Wood chips; green; at sawmill",
        flow_type: "PRODUCT_FLOW",
        category: "Technosphere flows/3211: Sawmills",
        ref_unit: "kg",
        prop: PROP_MASS,
        cas: None,
        formula: None,
    },
    FlowSpec {
        path: "flows/sawdust.json",
        id: FLOW_SAWDUST_ID,
        name: "Sawdust; kiln dried; at sawmill",
        flow_type: "PRODUCT_FLOW",
        category: "Technosphere flows/3211: Sawmills",
        ref_unit: "kg",
        prop: PROP_MASS,
        cas: None,
        formula: None,
    },
    FlowSpec {
        path: "flows/slag_bare.json",
        id: FLOW_SLAG_BARE_ID,
        name: "Industrial slag",
        flow_type: "WASTE_FLOW",
        category: "Technosphere flows/Waste treatment",
        ref_unit: "kg",
        prop: PROP_MASS,
        cas: None,
        formula: None,
    },
    FlowSpec {
        path: "flows/timber.json",
        id: FLOW_TIMBER_ID,
        name: "Raw timber; debarked; at forest road",
        flow_type: "PRODUCT_FLOW",
        category: "Technosphere flows/Forestry",
        ref_unit: "kg",
        prop: PROP_MASS,
        cas: None,
        formula: None,
    },
    FlowSpec {
        path: "flows/co2.json",
        id: FLOW_CO2_ELEM_ID,
        name: "Carbon dioxide",
        flow_type: "ELEMENTARY_FLOW",
        category: "Elementary flows/Emission to air/unspecified",
        ref_unit: "kg",
        prop: PROP_MASS,
        cas: Some("124-38-9"),
        formula: Some("CO2"),
    },
];

fn openlca_flow_entries() -> Vec<(&'static str, String)> {
    OPENLCA_FLOW_SPECS.iter().map(build_flow_entry).collect()
}

fn openlca_physical_process_entry() -> (&'static str, String) {
    let long_collection = "Detailed multi-year facility inventory campaign. ".repeat(15);
    let long_exchange_comment = "Measured meter telemetry across seasonal shifts. ".repeat(15);
    assert!(long_collection.chars().count() > 500);
    assert!(long_exchange_comment.chars().count() > 500);

    (
        "processes/physical_sawmill.json",
        json!({
            "@type": "Process",
            "@id": PROC_PHYSICAL_ID,
            "name": "Hardwood sawmill, physical allocation",
            "processType": "UNIT_PROCESS",
            "defaultAllocationMethod": "PHYSICAL_ALLOCATION",
            "location": {"@type": "Location", "@id": LOC_US_CA_ID, "code": "US-CA"},
            "processDocumentation": {
                "validFrom": "2022-01-01",
                "validUntil": "2026-12-31",
                "dataCollectionDescription": long_collection
            },
            "exchanges": [
                {
                    "internalId": 1,
                    "isInput": false,
                    "isQuantitativeReference": true,
                    "flow": {"@id": FLOW_LUMBER_5SEG_ID, "name": "Sawn lumber; hardwood; rough; kiln dried; at kiln", "flowType": "PRODUCT_FLOW"},
                    "unit": {"@id": "u-m3", "name": "m3"},
                    "flowProperty": {"@id": FP_VOLUME_ID, "name": "Volume"},
                    "amount": 1.0
                },
                {
                    "internalId": 2,
                    "isInput": false,
                    "flow": {"@id": FLOW_CHIPS_ID, "name": "Wood chips; green; at sawmill", "flowType": "PRODUCT_FLOW"},
                    "unit": {"@id": "u-kg", "name": "kg"},
                    "flowProperty": {"@id": FP_MASS_ID, "name": "Mass"},
                    "amount": 120.0
                },
                {
                    "internalId": 3,
                    "isInput": false,
                    "flow": {"@id": FLOW_SAWDUST_ID, "name": "Sawdust; kiln dried; at sawmill", "flowType": "PRODUCT_FLOW"},
                    "unit": {"@id": "u-kg", "name": "kg"},
                    "flowProperty": {"@id": FP_MASS_ID, "name": "Mass"},
                    "amount": 80.0
                },
                {
                    "internalId": 4,
                    "isInput": true,
                    "flow": {"@id": FLOW_TIMBER_ID, "name": "Raw timber; debarked; at forest road", "flowType": "PRODUCT_FLOW"},
                    "unit": {"@id": "u-kg", "name": "kg"},
                    "flowProperty": {"@id": FP_MASS_ID, "name": "Mass"},
                    "defaultProvider": {"@type": "Process", "@id": PROC_NO_ALLOC_ID, "name": "Forestry harvest"},
                    "description": long_exchange_comment,
                    "amount": 500.0
                },
                {
                    "internalId": 5,
                    "isInput": false,
                    "flow": {"@id": FLOW_CO2_ELEM_ID, "name": "Carbon dioxide", "flowType": "ELEMENTARY_FLOW"},
                    "unit": {"@id": "u-kg", "name": "kg"},
                    "flowProperty": {"@id": FP_MASS_ID, "name": "Mass"},
                    "amount": 12.5
                }
            ],
            "allocationFactors": [
                {"allocationType": "PHYSICAL_ALLOCATION", "product": {"@id": FLOW_LUMBER_5SEG_ID}, "value": 0.333_333_333_3},
                {"allocationType": "PHYSICAL_ALLOCATION", "product": {"@id": FLOW_CHIPS_ID}, "value": 0.333_333_333_3},
                {"allocationType": "PHYSICAL_ALLOCATION", "product": {"@id": FLOW_SAWDUST_ID}, "value": 0.333_333_333_4},
                {"allocationType": "ECONOMIC_ALLOCATION", "product": {"@id": FLOW_LUMBER_5SEG_ID}, "value": 0.9},
                {"allocationType": "ECONOMIC_ALLOCATION", "product": {"@id": FLOW_CHIPS_ID}, "value": 0.1},
                {"allocationType": "CAUSAL_ALLOCATION", "exchange": {"internalId": 4}, "product": {"@id": FLOW_CHIPS_ID}, "value": 1.0}
            ]
        })
        .to_string(),
    )
}

fn openlca_economic_process_entry() -> (&'static str, String) {
    (
        "processes/economic_mill.json",
        json!({
            "@type": "Process",
            "@id": PROC_ECONOMIC_ID,
            "name": "Steel and power cogeneration, economic allocation",
            "processType": "UNIT_PROCESS",
            "defaultAllocationMethod": "ECONOMIC_ALLOCATION",
            "location": {"@type": "Location", "@id": LOC_NERC_ID, "code": "NERC"},
            "exchanges": [
                {
                    "internalId": 1,
                    "isInput": false,
                    "isQuantitativeReference": true,
                    "flow": {"@id": FLOW_STEEL_3SEG_ID, "name": "Hot rolled steel; electric arc furnace; consumption mix", "flowType": "PRODUCT_FLOW"},
                    "unit": {"@id": "u-kg", "name": "kg"},
                    "flowProperty": {"@id": FP_MASS_ID, "name": "Mass"},
                    "amount": 1.0
                },
                {
                    "internalId": 2,
                    "isInput": false,
                    "flow": {"@id": FLOW_ELEC_2SEG_ID, "name": "Electricity; at grid", "flowType": "PRODUCT_FLOW"},
                    "unit": {"@id": "u-mj", "name": "MJ"},
                    "flowProperty": {"@id": FP_ENERGY_ID, "name": "Energy"},
                    "amount": 4.0
                },
                {
                    "internalId": 3,
                    "isInput": true,
                    "flow": {"@id": FLOW_TIMBER_ID, "name": "Raw timber; debarked; at forest road", "flowType": "PRODUCT_FLOW"},
                    "unit": {"@id": "u-kg", "name": "kg"},
                    "flowProperty": {"@id": FP_MASS_ID, "name": "Mass"},
                    "amount": 2.5
                },
                {
                    "internalId": 4,
                    "isInput": false,
                    "flow": {"@id": FLOW_WASTE_4SEG_ID, "name": "Scrap wood; shredded; untreated; at collection point", "flowType": "WASTE_FLOW"},
                    "unit": {"@id": "u-kg", "name": "kg"},
                    "flowProperty": {"@id": FP_MASS_ID, "name": "Mass"},
                    "amount": 0.1
                }
            ],
            "allocationFactors": [
                {"allocationType": "PHYSICAL_ALLOCATION", "product": {"@id": FLOW_STEEL_3SEG_ID}, "value": 0.5},
                {"allocationType": "PHYSICAL_ALLOCATION", "product": {"@id": FLOW_ELEC_2SEG_ID}, "value": 0.5},
                {"allocationType": "ECONOMIC_ALLOCATION", "product": {"@id": FLOW_STEEL_3SEG_ID}, "value": 0.714_285_7},
                {"allocationType": "ECONOMIC_ALLOCATION", "product": {"@id": FLOW_ELEC_2SEG_ID}, "value": 0.285_714_3}
            ]
        })
        .to_string(),
    )
}

fn openlca_causal_process_entry() -> (&'static str, String) {
    (
        "processes/causal_plant.json",
        json!({
            "@type": "Process",
            "@id": PROC_CAUSAL_ID,
            "name": "Integrated finishing, causal allocation",
            "processType": "UNIT_PROCESS",
            "defaultAllocationMethod": "CAUSAL_ALLOCATION",
            "location": {"@type": "Location", "@id": LOC_US_ID, "code": "US"},
            "exchanges": [
                {
                    "internalId": 1,
                    "isInput": false,
                    "isQuantitativeReference": true,
                    "flow": {"@id": FLOW_STEEL_3SEG_ID, "name": "Hot rolled steel; electric arc furnace; consumption mix", "flowType": "PRODUCT_FLOW"},
                    "unit": {"@id": "u-kg", "name": "kg"},
                    "flowProperty": {"@id": FP_MASS_ID, "name": "Mass"},
                    "amount": 1.0
                },
                {
                    "internalId": 2,
                    "isInput": false,
                    "flow": {"@id": FLOW_SAWDUST_ID, "name": "Sawdust; kiln dried; at sawmill", "flowType": "PRODUCT_FLOW"},
                    "unit": {"@id": "u-kg", "name": "kg"},
                    "flowProperty": {"@id": FP_MASS_ID, "name": "Mass"},
                    "amount": 0.5
                },
                {
                    "internalId": 3,
                    "isInput": true,
                    "flow": {"@id": FLOW_ELEC_2SEG_ID, "name": "Electricity; at grid", "flowType": "PRODUCT_FLOW"},
                    "unit": {"@id": "u-mj", "name": "MJ"},
                    "flowProperty": {"@id": FP_ENERGY_ID, "name": "Energy"},
                    "defaultProvider": {"@type": "Process", "@id": PROC_ECONOMIC_ID, "name": "Steel and power cogeneration, economic allocation"},
                    "amount": 3.0
                },
                {
                    "internalId": 4,
                    "isInput": false,
                    "flow": {"@id": FLOW_CO2_ELEM_ID, "name": "Carbon dioxide", "flowType": "ELEMENTARY_FLOW"},
                    "unit": {"@id": "u-kg", "name": "kg"},
                    "flowProperty": {"@id": FP_MASS_ID, "name": "Mass"},
                    "amount": 0.8
                }
            ],
            "allocationFactors": [
                {"allocationType": "CAUSAL_ALLOCATION", "exchange": {"internalId": 3}, "product": {"@id": FLOW_STEEL_3SEG_ID}, "value": 0.6},
                {"allocationType": "CAUSAL_ALLOCATION", "exchange": {"internalId": 3}, "product": {"@id": FLOW_SAWDUST_ID}, "value": 0.4},
                {"allocationType": "PHYSICAL_ALLOCATION", "product": {"@id": FLOW_STEEL_3SEG_ID}, "value": 0.25},
                {"allocationType": "PHYSICAL_ALLOCATION", "product": {"@id": FLOW_SAWDUST_ID}, "value": 0.75}
            ]
        })
        .to_string(),
    )
}

fn openlca_no_alloc_process_entry() -> (&'static str, String) {
    (
        "processes/no_alloc_forestry.json",
        json!({
            "@type": "Process",
            "@id": PROC_NO_ALLOC_ID,
            "name": "Forestry harvest, no allocation",
            "processType": "UNIT_PROCESS",
            "defaultAllocationMethod": "NO_ALLOCATION",
            "location": {"@type": "Location", "@id": LOC_US_ID, "code": "US"},
            "exchanges": [
                {
                    "internalId": 1,
                    "isInput": false,
                    "isQuantitativeReference": true,
                    "flow": {"@id": FLOW_TIMBER_ID, "name": "Raw timber; debarked; at forest road", "flowType": "PRODUCT_FLOW"},
                    "unit": {"@id": "u-kg", "name": "kg"},
                    "flowProperty": {"@id": FP_MASS_ID, "name": "Mass"},
                    "amount": 1.0
                },
                {
                    "internalId": 2,
                    "isInput": true,
                    "flow": {"@id": FLOW_ELEC_2SEG_ID, "name": "Electricity; at grid", "flowType": "PRODUCT_FLOW"},
                    "unit": {"@id": "u-mj", "name": "MJ"},
                    "flowProperty": {"@id": FP_ENERGY_ID, "name": "Energy"},
                    "amount": 0.5
                },
                {
                    "internalId": 3,
                    "isInput": false,
                    "flow": {"@id": FLOW_SLAG_BARE_ID, "name": "Industrial slag", "flowType": "WASTE_FLOW"},
                    "unit": {"@id": "u-kg", "name": "kg"},
                    "flowProperty": {"@id": FP_MASS_ID, "name": "Mass"},
                    "amount": 0.05
                }
            ],
            "allocationFactors": [
                {"allocationType": "CAUSAL_ALLOCATION", "exchange": {"internalId": 2}, "product": {"@id": FLOW_TIMBER_ID}, "value": 1.0}
            ]
        })
        .to_string(),
    )
}

fn openlca_process_entries() -> Vec<(&'static str, String)> {
    vec![
        openlca_physical_process_entry(),
        openlca_economic_process_entry(),
        openlca_causal_process_entry(),
        openlca_no_alloc_process_entry(),
    ]
}

fn allocation_sum(exchange: &Value) -> BigDecimal {
    exchange["allocations"]["allocation"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| BigDecimal::from_str(entry["@allocatedFraction"].as_str().unwrap()).unwrap())
        .sum()
}

fn assert_openlca_flows_and_sanitization(tidas_dir: &Path) {
    let assert_flow_name = |id: &str, expected_type: &str, base: &str, tsr: &str, mlt: &str| {
        let doc = read_json(&tidas_dir.join(format!("flows/{id}.json")));
        let info = &doc["flowDataSet"]["flowInformation"]["dataSetInformation"];
        assert_eq!(
            doc["flowDataSet"]["modellingAndValidation"]["LCIMethod"]["typeOfDataSet"],
            expected_type
        );
        assert_eq!(info["name"]["baseName"]["#text"], base);
        assert_eq!(info["name"]["treatmentStandardsRoutes"]["#text"], tsr);
        assert_eq!(info["name"]["mixAndLocationTypes"]["#text"], mlt);
        doc
    };

    let elec = assert_flow_name(
        FLOW_ELEC_2SEG_ID,
        "Product flow",
        "Electricity",
        "Utilities",
        "at grid",
    );
    assert!(
        elec["flowDataSet"]["flowInformation"]["dataSetInformation"]
            .get("CASNumber")
            .is_none()
    );
    let steel = assert_flow_name(
        FLOW_STEEL_3SEG_ID,
        "Product flow",
        "Hot rolled steel",
        "electric arc furnace",
        "consumption mix",
    );
    assert!(
        steel["flowDataSet"]["flowInformation"]["dataSetInformation"]
            .get("CASNumber")
            .is_none()
    );
    assert_flow_name(
        FLOW_WASTE_4SEG_ID,
        "Waste flow",
        "Scrap wood",
        "shredded; untreated",
        "at collection point",
    );
    assert_flow_name(
        FLOW_LUMBER_5SEG_ID,
        "Product flow",
        "Sawn lumber",
        "hardwood; rough; kiln dried",
        "at kiln",
    );
    assert_flow_name(
        FLOW_SLAG_BARE_ID,
        "Waste flow",
        "Industrial slag",
        "Waste treatment",
        "US",
    );

    let co2 = read_json(&tidas_dir.join(format!("flows/{FLOW_CO2_ELEM_ID}.json")));
    assert_eq!(
        co2["flowDataSet"]["flowInformation"]["dataSetInformation"]["CASNumber"],
        "124-38-9"
    );

    let dirty_actor = read_json(&tidas_dir.join(format!("contacts/{ACTOR_DIRTY_ID}.json")));
    assert!(
        dirty_actor["contactDataSet"]["contactInformation"]["dataSetInformation"]
            .get("email")
            .is_none()
    );
    let clean_actor = read_json(&tidas_dir.join(format!("contacts/{ACTOR_CLEAN_ID}.json")));
    assert_eq!(
        clean_actor["contactDataSet"]["contactInformation"]["dataSetInformation"]["email"],
        "team@example.invalid"
    );

    for dirty_source_id in [SOURCE_DOI_ID, SOURCE_NAN_ID] {
        let src = read_json(&tidas_dir.join(format!("sources/{dirty_source_id}.json")));
        assert!(
            src["sourceDataSet"]["sourceInformation"]["dataSetInformation"]
                .get("referenceToDigitalFile")
                .is_none()
        );
    }
    let valid_source = read_json(&tidas_dir.join(format!("sources/{SOURCE_VALID_ID}.json")));
    assert!(
        valid_source["sourceDataSet"]["sourceInformation"]["dataSetInformation"]
            ["sourceDescriptionOrComment"]["#text"]
            .as_str()
            .unwrap()
            .contains("https://example.invalid/study")
    );
}

fn assert_openlca_processes_and_allocations(tidas_dir: &Path) {
    let hundred = BigDecimal::from(100);

    // Process 1: PHYSICAL_ALLOCATION (3 co-products conserving 100.000%), US-CA -> US, bounded strings.
    let physical = read_json(&tidas_dir.join(format!("processes/{PROC_PHYSICAL_ID}.json")));
    let phys_geo = &physical["processDataSet"]["processInformation"]["geography"]["locationOfOperationSupplyOrProduction"];
    assert_eq!(phys_geo["@location"], "US");
    assert!(
        phys_geo["descriptionOfRestrictions"]["#text"]
            .as_str()
            .unwrap()
            .contains("US-CA")
    );
    let data_period = physical["processDataSet"]["modellingAndValidation"]
        ["dataSourcesTreatmentAndRepresentativeness"]["dataCollectionPeriod"]["#text"]
        .as_str()
        .unwrap();
    assert!(data_period.chars().count() <= 500);
    let phys_exchanges = physical["processDataSet"]["exchanges"]["exchange"]
        .as_array()
        .unwrap();
    for exchange in phys_exchanges.iter().take(3) {
        assert!(exchange.get("allocations").is_none());
    }
    assert_eq!(allocation_sum(&phys_exchanges[3]), hundred);
    assert_eq!(allocation_sum(&phys_exchanges[4]), hundred);
    assert!(
        phys_exchanges[3]["generalComment"]["#text"]
            .as_str()
            .unwrap()
            .chars()
            .count()
            <= 500
    );

    // Process 2: ECONOMIC_ALLOCATION (2 co-products conserving 100.000%), NERC -> GLO.
    let economic = read_json(&tidas_dir.join(format!("processes/{PROC_ECONOMIC_ID}.json")));
    let econ_geo = &economic["processDataSet"]["processInformation"]["geography"]["locationOfOperationSupplyOrProduction"];
    assert_eq!(econ_geo["@location"], "GLO");
    assert!(
        econ_geo["descriptionOfRestrictions"]["#text"]
            .as_str()
            .unwrap()
            .contains("NERC")
    );
    let econ_exchanges = economic["processDataSet"]["exchanges"]["exchange"]
        .as_array()
        .unwrap();
    assert_eq!(allocation_sum(&econ_exchanges[2]), hundred);
    assert_eq!(allocation_sum(&econ_exchanges[3]), hundred);
    assert_eq!(
        econ_exchanges[2]["allocations"]["allocation"][0]["@allocatedFraction"],
        "71.429"
    );
    assert_eq!(
        econ_exchanges[2]["allocations"]["allocation"][1]["@allocatedFraction"],
        "28.571"
    );

    // Process 3: CAUSAL_ALLOCATION (causal on input + physical fallback on CO2, both 100.000%).
    let causal = read_json(&tidas_dir.join(format!("processes/{PROC_CAUSAL_ID}.json")));
    let causal_exchanges = causal["processDataSet"]["exchanges"]["exchange"]
        .as_array()
        .unwrap();
    assert_eq!(allocation_sum(&causal_exchanges[2]), hundred);
    assert_eq!(
        causal_exchanges[2]["allocations"]["allocation"][0]["@allocatedFraction"],
        "60"
    );
    assert_eq!(allocation_sum(&causal_exchanges[3]), hundred);
    assert_eq!(
        causal_exchanges[3]["allocations"]["allocation"][0]["@allocatedFraction"],
        "25"
    );

    // Process 4: NO_ALLOCATION suppresses stale allocationFactors.
    let no_alloc = read_json(&tidas_dir.join(format!("processes/{PROC_NO_ALLOC_ID}.json")));
    for exchange in no_alloc["processDataSet"]["exchanges"]["exchange"]
        .as_array()
        .unwrap()
    {
        assert!(exchange.get("allocations").is_none());
    }

    // defaultProvider links emit a valid candidate lifecycle model with both edges.
    let models = load_category_json(tidas_dir, "lifecyclemodels");
    assert_eq!(models.len(), 1);
    let model = models.values().next().unwrap();
    let instances = model["lifeCycleModelDataSet"]["lifeCycleModelInformation"]["technology"]
        ["processes"]["processInstance"]
        .as_array()
        .unwrap();
    let connected_providers: BTreeSet<&str> = instances
        .iter()
        .filter(|inst| inst.get("connections").is_some())
        .map(|inst| inst["referenceToProcess"]["@refObjectId"].as_str().unwrap())
        .collect();
    assert!(connected_providers.contains(PROC_NO_ALLOC_ID));
    assert!(connected_providers.contains(PROC_ECONOMIC_ID));
}

#[test]
fn openlca_jsonld_multi_entity_package_regression_309() {
    let dir = tempdir().unwrap();
    let zip_path = dir.path().join("openlca_jsonld_multi_entity.zip");
    let mut entries = openlca_metadata_entries();
    entries.extend(openlca_flow_entries());
    entries.extend(openlca_process_entries());
    write_zip(&zip_path, &entries);

    let out_a = dir.path().join("out_a");
    let out_b = dir.path().join("out_b");
    let report_a = import_both_with_artifacts(&zip_path, &out_a, SourceFormat::OpenlcaJsonld);
    let report_b = import_both_with_artifacts(&zip_path, &out_b, SourceFormat::OpenlcaJsonld);

    assert_eq!(report_a.detected_format, SourceFormat::OpenlcaJsonld);
    assert_eq!(report_a.error_count, 0);
    assert_eq!(report_a.tidas_validation_issue_count, 0);
    assert_eq!(report_a.ilcd_validation_issue_count, Some(0));

    let bundles = report_a.process_bundles.as_ref().unwrap();
    assert_eq!(bundles.process_count, 4);
    assert_eq!(bundles.unresolved_reference_count, 0);
    assert!(report_a.mapping.as_ref().unwrap().row_count > 0);

    assert_tidas_validation_clean(&out_a.join("tidas"), 4);
    assert_openlca_flows_and_sanitization(&out_a.join("tidas"));
    assert_openlca_processes_and_allocations(&out_a.join("tidas"));

    assert_determinism(&out_a, &out_b, &report_a, &report_b);
}

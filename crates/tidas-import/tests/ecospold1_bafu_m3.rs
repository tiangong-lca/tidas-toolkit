use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{Read as _, Write as _};
use std::path::Path;

use flate2::read::GzDecoder;
use serde_json::Value;
use tempfile::tempdir;
use tidas_import::{
    ImportExecutionReportV1, ImportRequest, ImportTarget, SourceFormat, run_import,
};
use tidas_runtime::{CancellationToken, MemoryBudget};
use tidas_validation::{ValidationRequest, validate_ilcd_package, validate_tidas_package};
use zip::write::SimpleFileOptions;

fn write_zip(path: &Path, entries: &[(&str, &str)]) {
    let mut archive = zip::ZipWriter::new(File::create(path).unwrap());
    let options = SimpleFileOptions::default();
    for (name, content) in entries {
        archive.start_file(*name, options).unwrap();
        archive.write_all(content.as_bytes()).unwrap();
    }
    archive.finish().unwrap();
}

fn read_json(path: &Path) -> Value {
    serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
}

fn load_category_json(tidas_dir: &Path, category: &str) -> BTreeMap<String, Value> {
    let mut docs = BTreeMap::new();
    for entry in fs::read_dir(tidas_dir.join(category)).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|ext| ext == "json") {
            let id = path.file_stem().unwrap().to_string_lossy().into_owned();
            docs.insert(id, read_json(&path));
        }
    }
    docs
}

fn run_both(source: &Path, output: &Path) -> ImportExecutionReportV1 {
    run_import(&ImportRequest {
        source: source.to_path_buf(),
        requested_format: Some(SourceFormat::Ecospold1),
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

fn read_issues(path: &Path) -> Vec<Value> {
    fs::read_to_string(path)
        .unwrap()
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

// Multi-output BAFU-shaped EcoSpold v1 UPR exercising:
// 1. Out-of-order outputGroup="0" reference flow & referenceFunction consistency
// 2. Missing & invalid exchange amounts (never silently zeroed)
// 3. dataset/@number, dataSetInformation/@type="1", cross-dataset provider linking (2020)
//    without fabricating bogus providers on unrelated collision (3030) or duplicates (4040)
// 4. <allocation> (both attribute and child-element forms + Hamilton 100% rounding + invalid warnings)
// 5. BAFU singular compartments, Waste / ecopoints 97, Immaterial emission, long locations, SI units
// 6. Versioned EF 3.1 crosswalk matches + unmapped_elementary_flow diagnostics
const BAFU_MULTI_OUTPUT_UPR: &str = r#"<ecoSpold xmlns="http://www.EcoInvent.org/EcoSpold01">
  <dataset number="1010">
    <metaInformation>
      <processInformation>
        <dataSetInformation number="1010" type="1"/>
        <referenceFunction name="Combined heat and power, natural gas" amount="1" unit="t" category="energy" subCategory="cogeneration"/>
        <geography location="Europe without Switzerland" text="European CHP fleet excluding CH"/>
        <technology text="Gas turbine cogeneration"/>
        <timePeriod startDate="2024-01-01" endDate="2026-12-31">2024-2026</timePeriod>
      </processInformation>
    </metaInformation>
    <flowData>
      <!-- Deliberately placed BEFORE outputGroup="0" to prove explicit qref binding -->
      <exchange number="40" name="Carbon dioxide, fossil" CASNumber="124-38-9" formula="CO2" category="Emission to air" subCategory="high. pop." unit="t" meanValue="0.002" outputGroup="4"/>
      <exchange number="20" name="Heat, cogeneration" category="energy" subCategory="heat" unit="kWh" meanValue="100" outputGroup="2"/>
      <exchange number="10" name="Electricity, cogeneration" category="energy" subCategory="electricity" location="Europe without Switzerland" unit="kg" meanValue="1000" outputGroup="0"/>
      <!-- Cross-dataset provider match (dataset 2020 produces Natural gas, at grid) -->
      <exchange number="2020" name="Natural gas, at grid" category="natural gas" subCategory="supply" location="CH" unit="dm3" meanValue="500" inputGroup="5"/>
      <!-- Sequential number collision with dataset 3030 (Concrete): must NOT fabricate provider -->
      <exchange number="3030" name="Steel pipe" category="metals" subCategory="steel" location="RoW" unit="km" meanValue="0.002" inputGroup="5"/>
      <!-- Duplicate dataset number 4040: ambiguous, must NOT fabricate provider -->
      <exchange number="4040" name="Duplicate service" category="services" subCategory="misc" location="RER" unit="tkm" meanValue="1.5" inputGroup="5"/>
      <!-- Unit conversions & preserved composite units -->
      <exchange number="51" name="Lubricant oil" category="chemicals" subCategory="oils" location="RER" unit="L" meanValue="2.5" inputGroup="5"/>
      <exchange number="52" name="Copper wire" category="metals" subCategory="copper" location="GLO" unit="cm" meanValue="50" inputGroup="5"/>
      <exchange number="53" name="Seal ring" category="plastics" subCategory="elastomers" location="CH" unit="mm" meanValue="25" inputGroup="5"/>
      <exchange number="54" name="Additive powder" category="chemicals" subCategory="additives" location="CH" unit="mg" meanValue="500000" inputGroup="5"/>
      <exchange number="55" name="Passenger travel" category="transport" subCategory="rail" location="CH" unit="pkm" meanValue="12" inputGroup="5"/>
      <!-- Missing & invalid amounts -->
      <exchange number="60" name="Auxiliary catalyst" category="chemicals" subCategory="catalysts" location="CH" unit="g" inputGroup="5"/>
      <exchange number="61" name="Trace solvent" category="chemicals" subCategory="solvents" location="CH" unit="kg" meanValue="NaN" isCalculatedAmount="true" inputGroup="5"/>
      <!-- EF 3.1 crosswalk matches across origins, compartments, and units -->
      <exchange number="70" name="Carbon dioxide, biogenic" CASNumber="124-38-9" category="Emission to air" subCategory="unspecified" unit="kg" meanValue="1.5" outputGroup="4"/>
      <exchange number="71" name="Methane, fossil" CASNumber="74-82-8" category="Emission to air" subCategory="low. pop." unit="g" meanValue="500" outputGroup="4"/>
      <exchange number="72" name="Dinitrogen monoxide" CASNumber="10024-97-2" category="Emission to air" subCategory="unspecified" unit="mg" meanValue="1000" outputGroup="4"/>
      <exchange number="73" name="Radon-222" CASNumber="14859-67-7" category="Emission to air" subCategory="unspecified" unit="Bq" meanValue="2500" outputGroup="4"/>
      <exchange number="74" name="Carbon-14" CASNumber="14762-75-5" category="Emission to air" subCategory="unspecified" unit="MBq" meanValue="0.003" outputGroup="4"/>
      <exchange number="75" name="Water, river" CASNumber="7732-18-5" category="resource" subCategory="in water" unit="kg" meanValue="500" inputGroup="4"/>
      <exchange number="76" name="Hard coal" category="resource" subCategory="in ground" unit="kWh" meanValue="2" inputGroup="4"/>
      <exchange number="77" name="Nitrate" CASNumber="14797-55-8" category="Emission to water" subCategory="river" unit="g" meanValue="40" outputGroup="4"/>
      <exchange number="78" name="Zinc" CASNumber="7440-66-6" category="Emission to soil" subCategory="agricultural" unit="kg" meanValue="0.001" outputGroup="4"/>
      <!-- EF 3.1 v2 extended crosswalk: halogenated GHG, biosphere CO2 uptake, industrial soil -->
      <exchange number="79" name="Ethane, 1,1,1,2-tetrafluoro-, HFC-134a" CASNumber="000811-97-2" category="Emission to air" subCategory="unspecified" unit="g" meanValue="10" outputGroup="4"/>
      <exchange number="85" name="Carbon dioxide, in air" category="resource" subCategory="biotic" unit="kg" meanValue="0.5" inputGroup="4"/>
      <exchange number="86" name="Cadmium" CASNumber="007440-43-9" category="Emission to soil" subCategory="industrial" unit="mg" meanValue="1000" outputGroup="4"/>
      <!-- BAFU special categories & unmapped elementary flows -->
      <exchange number="80" name="Occupation, industrial area" category="resource" subCategory="land" unit="m2*a" meanValue="0.25" inputGroup="4"/>
      <exchange number="81" name="Waste, radioactive" category="Waste / ecopoints 97" subCategory="unspecified" unit="m3" meanValue="0.0001" outputGroup="4"/>
      <exchange number="82" name="Waste, mineral" category="Waste to landfill" subCategory="ground" unit="kg" meanValue="0.05" outputGroup="4"/>
      <exchange number="83" name="Noise, industrial" category="Immaterial emission" subCategory="unspecified" unit="MJ" meanValue="0.1" outputGroup="4"/>
      <exchange number="84" name="Exotic catalyst dust" category="Emission to air" subCategory="unspecified" unit="g" meanValue="250" outputGroup="4"/>
      <!-- Allocations: attribute-style (Hamilton rounding) + XSD child-element style + invalid -->
      <allocation referenceToCoProduct="10" allocatedFraction="66.6666" referenceToInputOutput="2020"/>
      <allocation referenceToCoProduct="20" allocatedFraction="33.3334" referenceToInputOutput="2020"/>
      <allocation referenceToCoProduct="10" fraction="60">
        <referenceToInputOutput>40</referenceToInputOutput>
      </allocation>
      <allocation referenceToCoProduct="20" fraction="40">
        <referenceToInputOutput>40</referenceToInputOutput>
      </allocation>
      <!-- Invalid allocations must emit warnings and never panic or break validation -->
      <allocation referenceToCoProduct="999" allocatedFraction="50" referenceToInputOutput="51"/>
      <allocation referenceToCoProduct="40" allocatedFraction="100" referenceToInputOutput="51"/>
    </flowData>
  </dataset>
</ecoSpold>"#;

const BAFU_PROVIDER_LCI_RESULT: &str = r#"<ecoSpold xmlns="http://www.EcoInvent.org/EcoSpold01">
  <dataset number="2020">
    <metaInformation>
      <processInformation>
        <dataSetInformation number="2020" type="2"/>
        <referenceFunction name="Natural gas, at grid" amount="1" unit="m3" category="natural gas" subCategory="supply"/>
        <geography location="CH"/>
      </processInformation>
    </metaInformation>
    <flowData>
      <exchange number="2020" name="Natural gas, at grid" category="natural gas" subCategory="supply" location="CH" unit="m3" meanValue="1" outputGroup="0"/>
    </flowData>
  </dataset>
</ecoSpold>"#;

const BAFU_UNRELATED_COLLISION_DATASET: &str = r#"<ecoSpold xmlns="http://www.EcoInvent.org/EcoSpold01">
  <dataset number="3030">
    <metaInformation>
      <processInformation>
        <dataSetInformation number="3030" type="1"/>
        <referenceFunction name="Concrete, normal" category="construction" subCategory="concrete"/>
        <geography location="CH"/>
      </processInformation>
    </metaInformation>
    <flowData>
      <exchange number="1" name="Concrete, normal" category="construction" subCategory="concrete" location="CH" unit="m3" meanValue="1" outputGroup="0"/>
    </flowData>
  </dataset>
</ecoSpold>"#;

const BAFU_DUPLICATE_NUMBER_DATASETS: &str = r#"<ecoSpold xmlns="http://www.EcoInvent.org/EcoSpold01">
  <dataset number="4040">
    <metaInformation>
      <processInformation>
        <dataSetInformation number="4040" type="1"/>
        <referenceFunction name="Duplicate service" category="services" subCategory="misc"/>
        <geography location="RER"/>
      </processInformation>
    </metaInformation>
    <flowData>
      <exchange number="1" name="Duplicate service" category="services" subCategory="misc" location="RER" unit="tkm" meanValue="1" outputGroup="0"/>
    </flowData>
  </dataset>
  <dataset number="4040">
    <metaInformation>
      <processInformation>
        <dataSetInformation number="4040" type="1"/>
        <referenceFunction name="Duplicate service" category="services" subCategory="misc"/>
        <geography location="RER"/>
      </processInformation>
    </metaInformation>
    <flowData>
      <exchange number="1" name="Duplicate service" category="services" subCategory="misc" location="RER" unit="tkm" meanValue="1" outputGroup="0"/>
    </flowData>
  </dataset>
</ecoSpold>"#;

#[test]
fn bafu_2026_ecospold1_end_to_end_covers_all_six_m3_fixes() {
    let dir = tempdir().unwrap();
    let zip_path = dir.path().join("bafu_2026_m3_fixture.zip");
    write_zip(
        &zip_path,
        &[
            ("datasets/01_chp_upr.xml", BAFU_MULTI_OUTPUT_UPR),
            ("datasets/02_gas_lci.xml", BAFU_PROVIDER_LCI_RESULT),
            ("datasets/03_concrete.xml", BAFU_UNRELATED_COLLISION_DATASET),
            ("datasets/04_duplicates.xml", BAFU_DUPLICATE_NUMBER_DATASETS),
        ],
    );

    let out_a = dir.path().join("out_a");
    let out_b = dir.path().join("out_b");
    let report_a = run_both(&zip_path, &out_a);
    let report_b = run_both(&zip_path, &out_b);

    assert_eq!(report_a.error_count, 0);
    assert_eq!(report_a.tidas_validation_issue_count, 0);
    assert_eq!(report_a.ilcd_validation_issue_count, Some(0));
    assert_eq!(
        report_a.tidas_package.output_tree_sha256,
        report_b.tidas_package.output_tree_sha256
    );
    assert_eq!(
        report_a
            .ilcd_conversion
            .as_ref()
            .unwrap()
            .output_tree_sha256,
        report_b
            .ilcd_conversion
            .as_ref()
            .unwrap()
            .output_tree_sha256
    );
    assert_eq!(
        report_a
            .process_bundles
            .as_ref()
            .unwrap()
            .unresolved_reference_count,
        0
    );

    let tidas_dir = out_a.join("tidas");
    let tidas_validation = validate_tidas_package(&ValidationRequest {
        input_dir: tidas_dir.clone(),
        issue_spool: None,
        cancellation: CancellationToken::default(),
        memory_budget: MemoryBudget::new(64 * 1024 * 1024),
        queue_capacity: 4,
        progress: None,
    })
    .unwrap();
    assert!(tidas_validation.summary.ok);
    let coverage = tidas_validation.summary.semantic_coverage.as_ref().unwrap();
    assert!(coverage.complete);
    assert_eq!(coverage.process_count, 5);
    for (check_name, counts) in &coverage.checks {
        assert_eq!(counts.invalid, 0, "semantic check `{check_name}` invalid");
        assert_eq!(
            counts.unresolved, 0,
            "semantic check `{check_name}` unresolved"
        );
    }

    let ilcd_validation = validate_ilcd_package(&ValidationRequest {
        input_dir: out_a.join("ilcd"),
        issue_spool: None,
        cancellation: CancellationToken::default(),
        memory_budget: MemoryBudget::new(64 * 1024 * 1024),
        queue_capacity: 4,
        progress: None,
    })
    .unwrap();
    assert!(ilcd_validation.summary.ok);

    let processes = load_category_json(&tidas_dir, "processes");
    let flows = load_category_json(&tidas_dir, "flows");

    let chp = processes
        .values()
        .find(|doc| {
            doc["processDataSet"]["processInformation"]["dataSetInformation"]["name"]["baseName"]
                ["#text"]
                == "Combined heat and power, natural gas"
        })
        .unwrap();
    let gas_provider = processes
        .values()
        .find(|doc| {
            doc["processDataSet"]["processInformation"]["dataSetInformation"]["name"]["baseName"]
                ["#text"]
                == "Natural gas, at grid"
        })
        .unwrap();
    let exchanges = chp["processDataSet"]["exchanges"]["exchange"]
        .as_array()
        .unwrap();
    assert_qref_provenance_and_allocations(chp, gas_provider, exchanges);
    assert_units_missing_amounts_and_crosswalk(exchanges, &flows);
    assert_issues_and_mapping(&out_a);
}

fn meta(ex: &Value) -> &Value {
    &ex["common:other"]["tidasimport:sourceTrace"]["payload"]["exchangeMetadata"]
}

fn ex_by_num<'a>(exchanges: &'a [Value], num: &str) -> &'a Value {
    exchanges
        .iter()
        .find(|ex| meta(ex)["sourceExchangeNumber"] == num)
        .unwrap_or_else(|| panic!("missing exchange with sourceExchangeNumber={num}"))
}

fn assert_qref_provenance_and_allocations(chp: &Value, gas_provider: &Value, exchanges: &[Value]) {
    let gas_provider_id =
        gas_provider["processDataSet"]["processInformation"]["dataSetInformation"]["common:UUID"]
            .as_str()
            .unwrap();

    // Fix 1: Explicit quantitative reference binds outputGroup="0" (3rd exchange -> internalId "3")
    assert_eq!(
        chp["processDataSet"]["processInformation"]["quantitativeReference"]["referenceToReferenceFlow"],
        "3"
    );

    // Fix 3: dataset/@number and dataSetInformation/@type
    assert_eq!(
        chp["processDataSet"]["modellingAndValidation"]["LCIMethodAndAllocation"]["typeOfDataSet"],
        "Unit process, single operation"
    );
    assert_eq!(
        chp["processDataSet"]["processInformation"]["dataSetInformation"]["common:other"]["tidasimport:sourceTrace"]
            ["payload"]["sourceIdentifiers"]["datasetNumber"],
        "1010"
    );
    assert_eq!(
        gas_provider["processDataSet"]["modellingAndValidation"]["LCIMethodAndAllocation"]["typeOfDataSet"],
        "LCI result"
    );
    assert_eq!(
        gas_provider["processDataSet"]["processInformation"]["dataSetInformation"]["common:other"]
            ["tidasimport:sourceTrace"]["payload"]["sourceIdentifiers"]["datasetNumber"],
        "2020"
    );

    // Fix 5: Long BAFU location normalized on process geography with restriction trace
    assert_eq!(
        chp["processDataSet"]["processInformation"]["geography"]["locationOfOperationSupplyOrProduction"]
            ["@location"],
        "GLO"
    );
    assert!(
        chp["processDataSet"]["processInformation"]["geography"]
            ["locationOfOperationSupplyOrProduction"]["descriptionOfRestrictions"]["#text"]
            .as_str()
            .unwrap()
            .contains("Europe without Switzerland")
    );

    // Fix 1: outputGroup="0" marked explicitly in exchangeMetadata
    assert_eq!(
        meta(ex_by_num(exchanges, "10"))["isQuantitativeReference"],
        true
    );
    assert_eq!(
        ex_by_num(exchanges, "10")["location"],
        "Europe without Switzerland"
    );
    assert_eq!(ex_by_num(exchanges, "20")["meanAmount"], "360");
    assert_eq!(meta(ex_by_num(exchanges, "20"))["unitName"], "MJ");

    // Fix 3: Genuine provider linkage (2020) recorded; bogus collision (3030) & duplicate (4040) omitted
    let ex_gas = ex_by_num(exchanges, "2020");
    assert_eq!(meta(ex_gas)["sourceProviderDatasetNumber"], "2020");
    assert_eq!(meta(ex_gas)["providerRefId"], gas_provider_id);
    assert_eq!(
        ex_gas["common:other"]["tidasimport:sourceTrace"]["payload"]["sourceTrace"]["sourceProviderDatasetNumber"],
        "2020"
    );
    for num in ["3030", "4040"] {
        assert!(
            meta(ex_by_num(exchanges, num))
                .get("sourceProviderDatasetNumber")
                .is_none()
        );
        assert!(
            meta(ex_by_num(exchanges, num))
                .get("providerRefId")
                .is_none()
        );
    }

    // Fix 4: <allocation> mapped sourceExchangeNumber -> 1-based internalId ("10"->"3", "20"->"2")
    let gas_allocs = ex_gas["allocations"]["allocation"].as_array().unwrap();
    assert_eq!(gas_allocs.len(), 2);
    assert_eq!(gas_allocs[0]["@internalReferenceToCoProduct"], "2");
    assert_eq!(gas_allocs[0]["@allocatedFraction"], "33.333");
    assert_eq!(gas_allocs[1]["@internalReferenceToCoProduct"], "3");
    assert_eq!(gas_allocs[1]["@allocatedFraction"], "66.667");

    let co2_allocs = ex_by_num(exchanges, "40")["allocations"]["allocation"]
        .as_array()
        .unwrap();
    assert_eq!(co2_allocs.len(), 2);
    assert_eq!(co2_allocs[0]["@internalReferenceToCoProduct"], "2");
    assert_eq!(co2_allocs[0]["@allocatedFraction"], "40");
    assert_eq!(co2_allocs[1]["@internalReferenceToCoProduct"], "3");
    assert_eq!(co2_allocs[1]["@allocatedFraction"], "60");
}

fn assert_units_missing_amounts_and_crosswalk(
    exchanges: &[Value],
    flows: &BTreeMap<String, Value>,
) {
    // Fix 5: SI unit conversions & preserved composite units
    for (num, expected_amount, expected_unit) in [
        ("2020", "0.5", "m3"),
        ("3030", "2", "m"),
        ("4040", "1.5", "tkm"),
        ("51", "0.0025", "m3"),
        ("52", "0.5", "m"),
        ("53", "0.025", "m"),
        ("54", "0.5", "kg"),
        ("55", "12", "pkm"),
    ] {
        let ex = ex_by_num(exchanges, num);
        assert_eq!(ex["meanAmount"], expected_amount, "{num}");
        assert_eq!(meta(ex)["unitName"], expected_unit, "{num}");
    }
    assert_eq!(meta(ex_by_num(exchanges, "80"))["unitName"], "m2*a");
    assert_eq!(meta(ex_by_num(exchanges, "80"))["crosswalkMatched"], true);
    assert_eq!(
        meta(ex_by_num(exchanges, "80"))["crosswalkVersion"],
        "bafu-ecospold1-ef31.v2"
    );

    // Fix 2: Missing & invalid exchange amounts never silent
    for num in ["60", "61"] {
        let ex = ex_by_num(exchanges, num);
        assert_eq!(ex["dataDerivationTypeStatus"], "Unknown derivation");
        assert_eq!(meta(ex)["amountMissing"], true);
        assert!(
            ex["generalComment"]["#text"]
                .as_str()
                .unwrap()
                .contains("amountMissing=true")
        );
    }
    assert_eq!(meta(ex_by_num(exchanges, "61"))["rawInvalidAmount"], "NaN");

    // Fix 6: EF 3.1 crosswalk bindings + unit conversions
    for (num, uuid, expected_amount, expected_unit) in [
        ("40", "08a91e70-3ddc-11dd-9c12-0050c2490048", "2", "kg"),
        ("70", "08a91e70-3ddc-11dd-9c15-0050c2490048", "1.5", "kg"),
        ("71", "fe0acd60-3ddc-11dd-a8e6-0050c2490048", "0.5", "kg"),
        ("72", "08a91e70-3ddc-11dd-94c3-0050c2490048", "0.001", "kg"),
        ("73", "fe0acd60-3ddc-11dd-abb0-0050c2490048", "2.5", "kBq"),
        ("74", "08a91e70-3ddc-11dd-9257-0050c2490048", "3", "kBq"),
        ("75", "805a7346-1664-4483-afe3-4b224be5e361", "0.5", "m3"),
        ("76", "fe0acd60-3ddc-11dd-a6fc-0050c2490048", "7.2", "MJ"),
        ("77", "4d9a8790-3ddd-11dd-8d68-0050c2490048", "0.04", "kg"),
        ("78", "4d9a8790-3ddd-11dd-96a9-0050c2490048", "0.001", "kg"),
        ("79", "fe0acd60-3ddc-11dd-a6d2-0050c2490048", "0.01", "kg"),
        ("85", "da174fac-e567-42d3-99b5-a688913dc88e", "0.5", "kg"),
    ] {
        let ex = ex_by_num(exchanges, num);
        assert_eq!(ex["referenceToFlowDataSet"]["@refObjectId"], uuid, "{num}");
        assert_eq!(ex["meanAmount"], expected_amount, "{num}");
        assert_eq!(meta(ex)["unitName"], expected_unit, "{num}");
        assert_eq!(meta(ex)["crosswalkMatched"], true, "{num}");
        assert_eq!(meta(ex)["crosswalkVersion"], "bafu-ecospold1-ef31.v2");
    }
    let cd_ind = ex_by_num(exchanges, "86");
    assert_eq!(cd_ind["meanAmount"], "0.001");
    assert_eq!(meta(cd_ind)["unitName"], "kg");
    assert_eq!(meta(cd_ind)["crosswalkMatched"], true);
    assert_eq!(meta(cd_ind)["crosswalkVersion"], "bafu-ecospold1-ef31.v2");

    assert_crosswalk_flow_categorizations(exchanges, flows);

    assert_eq!(
        meta(ex_by_num(exchanges, "75"))["amountNormalization"]["crossProperty"],
        true
    );

    // Fix 5 & 6: BAFU special categories map cleanly to Other elementary flows
    for num in ["81", "82", "83"] {
        let fid = ex_by_num(exchanges, num)["referenceToFlowDataSet"]["@refObjectId"]
            .as_str()
            .unwrap();
        let cats = flows[fid]["flowDataSet"]["flowInformation"]["dataSetInformation"]
            ["classificationInformation"]["common:elementaryFlowCategorization"]["common:category"]
            .as_array()
            .unwrap();
        assert_eq!(cats.last().unwrap()["#text"], "Other elementary flows");
        assert_eq!(meta(ex_by_num(exchanges, num))["crosswalkMatched"], false);
    }
    assert_eq!(ex_by_num(exchanges, "84")["meanAmount"], "0.25");
    assert_eq!(meta(ex_by_num(exchanges, "84"))["unitName"], "kg");
    assert_eq!(meta(ex_by_num(exchanges, "84"))["crosswalkMatched"], false);
}

fn assert_crosswalk_flow_categorizations(exchanges: &[Value], flows: &BTreeMap<String, Value>) {
    // Cross-compartment crosswalk matches must synchronize the emitted Flow JSON's
    // elementary categorization to the canonical EF 3.1 compartment while preserving
    // original EcoSpold1 categories in sourceTrace.
    let bio_co2_fid = ex_by_num(exchanges, "85")["referenceToFlowDataSet"]["@refObjectId"]
        .as_str()
        .unwrap();
    let bio_co2_cats: Vec<&str> = flows[bio_co2_fid]["flowDataSet"]["flowInformation"]
        ["dataSetInformation"]["classificationInformation"]["common:elementaryFlowCategorization"]
        ["common:category"]
        .as_array()
        .unwrap()
        .iter()
        .map(|cat| cat["#text"].as_str().unwrap())
        .collect();
    assert_eq!(
        bio_co2_cats,
        vec![
            "Resources",
            "Resources from air",
            "Renewable material resources from air"
        ]
    );
    assert_eq!(
        flows[bio_co2_fid]["flowDataSet"]["flowInformation"]["dataSetInformation"]["common:other"]
            ["tidasimport:sourceTrace"]["payload"]["sourceClassification"]["subCategory"],
        "biotic"
    );

    let cd_ind_fid = ex_by_num(exchanges, "86")["referenceToFlowDataSet"]["@refObjectId"]
        .as_str()
        .unwrap();
    let cd_ind_cats: Vec<&str> = flows[cd_ind_fid]["flowDataSet"]["flowInformation"]
        ["dataSetInformation"]["classificationInformation"]["common:elementaryFlowCategorization"]
        ["common:category"]
        .as_array()
        .unwrap()
        .iter()
        .map(|cat| cat["#text"].as_str().unwrap())
        .collect();
    assert_eq!(
        cd_ind_cats,
        vec![
            "Emissions",
            "Emissions to soil",
            "Emissions to non-agricultural soil"
        ]
    );
    assert_eq!(
        flows[cd_ind_fid]["flowDataSet"]["flowInformation"]["dataSetInformation"]["common:other"]["tidasimport:sourceTrace"]
            ["payload"]["sourceClassification"]["subCategory"],
        "industrial"
    );
}

fn assert_issues_and_mapping(out_a: &Path) {
    let issues = read_issues(&out_a.join("issues.jsonl"));
    assert!(
        !issues
            .iter()
            .any(|event| event["code"] == "elementary_taxonomy_fallback")
    );
    assert!(
        !issues
            .iter()
            .any(|event| event["code"] == "ecospold_reference_function_mismatch")
    );
    assert_eq!(
        issues
            .iter()
            .filter(|event| event["code"] == "missing_exchange_amount"
                && event["severity"] == "warning")
            .count(),
        2
    );
    assert_eq!(
        issues
            .iter()
            .filter(|event| event["code"] == "invalid_ecospold_allocation")
            .count(),
        2
    );
    let unmapped_events: Vec<&Value> = issues
        .iter()
        .filter(|event| event["code"] == "unmapped_elementary_flow")
        .collect();
    assert_eq!(unmapped_events.len(), 4);
    assert!(
        unmapped_events
            .iter()
            .any(|e| e["context"]["flow_name"] == "Exotic catalyst dust")
    );

    let mut csv = String::new();
    GzDecoder::new(File::open(out_a.join("mapping.csv.gz")).unwrap())
        .read_to_string(&mut csv)
        .unwrap();
    assert_eq!(csv.matches("SOURCE_EXCHANGE_AMOUNT_MISSING").count(), 2);
}

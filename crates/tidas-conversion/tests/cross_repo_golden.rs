use std::fs;
use std::path::Path;

use serde_json::{Value, json};
use tempfile::tempdir;
use tidas_conversion::{
    ConversionDirection, ConversionError, ConversionRequest, convert_directory,
    normalize_semantic_value,
};
use tidas_runtime::{CancellationToken, MemoryBudget};
use tidas_validation::{
    ValidationIssueEventV1, ValidationRequest, validate_ilcd_package, validate_tidas_package,
};

const MODEL_FIXTURE: &[u8] = include_bytes!("fixtures/lifecycle-comments-v1/synthetic-model.json");
const FLOW_UUID: &str = "44444444-4444-4444-8444-444444444444";
const PROCESS_UUID: &str = "55555555-5555-4555-8555-555555555555";
const CONTACT_UUID: &str = "66666666-6666-4666-8666-666666666666";
const SOURCE_UUID: &str = "77777777-7777-4777-8777-777777777777";
const FLOW_PROPERTY_UUID: &str = "33333333-3333-4333-8333-333333333333";

fn conversion(input: &Path, output: &Path, direction: ConversionDirection) -> ConversionRequest {
    ConversionRequest {
        input_dir: input.to_path_buf(),
        output_dir: output.to_path_buf(),
        direction,
        cancellation: CancellationToken::default(),
        memory_budget: MemoryBudget::new(32 * 1024 * 1024),
        queue_capacity: 2,
        progress: None,
    }
}

fn validation(input: &Path, issues: &Path) -> ValidationRequest {
    ValidationRequest {
        input_dir: input.to_path_buf(),
        issue_spool: Some(issues.to_path_buf()),
        cancellation: CancellationToken::default(),
        memory_budget: MemoryBudget::new(32 * 1024 * 1024),
        queue_capacity: 2,
        progress: None,
    }
}

fn read_issue_codes(spool: &Path) -> Vec<String> {
    fs::read(spool)
        .unwrap()
        .split(|byte| *byte == b'\n')
        .filter(|line| !line.is_empty())
        .map(|line| {
            serde_json::from_slice::<ValidationIssueEventV1>(line)
                .unwrap()
                .issue
                .issue_code
        })
        .collect()
}

fn single_exchange_ilcd_process_xml() -> String {
    format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
<processDataSet xmlns="http://lca.jrc.it/ILCD/Process" xmlns:common="http://lca.jrc.it/ILCD/Common" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" version="1.1" locations="../ILCDLocations.xml" xsi:schemaLocation="http://lca.jrc.it/ILCD/Process ../../schemas/ILCD_ProcessDataSet.xsd">
  <processInformation>
    <dataSetInformation>
      <common:UUID>{PROCESS_UUID}</common:UUID>
      <name>
        <baseName xml:lang="en">Single-exchange golden process</baseName>
        <treatmentStandardsRoutes xml:lang="en">Direct production route</treatmentStandardsRoutes>
        <mixAndLocationTypes xml:lang="en">Production mix, at plant</mixAndLocationTypes>
      </name>
      <classificationInformation>
        <common:classification name="ISIC rev.4">
          <common:class level="0" classId="C">Manufacturing</common:class>
          <common:class level="1" classId="24">Manufacture of basic metals</common:class>
        </common:classification>
      </classificationInformation>
      <common:generalComment xml:lang="en">Golden single-exchange ILCD Process fixture.</common:generalComment>
    </dataSetInformation>
    <quantitativeReference type="Reference flow(s)">
      <referenceToReferenceFlow>0</referenceToReferenceFlow>
    </quantitativeReference>
    <time>
      <common:referenceYear>2024</common:referenceYear>
      <common:dataSetValidUntil>2030</common:dataSetValidUntil>
    </time>
    <geography>
      <locationOfOperationSupplyOrProduction location="GLO"/>
    </geography>
  </processInformation>
  <modellingAndValidation>
    <LCIMethodAndAllocation>
      <typeOfDataSet>Unit process, single operation</typeOfDataSet>
    </LCIMethodAndAllocation>
    <validation>
      <review type="Not reviewed"/>
    </validation>
    <complianceDeclarations>
      <compliance>
        <common:referenceToComplianceSystem type="source data set" refObjectId="{SOURCE_UUID}" version="01.00.000" uri="../sources/{SOURCE_UUID}.xml">
          <common:shortDescription xml:lang="en">Golden compliance source</common:shortDescription>
        </common:referenceToComplianceSystem>
        <common:approvalOfOverallCompliance>Not defined</common:approvalOfOverallCompliance>
        <common:nomenclatureCompliance>Not defined</common:nomenclatureCompliance>
        <common:methodologicalCompliance>Not defined</common:methodologicalCompliance>
        <common:reviewCompliance>Not defined</common:reviewCompliance>
        <common:documentationCompliance>Not defined</common:documentationCompliance>
        <common:qualityCompliance>Not defined</common:qualityCompliance>
      </compliance>
    </complianceDeclarations>
  </modellingAndValidation>
  <administrativeInformation>
    <common:commissionerAndGoal>
      <common:referenceToCommissioner type="contact data set" refObjectId="{CONTACT_UUID}" version="01.00.000" uri="../contacts/{CONTACT_UUID}.xml">
        <common:shortDescription xml:lang="en">Golden contact</common:shortDescription>
      </common:referenceToCommissioner>
      <common:intendedApplications xml:lang="en">Cross-repo golden round-trip verification</common:intendedApplications>
    </common:commissionerAndGoal>
    <dataEntryBy>
      <common:timeStamp>2024-01-01T00:00:00Z</common:timeStamp>
      <common:referenceToDataSetFormat type="source data set" refObjectId="{SOURCE_UUID}" version="01.00.000" uri="../sources/{SOURCE_UUID}.xml">
        <common:shortDescription xml:lang="en">ILCD format</common:shortDescription>
      </common:referenceToDataSetFormat>
      <common:referenceToPersonOrEntityEnteringTheData type="contact data set" refObjectId="{CONTACT_UUID}" version="01.00.000" uri="../contacts/{CONTACT_UUID}.xml">
        <common:shortDescription xml:lang="en">Golden contact</common:shortDescription>
      </common:referenceToPersonOrEntityEnteringTheData>
    </dataEntryBy>
    <publicationAndOwnership>
      <common:dataSetVersion>01.00.000</common:dataSetVersion>
      <common:permanentDataSetURI>https://example.invalid/golden-single-exchange-process</common:permanentDataSetURI>
      <common:referenceToOwnershipOfDataSet type="contact data set" refObjectId="{CONTACT_UUID}" version="01.00.000" uri="../contacts/{CONTACT_UUID}.xml">
        <common:shortDescription xml:lang="en">Golden contact</common:shortDescription>
      </common:referenceToOwnershipOfDataSet>
      <common:copyright>false</common:copyright>
      <common:licenseType>Free of charge for all users and uses</common:licenseType>
    </publicationAndOwnership>
  </administrativeInformation>
  <exchanges>
    <exchange dataSetInternalID="0">
      <referenceToFlowDataSet type="flow data set" refObjectId="{FLOW_UUID}" version="01.00.000" uri="../flows/{FLOW_UUID}.xml">
        <common:shortDescription xml:lang="en">Primary steel product</common:shortDescription>
      </referenceToFlowDataSet>
      <exchangeDirection>Output</exchangeDirection>
      <meanAmount>1</meanAmount>
      <resultingAmount>1</resultingAmount>
      <dataDerivationTypeStatus>Calculated</dataDerivationTypeStatus>
    </exchange>
  </exchanges>
</processDataSet>
"#
    )
}

fn reference_product_flow_xml() -> String {
    format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
<flowDataSet xmlns="http://lca.jrc.it/ILCD/Flow" xmlns:common="http://lca.jrc.it/ILCD/Common" xmlns:ecn="http://eplca.jrc.ec.europa.eu/ILCD/Extensions/2018/ECNumber" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" version="1.1" locations="../ILCDLocations.xml" xsi:schemaLocation="http://lca.jrc.it/ILCD/Flow ../../schemas/ILCD_FlowDataSet.xsd">
  <flowInformation>
    <dataSetInformation>
      <common:UUID>{FLOW_UUID}</common:UUID>
      <name>
        <baseName xml:lang="en">Primary steel product</baseName>
        <treatmentStandardsRoutes xml:lang="en">Hot rolled</treatmentStandardsRoutes>
        <mixAndLocationTypes xml:lang="en">Production mix, at plant</mixAndLocationTypes>
      </name>
      <classificationInformation>
        <common:classification name="CPC">
          <common:class level="0" classId="4">Metal products, machinery and equipment</common:class>
          <common:class level="1" classId="41">Basic metals</common:class>
        </common:classification>
      </classificationInformation>
    </dataSetInformation>
    <quantitativeReference>
      <referenceToReferenceFlowProperty>0</referenceToReferenceFlowProperty>
    </quantitativeReference>
  </flowInformation>
  <modellingAndValidation>
    <LCIMethod>
      <typeOfDataSet>Product flow</typeOfDataSet>
    </LCIMethod>
    <complianceDeclarations>
      <compliance>
        <common:referenceToComplianceSystem type="source data set" refObjectId="{SOURCE_UUID}" version="01.00.000" uri="../sources/{SOURCE_UUID}.xml">
          <common:shortDescription xml:lang="en">Golden compliance source</common:shortDescription>
        </common:referenceToComplianceSystem>
        <common:approvalOfOverallCompliance>Not defined</common:approvalOfOverallCompliance>
      </compliance>
    </complianceDeclarations>
  </modellingAndValidation>
  <administrativeInformation>
    <dataEntryBy>
      <common:timeStamp>2024-01-01T00:00:00Z</common:timeStamp>
      <common:referenceToDataSetFormat type="source data set" refObjectId="{SOURCE_UUID}" version="01.00.000" uri="../sources/{SOURCE_UUID}.xml">
        <common:shortDescription xml:lang="en">ILCD format</common:shortDescription>
      </common:referenceToDataSetFormat>
    </dataEntryBy>
    <publicationAndOwnership>
      <common:dataSetVersion>01.00.000</common:dataSetVersion>
      <common:permanentDataSetURI>https://example.invalid/golden-steel-flow</common:permanentDataSetURI>
      <common:referenceToOwnershipOfDataSet type="contact data set" refObjectId="{CONTACT_UUID}" version="01.00.000" uri="../contacts/{CONTACT_UUID}.xml">
        <common:shortDescription xml:lang="en">Golden contact</common:shortDescription>
      </common:referenceToOwnershipOfDataSet>
    </publicationAndOwnership>
  </administrativeInformation>
  <flowProperties>
    <flowProperty dataSetInternalID="0">
      <referenceToFlowPropertyDataSet type="flow property data set" refObjectId="{FLOW_PROPERTY_UUID}" version="01.00.000" uri="../flowproperties/{FLOW_PROPERTY_UUID}.xml">
        <common:shortDescription xml:lang="en">Mass</common:shortDescription>
      </referenceToFlowPropertyDataSet>
      <meanValue>1</meanValue>
    </flowProperty>
  </flowProperties>
</flowDataSet>
"#
    )
}

fn assert_tidas_ok(dir: &Path, issues: &Path, label: &str) {
    let report = validate_tidas_package(&validation(dir, issues)).unwrap();
    assert!(
        report.summary.ok && report.summary.issue_count == 0,
        "{label} TIDAS validation failed: {:?}\n{}",
        report.summary,
        fs::read_to_string(issues).unwrap_or_default()
    );
}

fn assert_ilcd_ok(dir: &Path, issues: &Path, label: &str) {
    let report = validate_ilcd_package(&validation(dir, issues)).unwrap();
    assert!(
        report.summary.ok && report.summary.issue_count == 0,
        "{label} ILCD XSD validation failed: {:?}\n{}",
        report.summary,
        fs::read_to_string(issues).unwrap_or_default()
    );
}

fn assert_single_exchange_roundtrip_back(
    dir: &Path,
    tidas_data: &Path,
    tidas_process: &Value,
    expected_converted_count: u64,
) {
    let ilcd_rt_a = dir.join("ilcd-rt-a");
    let ilcd_rt_b = dir.join("ilcd-rt-b");
    let forward_a = convert_directory(&conversion(
        tidas_data,
        &ilcd_rt_a,
        ConversionDirection::TidasToIlcd,
    ))
    .unwrap();
    let forward_b = convert_directory(&conversion(
        tidas_data,
        &ilcd_rt_b,
        ConversionDirection::TidasToIlcd,
    ))
    .unwrap();
    assert_eq!(forward_a.output_tree_sha256, forward_b.output_tree_sha256);
    let roundtrip_xml =
        fs::read_to_string(ilcd_rt_a.join(format!("data/processes/{PROCESS_UUID}.xml"))).unwrap();
    assert_eq!(roundtrip_xml.matches("<exchange ").count(), 1);
    assert_ilcd_ok(
        &ilcd_rt_a.join("data"),
        &dir.join("ilcd-rt.jsonl"),
        "roundtrip",
    );

    let tidas_rt = dir.join("tidas-rt");
    let reverse_rt = convert_directory(&conversion(
        &ilcd_rt_a.join("data"),
        &tidas_rt,
        ConversionDirection::IlcdToTidas,
    ))
    .unwrap();
    assert_eq!(expected_converted_count, reverse_rt.converted_file_count);
    let restored_process: Value = serde_json::from_slice(
        &fs::read(tidas_rt.join(format!("data/processes/{PROCESS_UUID}.json"))).unwrap(),
    )
    .unwrap();
    assert_eq!(
        restored_process
            .pointer("/processDataSet/exchanges/exchange")
            .and_then(Value::as_array)
            .map(Vec::len),
        Some(1)
    );
    assert_eq!(
        normalize_semantic_value(tidas_process.clone()),
        normalize_semantic_value(restored_process)
    );
    assert_tidas_ok(
        &tidas_rt.join("data"),
        &dir.join("tidas-rt.jsonl"),
        "second-reverse",
    );
}

#[test]
fn single_exchange_ilcd_process_xml_roundtrips_to_valid_tidas_and_back() {
    let dir = tempdir().unwrap();
    let ilcd_in = dir.path().join("ilcd-in");
    fs::create_dir_all(ilcd_in.join("processes")).unwrap();
    fs::create_dir_all(ilcd_in.join("flows")).unwrap();
    fs::write(
        ilcd_in.join(format!("processes/{PROCESS_UUID}.xml")),
        single_exchange_ilcd_process_xml(),
    )
    .unwrap();
    fs::write(
        ilcd_in.join(format!("flows/{FLOW_UUID}.xml")),
        reference_product_flow_xml(),
    )
    .unwrap();

    // 1. Source ILCD XML (with a single <exchange>) is XSD-valid.
    assert_ilcd_ok(&ilcd_in, &dir.path().join("ilcd-in.jsonl"), "source");

    // 2. ILCD XML -> TIDAS JSON wraps the singleton <exchange> into a 1-element array
    //    and restores integer years so native TIDAS + semantic validation passes cleanly.
    let tidas_out = dir.path().join("tidas-out");
    let to_tidas = convert_directory(&conversion(
        &ilcd_in,
        &tidas_out,
        ConversionDirection::IlcdToTidas,
    ))
    .unwrap();
    let tidas_process: Value = serde_json::from_slice(
        &fs::read(tidas_out.join(format!("data/processes/{PROCESS_UUID}.json"))).unwrap(),
    )
    .unwrap();
    let exchanges = tidas_process
        .pointer("/processDataSet/exchanges/exchange")
        .and_then(Value::as_array)
        .expect("single <exchange> XML must reverse to a 1-element JSON array");
    assert_eq!(exchanges.len(), 1);
    assert_eq!(exchanges[0]["@dataSetInternalID"], "0");
    assert_eq!(
        tidas_process.pointer("/processDataSet/processInformation/time/common:referenceYear"),
        Some(&json!(2024))
    );
    assert_eq!(
        tidas_process.pointer("/processDataSet/processInformation/time/common:dataSetValidUntil"),
        Some(&json!(2030))
    );
    let tidas_issues = dir.path().join("tidas-out.jsonl");
    let tidas_validation =
        validate_tidas_package(&validation(&tidas_out.join("data"), &tidas_issues)).unwrap();
    assert!(
        tidas_validation.summary.ok && tidas_validation.summary.issue_count == 0,
        "reversed single-exchange TIDAS failed validation: {}",
        fs::read_to_string(&tidas_issues).unwrap()
    );
    let coverage = tidas_validation.summary.semantic_coverage.as_ref().unwrap();
    assert!(coverage.complete);
    assert_eq!(coverage.process_count, 1);

    // 3-4. TIDAS -> ILCD -> TIDAS preserves single-<exchange> array & passes XSD + TIDAS validation.
    assert_single_exchange_roundtrip_back(
        dir.path(),
        &tidas_out.join("data"),
        &tidas_process,
        to_tidas.converted_file_count,
    );
}

fn assert_invalid_lifecycle_model_semantics(dir: &Path, model: &Value) {
    let bad_dir = dir.join("bad-tidas");
    fs::create_dir_all(bad_dir.join("lifecyclemodels")).unwrap();
    let mut bad_model = model.clone();
    *bad_model
        .pointer_mut("/lifeCycleModelDataSet/lifeCycleModelInformation/dataSetInformation/classificationInformation/common:classification/common:class")
        .unwrap() = json!([
        {"@level": "0", "@classId": "C", "#text": "Manufacturing"},
        {"@level": "2", "@classId": "01", "#text": "Wrong level and parent"}
    ]);
    *bad_model
        .pointer_mut(
            "/lifeCycleModelDataSet/lifeCycleModelInformation/dataSetInformation/name/baseName",
        )
        .unwrap() = json!({"@xml:lang": "en", "#text": "中文名称"});
    fs::write(
        bad_dir.join("lifecyclemodels/model.json"),
        serde_json::to_vec_pretty(&bad_model).unwrap(),
    )
    .unwrap();
    let bad_issues = dir.join("bad.jsonl");
    let bad_report = validate_tidas_package(&validation(&bad_dir, &bad_issues)).unwrap();
    assert!(!bad_report.summary.ok);
    let codes = read_issue_codes(&bad_issues);
    assert!(
        codes
            .iter()
            .any(|code| code == "classification_hierarchy_error"),
        "expected classification_hierarchy_error under lifeCycleModelDataSet, got {codes:?}"
    );
    assert!(
        codes
            .iter()
            .any(|code| code == "localized_text_language_error"),
        "expected localized_text_language_error under lifeCycleModelDataSet, got {codes:?}"
    );
}

fn assert_lifecycle_model_edit_and_sidecar_free_reverse(dir: &Path, ilcd: &Path, xml: &str) {
    let xml_path = ilcd.join("data/lifecyclemodels/model.xml");
    fs::write(
        &xml_path,
        xml.replace(
            "<referenceToReferenceProcess>0</referenceToReferenceProcess>",
            "<referenceToReferenceProcess>1</referenceToReferenceProcess>",
        ),
    )
    .unwrap();
    let tampered_out = dir.join("tampered");
    let tampered_err = convert_directory(&conversion(
        &ilcd.join("data"),
        &tampered_out,
        ConversionDirection::IlcdToTidas,
    ))
    .unwrap_err();
    assert!(
        matches!(
            tampered_err,
            ConversionError::ProjectionRecoveryFailed { .. }
        ),
        "expected ProjectionRecoveryFailed, got {tampered_err}"
    );
    assert!(!tampered_out.exists());

    fs::write(&xml_path, xml).unwrap();
    fs::remove_file(ilcd.join("data/lifecyclemodels/model.tidas-recovery.json")).unwrap();
    let single_lang_xml = fs::read_to_string(&xml_path)
        .unwrap()
        .replace(r#"xml:lang="mul""#, r#"xml:lang="en""#)
        .replace("原始中文说明。", "Chinese note transliterated.");
    fs::write(&xml_path, single_lang_xml).unwrap();
    let sidecar_free = dir.join("sidecar-free");
    convert_directory(&conversion(
        &ilcd.join("data"),
        &sidecar_free,
        ConversionDirection::IlcdToTidas,
    ))
    .unwrap();
    let sidecar_free_doc: Value = serde_json::from_slice(
        &fs::read(sidecar_free.join("data/lifecyclemodels/model.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(
        sidecar_free_doc.pointer(
            "/lifeCycleModelDataSet/lifeCycleModelInformation/quantitativeReference/referenceToReferenceProcess"
        ),
        Some(&json!(0))
    );
    assert_tidas_ok(
        &sidecar_free.join("data"),
        &dir.join("sidecar-free.jsonl"),
        "sidecar-free model",
    );
}

#[test]
fn lifecycle_model_exact_casing_semantic_validation_and_conversion_roundtrip() {
    let dir = tempdir().unwrap();
    let model: Value = serde_json::from_slice(MODEL_FIXTURE).unwrap();
    assert!(model.get("lifeCycleModelDataSet").is_some());
    assert!(model.get("lifecycleModelDataSet").is_none());

    // 1-2. Positive & negative semantic validation under canonical `lifeCycleModelDataSet` casing.
    let valid_dir = dir.path().join("valid-tidas");
    fs::create_dir_all(valid_dir.join("lifecyclemodels")).unwrap();
    fs::write(
        valid_dir.join("lifecyclemodels/model.json"),
        serde_json::to_vec_pretty(&model).unwrap(),
    )
    .unwrap();
    assert_tidas_ok(&valid_dir, &dir.path().join("valid.jsonl"), "valid model");
    assert_invalid_lifecycle_model_semantics(dir.path(), &model);

    // 3. TIDAS -> eILCD XML -> XSD validation (deterministically).
    let ilcd_a = dir.path().join("ilcd-a");
    let ilcd_b = dir.path().join("ilcd-b");
    let forward_a = convert_directory(&conversion(
        &valid_dir,
        &ilcd_a,
        ConversionDirection::TidasToIlcd,
    ))
    .unwrap();
    let forward_b = convert_directory(&conversion(
        &valid_dir,
        &ilcd_b,
        ConversionDirection::TidasToIlcd,
    ))
    .unwrap();
    assert_eq!(forward_a.output_tree_sha256, forward_b.output_tree_sha256);
    let xml = fs::read_to_string(ilcd_a.join("data/lifecyclemodels/model.xml")).unwrap();
    assert!(xml.contains("<lifeCycleModelDataSet "));
    assert!(xml.contains("<lifeCycleModelInformation>"));
    assert!(xml.contains("<referenceToReferenceProcess>0</referenceToReferenceProcess>"));
    assert_ilcd_ok(
        &ilcd_a.join("data"),
        &dir.path().join("ilcd.jsonl"),
        "model",
    );

    // 4. eILCD XML -> TIDAS JSON restores integer referenceToReferenceProcess, preserves exact
    //    `lifeCycleModelDataSet` casing, recovers multilingual comments, and passes TIDAS validation.
    let restored = dir.path().join("restored");
    let restored_repeat = dir.path().join("restored-repeat");
    let rev_a = convert_directory(&conversion(
        &ilcd_a.join("data"),
        &restored,
        ConversionDirection::IlcdToTidas,
    ))
    .unwrap();
    let rev_b = convert_directory(&conversion(
        &ilcd_a.join("data"),
        &restored_repeat,
        ConversionDirection::IlcdToTidas,
    ))
    .unwrap();
    assert_eq!(rev_a.output_tree_sha256, rev_b.output_tree_sha256);
    let restored_doc: Value = serde_json::from_slice(
        &fs::read(restored.join("data/lifecyclemodels/model.json")).unwrap(),
    )
    .unwrap();
    assert!(restored_doc.get("lifeCycleModelDataSet").is_some());
    assert_eq!(
        restored_doc.pointer(
            "/lifeCycleModelDataSet/lifeCycleModelInformation/quantitativeReference/referenceToReferenceProcess"
        ),
        Some(&json!(0))
    );
    assert_eq!(
        normalize_semantic_value(model),
        normalize_semantic_value(restored_doc)
    );
    assert_tidas_ok(
        &restored.join("data"),
        &dir.path().join("restored.jsonl"),
        "restored model",
    );

    // 5. XML edit rejection & sidecar-free integer recovery.
    assert_lifecycle_model_edit_and_sidecar_free_reverse(dir.path(), &ilcd_a, &xml);
}

const FLOW_CLASSIFICATION: &str =
    "/flowDataSet/flowInformation/dataSetInformation/classificationInformation";

fn classified_flow(elementary: bool) -> Value {
    let bytes = tidas_conversion::convert_xml_to_json(
        reference_product_flow_xml().as_bytes(),
        &CancellationToken::default(),
    )
    .unwrap();
    let mut doc: Value = serde_json::from_slice(&bytes).unwrap();
    let flow = &mut doc["flowDataSet"];
    // Force an unrelated recovery entry and ensure that it cannot overwrite classification edits.
    flow["administrativeInformation"]["publicationAndOwnership"]["common:dateOfLastRevision"] =
        json!("2024-01-02T00:00:00Z");
    let info = &mut flow["flowInformation"]["dataSetInformation"];
    if elementary {
        info["name"] = json!({"baseName":{"@xml:lang":"en","#text":"Synthetic emission"}});
        info["classificationInformation"] = json!({
            "common:elementaryFlowCategorization":{
                "common:category":[{"@level":"0","@catId":"1","#text":"Emissions"}]
            }
        });
        flow["modellingAndValidation"]["LCIMethod"]["typeOfDataSet"] = json!("Elementary flow");
    } else {
        info["classificationInformation"]["common:classification"]["common:class"]
            .as_array_mut()
            .unwrap()
            .truncate(1);
    }
    doc
}

fn check_flow_classification(elementary: bool, label: &str) {
    let dir = tempdir().unwrap();
    let source = dir.path().join("input");
    fs::create_dir_all(source.join("flows")).unwrap();
    let doc = classified_flow(elementary);
    let filename = format!("flows/{FLOW_UUID}.json");
    fs::write(source.join(&filename), serde_json::to_vec(&doc).unwrap()).unwrap();
    assert_tidas_ok(&source, &dir.path().join("source.jsonl"), "original Flow");
    let xml = dir.path().join("xml");
    convert_directory(&conversion(&source, &xml, ConversionDirection::TidasToIlcd)).unwrap();
    let data = xml.join("data");
    assert_ilcd_ok(&data, &dir.path().join("xsd.jsonl"), "classified Flow");
    let sidecar = data.join(format!("flows/{FLOW_UUID}.tidas-recovery.json"));
    assert!(
        !fs::read_to_string(&sidecar)
            .unwrap()
            .contains("classificationInformation")
    );
    let file = data.join(format!("flows/{FLOW_UUID}.xml"));
    let original = fs::read_to_string(&file).unwrap();
    assert!(original.contains(label));
    let edited = original.replace(label, "Edited classification");
    fs::write(&file, &edited).unwrap();
    let failed = dir.path().join("rejected");
    assert!(matches!(
        convert_directory(&conversion(
            &data,
            &failed,
            ConversionDirection::IlcdToTidas
        )),
        Err(ConversionError::ProjectionRecoveryFailed { .. })
    ));
    assert!(!failed.exists());
    fs::write(&file, &original).unwrap();
    for mode in ["with-recovery", "without-recovery"] {
        if mode == "without-recovery" {
            fs::remove_file(&sidecar).unwrap();
        }
        let dest = dir.path().join(mode);
        let report =
            convert_directory(&conversion(&data, &dest, ConversionDirection::IlcdToTidas)).unwrap();
        let repeat = convert_directory(&conversion(
            &data,
            &dir.path().join(format!("{mode}-again")),
            ConversionDirection::IlcdToTidas,
        ))
        .unwrap();
        assert_eq!(report.output_tree_sha256, repeat.output_tree_sha256);
        assert_tidas_ok(&dest.join("data"), &dest.join("issues.jsonl"), mode);
        let actual: Value =
            serde_json::from_slice(&fs::read(dest.join("data").join(&filename)).unwrap()).unwrap();
        assert_eq!(
            actual.pointer(FLOW_CLASSIFICATION),
            doc.pointer(FLOW_CLASSIFICATION)
        );
    }
    // No sidecar means no source digest. Preserve the user's edited text in the recovered list.
    fs::write(file, edited).unwrap();
    let dest = dir.path().join("changed");
    convert_directory(&conversion(&data, &dest, ConversionDirection::IlcdToTidas)).unwrap();
    let actual: Value =
        serde_json::from_slice(&fs::read(dest.join("data").join(filename)).unwrap()).unwrap();
    assert!(
        actual
            .pointer(FLOW_CLASSIFICATION)
            .unwrap()
            .to_string()
            .contains("Edited classification")
    );
}

#[test]
fn singleton_elementary_flow_category_survives_xml() {
    check_flow_classification(true, "Emissions");
}

#[test]
fn singleton_product_flow_class_survives_xml() {
    check_flow_classification(false, "Metal products, machinery and equipment");
}

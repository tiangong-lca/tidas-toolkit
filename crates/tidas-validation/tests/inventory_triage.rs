//! Behavioral parity with the TypeScript inventory-triage contract.

use serde_json::{Value, json};
use tidas_validation::{
    INVENTORY_TRIAGE_CONTRACT, analyze_inventory_triage, analyze_tidas_inventory_triage,
    apply_inventory_triage_operations,
};

const VERSION: &str = "01.00.000";
const PRODUCT: &str = "11111111-1111-4111-8111-111111110001";
const WATER: &str = "11111111-1111-4111-8111-111111110002";
const WASTE: &str = "11111111-1111-4111-8111-111111110003";
const UPPER: &str = "cccccccc-cccc-4ccc-8ccc-cccccccccccc";
const STANDARD: &str = "dddddddd-dddd-4ddd-8ddd-dddddddddddd";
const UG_MASS: &str = "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaa0001";
const UG_VOLUME: &str = "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaa0002";
const FP_MASS: &str = "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbb0001";
const FP_VOLUME: &str = "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbb0002";

fn extend(mut base: Value, patch: Value) -> Value {
    let Value::Object(patch) = patch else {
        panic!("object patch required")
    };
    base.as_object_mut().unwrap().extend(patch);
    base
}

fn subject(kind: &str, id: &str) -> Value {
    json!({"kind":kind,"id":id,"version":VERSION})
}

fn flow(id: &str, patch: Value) -> Value {
    extend(
        json!({"subject":subject("flow", id),"type":"Product","unit":"kg"}),
        patch,
    )
}

fn global_reference(id: &str) -> Value {
    json!({"@type":"flow data set","@refObjectId":id,"@version":VERSION,
        "@uri":format!("../flows/{id}_{VERSION}.xml"),
        "common:shortDescription":[{"@xml:lang":"en","#text":"Test flow"}]})
}

fn exchange(id: &str, flow: &Value, patch: Value) -> Value {
    extend(
        json!({"id":id,"pointer":format!("/processDataSet/exchanges/exchange/{id}"),
        "flow":flow,"flowReference":global_reference(flow["subject"]["id"].as_str().unwrap()),
        "direction":"Output","resultingAmount":"1"}),
        patch,
    )
}

fn process(exchanges: Vec<Value>, patch: Value) -> Value {
    extend(
        json!({"subject":subject("process", "proc-test"),"referenceId":"0","exchanges":Value::Array(exchanges)}),
        patch,
    )
}

fn analyze(input: &Value) -> Value {
    let original = input.clone();
    let report = analyze_inventory_triage(input).expect("valid normalized evidence");
    assert_eq!(input, &original, "analysis must not mutate input");
    assert_eq!(report["contract"], INVENTORY_TRIAGE_CONTRACT);
    assert_eq!(report["subject"], input["subject"]);
    report
}

fn analyze_raw(input: &Value) -> Value {
    let original = input.clone();
    let report = analyze_tidas_inventory_triage(input).expect("valid raw options");
    assert_eq!(
        input, &original,
        "adapter must not mutate documents or references"
    );
    assert_eq!(report["contract"], INVENTORY_TRIAGE_CONTRACT);
    report
}

fn finding<'a>(report: &'a Value, rule: &str) -> &'a Value {
    report["findings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|finding| finding["rule"] == rule)
        .unwrap_or_else(|| panic!("missing {rule}: {report}"))
}

fn has_rule(report: &Value, rule: &str) -> bool {
    report["findings"]
        .as_array()
        .unwrap()
        .iter()
        .any(|finding| finding["rule"] == rule)
}

fn replacements(finding: &Value) -> Vec<Value> {
    finding["operations"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|operation| operation["op"] == "replace")
        .cloned()
        .collect()
}

fn assert_review(report: &Value, rule: &str) {
    assert_eq!(report["state"], "review_required", "{report}");
    let finding = finding(report, rule);
    assert_eq!(finding["state"], "review_required");
    assert_eq!(finding["operations"], json!([]));
}

#[test]
fn healthy_inventory_and_reference_policy_matrix() {
    assert_eq!(INVENTORY_TRIAGE_CONTRACT, "inventory_triage.v1");
    let product = flow(PRODUCT, json!({}));
    let healthy = process(vec![exchange("0", &product, json!({}))], json!({}));
    assert_eq!(analyze(&healthy)["findings"], json!([]));
    assert_eq!(analyze(&healthy)["state"], "pass");
    let absent = analyze(&process(vec![], json!({"referenceId":null})));
    assert_eq!(absent["state"], "advisory_log");
    assert_eq!(
        finding(&absent, "reference_unresolved")["evidence"]["exchange_ids"],
        json!([])
    );
    for patch in [
        json!({"referenceAmbiguous":true}),
        json!({"referenceId":"missing"}),
    ] {
        let report = analyze(&extend(healthy.clone(), patch.clone()));
        if patch["referenceAmbiguous"] == true {
            assert_review(&report, "reference_unresolved");
        } else {
            assert_eq!(report["state"], "advisory_log");
        }
    }
    let duplicate = process(
        vec![
            exchange("0", &product, json!({})),
            exchange("0", &product, json!({})),
        ],
        json!({}),
    );
    assert_review(&analyze(&duplicate), "reference_unresolved");
    for (kind, direction, rule) in [
        ("Elementary", "Output", "elementary_reference_policy"),
        ("Product", "Input", "reference_direction_conflict"),
        ("Waste", "Output", "reference_direction_conflict"),
    ] {
        let candidate = flow(PRODUCT, json!({"type":kind}));
        let report = analyze(&process(
            vec![exchange("0", &candidate, json!({"direction":direction}))],
            json!({}),
        ));
        assert_review(&report, rule);
        assert_eq!(
            finding(&report, rule)["evidence"]["reference_exchange"],
            "0"
        );
    }
    let waste = flow(WASTE, json!({"type":"Waste"}));
    assert_eq!(
        analyze(&process(
            vec![exchange("0", &waste, json!({"direction":"Input"}))],
            json!({})
        ))["state"],
        "pass"
    );
    assert_eq!(
        analyze(&process(vec![], json!({"referenceMode":"non_flow"})))["state"],
        "pass"
    );
}

#[test]
fn freight_exact_decimal_scaling_and_authoring_guards() {
    let freight = flow(PRODUCT, json!({"unit":"kg*km"}));
    let base = process(
        vec![exchange(
            "0",
            &freight,
            json!({"meanAmount":"1.0","resultingAmount":"1e0"}),
        )],
        json!({"authoredBasis":"1 t*km"}),
    );
    let report = analyze(&base);
    assert_eq!(report["state"], "deterministic_fix_hint");
    let ops = replacements(finding(&report, "freight_reference_scale"));
    assert_eq!(ops.len(), 2);
    assert!(ops.iter().all(|operation| operation["value"] == "1000"));
    for basis in ["0.1 t*km", "-1 t*km", "2.5 t*km", "11 t*km", "1 kg*km"] {
        assert_eq!(
            analyze(&extend(base.clone(), json!({"authoredBasis":basis})))["state"],
            "pass",
            "{basis}"
        );
    }
    for amount in ["1.00000000000000001", "0.99999999999999999", "1junk"] {
        let input = process(
            vec![exchange("0", &freight, json!({"resultingAmount":amount}))],
            json!({"authoredBasis":"1 t*km"}),
        );
        assert!(
            !has_rule(&analyze(&input), "freight_reference_scale"),
            "{amount}"
        );
    }
    for patch in [
        json!({"meanAmount":"1","resultingAmount":"2"}),
        json!({"meanAmount":"2","resultingAmount":"1"}),
        json!({"referenceToVariable":"x"}),
        json!({"rawAmountInvalid":true}),
    ] {
        let report = analyze(&process(
            vec![exchange("0", &freight, patch)],
            json!({"authoredBasis":"1 t*km"}),
        ));
        assert_review(&report, "freight_reference_scale");
    }
    assert_review(
        &analyze(&extend(
            base.clone(),
            json!({"authoredBasis":"1 t*km or per kg*km"}),
        )),
        "freight_reference_scale",
    );
    let mut caller = base;
    let emitted = analyze(&caller);
    caller["exchanges"][0]["flowReference"]["@version"] = json!("02.00.000");
    let operation = finding(&emitted, "freight_reference_scale")["operations"]
        .as_array()
        .unwrap()
        .iter()
        .find(|operation| {
            operation["path"]
                .as_str()
                .unwrap()
                .ends_with("/referenceToFlowDataSet")
        })
        .unwrap();
    assert_eq!(operation["value"]["@version"], VERSION);
}

fn count_reference() -> Value {
    json!({"@type":"flow property data set","@refObjectId":"01846770-4cfe-4a25-8ad9-919d8d378345",
        "@version":VERSION,"@uri":"../flowproperties/01846770-4cfe-4a25-8ad9-919d8d378345_01.00.000.xml",
        "common:shortDescription":[{"@xml:lang":"en","#text":"Number of items"}]})
}

fn toxicity_flow() -> Value {
    flow(
        PRODUCT,
        json!({"unit":"Item(s)","property":{"name":"Freshwater ecotoxicity (CTUe)","unit":"CTUe",
        "pointer":"/flowDataSet/flowProperties/flowProperty/0/referenceToFlowPropertyDataSet",
        "value":{"@type":"flow property data set","@refObjectId":FP_MASS,"@version":VERSION}}}),
    )
}

#[test]
fn impact_property_count_repair_and_unicode_dimensional_guards() {
    let tox = toxicity_flow();
    let base = json!({"subject":tox["subject"],"flow":tox,"numberOfItems":count_reference()});
    let report = analyze(&base);
    assert_eq!(report["state"], "deterministic_fix_hint");
    assert_eq!(
        replacements(finding(&report, "technosphere_impact_property"))[0]["value"],
        count_reference()
    );
    for comment in [
        "1m2kg",
        "1cm3litres",
        "5 m³",
        "5 m²",
        "5 g",
        "2.5 L",
        "[tg_io_uom_tag=m3]",
        "[tg_io_uom_tag=km]",
        "[tg_io_uom_tag=GJ]",
        "[tg_io_uom_tag=kg*km]",
        "[tg_io_uom_tag=m^3]",
        "[tg_io_uom_tag=kg ]",
        "[tg_io_uom_tag=]",
        "İİİ [tg_io_uom_tag=kg] p",
    ] {
        let input = extend(
            base.clone(),
            json!({"otherFlowUses":[exchange("9",&tox,json!({"direction":"Input","comment":comment}))]}),
        );
        assert_review(&analyze(&input), "technosphere_impact_property");
    }
    for comment in ["[tg_io_uom_tag=Item(s)]", "İ [tg_io_uom_tag=Item(s)]"] {
        assert_eq!(
            analyze(&extend(
                base.clone(),
                json!({"otherFlowUses":[exchange("9",&tox,json!({"comment":comment}))]})
            ))["state"],
            "deterministic_fix_hint"
        );
    }
    let conflict = extend(tox.clone(), json!({"dimensionalConflict":true}));
    let clean = exchange("0", &tox, json!({}));
    let flagged = exchange("1", &conflict, json!({"direction":"Input"}));
    for rows in [vec![clean.clone(), flagged.clone()], vec![flagged, clean]] {
        assert_review(
            &analyze(&process(rows, json!({"numberOfItems":count_reference()}))),
            "technosphere_impact_property",
        );
    }
    let no_target = json!({"subject":tox["subject"],"flow":tox});
    assert_review(&analyze(&no_target), "technosphere_impact_property");
    let elementary = extend(tox, json!({"type":"Elementary"}));
    assert_eq!(
        analyze(&json!({"subject":elementary["subject"],"flow":elementary}))["state"],
        "pass"
    );
}

#[test]
fn isotope_mass_and_reagent_interfaces_require_review_without_conversion() {
    for (unit, name, property_unit) in [("kg", "Radioactivity", "Bq"), ("Bq", "Mass", "kg")] {
        let radioactive = flow(
            PRODUCT,
            json!({"unit":unit,"property":{"name":name,"unit":property_unit}}),
        );
        assert_review(
            &analyze(&json!({"subject":radioactive["subject"],"flow":radioactive})),
            "isotope_mass_mismatch",
        );
    }
    for (unit, comment) in [("kg", "Release of 3 Bq"), ("Bq", "Release of 3 kg")] {
        let isotope = flow(
            WATER,
            json!({"type":"Elementary","unit":unit,"name":"Uranium-235"}),
        );
        let report = analyze(&process(
            vec![
                exchange("0", &flow(PRODUCT, json!({})), json!({})),
                exchange("1", &isotope, json!({"comment":comment})),
            ],
            json!({}),
        ));
        assert_review(&report, "isotope_mass_mismatch");
    }
    for compartment in ["emission", "upper_air", "standard_air", "indoor_air"] {
        let reagent = flow(
            WATER,
            json!({"type":"Elementary","compartment":compartment}),
        );
        let row = exchange(
            "1",
            &reagent,
            json!({"direction":"Input","roleConflict":"reagent_on_emission"}),
        );
        assert_review(
            &analyze(&process(
                vec![exchange("0", &flow(PRODUCT, json!({})), json!({})), row],
                json!({}),
            )),
            "reagent_on_emission_interface",
        );
        let output = exchange(
            "1",
            &reagent,
            json!({"direction":"Output","roleConflict":"reagent_on_emission"}),
        );
        assert!(!has_rule(
            &analyze(&process(
                vec![exchange("0", &flow(PRODUCT, json!({})), json!({})), output],
                json!({})
            )),
            "reagent_on_emission_interface"
        ));
    }
}

fn pm_input() -> Value {
    let upper = flow(
        UPPER,
        json!({"type":"Elementary","compartment":"upper_air","particle":"PM2.5"}),
    );
    let standard = flow(
        STANDARD,
        json!({"type":"Elementary","compartment":"standard_air","particle":"PM2.5"}),
    );
    process(
        vec![
            exchange("0", &flow(PRODUCT, json!({})), json!({})),
            exchange(
                "1",
                &upper,
                json!({"comment":"Ground-level stack emission"}),
            ),
        ],
        json!({"activity":"ground","standardAir":[{"flow":standard,"reference":global_reference(STANDARD)}]}),
    )
}

#[test]
fn particulate_mapping_is_unique_unoccupied_ground_only() {
    let base = pm_input();
    let report = analyze(&base);
    assert_eq!(report["state"], "deterministic_fix_hint");
    assert_eq!(
        replacements(finding(&report, "ground_particulate_compartment"))[0]["value"],
        global_reference(STANDARD)
    );
    assert_eq!(
        analyze(&extend(base.clone(), json!({"activity":"aviation"})))["state"],
        "pass"
    );
    for patch in [
        json!({"comment":"Uncertain whether released to air or captured"}),
        json!({"releaseContext":"uncertain"}),
        json!({"comment":"no release location"}),
    ] {
        let mut input = base.clone();
        input["exchanges"][1] = extend(input["exchanges"][1].clone(), patch);
        assert_review(&analyze(&input), "ground_particulate_compartment");
    }
    for patch in [
        json!({"standardAir":[]}),
        json!({"occupiedOutputFlowKeys":[format!("{STANDARD}@{VERSION}")]}),
    ] {
        assert_review(
            &analyze(&extend(base.clone(), patch)),
            "ground_particulate_compartment",
        );
    }
    let mut competing = base.clone();
    let mut second = competing["exchanges"][1].clone();
    second["id"] = json!("2");
    second["flow"]["subject"]["id"] = json!("77777777-7777-4777-8777-777777777777");
    competing["exchanges"].as_array_mut().unwrap().push(second);
    let report = analyze(&competing);
    assert_eq!(report["findings"].as_array().unwrap().len(), 2);
    assert!(
        report["findings"]
            .as_array()
            .unwrap()
            .iter()
            .all(|f| f["state"] == "review_required" && f["operations"] == json!([]))
    );
    let mut two_targets = base.clone();
    let extra = two_targets["standardAir"][0].clone();
    two_targets["standardAir"]
        .as_array_mut()
        .unwrap()
        .push(extra);
    assert_review(&analyze(&two_targets), "ground_particulate_compartment");
}

fn land_input() -> Value {
    let from = flow(
        "f-from",
        json!({"type":"Elementary","unit":"m2","compartment":"land_transformation","land":"From"}),
    );
    let to = flow(
        "f-to",
        json!({"type":"Elementary","unit":"m2","compartment":"land_transformation","land":"To","characterizedDirection":"Output"}),
    );
    process(
        vec![
            exchange("0", &flow(PRODUCT, json!({})), json!({})),
            exchange(
                "1",
                &from,
                json!({"direction":"Input","resultingAmount":"10"}),
            ),
            exchange(
                "2",
                &to,
                json!({"direction":"Input","resultingAmount":"10.0"}),
            ),
        ],
        json!({}),
    )
}

#[test]
fn land_pairs_are_reciprocal_exact_and_non_bidirectional() {
    let base = land_input();
    let report = analyze(&base);
    assert_eq!(report["state"], "deterministic_fix_hint");
    let f = finding(&report, "land_destination_direction");
    assert_eq!(f["evidence"]["exchange_ids"], json!(["2", "1"]));
    assert_eq!(
        replacements(f),
        vec![
            json!({"op":"replace","path":"/processDataSet/exchanges/exchange/2/exchangeDirection","value":"Output"})
        ]
    );
    let mut big = base.clone();
    big["exchanges"][1]["resultingAmount"] = json!("9007199254740993.00000000000000001");
    big["exchanges"][2]["resultingAmount"] = json!("900719925474099300000000000000001e-17");
    assert_eq!(analyze(&big)["state"], "deterministic_fix_hint");
    big["exchanges"][2]["resultingAmount"] = json!("9007199254740993.00000000000000002");
    assert_eq!(analyze(&big)["state"], "pass");
    for index in [1, 2] {
        let mut many = base.clone();
        let mut extra = many["exchanges"][index].clone();
        extra["id"] = json!("3");
        extra["flow"]["subject"]["id"] = json!("extra-land");
        many["exchanges"].as_array_mut().unwrap().push(extra);
        assert_review(&analyze(&many), "land_destination_direction");
    }
    let mut bidirectional = base.clone();
    let mut same = bidirectional["exchanges"][2].clone();
    same["id"] = json!("3");
    same["direction"] = json!("Output");
    bidirectional["exchanges"]
        .as_array_mut()
        .unwrap()
        .push(same);
    assert_eq!(analyze(&bidirectional)["state"], "pass");
    for amount in ["-10", "0", "10oops"] {
        let mut input = base.clone();
        input["exchanges"][2]["resultingAmount"] = json!(amount);
        assert_eq!(analyze(&input)["state"], "pass");
    }
}

fn water_input(protected: bool) -> Value {
    let product = flow(PRODUCT, json!({"name":"Aqueous product"}));
    let water = flow(
        WATER,
        json!({"type":"Elementary","unit":"m3","name":"Water, river","liquid":"freshwater"}),
    );
    let waste = flow(
        WASTE,
        json!({"type":"Waste","name":"Wastewater","liquid":"effluent"}),
    );
    let mut input = process(
        vec![
            exchange("0", &product, json!({})),
            exchange(
                "1",
                &water,
                json!({"direction":"Input","meanAmount":"1.5","resultingAmount":"1.5"}),
            ),
            exchange("2", &waste, json!({"resultingAmount":"0.5"})),
        ],
        json!({}),
    );
    if protected {
        input["contextPreimages"] = json!([
            {"op":"test","path":"/processDataSet/processInformation/dataSetInformation/common:UUID","value":"proc-test"},
            {"op":"test","path":"/processDataSet/administrativeInformation/publicationAndOwnership/common:dataSetVersion","value":VERSION},
            {"op":"test","path":"/processDataSet/processInformation/quantitativeReference","value":{"@type":"Reference flow(s)","referenceToReferenceFlow":"0"}}]);
        input["waterClosurePreimages"] =
            json!([{"op":"test","path":"/processDataSet/exchanges/exchange","value":[]}]);
    }
    input
}

#[test]
fn water_scale_requires_complete_context_and_exact_decimal_preservation() {
    let base = water_input(true);
    let report = analyze(&base);
    assert_eq!(report["state"], "deterministic_fix_hint");
    let f = finding(&report, "water_intake_scale");
    assert_eq!(
        f["evidence"]["structured"],
        json!({"density_kg_per_m3":1000,"recorded_freshwater_m3":"1.5","closure_kg":"1.5","proposed_freshwater_m3":"0.0015"})
    );
    assert_eq!(
        replacements(f)
            .iter()
            .map(|op| op["value"].clone())
            .collect::<Vec<_>>(),
        vec![json!("0.0015"), json!("0.0015")]
    );
    assert_review(&analyze(&water_input(false)), "water_intake_scale");
    for patch in [
        json!({"duplicateExchangeIds":["1"]}),
        json!({"waterClosurePreimageIncomplete":true}),
        json!({"waterClosurePreimages":[]}),
        json!({"subject":subject("process","unknown")}),
    ] {
        assert_review(&analyze(&extend(base.clone(), patch)), "water_intake_scale");
    }
    for removed in 0..3 {
        let mut input = base.clone();
        input["contextPreimages"]
            .as_array_mut()
            .unwrap()
            .remove(removed);
        assert_review(&analyze(&input), "water_intake_scale");
    }
    let mut exact = base.clone();
    exact["exchanges"][1]["meanAmount"] = json!("1.50000000000000000000000000000000000001");
    exact["exchanges"][1]["resultingAmount"] = exact["exchanges"][1]["meanAmount"].clone();
    exact["exchanges"][2]["resultingAmount"] = json!("0.50000000000000000000000000000000000001");
    let report = analyze(&exact);
    assert_eq!(report["state"], "deterministic_fix_hint");
    assert_eq!(
        replacements(finding(&report, "water_intake_scale"))[0]["value"],
        "0.00150000000000000000000000000000000000001"
    );
    exact["exchanges"][1]["meanAmount"] = json!("1.50000000001");
    exact["exchanges"][1]["resultingAmount"] = json!("1.50000000001");
    exact["exchanges"][2]["resultingAmount"] = json!("0.5");
    assert_review(&analyze(&exact), "water_intake_scale");
}

#[test]
fn water_unsafe_numbers_conflicts_variables_and_malformed_amounts_block_repairs() {
    let base = water_input(true);
    for (index, patch) in [
        (
            1,
            json!({"meanAmount":1.500_000_000_000_000_4,"resultingAmount":"1.5000000000000004"}),
        ),
        (1, json!({"meanAmount":"1.5","resultingAmount":"2"})),
        (1, json!({"referenceToVariable":"water_param"})),
        (1, json!({"rawAmountInvalid":true})),
        (1, json!({"meanAmount":"-1.5","resultingAmount":"-1.5"})),
        (0, json!({"meanAmount":"1","resultingAmount":"2"})),
        (2, json!({"resultingAmount":"-0.5"})),
    ] {
        let mut input = base.clone();
        input["exchanges"][index] = extend(input["exchanges"][index].clone(), patch);
        let report = analyze(&input);
        assert_eq!(report["state"], "review_required", "{report}");
        assert!(
            report["findings"]
                .as_array()
                .unwrap()
                .iter()
                .all(|f| f["operations"] == json!([]))
        );
    }
    for index in 0..3 {
        let mut input = base.clone();
        input["exchanges"][index]
            .as_object_mut()
            .unwrap()
            .remove("meanAmount");
        input["exchanges"][index]["resultingAmount"] = json!(9_007_199_254_740_992_u64);
        let report = analyze(&input);
        assert_eq!(report["state"], "review_required");
        assert!(
            !report["findings"]
                .as_array()
                .unwrap()
                .iter()
                .any(|f| f["state"] == "deterministic_fix_hint")
        );
    }
}

#[test]
fn water_isolation_distinguishes_material_and_ancillary_inputs() {
    for (unit, expected) in [("kg", false), ("kWh", true)] {
        let mut input = water_input(true);
        let extra = flow("extra", json!({"unit":unit}));
        input["exchanges"].as_array_mut().unwrap().push(exchange(
            "3",
            &extra,
            json!({"direction":"Input"}),
        ));
        assert_eq!(has_rule(&analyze(&input), "water_intake_scale"), expected);
    }
    let mut unresolved = water_input(true);
    unresolved["hasUnresolvedExchanges"] = json!(true);
    assert!(!has_rule(&analyze(&unresolved), "water_intake_scale"));
    let mut numeric = water_input(true);
    numeric["exchanges"][1]["meanAmount"] = json!(1.5);
    numeric["exchanges"][1]["resultingAmount"] = json!(1.5);
    let report = analyze(&numeric);
    assert_eq!(report["state"], "deterministic_fix_hint");
    assert_eq!(
        replacements(finding(&report, "water_intake_scale"))[0]["value"],
        json!(0.0015)
    );
}

fn unclosed_water() -> Value {
    let mut input = water_input(false);
    input["exchanges"].as_array_mut().unwrap().pop();
    input["exchanges"][1]["meanAmount"] = json!("5");
    input["exchanges"][1]["resultingAmount"] = json!("5");
    input
}

#[test]
fn water_boundary_allowlist_does_not_hide_invalid_liquid_quantities() {
    assert_review(&analyze(&unclosed_water()), "water_intake_unclosed");
    for boundary in [
        "seawater",
        "biological_growth",
        "brine",
        "concentration",
        "refining",
        "high_purity",
        "high_energy",
    ] {
        let mut input = extend(unclosed_water(), json!({"boundary":boundary}));
        assert_eq!(analyze(&input)["state"], "pass", "{boundary}");
        input["exchanges"][1]["meanAmount"] = json!("-5");
        input["exchanges"][1]["resultingAmount"] = json!("-5");
        assert_review(&analyze(&input), "water_intake_unclosed");
    }
    for basis in [
        "Seawater desalination plant",
        "Yeast fermentation process",
        "Algae cultivation pond",
        "Ore concentration stage",
        "Crude oil refining unit",
    ] {
        assert_eq!(
            analyze(&extend(unclosed_water(), json!({"authoredBasis":basis})))["state"],
            "pass",
            "{basis}"
        );
        assert_eq!(
            analyze(&extend(unclosed_water(), json!({"processName":basis})))["state"],
            "pass",
            "{basis}"
        );
    }
    for (unit, amount, expected) in [
        ("m3", "10", "pass"),
        ("MJ", "10", "review_required"),
        ("m3", "-2", "review_required"),
    ] {
        let mut input = unclosed_water();
        let sea = flow(
            "sea",
            json!({"type":"Elementary","unit":unit,"liquid":"seawater"}),
        );
        input["exchanges"].as_array_mut().unwrap().push(exchange(
            "3",
            &sea,
            json!({"direction":"Input","resultingAmount":amount}),
        ));
        assert_eq!(analyze(&input)["state"], expected);
    }
}

#[test]
fn water_outlet_units_threshold_and_duplicate_outlet_ids() {
    for (unit, amount) in [
        ("kg", "4500"),
        ("m3", "4.5"),
        ("t", "4.5"),
        ("L", "4500"),
        ("g", "4500000"),
    ] {
        let mut input = unclosed_water();
        let outlet = flow(
            WASTE,
            json!({"type":"Waste","unit":unit,"liquid":"effluent"}),
        );
        input["exchanges"].as_array_mut().unwrap().push(exchange(
            "2",
            &outlet,
            json!({"resultingAmount":amount}),
        ));
        assert_eq!(analyze(&input)["state"], "pass", "outlet {unit}");
    }
    for (amount, state) in [
        ("1", "pass"),
        ("1.000000000000000000000000001", "review_required"),
    ] {
        let mut input = unclosed_water();
        input["exchanges"][1]["meanAmount"] = json!(amount);
        input["exchanges"][1]["resultingAmount"] = json!(amount);
        assert_eq!(analyze(&input)["state"], state);
    }
    let mut unsupported = unclosed_water();
    let outlet = flow(
        WASTE,
        json!({"type":"Waste","unit":"MJ","liquid":"effluent"}),
    );
    unsupported["exchanges"]
        .as_array_mut()
        .unwrap()
        .push(exchange("2", &outlet, json!({"resultingAmount":"5000"})));
    assert_review(&analyze(&unsupported), "water_intake_unclosed");
    let mut duplicate = unclosed_water();
    let outlet = flow(WASTE, json!({"type":"Waste","liquid":"effluent"}));
    for _ in 0..2 {
        duplicate["exchanges"]
            .as_array_mut()
            .unwrap()
            .push(exchange("2", &outlet, json!({"resultingAmount":"2500"})));
    }
    assert_review(&analyze(&duplicate), "water_intake_unclosed");
}

#[test]
fn apply_reports_every_rejection_reason_and_remains_atomic() {
    let document = json!({"a":{"b":"1"},"arr":[1,2],"a/b":{"~key":7}});
    let cases = [
        (vec![], "empty_operations", -1, ""),
        (
            vec![json!({"op":"add","path":"/a/b","value":2})],
            "unsupported_operation",
            0,
            "/a/b",
        ),
        (
            vec![json!({"op":"test","path":"a/b","value":"1"})],
            "invalid_pointer",
            0,
            "a/b",
        ),
        (
            vec![json!({"op":"test","path":"/a/~2","value":null})],
            "invalid_pointer",
            0,
            "/a/~2",
        ),
        (
            vec![json!({"op":"test","path":"/missing","value":null})],
            "path_missing",
            0,
            "/missing",
        ),
        (
            vec![json!({"op":"test","path":"/a/b","value":1})],
            "preimage_mismatch",
            0,
            "/a/b",
        ),
        (
            vec![json!({"op":"replace","path":"/a/b","value":"1000"})],
            "missing_preimage",
            0,
            "/a/b",
        ),
        (
            vec![
                json!({"op":"test","path":"/a/b","value":"1"}),
                json!({"op":"replace","path":"/arr/0","value":4}),
            ],
            "missing_preimage",
            1,
            "/arr/0",
        ),
    ];
    for (ops, reason, index, path) in cases {
        let original = document.clone();
        assert_eq!(
            apply_inventory_triage_operations(&document, &ops),
            json!({"applied":false,"reason":reason,"failedOperationIndex":index,"path":path})
        );
        assert_eq!(document, original);
    }
    let ops = vec![
        json!({"op":"test","path":"/a/b","value":"1"}),
        json!({"op":"replace","path":"/a/b","value":"2"}),
        json!({"op":"test","path":"/a/b","value":"1"}),
    ];
    assert_eq!(
        apply_inventory_triage_operations(&document, &ops)["reason"],
        "preimage_mismatch"
    );
    assert_eq!(document["a"]["b"], "1");
    let missing_after_replace = vec![
        json!({"op":"test","path":"/a","value":{"b":"1"}}),
        json!({"op":"replace","path":"/a","value":{}}),
        json!({"op":"replace","path":"/a/b","value":"2"}),
    ];
    assert_eq!(
        apply_inventory_triage_operations(&document, &missing_after_replace)["reason"],
        "path_missing"
    );
}

#[test]
fn apply_pointer_security_escaping_arrays_and_ancestor_preimages() {
    let doc = json!({"a":{"b":"1"},"arr":[1,2],"a/b":{"~key":7},"":9});
    for path in [
        "",
        "/constructor",
        "/a/__proto__",
        "/prototype",
        "/a/~",
        "/a/~3",
    ] {
        let ops = [json!({"op":"test","path":path,"value":null})];
        assert_eq!(
            apply_inventory_triage_operations(&doc, &ops)["reason"],
            "invalid_pointer",
            "{path}"
        );
    }
    for path in ["/arr/01", "/arr/-1", "/arr/-", "/arr/2", "/a/b/child"] {
        let ops = [json!({"op":"test","path":path,"value":null})];
        assert_eq!(
            apply_inventory_triage_operations(&doc, &ops)["reason"],
            "path_missing",
            "{path}"
        );
    }
    let ops = [
        json!({"op":"test","path":"/a","value":{"b":"1"}}),
        json!({"op":"replace","path":"/a/b","value":"1000"}),
        json!({"op":"test","path":"/arr","value":[1,2]}),
        json!({"op":"replace","path":"/arr/0","value":3}),
        json!({"op":"test","path":"/a~1b/~0key","value":7}),
        json!({"op":"replace","path":"/a~1b/~0key","value":8}),
    ];
    let result = apply_inventory_triage_operations(&doc, &ops);
    assert_eq!(result["applied"], true);
    assert_eq!(result["appliedOperations"], 3);
    assert_eq!(
        result["document"],
        json!({"a":{"b":"1000"},"arr":[3,2],"a/b":{"~key":8},"":9})
    );
    assert_eq!(doc["arr"], json!([1, 2]));
    let drift = json!({"a":{"b":"1","referenceToVariable":"x"}});
    assert_eq!(
        apply_inventory_triage_operations(&drift, &ops)["reason"],
        "preimage_mismatch"
    );
    let reverse = [
        json!({"op":"replace","path":"/a/b","value":"2"}),
        json!({"op":"test","path":"/a/b","value":"1"}),
    ];
    assert_eq!(
        apply_inventory_triage_operations(&doc, &reverse)["reason"],
        "missing_preimage"
    );
}

fn unit_group(id: &str, unit: &str) -> Value {
    json!({"unitGroupDataSet":{"unitGroupInformation":{"dataSetInformation":{"common:UUID":id},
        "quantitativeReference":{"referenceToReferenceUnit":"0"}},
        "administrativeInformation":{"publicationAndOwnership":{"common:dataSetVersion":VERSION}},
        "units":{"unit":[{"@dataSetInternalID":"0","name":unit,"meanValue":"1"}]}}})
}

fn property(id: &str, name: &str, unit_group_id: &str) -> Value {
    json!({"flowPropertyDataSet":{"flowPropertiesInformation":{"dataSetInformation":{"common:UUID":id,
        "common:name":[{"@xml:lang":"en","#text":name}]},"quantitativeReference":{
        "referenceToReferenceUnitGroup":[{"@refObjectId":unit_group_id,"@version":VERSION}]}},
        "administrativeInformation":{"publicationAndOwnership":{"common:dataSetVersion":VERSION}}}})
}

fn raw_flow(id: &str, name: &str, kind: &str, property_id: &str, category: &str) -> Value {
    json!({"flowDataSet":{"flowInformation":{"dataSetInformation":{"common:UUID":id,
        "name":{"baseName":[{"@xml:lang":"en","#text":name},{"@xml:lang":"zh","#text":format!("{name}（中文）")}]},
        "classificationInformation":{"common:elementaryFlowCategorization":{"common:category":[{"@level":"0","#text":category}]}}},
        "quantitativeReference":{"referenceToReferenceFlowProperty":"0"}},
        "modellingAndValidation":{"LCIMethod":{"typeOfDataSet":kind}},
        "administrativeInformation":{"publicationAndOwnership":{"common:dataSetVersion":VERSION}},
        "flowProperties":{"flowProperty":[{"@dataSetInternalID":"0","meanValue":"1",
            "referenceToFlowPropertyDataSet":[{"@type":"flow property data set","@refObjectId":property_id,"@version":VERSION}]}]}}})
}

fn raw_exchange(id: Value, flow_id: &str, direction: &str, amount: &str) -> Value {
    let mut row = json!({"exchangeDirection":direction,"resultingAmount":amount,"referenceToFlowDataSet":global_reference(flow_id)});
    row["@dataSetInternalID"] = id;
    row
}

fn raw_process(rows: Vec<Value>) -> Value {
    json!({"processDataSet":{"processInformation":{"dataSetInformation":{"common:UUID":"12121212-1212-4212-8212-121212121212",
        "name":{"baseName":[{"@xml:lang":"en","#text":"Aqueous mixing"}]}},
        "quantitativeReference":{"@type":"Reference flow(s)","referenceToReferenceFlow":["0"]}},
        "administrativeInformation":{"publicationAndOwnership":{"common:dataSetVersion":VERSION}},"exchanges":{"exchange":Value::Array(rows)}}})
}

fn raw_water_options() -> Value {
    json!({"document":raw_process(vec![raw_exchange(json!(0),PRODUCT,"Output","1"),raw_exchange(json!("1"),WATER,"Input","1.5"),raw_exchange(json!("2"),WASTE,"Output","0.5")]),
        "referenceDocuments":[unit_group(UG_MASS,"kg"),unit_group(UG_VOLUME,"m3"),property(FP_MASS,"Mass",UG_MASS),property(FP_VOLUME,"Volume",UG_VOLUME),
            raw_flow(PRODUCT,"Aqueous product","Product flow",FP_MASS,"Products"),raw_flow(WATER,"Water, river","Elementary flow",FP_VOLUME,"Resources"),
            raw_flow(WASTE,"Wastewater","Waste flow",FP_MASS,"Waste")]})
}

fn apply_finding(document: &Value, finding: &Value) -> Value {
    apply_inventory_triage_operations(document, finding["operations"].as_array().unwrap())
}

#[test]
fn raw_water_extraction_generates_applicable_preimages_and_rejects_every_stale_context() {
    let options = raw_water_options();
    let report = analyze_raw(&options);
    assert_eq!(report["state"], "deterministic_fix_hint");
    let f = finding(&report, "water_intake_scale");
    let applied = apply_finding(&options["document"], f);
    assert_eq!(applied["applied"], true, "{applied}");
    assert_eq!(
        applied["document"]["processDataSet"]["exchanges"]["exchange"][1]["resultingAmount"],
        "0.0015"
    );
    assert_eq!(
        options["document"]["processDataSet"]["exchanges"]["exchange"][1]["resultingAmount"],
        "1.5"
    );
    for (path, value) in [
        (
            "/processDataSet/processInformation/dataSetInformation/common:UUID",
            json!("changed"),
        ),
        (
            "/processDataSet/administrativeInformation/publicationAndOwnership/common:dataSetVersion",
            json!("02.00.000"),
        ),
        (
            "/processDataSet/processInformation/quantitativeReference/@type",
            json!("Production period"),
        ),
        (
            "/processDataSet/exchanges/exchange/0/resultingAmount",
            json!("2"),
        ),
        (
            "/processDataSet/exchanges/exchange/2/resultingAmount",
            json!("1"),
        ),
    ] {
        let mut drifted = options["document"].clone();
        *drifted.pointer_mut(path).unwrap() = value;
        assert_eq!(
            apply_finding(&drifted, f)["reason"],
            "preimage_mismatch",
            "{path}"
        );
    }
    let mut added = options["document"].clone();
    added["processDataSet"]["exchanges"]["exchange"]
        .as_array_mut()
        .unwrap()
        .push(raw_exchange(json!("3"), PRODUCT, "Input", "1"));
    assert_eq!(apply_finding(&added, f)["reason"], "preimage_mismatch");
    let mut variable = options["document"].clone();
    variable["processDataSet"]["exchanges"]["exchange"][1]["referenceToVariable"] = json!("x");
    assert_eq!(apply_finding(&variable, f)["reason"], "preimage_mismatch");
}

#[test]
fn raw_reference_resolution_conflicts_missing_versions_and_duplicate_ids() {
    let base = raw_water_options();
    let mut missing = base.clone();
    missing["referenceDocuments"]
        .as_array_mut()
        .unwrap()
        .retain(|doc| {
            doc["flowDataSet"]["flowInformation"]["dataSetInformation"]["common:UUID"] != WATER
        });
    assert!(has_rule(
        &analyze_raw(&missing),
        "reference_evidence_unresolved"
    ));
    assert!(!has_rule(&analyze_raw(&missing), "water_intake_scale"));
    let mut wrong_version = base.clone();
    wrong_version["document"]["processDataSet"]["exchanges"]["exchange"][1]["referenceToFlowDataSet"]
        ["@version"] = json!("02.00.000");
    assert!(has_rule(
        &analyze_raw(&wrong_version),
        "reference_evidence_unresolved"
    ));
    let mut conflict = base.clone();
    let mut other = conflict["referenceDocuments"][4].clone();
    other["flowDataSet"]["modellingAndValidation"]["LCIMethod"]["typeOfDataSet"] =
        json!("Waste flow");
    conflict["referenceDocuments"]
        .as_array_mut()
        .unwrap()
        .push(other);
    assert_review(&analyze_raw(&conflict), "reference_evidence_unresolved");
    let mut identical = base.clone();
    let duplicate = identical["referenceDocuments"][4].clone();
    identical["referenceDocuments"]
        .as_array_mut()
        .unwrap()
        .push(duplicate);
    assert_eq!(analyze_raw(&identical)["state"], "deterministic_fix_hint");
    let mut duplicate_id = base.clone();
    duplicate_id["document"]["processDataSet"]["exchanges"]["exchange"]
        .as_array_mut()
        .unwrap()
        .push(raw_exchange(json!("0"), "missing", "Output", "1"));
    assert_review(&analyze_raw(&duplicate_id), "reference_unresolved");
    let mut ambiguous = base.clone();
    ambiguous["document"]["processDataSet"]["exchanges"]["exchange"][1]["referenceToFlowDataSet"] =
        json!([global_reference(WATER), global_reference(WASTE)]);
    assert_review(&analyze_raw(&ambiguous), "reference_evidence_unresolved");
    for index in [0, 2] {
        let mut conflicting_dependency = base.clone();
        let mut other = conflicting_dependency["referenceDocuments"][index].clone();
        other["extra"] = json!(true);
        conflicting_dependency["referenceDocuments"]
            .as_array_mut()
            .unwrap()
            .push(other);
        assert_review(
            &analyze_raw(&conflicting_dependency),
            "reference_evidence_unresolved",
        );
    }
}

#[test]
fn raw_water_excludes_saline_solid_service_flows_and_reads_process_boundary_name() {
    let base = raw_water_options();
    for name in [
        "Saline groundwater",
        "Groundwater, saline",
        "Brackish groundwater",
        "Water, solid",
        "Water, saltwater",
        "Tap water distribution",
        "Steam",
    ] {
        let mut options = base.clone();
        options["referenceDocuments"][5]["flowDataSet"]["flowInformation"]["dataSetInformation"]
            ["name"]["baseName"] = json!([{"@xml:lang":"en","#text":name}]);
        assert!(
            !has_rule(&analyze_raw(&options), "water_intake_scale"),
            "{name}"
        );
    }
    for bad_type in [Value::Null, json!([])] {
        let mut options = base.clone();
        let qr = &mut options["document"]["processDataSet"]["processInformation"]["quantitativeReference"];
        if bad_type.is_null() {
            qr.as_object_mut().unwrap().remove("@type");
        } else {
            qr["@type"] = bad_type;
        }
        assert_review(&analyze_raw(&options), "water_intake_scale");
    }
    let mut boundary = base.clone();
    boundary["document"]["processDataSet"]["processInformation"]["dataSetInformation"]["name"]["baseName"] =
        json!([{"@xml:lang":"en","#text":"Yeast fermentation process"}]);
    boundary["document"]["processDataSet"]["exchanges"]["exchange"]
        .as_array_mut()
        .unwrap()
        .pop();
    boundary["document"]["processDataSet"]["exchanges"]["exchange"][1]["resultingAmount"] =
        json!("2500");
    assert_eq!(analyze_raw(&boundary)["state"], "pass");
}

fn raw_pm_options() -> Value {
    let mut upper_row = raw_exchange(json!("1"), UPPER, "Output", "0.001");
    upper_row["generalComment"] = json!([{"@xml:lang":"en","#text":"Ground-level stack emission"}]);
    json!({"document":raw_process(vec![raw_exchange(json!(0),PRODUCT,"Output","1"),upper_row]),"activity":"ground",
        "referenceDocuments":[unit_group(UG_MASS,"kg"),property(FP_MASS,"Mass",UG_MASS),raw_flow(PRODUCT,"Steel plate","Product flow",FP_MASS,"Metals"),
            raw_flow(UPPER,"Particulates, < 2.5 um","Elementary flow",FP_MASS,"Emissions to air, lower stratosphere + upper troposphere")],
        "standardAirFlowDocuments":[raw_flow(STANDARD,"Particulates, < 2.5 um","Elementary flow",FP_MASS,"Emissions to air, unspecified")]})
}

#[test]
fn raw_particulates_select_valid_standard_air_reference_preserve_names_and_array_pointer() {
    let mut options = raw_pm_options();
    let reference =
        options["document"]["processDataSet"]["exchanges"]["exchange"][1]["referenceToFlowDataSet"]
            .clone();
    options["document"]["processDataSet"]["exchanges"]["exchange"][1]["referenceToFlowDataSet"] =
        json!([reference]);
    let indoor = raw_flow(
        "eeeeeeee-eeee-4eee-8eee-eeeeeeeeeeee",
        "Particulates, < 2.5 um",
        "Elementary flow",
        FP_MASS,
        "Emissions to air, indoor",
    );
    options["standardAirFlowDocuments"]
        .as_array_mut()
        .unwrap()
        .push(indoor);
    let report = analyze_raw(&options);
    assert_eq!(report["state"], "deterministic_fix_hint");
    let f = finding(&report, "ground_particulate_compartment");
    let op = &replacements(f)[0];
    assert_eq!(
        op["path"],
        "/processDataSet/exchanges/exchange/1/referenceToFlowDataSet/0"
    );
    assert_eq!(op["value"]["@refObjectId"], STANDARD);
    assert_eq!(op["value"]["@type"], "flow data set");
    assert_eq!(
        op["value"]["@uri"],
        format!("../flows/{STANDARD}_{VERSION}.xml")
    );
    let descriptions = op["value"]["common:shortDescription"].as_array().unwrap();
    assert_eq!(
        descriptions
            .iter()
            .map(|d| d["@xml:lang"].clone())
            .collect::<Vec<_>>(),
        vec![json!("en"), json!("zh")]
    );
    assert_eq!(apply_finding(&options["document"], f)["applied"], true);
    assert_eq!(
        analyze_raw(&extend(options.clone(), json!({"activity":"aviation"})))["state"],
        "pass"
    );
    let mut stale = options["document"].clone();
    stale["processDataSet"]["exchanges"]["exchange"][1]["referenceToVariable"] = json!("x");
    assert_eq!(apply_finding(&stale, f)["reason"], "preimage_mismatch");
}

#[test]
fn raw_non_flow_qr_singletons_and_occupied_unresolved_output_guard() {
    let mut options = raw_pm_options();
    options["document"]["processDataSet"]["processInformation"]["quantitativeReference"]["@type"] =
        json!("Production period");
    assert!(!has_rule(&analyze_raw(&options), "reference_unresolved"));
    let mut singleton = raw_water_options();
    let row = singleton["document"]["processDataSet"]["exchanges"]["exchange"][0].clone();
    singleton["document"]["processDataSet"]["exchanges"]["exchange"] = row;
    assert_eq!(analyze_raw(&singleton)["state"], "pass");
    let mut occupied = raw_pm_options();
    occupied["document"]["processDataSet"]["exchanges"]["exchange"]
        .as_array_mut()
        .unwrap()
        .push(raw_exchange(json!("2"), STANDARD, "Output", "1"));
    assert_review(&analyze_raw(&occupied), "ground_particulate_compartment");
    let mut multi_qr = raw_water_options();
    multi_qr["document"]["processDataSet"]["processInformation"]["quantitativeReference"]["referenceToReferenceFlow"] =
        json!(["0", "1"]);
    assert_review(&analyze_raw(&multi_qr), "reference_unresolved");
}

#[test]
fn raw_land_direction_uses_exact_characterization_and_applies_safely() {
    let land_id = "eeeeeeee-eeee-4eee-8eee-eeeeeeeeeee1";
    let from_id = "eeeeeeee-eeee-4eee-8eee-eeeeeeeeeee2";
    let ug_area = "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaa0003";
    let fp_area = "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbb0003";
    let mut options = raw_water_options();
    options["document"] = raw_process(vec![
        raw_exchange(json!("0"), PRODUCT, "Output", "1"),
        raw_exchange(json!("1"), from_id, "Input", "10"),
        raw_exchange(json!("2"), land_id, "Input", "10.0"),
    ]);
    options["referenceDocuments"]
        .as_array_mut()
        .unwrap()
        .extend([
            unit_group(ug_area, "m2"),
            property(fp_area, "Area", ug_area),
            raw_flow(
                from_id,
                "Transformation, from forest",
                "Elementary flow",
                fp_area,
                "Land",
            ),
            raw_flow(
                land_id,
                "Transformation, to industrial land",
                "Elementary flow",
                fp_area,
                "Land",
            ),
        ]);
    let mut directions = serde_json::Map::new();
    directions.insert(format!("{land_id}@{VERSION}"), json!("Output"));
    options["characterizedDirections"] = Value::Object(directions);
    let report = analyze_raw(&options);
    assert_eq!(report["state"], "deterministic_fix_hint");
    let applied = apply_finding(
        &options["document"],
        finding(&report, "land_destination_direction"),
    );
    assert_eq!(applied["applied"], true);
    assert_eq!(
        applied["document"]["processDataSet"]["exchanges"]["exchange"][2]["exchangeDirection"],
        "Output"
    );
    options["characterizedDirections"] = json!({});
    assert_eq!(analyze_raw(&options)["state"], "pass");
}

#[test]
fn raw_standalone_flow_resolves_properties_and_protects_identity_and_type() {
    let ug_count = "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaa0004";
    let fp_toxic = "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbb0004";
    let options = json!({"document":raw_flow(PRODUCT,"Counted component","Product flow",fp_toxic,"Products"),
        "referenceDocuments":[unit_group(ug_count,"Item(s)"),property(fp_toxic,"Freshwater ecotoxicity (CTUe)",ug_count)],
        "numberOfItemsReference":count_reference()});
    let report = analyze_raw(&options);
    assert_eq!(report["state"], "deterministic_fix_hint");
    let f = finding(&report, "technosphere_impact_property");
    let applied = apply_finding(&options["document"], f);
    assert_eq!(applied["applied"], true, "{applied}");
    assert_eq!(
        applied["document"]["flowDataSet"]["flowProperties"]["flowProperty"][0]["referenceToFlowPropertyDataSet"]
            [0],
        count_reference()
    );
    let mut stale = options["document"].clone();
    stale["flowDataSet"]["modellingAndValidation"]["LCIMethod"]["typeOfDataSet"] =
        json!("Elementary flow");
    assert_eq!(apply_finding(&stale, f)["reason"], "preimage_mismatch");
    let invalid = analyze_raw(&json!({"document":{"flowDataSet":{}}}));
    assert_eq!(invalid["state"], "advisory_log");
    assert!(has_rule(&invalid, "reference_evidence_unresolved"));
}

#[test]
fn malformed_arguments_are_distinct_from_unresolved_raw_evidence() {
    let healthy = exchange("0", &flow(PRODUCT, json!({})), json!({}));
    for invalid in [
        Value::Null,
        json!({}),
        json!({"subject":subject("flow", PRODUCT)}),
        json!({"subject":subject("process", "p"),"exchanges":[]}),
        process(vec![], json!({"referenceId":0})),
        process(vec![Value::Null], json!({})),
        process(vec![], json!({"otherFlowUses":[{}]})),
        process(
            vec![],
            json!({"contextPreimages":[{"op":"test","path":"/id"}]}),
        ),
        process(
            vec![extend(healthy.clone(), json!({"flowReference":[]}))],
            json!({}),
        ),
        process(
            vec![extend(healthy.clone(), json!({"direction":"Both"}))],
            json!({}),
        ),
        process(vec![extend(healthy, json!({"meanAmount":{}}))], json!({})),
    ] {
        assert!(analyze_inventory_triage(&invalid).is_err(), "{invalid}");
    }
    for invalid in [
        json!({}),
        json!({"document":[]}),
        json!({"document":{},"referenceDocuments":{}}),
        json!({"document":{},"characterizedDirections":{"a@v":"Both"}}),
    ] {
        assert!(
            analyze_tidas_inventory_triage(&invalid).is_err(),
            "{invalid}"
        );
    }
    let report =
        analyze_raw(&json!({"document":{"processDataSet":{"exchanges":{"exchange":[null]}}}}));
    assert_eq!(report["state"], "review_required");
    assert_eq!(report["findings"][0]["rule"], "reference_unresolved");
    assert_eq!(
        report["findings"][1]["evidence"],
        json!({
            "exchange_ids":[],"detail":"Malformed non-object exchange entry at /processDataSet/exchanges/exchange/0."
        })
    );
}

#[test]
fn exact_freight_report_deduplicates_equal_tests_and_preserves_wire_types() {
    let trip = flow(PRODUCT, json!({"unit":"kg·km"}));
    let row = exchange(
        "0",
        &trip,
        json!({
            "pointer":"/x","flowReferencePointer":"/x/referenceToFlowDataSet/0",
            "flowReference":{"id":"flow"},"rawId":0,"meanAmount":1,"resultingAmount":"1e0",
            "contextPreimages":[{"op":"test","path":"/metadata","value":{"n":1.0,"k":true}}]
        }),
    );
    let input = process(
        vec![row],
        json!({
            "authoredBasis":"per metric tonne × km",
            "contextPreimages":[{"op":"test","path":"/metadata","value":{"k":true,"n":1}}]
        }),
    );
    assert_eq!(
        analyze(&input),
        json!({
            "contract":"inventory_triage.v1","subject":input["subject"],"state":"deterministic_fix_hint",
            "findings":[{
                "rule":"freight_reference_scale","subject":input["subject"],"state":"deterministic_fix_hint",
                "evidence":{
                    "exchange_ids":["0"],"reference_exchange":"0",
                    "detail":"One tonne-kilometre equals 1,000 kg·km.",
                    "structured":{"amount":"1e0","unit":"kg*km"},
                    "authored":{"amount":"1","unit":"t*km"}
                },
                "operations":[
                    {"op":"test","path":"/metadata","value":{"k":true,"n":1}},
                    {"op":"test","path":"/x/@dataSetInternalID","value":0},
                    {"op":"test","path":"/x/referenceToFlowDataSet/0","value":{"id":"flow"}},
                    {"op":"test","path":"/x/exchangeDirection","value":"Output"},
                    {"op":"test","path":"/x/meanAmount","value":1},
                    {"op":"test","path":"/x/resultingAmount","value":"1e0"},
                    {"op":"replace","path":"/x/meanAmount","value":1000},
                    {"op":"replace","path":"/x/resultingAmount","value":"1000"}
                ]
            }]
        })
    );
}

#[test]
fn javascript_boundaries_preserve_overlapping_symbols_and_conflict_precedence() {
    let freight = flow(PRODUCT, json!({"unit":"kg-km"}));
    for (variable, conflict) in [("\u{feff}", true), ("\u{85}", false)] {
        let row = exchange(
            "0",
            &freight,
            json!({"meanAmount":2,"referenceToVariable":variable}),
        );
        let report = analyze(&process(
            vec![row],
            json!({"authoredBasis":"1\u{feff}t·km"}),
        ));
        assert_review(&report, "freight_reference_scale");
        assert_eq!(
            report["findings"][0]["evidence"]["detail"]
                .as_str()
                .unwrap()
                .contains("meanAmount"),
            conflict
        );
    }
    for basis in [
        "1 t*km²",
        "1 t*km货",
        "1 t*km/h",
        "--1t km",
        ".+1t km",
        "1\u{85}t*km",
    ] {
        let row = exchange("0", &freight, json!({}));
        assert_eq!(
            analyze(&process(vec![row], json!({"authoredBasis":basis})))["state"],
            "pass",
            "{basis}"
        );
    }
    for (name, comment, expected) in [
        ("aRa-1-Co", "1 Bq", true),
        ("aI-22-U", "3 µBq", true),
        ("中C-14", "1 Bq", true),
        ("xC-14", "1 Bq", false),
        ("U-235", "1 Bq²", false),
        ("U-235", "-1 Bq", false),
        ("U-235", "12 Bq/kg", false),
        ("U-235", "12 Bq中", false),
    ] {
        let row = exchange(
            "0",
            &flow(PRODUCT, json!({"name":name})),
            json!({"comment":comment}),
        );
        assert_eq!(
            has_rule(
                &analyze(&process(vec![row], json!({}))),
                "isotope_mass_mismatch"
            ),
            expected,
            "{name} {comment}"
        );
    }
    let nested = flow(
        PRODUCT,
        json!({"property":{"name":"Xactivity (radioactivity)"}}),
    );
    assert_review(
        &analyze(&json!({"subject":nested["subject"],"flow":nested})),
        "isotope_mass_mismatch",
    );
}

#[test]
fn ordered_findings_keep_grouped_flow_evidence_and_highest_severity() {
    let mut input = pm_input();
    input["referenceId"] = Value::Null;
    assert_eq!(analyze(&input)["state"], "deterministic_fix_hint");
    let isotope = flow(
        "iso",
        json!({"type":"Elementary","name":"Cs-137","compartment":"emission"}),
    );
    input["exchanges"].as_array_mut().unwrap().extend([
        exchange(
            "3",
            &isotope,
            json!({"direction":"Input","comment":"used as solvent"}),
        ),
        exchange("4", &isotope, json!({"comment":"1 kBq"})),
    ]);
    let report = analyze(&input);
    assert_eq!(report["state"], "review_required");
    let findings = report["findings"].as_array().unwrap();
    assert_eq!(
        findings
            .iter()
            .map(|f| f["rule"].as_str().unwrap())
            .collect::<Vec<_>>(),
        [
            "reference_unresolved",
            "isotope_mass_mismatch",
            "reagent_on_emission_interface",
            "ground_particulate_compartment"
        ]
    );
    assert_eq!(findings[1]["subject"], isotope["subject"]);
    assert_eq!(findings[1]["evidence"]["exchange_ids"], json!(["3", "4"]));
    assert_eq!(findings[2]["subject"], input["subject"]);
}

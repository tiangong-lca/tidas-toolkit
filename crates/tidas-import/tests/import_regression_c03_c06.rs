use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::Write as _;
use std::path::Path;

use serde_json::{Value, json};
use tempfile::tempdir;
use tidas_import::{
    FlowNormalizationError, ImportExecutionError, ImportExecutionReportV1, ImportRequest,
    ImportTarget, PackageWriteError, SourceFormat, run_import,
};
use tidas_runtime::{CancellationToken, MemoryBudget};
use zip::write::SimpleFileOptions;

const UG_MASS: &str = "11000000-0000-4000-8000-000000000001";
const UG_ENERGY: &str = "11000000-0000-4000-8000-000000000002";
const UG_VOLUME: &str = "11000000-0000-4000-8000-000000000003";
const UG_AREA: &str = "11000000-0000-4000-8000-000000000004";
const FP_MASS: &str = "22000000-0000-4000-8000-000000000001";
const FP_ENERGY: &str = "22000000-0000-4000-8000-000000000002";
const FP_VOLUME: &str = "22000000-0000-4000-8000-000000000003";
const FP_AREA: &str = "22000000-0000-4000-8000-000000000004";

const UNIT_KG: &str = "33000000-0000-4000-8000-000000000001";
const UNIT_G: &str = "33000000-0000-4000-8000-000000000002";
const UNIT_SHTN: &str = "33000000-0000-4000-8000-000000000003";
const UNIT_MJ: &str = "33000000-0000-4000-8000-000000000004";
const UNIT_KWH: &str = "33000000-0000-4000-8000-000000000005";
const UNIT_M3: &str = "33000000-0000-4000-8000-000000000006";
const UNIT_M2: &str = "33000000-0000-4000-8000-000000000007";

const LOC_US: &str = "44000000-0000-4000-8000-000000000001";

const FLOW_MSW_WASTE: &str = "55000000-0000-4000-8000-000000000001";
const FLOW_ELEC: &str = "55000000-0000-4000-8000-000000000002";
const FLOW_STEEL_RECYC: &str = "55000000-0000-4000-8000-000000000003";
const FLOW_NG_BOILER: &str = "55000000-0000-4000-8000-000000000004";
const FLOW_LDPE: &str = "55000000-0000-4000-8000-000000000005";
const FLOW_PLA: &str = "55000000-0000-4000-8000-000000000006";
const FLOW_ZINC: &str = "55000000-0000-4000-8000-000000000007";

const FLOW_CO2_AIR: &str = "66000000-0000-4000-8000-000000000001";
const FLOW_NA_WATER: &str = "66000000-0000-4000-8000-000000000002";
const FLOW_MN_GROUND_RES: &str = "66000000-0000-4000-8000-000000000003";
const FLOW_WATER_RIVER_RES: &str = "66000000-0000-4000-8000-000000000004";
const FLOW_CARBON_GROUND_RES: &str = "66000000-0000-4000-8000-000000000005";
const FLOW_TRANS_TO_AG: &str = "66000000-0000-4000-8000-000000000006";
const FLOW_SOIL_IND: &str = "66000000-0000-4000-8000-000000000007";
const FLOW_AIR_RURAL_LOW: &str = "66000000-0000-4000-8000-000000000008";
const FLOW_WATER_OCEAN: &str = "66000000-0000-4000-8000-000000000009";
const FLOW_BIOTIC_RES: &str = "66000000-0000-4000-8000-000000000010";
const FLOW_ECON: &str = "66000000-0000-4000-8000-000000000011";
const FLOW_ILCD_COAL_RES: &str = "66000000-0000-4000-8000-000000000012";
const FLOW_ILCD_AIR_NONURBAN: &str = "66000000-0000-4000-8000-000000000013";

const PROC_ELEC_BRIDGE: &str = "77000000-0000-4000-8000-000000000001";
const PROC_MSW_COMB: &str = "77000000-0000-4000-8000-000000000002";
const PROC_MSW_LANDFILL: &str = "77000000-0000-4000-8000-000000000003";
const PROC_LDPE: &str = "77000000-0000-4000-8000-000000000004";
const PROC_PLA: &str = "77000000-0000-4000-8000-000000000005";
const PROC_ZINC: &str = "77000000-0000-4000-8000-000000000006";

struct FlowFixture {
    path: &'static str,
    id: &'static str,
    name: &'static str,
    flow_type: &'static str,
    category: &'static str,
    unit: &'static str,
    fp_id: &'static str,
    fp_name: &'static str,
}

const FLOW_FIXTURES: &[FlowFixture] = &[
    FlowFixture {
        path: "flows/msw.json",
        id: FLOW_MSW_WASTE,
        name: "Mixed municipal solid waste; combusted; at plant",
        flow_type: "WASTE_FLOW",
        category: "Technosphere flows/Waste Treatment",
        unit: "kg",
        fp_id: FP_MASS,
        fp_name: "Mass",
    },
    FlowFixture {
        path: "flows/elec.json",
        id: FLOW_ELEC,
        name: "Electricity, AC, 120 V; consumption mix; at user",
        flow_type: "PRODUCT_FLOW",
        category: "Technosphere flows/Utilities",
        unit: "MJ",
        fp_id: FP_ENERGY,
        fp_name: "Energy",
    },
    FlowFixture {
        path: "flows/steel_recyc.json",
        id: FLOW_STEEL_RECYC,
        name: "Steel from combustion to recycling; secondary; at plant",
        flow_type: "PRODUCT_FLOW",
        category: "Technosphere flows/Waste Treatment",
        unit: "kg",
        fp_id: FP_MASS,
        fp_name: "Mass",
    },
    FlowFixture {
        path: "flows/ng_boiler.json",
        id: FLOW_NG_BOILER,
        name: "Natural gas; combusted in industrial boiler; at plant",
        flow_type: "PRODUCT_FLOW",
        category: "Technosphere flows/Equipment",
        unit: "m3",
        fp_id: FP_VOLUME,
        fp_name: "Volume",
    },
    FlowFixture {
        path: "flows/ldpe.json",
        id: FLOW_LDPE,
        name: "Low-density polyethylene, LDPE; virgin resin; at plant",
        flow_type: "PRODUCT_FLOW",
        category: "Technosphere flows/Resins",
        unit: "kg",
        fp_id: FP_MASS,
        fp_name: "Mass",
    },
    FlowFixture {
        path: "flows/pla.json",
        id: FLOW_PLA,
        name: "Polylactide, PLA; biopolymer resin; at plant",
        flow_type: "PRODUCT_FLOW",
        category: "Technosphere flows/Resins",
        unit: "kg",
        fp_id: FP_MASS,
        fp_name: "Mass",
    },
    FlowFixture {
        path: "flows/zinc.json",
        id: FLOW_ZINC,
        name: "Zinc; special high grade; at plant",
        flow_type: "PRODUCT_FLOW",
        category: "Technosphere flows/Metals",
        unit: "kg",
        fp_id: FP_MASS,
        fp_name: "Mass",
    },
    FlowFixture {
        path: "flows/co2.json",
        id: FLOW_CO2_AIR,
        name: "Carbon dioxide",
        flow_type: "ELEMENTARY_FLOW",
        category: "Elementary flows/emission/air",
        unit: "kg",
        fp_id: FP_MASS,
        fp_name: "Mass",
    },
    FlowFixture {
        path: "flows/na_water.json",
        id: FLOW_NA_WATER,
        name: "Sodium(I)",
        flow_type: "ELEMENTARY_FLOW",
        category: "Elementary flows/emission/water",
        unit: "kg",
        fp_id: FP_MASS,
        fp_name: "Mass",
    },
    FlowFixture {
        path: "flows/mn_ground.json",
        id: FLOW_MN_GROUND_RES,
        name: "Manganese",
        flow_type: "ELEMENTARY_FLOW",
        category: "Elementary flows/resource/ground/subterranean",
        unit: "kg",
        fp_id: FP_MASS,
        fp_name: "Mass",
    },
    FlowFixture {
        path: "flows/water_river.json",
        id: FLOW_WATER_RIVER_RES,
        name: "Water",
        flow_type: "ELEMENTARY_FLOW",
        category: "Elementary flows/resource/water/fresh water body/river",
        unit: "kg",
        fp_id: FP_MASS,
        fp_name: "Mass",
    },
    FlowFixture {
        path: "flows/carbon_res.json",
        id: FLOW_CARBON_GROUND_RES,
        name: "Carbon",
        flow_type: "ELEMENTARY_FLOW",
        category: "Elementary flows/resource/ground",
        unit: "kg",
        fp_id: FP_MASS,
        fp_name: "Mass",
    },
    FlowFixture {
        path: "flows/trans_to_ag.json",
        id: FLOW_TRANS_TO_AG,
        name: "Transformation, to agriculture",
        flow_type: "ELEMENTARY_FLOW",
        category: "Ecosystem Services",
        unit: "m2",
        fp_id: FP_AREA,
        fp_name: "Area",
    },
    FlowFixture {
        path: "flows/soil_ind.json",
        id: FLOW_SOIL_IND,
        name: "Lead",
        flow_type: "ELEMENTARY_FLOW",
        category: "Elementary flows/emission/ground/human-dominated/industrial",
        unit: "kg",
        fp_id: FP_MASS,
        fp_name: "Mass",
    },
    FlowFixture {
        path: "flows/air_rural_low.json",
        id: FLOW_AIR_RURAL_LOW,
        name: "Mercaptans",
        flow_type: "ELEMENTARY_FLOW",
        category: "Elementary flows/emission/air/troposphere/rural/low",
        unit: "kg",
        fp_id: FP_MASS,
        fp_name: "Mass",
    },
    FlowFixture {
        path: "flows/water_ocean.json",
        id: FLOW_WATER_OCEAN,
        name: "Chloride",
        flow_type: "ELEMENTARY_FLOW",
        category: "Elementary flows/emission/water/saline water body/ocean",
        unit: "kg",
        fp_id: FP_MASS,
        fp_name: "Mass",
    },
    FlowFixture {
        path: "flows/biotic.json",
        id: FLOW_BIOTIC_RES,
        name: "Biomass",
        flow_type: "ELEMENTARY_FLOW",
        category: "Elementary flows/resource/biotic",
        unit: "kg",
        fp_id: FP_MASS,
        fp_name: "Mass",
    },
    FlowFixture {
        path: "flows/econ.json",
        id: FLOW_ECON,
        name: "Wages",
        flow_type: "ELEMENTARY_FLOW",
        category: "Elementary flows/emission/non-FEDEFL/economic",
        unit: "kg",
        fp_id: FP_MASS,
        fp_name: "Mass",
    },
    FlowFixture {
        path: "flows/ilcd_coal_res.json",
        id: FLOW_ILCD_COAL_RES,
        name: "Hard coal",
        flow_type: "ELEMENTARY_FLOW",
        category: "Elementary flows/Resources/Resources from ground/Non-renewable energy resources from ground",
        unit: "kg",
        fp_id: FP_MASS,
        fp_name: "Mass",
    },
    FlowFixture {
        path: "flows/ilcd_air_nonurban.json",
        id: FLOW_ILCD_AIR_NONURBAN,
        name: "Sulfur dioxide",
        flow_type: "ELEMENTARY_FLOW",
        category: "Elementary flows/Emissions/Emissions to air/Emissions to non-urban air or from high stacks",
        unit: "kg",
        fp_id: FP_MASS,
        fp_name: "Mass",
    },
];

fn write_zip(path: &Path, entries: &[(&str, String)]) {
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

fn run_both(source: &Path, output: &Path, format: SourceFormat) -> ImportExecutionReportV1 {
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

fn openlca_base_entries() -> Vec<(&'static str, String)> {
    vec![
        (
            "context.jsonld",
            json!({"@context": "https://greendelta.github.io/olca-schema/context.jsonld"})
                .to_string(),
        ),
        (
            "locations/us.json",
            json!({"@type": "Location", "@id": LOC_US, "name": "United States", "code": "US"})
                .to_string(),
        ),
        (
            "unit_groups/mass.json",
            json!({
                "@type": "UnitGroup",
                "@id": UG_MASS,
                "name": "Units of mass",
                "units": [
                    {"@id": UNIT_KG, "name": "kg", "conversionFactor": 1.0, "referenceUnit": true},
                    {"@id": UNIT_G, "name": "g", "conversionFactor": 0.001},
                    {"@id": UNIT_SHTN, "name": "sh tn", "conversionFactor": 907.18474}
                ]
            })
            .to_string(),
        ),
        (
            "unit_groups/energy.json",
            json!({
                "@type": "UnitGroup",
                "@id": UG_ENERGY,
                "name": "Units of energy",
                "units": [
                    {"@id": UNIT_MJ, "name": "MJ", "conversionFactor": 1.0, "referenceUnit": true},
                    {"@id": UNIT_KWH, "name": "kWh", "conversionFactor": 3.6}
                ]
            })
            .to_string(),
        ),
        (
            "unit_groups/volume.json",
            json!({
                "@type": "UnitGroup",
                "@id": UG_VOLUME,
                "name": "Units of volume",
                "units": [{"@id": UNIT_M3, "name": "m3", "conversionFactor": 1.0, "referenceUnit": true}]
            })
            .to_string(),
        ),
        (
            "unit_groups/area.json",
            json!({
                "@type": "UnitGroup",
                "@id": UG_AREA,
                "name": "Units of area",
                "units": [{"@id": UNIT_M2, "name": "m2", "conversionFactor": 1.0, "referenceUnit": true}]
            })
            .to_string(),
        ),
        (
            "flow_properties/mass.json",
            json!({
                "@type": "FlowProperty",
                "@id": FP_MASS,
                "name": "Mass",
                "unitGroup": {"@type": "UnitGroup", "@id": UG_MASS, "name": "Units of mass"}
            })
            .to_string(),
        ),
        (
            "flow_properties/energy.json",
            json!({
                "@type": "FlowProperty",
                "@id": FP_ENERGY,
                "name": "Energy",
                "unitGroup": {"@type": "UnitGroup", "@id": UG_ENERGY, "name": "Units of energy"}
            })
            .to_string(),
        ),
        (
            "flow_properties/volume.json",
            json!({
                "@type": "FlowProperty",
                "@id": FP_VOLUME,
                "name": "Volume",
                "unitGroup": {"@type": "UnitGroup", "@id": UG_VOLUME, "name": "Units of volume"}
            })
            .to_string(),
        ),
        (
            "flow_properties/area.json",
            json!({
                "@type": "FlowProperty",
                "@id": FP_AREA,
                "name": "Area",
                "unitGroup": {"@type": "UnitGroup", "@id": UG_AREA, "name": "Units of area"}
            })
            .to_string(),
        ),
    ]
}

fn fp_ref(id: &str, name: &str) -> Value {
    json!([{
        "flowProperty": {"@type": "FlowProperty", "@id": id, "name": name},
        "conversionFactor": 1.0,
        "isRefFlowProperty": true
    }])
}

fn openlca_flow_entries() -> Vec<(&'static str, String)> {
    FLOW_FIXTURES
        .iter()
        .map(|spec| {
            (
                spec.path,
                json!({
                    "@type": "Flow",
                    "@id": spec.id,
                    "name": spec.name,
                    "flowType": spec.flow_type,
                    "category": spec.category,
                    "refUnit": spec.unit,
                    "flowProperties": fp_ref(spec.fp_id, spec.fp_name)
                })
                .to_string(),
            )
        })
        .collect()
}

fn proc_elec_and_msw_comb_entries() -> Vec<(&'static str, String)> {
    vec![
        (
            "processes/elec_bridge.json",
            json!({
                "@type": "Process",
                "@id": PROC_ELEC_BRIDGE,
                "name": "Electricity Bridge; US",
                "processType": "UNIT_PROCESS",
                "location": {"@id": LOC_US, "code": "US"},
                "exchanges": [{
                    "internalId": 1, "isInput": false, "isQuantitativeReference": true,
                    "flow": {"@id": FLOW_ELEC, "name": "Electricity, AC, 120 V", "flowType": "PRODUCT_FLOW"},
                    "unit": {"@id": UNIT_MJ, "name": "MJ"},
                    "flowProperty": {"@id": FP_ENERGY, "name": "Energy"},
                    "amount": 1.0
                }]
            })
            .to_string(),
        ),
        (
            "processes/msw_comb.json",
            json!({
                "@type": "Process",
                "@id": PROC_MSW_COMB,
                "name": "Combustion of mixed MSW",
                "processType": "UNIT_PROCESS",
                "location": {"@id": LOC_US, "code": "US"},
                "exchanges": [
                    {
                        "internalId": 1, "isInput": true, "isQuantitativeReference": true,
                        "flow": {"@id": FLOW_MSW_WASTE, "name": "Mixed municipal solid waste", "flowType": "WASTE_FLOW"},
                        "unit": {"@id": UNIT_SHTN, "name": "sh tn"},
                        "flowProperty": {"@id": FP_MASS, "name": "Mass"},
                        "amount": 1.0
                    },
                    {
                        "internalId": 6, "isInput": true, "isAvoidedProduct": true,
                        "flow": {"@id": FLOW_ELEC, "name": "Electricity, AC, 120 V", "flowType": "PRODUCT_FLOW"},
                        "unit": {"@id": UNIT_MJ, "name": "MJ"},
                        "flowProperty": {"@id": FP_ENERGY, "name": "Energy"},
                        "defaultProvider": {"@type": "Process", "@id": PROC_ELEC_BRIDGE, "name": "Electricity Bridge; US"},
                        "uncertainty": {"distributionType": "UNIFORM_DISTRIBUTION", "minimum": 1800.0, "maximum": 1950.0},
                        "amount": 1881.0
                    },
                    {
                        "internalId": 7, "isInput": true, "isAvoidedProduct": true,
                        "flow": {"@id": FLOW_STEEL_RECYC, "name": "Steel from combustion to recycling", "flowType": "PRODUCT_FLOW"},
                        "unit": {"@id": UNIT_KG, "name": "kg"},
                        "flowProperty": {"@id": FP_MASS, "name": "Mass"},
                        "amount": -2.5
                    },
                    {
                        "internalId": 8, "isInput": false, "isAvoidedProduct": true,
                        "flow": {"@id": FLOW_MSW_WASTE, "name": "Mixed municipal solid waste", "flowType": "WASTE_FLOW"},
                        "unit": {"@id": UNIT_KG, "name": "kg"},
                        "flowProperty": {"@id": FP_MASS, "name": "Mass"},
                        "amount": 5.0
                    }
                ]
            })
            .to_string(),
        ),
    ]
}

fn proc_landfill_and_ldpe_entries() -> Vec<(&'static str, String)> {
    vec![
        (
            "processes/msw_landfill.json",
            json!({
                "@type": "Process",
                "@id": PROC_MSW_LANDFILL,
                "name": "MSW landfilling",
                "processType": "UNIT_PROCESS",
                "location": {"@id": LOC_US, "code": "US"},
                "exchanges": [
                    {
                        "internalId": 1, "isInput": true, "isQuantitativeReference": true,
                        "flow": {"@id": FLOW_MSW_WASTE, "name": "Mixed municipal solid waste", "flowType": "WASTE_FLOW"},
                        "unit": {"@id": UNIT_KG, "name": "kg"},
                        "flowProperty": {"@id": FP_MASS, "name": "Mass"},
                        "amount": 1.0
                    },
                    {
                        "internalId": 3, "isInput": true, "isAvoidedProduct": true,
                        "flow": {"@id": FLOW_ELEC, "name": "Electricity, AC, 120 V", "flowType": "PRODUCT_FLOW"},
                        "unit": {"@id": UNIT_KWH, "name": "kWh"},
                        "flowProperty": {"@id": FP_ENERGY, "name": "Energy"},
                        "defaultProvider": {"@type": "Process", "@id": PROC_ELEC_BRIDGE, "name": "Electricity Bridge; US"},
                        "amount": 91.968_794_804_863_18
                    },
                    {
                        "internalId": 4, "isInput": true, "isAvoidedProduct": true,
                        "flow": {"@id": FLOW_ELEC, "name": "Electricity, AC, 120 V", "flowType": "PRODUCT_FLOW"},
                        "unit": {"@id": UNIT_MJ, "name": "MJ"},
                        "flowProperty": {"@id": FP_ENERGY, "name": "Energy"},
                        "amount": 0.0
                    }
                ]
            })
            .to_string(),
        ),
        (
            "processes/ldpe.json",
            json!({
                "@type": "Process",
                "@id": PROC_LDPE,
                "name": "Low-density polyethylene, LDPE",
                "processType": "UNIT_PROCESS",
                "location": {"@id": LOC_US, "code": "US"},
                "exchanges": [
                    {
                        "internalId": 1, "isInput": false, "isQuantitativeReference": true,
                        "flow": {"@id": FLOW_LDPE, "name": "LDPE", "flowType": "PRODUCT_FLOW"},
                        "unit": {"@id": UNIT_KG, "name": "kg"},
                        "flowProperty": {"@id": FP_MASS, "name": "Mass"},
                        "amount": 1.0
                    },
                    {
                        "internalId": 109, "isInput": false, "isAvoidedProduct": true,
                        "flow": {"@id": FLOW_NG_BOILER, "name": "Natural gas; combusted in industrial boiler", "flowType": "PRODUCT_FLOW"},
                        "unit": {"@id": UNIT_M3, "name": "m3"},
                        "flowProperty": {"@id": FP_VOLUME, "name": "Volume"},
                        "amount": 0.0136
                    }
                ]
            })
            .to_string(),
        ),
    ]
}

fn proc_pla_entry() -> (&'static str, String) {
    (
        "processes/pla.json",
        json!({
            "@type": "Process",
            "@id": PROC_PLA,
            "name": "Polylactide, PLA",
            "processType": "UNIT_PROCESS",
            "location": {"@id": LOC_US, "code": "US"},
            "exchanges": [
                {
                    "internalId": 1, "isInput": false, "isQuantitativeReference": true,
                    "flow": {"@id": FLOW_PLA, "name": "PLA", "flowType": "PRODUCT_FLOW"},
                    "unit": {"@id": UNIT_KG, "name": "kg"},
                    "flowProperty": {"@id": FP_MASS, "name": "Mass"},
                    "amount": 1.0
                },
                {
                    "internalId": 78, "isInput": true,
                    "flow": {"@id": FLOW_CO2_AIR, "name": "Carbon dioxide", "flowType": "ELEMENTARY_FLOW"},
                    "unit": {"@id": UNIT_G, "name": "g"},
                    "flowProperty": {"@id": FP_MASS, "name": "Mass"},
                    "amount": 1833.0
                },
                {
                    "internalId": 79, "isInput": false,
                    "flow": {"@id": FLOW_CO2_AIR, "name": "Carbon dioxide", "flowType": "ELEMENTARY_FLOW"},
                    "unit": {"@id": UNIT_KG, "name": "kg"},
                    "flowProperty": {"@id": FP_MASS, "name": "Mass"},
                    "amount": 0.265
                }
            ]
        })
        .to_string(),
    )
}

fn proc_zinc_entry() -> (&'static str, String) {
    let elem = |id: u32, is_input: bool, flow_id: &str, name: &str, amount: f64| {
        json!({
            "internalId": id, "isInput": is_input,
            "flow": {"@id": flow_id, "name": name, "flowType": "ELEMENTARY_FLOW"},
            "unit": {"@id": UNIT_KG, "name": "kg"},
            "flowProperty": {"@id": FP_MASS, "name": "Mass"},
            "amount": amount
        })
    };
    (
        "processes/zinc.json",
        json!({
            "@type": "Process",
            "@id": PROC_ZINC,
            "name": "Zinc; special high grade",
            "processType": "UNIT_PROCESS",
            "location": {"@id": LOC_US, "code": "US"},
            "exchanges": [
                {
                    "internalId": 1, "isInput": false, "isQuantitativeReference": true,
                    "flow": {"@id": FLOW_ZINC, "name": "Zinc", "flowType": "PRODUCT_FLOW"},
                    "unit": {"@id": UNIT_KG, "name": "kg"},
                    "flowProperty": {"@id": FP_MASS, "name": "Mass"},
                    "amount": 1.0
                },
                elem(2, true, FLOW_NA_WATER, "Sodium(I)", 24.307),
                {
                    "internalId": 3, "isInput": false,
                    "flow": {"@id": FLOW_MN_GROUND_RES, "name": "Manganese", "flowType": "ELEMENTARY_FLOW"},
                    "unit": {"@id": UNIT_KG, "name": "kg"},
                    "flowProperty": {"@id": FP_MASS, "name": "Mass"},
                    "uncertainty": {"distributionType": "UNIFORM_DISTRIBUTION", "minimum": 20.0, "maximum": 30.0},
                    "amount": 25.125
                },
                elem(4, false, FLOW_WATER_RIVER_RES, "Water", 7.64e-10),
                elem(5, false, FLOW_CARBON_GROUND_RES, "Carbon", 0.0),
                {
                    "internalId": 6, "isInput": true,
                    "flow": {"@id": FLOW_TRANS_TO_AG, "name": "Transformation, to agriculture", "flowType": "ELEMENTARY_FLOW"},
                    "unit": {"@id": UNIT_M2, "name": "m2"},
                    "flowProperty": {"@id": FP_AREA, "name": "Area"},
                    "amount": 1.25
                },
                elem(7, false, FLOW_SOIL_IND, "Lead", 0.002),
                elem(8, false, FLOW_AIR_RURAL_LOW, "Mercaptans", 0.003),
                elem(9, false, FLOW_WATER_OCEAN, "Chloride", 0.004),
                elem(10, false, FLOW_BIOTIC_RES, "Biomass", 0.005),
                elem(11, false, FLOW_ECON, "Wages", 10.0),
                elem(12, false, FLOW_ILCD_COAL_RES, "Hard coal", 3.5),
                elem(13, false, FLOW_ILCD_AIR_NONURBAN, "Sulfur dioxide", 0.01)
            ]
        })
        .to_string(),
    )
}

fn leaf_cat_id(tidas_dir: &Path, flow_id: &str) -> String {
    let flow = read_json(&tidas_dir.join(format!("flows/{flow_id}.json")));
    flow["flowDataSet"]["flowInformation"]["dataSetInformation"]["classificationInformation"]
        ["common:elementaryFlowCategorization"]["common:category"]
        .as_array()
        .unwrap()
        .last()
        .unwrap()["@catId"]
        .as_str()
        .unwrap()
        .to_owned()
}

fn assert_c04_fedefl_categories(tidas: &Path) {
    assert_eq!(leaf_cat_id(tidas, FLOW_CO2_AIR), "1.3.4");
    assert_eq!(leaf_cat_id(tidas, FLOW_NA_WATER), "1.1.3");
    assert_eq!(leaf_cat_id(tidas, FLOW_WATER_OCEAN), "1.1.2");
    assert_eq!(leaf_cat_id(tidas, FLOW_SOIL_IND), "1.4.1");
    assert_eq!(leaf_cat_id(tidas, FLOW_AIR_RURAL_LOW), "1.3.11");
    assert_eq!(leaf_cat_id(tidas, FLOW_MN_GROUND_RES), "2.1");
    assert_eq!(leaf_cat_id(tidas, FLOW_WATER_RIVER_RES), "2.2");
    assert_eq!(leaf_cat_id(tidas, FLOW_BIOTIC_RES), "2.4");
    assert_eq!(leaf_cat_id(tidas, FLOW_TRANS_TO_AG), "3.2");
    assert_eq!(leaf_cat_id(tidas, FLOW_ECON), "4");
    assert_eq!(leaf_cat_id(tidas, FLOW_ILCD_COAL_RES), "2.1.3");
    assert_eq!(leaf_cat_id(tidas, FLOW_ILCD_AIR_NONURBAN), "1.3.2");
}

fn assert_c03_avoided_processes(tidas: &Path) {
    let msw = read_json(&tidas.join(format!("processes/{PROC_MSW_COMB}.json")));
    let msw_ex = msw["processDataSet"]["exchanges"]["exchange"]
        .as_array()
        .unwrap();
    assert_eq!(msw_ex[0]["exchangeDirection"], "Input");
    assert_eq!(msw_ex[0]["meanAmount"], "907.18474");
    assert_eq!(msw_ex[1]["exchangeDirection"], "Input");
    assert_eq!(msw_ex[1]["meanAmount"], "-1881.0");
    assert_eq!(msw_ex[1]["resultingAmount"], "-1881.0");
    assert_eq!(msw_ex[1]["minimumAmount"], "-1950.0");
    assert_eq!(msw_ex[1]["maximumAmount"], "-1800.0");
    assert_eq!(msw_ex[2]["exchangeDirection"], "Input");
    assert_eq!(msw_ex[2]["meanAmount"], "2.5");
    assert_eq!(msw_ex[3]["exchangeDirection"], "Output");
    assert_eq!(msw_ex[3]["meanAmount"], "-5.0");

    let lf = read_json(&tidas.join(format!("processes/{PROC_MSW_LANDFILL}.json")));
    let lf_ex = lf["processDataSet"]["exchanges"]["exchange"]
        .as_array()
        .unwrap();
    assert_eq!(lf_ex[1]["exchangeDirection"], "Input");
    assert_eq!(lf_ex[1]["meanAmount"], "-331.087661297507448");
    assert_eq!(lf_ex[2]["exchangeDirection"], "Input");
    assert_eq!(lf_ex[2]["meanAmount"], "0");

    let ldpe = read_json(&tidas.join(format!("processes/{PROC_LDPE}.json")));
    let ldpe_ex = ldpe["processDataSet"]["exchanges"]["exchange"]
        .as_array()
        .unwrap();
    assert_eq!(ldpe_ex[1]["exchangeDirection"], "Input");
    assert_eq!(ldpe_ex[1]["meanAmount"], "-0.0136");
}

fn assert_c06_elementary_directions(tidas: &Path) {
    let pla = read_json(&tidas.join(format!("processes/{PROC_PLA}.json")));
    let pla_ex = pla["processDataSet"]["exchanges"]["exchange"]
        .as_array()
        .unwrap();
    assert_eq!(pla_ex[1]["exchangeDirection"], "Output");
    assert_eq!(pla_ex[1]["meanAmount"], "-1.833");
    assert_eq!(pla_ex[2]["exchangeDirection"], "Output");
    assert_eq!(pla_ex[2]["meanAmount"], "0.265");

    let zinc = read_json(&tidas.join(format!("processes/{PROC_ZINC}.json")));
    let zinc_ex = zinc["processDataSet"]["exchanges"]["exchange"]
        .as_array()
        .unwrap();
    assert_eq!(zinc_ex[1]["exchangeDirection"], "Output");
    assert_eq!(zinc_ex[1]["meanAmount"], "-24.307");
    assert_eq!(zinc_ex[2]["exchangeDirection"], "Input");
    assert_eq!(zinc_ex[2]["meanAmount"], "-25.125");
    assert_eq!(zinc_ex[2]["minimumAmount"], "-30.0");
    assert_eq!(zinc_ex[2]["maximumAmount"], "-20.0");
    assert_eq!(zinc_ex[3]["exchangeDirection"], "Input");
    assert_eq!(zinc_ex[3]["meanAmount"], "-7.64e-10");
    assert_eq!(zinc_ex[4]["exchangeDirection"], "Input");
    assert_eq!(zinc_ex[4]["meanAmount"], "0");
    assert_eq!(zinc_ex[5]["exchangeDirection"], "Input");
    assert_eq!(zinc_ex[5]["meanAmount"], "1.25");
    assert_eq!(zinc_ex[9]["exchangeDirection"], "Input");
    assert_eq!(zinc_ex[9]["meanAmount"], "-0.005");
    assert_eq!(zinc_ex[10]["exchangeDirection"], "Output");
    assert_eq!(zinc_ex[10]["meanAmount"], "10.0");
    assert_eq!(zinc_ex[11]["exchangeDirection"], "Input");
    assert_eq!(zinc_ex[11]["meanAmount"], "-3.5");
    assert_eq!(zinc_ex[12]["exchangeDirection"], "Output");
    assert_eq!(zinc_ex[12]["meanAmount"], "0.01");
}

#[test]
fn openlca_c03_avoided_c04_fedefl_c06_elementary_direction_end_to_end() {
    let dir = tempdir().unwrap();
    let zip_path = dir.path().join("openlca_c03_c04_c06.zip");
    let mut entries = openlca_base_entries();
    entries.extend(openlca_flow_entries());
    entries.extend(proc_elec_and_msw_comb_entries());
    entries.extend(proc_landfill_and_ldpe_entries());
    entries.push(proc_pla_entry());
    entries.push(proc_zinc_entry());
    write_zip(&zip_path, &entries);

    let out_a = dir.path().join("out_a");
    let out_b = dir.path().join("out_b");
    let report_a = run_both(&zip_path, &out_a, SourceFormat::OpenlcaJsonld);
    let report_b = run_both(&zip_path, &out_b, SourceFormat::OpenlcaJsonld);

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

    let issues_text = fs::read_to_string(out_a.join("issues.jsonl")).unwrap();
    assert!(
        !issues_text.contains("elementary_taxonomy_fallback"),
        "expected zero taxonomy fallbacks, got:\n{issues_text}"
    );
    assert!(issues_text.contains("openlca_avoided_exchanges_normalized"));
    assert!(issues_text.contains("openlca_elementary_direction_normalized"));

    let tidas = out_a.join("tidas");
    assert_c04_fedefl_categories(&tidas);
    assert_c03_avoided_processes(&tidas);
    assert_c06_elementary_directions(&tidas);
}

#[test]
fn openlca_unmapped_non_air_elementary_path_fails_closed_before_publication() {
    let dir = tempdir().unwrap();
    let zip_path = dir.path().join("openlca_unmapped_water.zip");
    let mut entries = openlca_base_entries();
    entries.push((
        "flows/bad_water.json",
        json!({
            "@type": "Flow",
            "@id": "88000000-0000-4000-8000-000000000001",
            "name": "Mystery pollutant",
            "flowType": "ELEMENTARY_FLOW",
            "category": "Custom taxonomy/water-discharge-zone",
            "refUnit": "kg",
            "flowProperties": fp_ref(FP_MASS, "Mass")
        })
        .to_string(),
    ));
    entries.push((
        "processes/p.json",
        json!({
            "@type": "Process",
            "@id": "99000000-0000-4000-8000-000000000001",
            "name": "Fixture",
            "processType": "UNIT_PROCESS",
            "exchanges": [{
                "internalId": 1,
                "isInput": false,
                "isQuantitativeReference": true,
                "flow": {"@id": "88000000-0000-4000-8000-000000000001", "name": "Mystery pollutant", "flowType": "ELEMENTARY_FLOW"},
                "unit": {"@id": UNIT_KG, "name": "kg"},
                "flowProperty": {"@id": FP_MASS, "name": "Mass"},
                "amount": 1.0
            }]
        })
        .to_string(),
    ));
    write_zip(&zip_path, &entries);

    let output = dir.path().join("must_not_exist");
    let err = run_import(&ImportRequest {
        source: zip_path,
        requested_format: Some(SourceFormat::OpenlcaJsonld),
        output_dir: output.clone(),
        target: ImportTarget::Both,
        write_mapping: false,
        write_process_bundles: false,
        cancellation: CancellationToken::default(),
        memory_budget: MemoryBudget::new(32 * 1024 * 1024),
        queue_capacity: 2,
        max_entry_bytes: 1024 * 1024,
        max_issue_bytes: 64 * 1024,
    })
    .unwrap_err();
    assert!(
        matches!(
            err,
            ImportExecutionError::Package(PackageWriteError::FlowPreflight(
                FlowNormalizationError::UnmappedElementaryTaxonomy { .. }
            ))
        ),
        "unexpected error: {err:?}"
    );
    assert!(!output.exists(), "failed preflight must not publish output");
}

fn collect_exchanges_by_flow_name(
    tidas_dir: &Path,
) -> BTreeMap<String, Vec<(String, String, String)>> {
    let mut by_name: BTreeMap<String, Vec<(String, String, String)>> = BTreeMap::new();
    for entry in fs::read_dir(tidas_dir.join("processes")).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|ext| ext != "json") {
            continue;
        }
        let proc_doc = read_json(&path);
        for ex in proc_doc["processDataSet"]["exchanges"]["exchange"]
            .as_array()
            .unwrap()
        {
            let name = ex["referenceToFlowDataSet"]["common:shortDescription"]["#text"]
                .as_str()
                .unwrap()
                .to_owned();
            let flow_id = ex["referenceToFlowDataSet"]["@refObjectId"]
                .as_str()
                .unwrap()
                .to_owned();
            let dir_str = ex["exchangeDirection"].as_str().unwrap().to_owned();
            let amt = ex["meanAmount"].as_str().unwrap().to_owned();
            by_name
                .entry(name)
                .or_default()
                .push((flow_id, dir_str, amt));
        }
    }
    by_name
}

#[test]
fn ecospold1_c05_bafu_unit_splits_merge_deterministically_with_tidas_and_ilcd_validation() {
    let provider_xml = r#"<ecoSpold xmlns="http://www.EcoInvent.org/EcoSpold01">
  <dataset>
    <metaInformation>
      <processInformation>
        <referenceFunction name="Natural gas, at production" category="natural gas" subCategory="production"/>
        <geography location="DZ"/>
      </processInformation>
    </metaInformation>
    <flowData>
      <exchange number="1" name="Natural gas, at production" category="natural gas" subCategory="production" location="DZ" unit="Nm3" meanValue="1" outputGroup="0" treatmentStandardsRoutes="production route"/>
      <exchange number="2" name="Wind turbine 5MW, offshore, tower" category="wind power" subCategory="infrastructure" location="RER" unit="unit" meanValue="1" outputGroup="2" treatmentStandardsRoutes="infrastructure"/>
      <exchange number="3" name="Electricity, natural gas, at power plant" category="electricity by fuel" subCategory="gas" location="FI" unit="MJ" meanValue="1" outputGroup="2" treatmentStandardsRoutes="power plant"/>
    </flowData>
  </dataset>
</ecoSpold>"#
        .to_owned();

    let consumer_xml = r#"<ecoSpold xmlns="http://www.EcoInvent.org/EcoSpold01">
  <dataset>
    <metaInformation>
      <processInformation>
        <referenceFunction name="Hydrogen, PEM electrolysis" category="hydrogen" subCategory="production"/>
        <geography location="RER"/>
      </processInformation>
    </metaInformation>
    <flowData>
      <exchange number="1" name="Hydrogen, PEM electrolysis" category="hydrogen" subCategory="production" location="RER" unit="kg" meanValue="1" outputGroup="0" treatmentStandardsRoutes="electrolysis"/>
      <exchange number="2" name="Natural gas, at production" category="fuels" subCategory="grid gas" location="DZ" unit="m3" meanValue="1.5" inputGroup="5" treatmentStandardsRoutes="production route"/>
      <exchange number="3" name="Wind turbine 5MW, offshore, tower" category="renewable power" subCategory="offshore" location="RER" unit="p" meanValue="0.0001" inputGroup="5" treatmentStandardsRoutes="infrastructure"/>
      <exchange number="4" name="Electricity, natural gas, at power plant" category="electricity" subCategory="mix" location="FI" unit="kWh" meanValue="0.0156738333179065" inputGroup="5" treatmentStandardsRoutes="power plant"/>
    </flowData>
  </dataset>
</ecoSpold>"#
        .to_owned();

    let dir = tempdir().unwrap();
    let zip_path = dir.path().join("ecospold1_c05_bafu_splits.zip");
    write_zip(
        &zip_path,
        &[
            ("datasets/01_provider.xml", provider_xml),
            ("datasets/02_consumer.xml", consumer_xml),
        ],
    );

    let out_a = dir.path().join("out_a");
    let out_b = dir.path().join("out_b");
    let report_a = run_both(&zip_path, &out_a, SourceFormat::Ecospold1);
    let report_b = run_both(&zip_path, &out_b, SourceFormat::Ecospold1);

    assert_eq!(report_a.error_count, 0);
    assert_eq!(report_a.tidas_validation_issue_count, 0);
    assert_eq!(report_a.ilcd_validation_issue_count, Some(0));
    assert_eq!(
        report_a.tidas_package.output_tree_sha256,
        report_b.tidas_package.output_tree_sha256
    );
    assert_eq!(
        report_a
            .process_bundles
            .as_ref()
            .unwrap()
            .unresolved_reference_count,
        0
    );
    assert_eq!(report_a.object_counts["flows"], 4);

    let flow_ids_by_name = collect_exchanges_by_flow_name(&out_a.join("tidas"));
    for shared_flow in [
        "Natural gas, at production",
        "Wind turbine 5MW, offshore, tower",
        "Electricity, natural gas, at power plant",
    ] {
        let refs = &flow_ids_by_name[shared_flow];
        assert_eq!(refs.len(), 2, "{shared_flow}");
        assert_eq!(refs[0].0, refs[1].0, "flow UUID split for {shared_flow}");
    }
    let fi_elec = &flow_ids_by_name["Electricity, natural gas, at power plant"];
    assert!(
        fi_elec
            .iter()
            .any(|(_, d, a)| d == "Input" && a == "0.0564257999444634"),
        "expected kWh->MJ converted amount, got {fi_elec:?}"
    );
}

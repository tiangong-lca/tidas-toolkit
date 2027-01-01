//! Versioned `EcoSpold` v1 / BAFU -> EF 3.1 elementary flow crosswalk.
//!
//! Maps verified high-impact `EcoSpold` v1 / BAFU elementary flows (by normalized
//! name/origin or unambiguous CAS number + canonical ILCD leaf compartment +
//! exchange direction) to exact canonical EF 3.1 / TIDAS flow UUIDs and
//! unit-conversion factors. Unmatched or unit-incompatible flows return
//! [`LookupOutcome::Unmatched`] so callers keep deterministic `UUIDv5`
//! identities and emit an explicit `unmapped_elementary_flow` diagnostic;
//! conflicting recognized name and CAS identifiers return
//! [`LookupOutcome::Conflict`] so callers keep deterministic `UUIDv5`
//! identities and emit an explicit `crosswalk_identifier_conflict` diagnostic.

#[path = "ecospold_ef31_crosswalk_extended.rs"]
mod extended;

pub const CROSSWALK_VERSION: &str = "bafu-ecospold1-ef31.v2";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LookupOutcome {
    Matched(CrosswalkMatch),
    Unmatched,
    Conflict,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CrosswalkMatch {
    pub ef31_uuid: &'static str,
    pub ef31_name: &'static str,
    pub target_unit: &'static str,
    pub target_category_path: &'static [&'static str],
    pub unit_scale_factor: Option<&'static str>,
    pub cross_property: bool,
    pub match_basis: &'static str,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
enum Compartment {
    AirUnspecified,
    AirUrban,
    AirNonUrban,
    AirStratosphere,
    AirLongTerm,
    AirIndoor,
    WaterFresh,
    WaterSea,
    WaterUnspecified,
    WaterLongTerm,
    SoilAgricultural,
    SoilNonAgricultural,
    SoilUnspecified,
    ResourceGround,
    ResourceWater,
    ResourceAir,
    LandOccupation,
    LandTransformation,
}

impl Compartment {
    fn from_code(code: &str) -> Option<Self> {
        match code {
            "AU" => Some(Self::AirUnspecified),
            "AUR" => Some(Self::AirUrban),
            "ANU" => Some(Self::AirNonUrban),
            "AS" => Some(Self::AirStratosphere),
            "AL" => Some(Self::AirLongTerm),
            "AI" => Some(Self::AirIndoor),
            "WF" => Some(Self::WaterFresh),
            "WS" => Some(Self::WaterSea),
            "WU" => Some(Self::WaterUnspecified),
            "WL" => Some(Self::WaterLongTerm),
            "SA" => Some(Self::SoilAgricultural),
            "SNA" => Some(Self::SoilNonAgricultural),
            "SU" => Some(Self::SoilUnspecified),
            "RG" => Some(Self::ResourceGround),
            "RW" => Some(Self::ResourceWater),
            "RA" => Some(Self::ResourceAir),
            "LO" => Some(Self::LandOccupation),
            "LT" => Some(Self::LandTransformation),
            _ => None,
        }
    }

    fn from_leaf(leaf: &str, is_input: bool) -> Option<Self> {
        if is_input {
            return match leaf {
                "Resources from ground" => Some(Self::ResourceGround),
                "Resources from water" => Some(Self::ResourceWater),
                "Resources from air" => Some(Self::ResourceAir),
                "Land occupation" => Some(Self::LandOccupation),
                "Land transformation" => Some(Self::LandTransformation),
                _ => None,
            };
        }
        match leaf {
            "Emissions to air, unspecified" => Some(Self::AirUnspecified),
            "Emissions to urban air close to ground" => Some(Self::AirUrban),
            "Emissions to non-urban air or from high stacks" => Some(Self::AirNonUrban),
            "Emissions to lower stratosphere and upper troposphere" => Some(Self::AirStratosphere),
            "Emissions to air, unspecified (long-term)" => Some(Self::AirLongTerm),
            "Emissions to air, indoor" => Some(Self::AirIndoor),
            "Emissions to fresh water" => Some(Self::WaterFresh),
            "Emissions to sea water" => Some(Self::WaterSea),
            "Emissions to water, unspecified" => Some(Self::WaterUnspecified),
            "Emissions to water, unspecified (long-term)" => Some(Self::WaterLongTerm),
            "Emissions to agricultural soil" => Some(Self::SoilAgricultural),
            "Emissions to non-agricultural soil" | "Other emissions to industrial soil" => {
                Some(Self::SoilNonAgricultural)
            }
            "Emissions to soil, unspecified" => Some(Self::SoilUnspecified),
            _ => None,
        }
    }

    const fn canonical_category_path_for_target(
        self,
        target_unit: &str,
    ) -> &'static [&'static str] {
        match self {
            Self::AirUnspecified => &[
                "Emissions",
                "Emissions to air",
                "Emissions to air, unspecified",
            ],
            Self::AirUrban => &[
                "Emissions",
                "Emissions to air",
                "Emissions to urban air close to ground",
            ],
            Self::AirNonUrban => &[
                "Emissions",
                "Emissions to air",
                "Emissions to non-urban air or from high stacks",
            ],
            Self::AirStratosphere => &[
                "Emissions",
                "Emissions to air",
                "Emissions to lower stratosphere and upper troposphere",
            ],
            Self::AirLongTerm => &[
                "Emissions",
                "Emissions to air",
                "Emissions to air, unspecified (long-term)",
            ],
            Self::AirIndoor => &["Emissions", "Emissions to air", "Emissions to air, indoor"],
            Self::WaterFresh => &[
                "Emissions",
                "Emissions to water",
                "Emissions to fresh water",
            ],
            Self::WaterSea => &["Emissions", "Emissions to water", "Emissions to sea water"],
            Self::WaterUnspecified => &[
                "Emissions",
                "Emissions to water",
                "Emissions to water, unspecified",
            ],
            Self::WaterLongTerm => &[
                "Emissions",
                "Emissions to water",
                "Emissions to water, unspecified (long-term)",
            ],
            Self::SoilAgricultural => &[
                "Emissions",
                "Emissions to soil",
                "Emissions to agricultural soil",
            ],
            Self::SoilNonAgricultural => &[
                "Emissions",
                "Emissions to soil",
                "Emissions to non-agricultural soil",
            ],
            Self::SoilUnspecified => &[
                "Emissions",
                "Emissions to soil",
                "Emissions to soil, unspecified",
            ],
            Self::ResourceGround => {
                if matches!(target_unit.as_bytes(), b"MJ") {
                    &[
                        "Resources",
                        "Resources from ground",
                        "Non-renewable energy resources from ground",
                    ]
                } else {
                    &[
                        "Resources",
                        "Resources from ground",
                        "Non-renewable element resources from ground",
                    ]
                }
            }
            Self::ResourceWater => &[
                "Resources",
                "Resources from water",
                "Renewable material resources from water",
            ],
            Self::ResourceAir => &[
                "Resources",
                "Resources from air",
                "Renewable material resources from air",
            ],
            Self::LandOccupation => &["Land use", "Land occupation"],
            Self::LandTransformation => &["Land use", "Land transformation"],
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum FlowKey {
    Co2Fossil,
    Co2Biogenic,
    Co2LandUseChange,
    Ch4Fossil,
    Ch4Biogenic,
    Ch4LandUseChange,
    CoFossil,
    CoBiogenic,
    N2o,
    Sf6,
    So2,
    Nox,
    No2,
    No,
    Nh3,
    Pm25,
    Pm10,
    Nmvoc,
    Nitrate,
    Phosphate,
    Phosphorus,
    Ammonium,
    Benzene,
    Hcl,
    Hf,
    H2s,
    Mercury,
    Lead,
    Cadmium,
    Arsenic,
    Chromium,
    Copper,
    Zinc,
    Nickel,
    Iron,
    Aluminium,
    Carbon14,
    Radon222,
    Krypton85,
    Tritium,
    Iodine129,
    Cesium137,
    WaterRiver,
    WaterLake,
    WaterGround,
    WaterCooling,
    WaterTurbine,
    WaterUnspecified,
    CrudeOil,
    NaturalGas,
    HardCoal,
    BrownCoal,
    Peat,
    Uranium,
}

#[derive(Clone, Copy)]
struct Entry {
    flow: FlowKey,
    compartment: Compartment,
    ef31_uuid: &'static str,
    ef31_name: &'static str,
    target_unit: &'static str,
}

/// Verified canonical EF 3.1 / TIDAS elementary flow UUIDs.
const ENTRIES: &[Entry] = &[
    // --- Carbon dioxide (fossil) ---
    Entry {
        flow: FlowKey::Co2Fossil,
        compartment: Compartment::AirUnspecified,
        ef31_uuid: "08a91e70-3ddc-11dd-923d-0050c2490048",
        ef31_name: "carbon dioxide (fossil)",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Co2Fossil,
        compartment: Compartment::AirUrban,
        ef31_uuid: "08a91e70-3ddc-11dd-9c12-0050c2490048",
        ef31_name: "carbon dioxide (fossil)",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Co2Fossil,
        compartment: Compartment::AirNonUrban,
        ef31_uuid: "08a91e70-3ddc-11dd-9c13-0050c2490048",
        ef31_name: "carbon dioxide (fossil)",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Co2Fossil,
        compartment: Compartment::AirStratosphere,
        ef31_uuid: "08a91e70-3ddc-11dd-9c14-0050c2490048",
        ef31_name: "carbon dioxide (fossil)",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Co2Fossil,
        compartment: Compartment::AirLongTerm,
        ef31_uuid: "08a91e70-3ddc-11dd-923e-0050c2490048",
        ef31_name: "carbon dioxide (fossil)",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Co2Fossil,
        compartment: Compartment::AirIndoor,
        ef31_uuid: "d0f8056e-dc09-45eb-9590-ed4c7b5ed3f5",
        ef31_name: "carbon dioxide (fossil)",
        target_unit: "kg",
    },
    // --- Carbon dioxide (biogenic) ---
    Entry {
        flow: FlowKey::Co2Biogenic,
        compartment: Compartment::AirUnspecified,
        ef31_uuid: "08a91e70-3ddc-11dd-9c15-0050c2490048",
        ef31_name: "carbon dioxide (biogenic)",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Co2Biogenic,
        compartment: Compartment::AirUrban,
        ef31_uuid: "08a91e70-3ddc-11dd-9240-0050c2490048",
        ef31_name: "carbon dioxide (biogenic)",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Co2Biogenic,
        compartment: Compartment::AirNonUrban,
        ef31_uuid: "08a91e70-3ddc-11dd-9241-0050c2490048",
        ef31_name: "carbon dioxide (biogenic)",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Co2Biogenic,
        compartment: Compartment::AirStratosphere,
        ef31_uuid: "08a91e70-3ddc-11dd-9242-0050c2490048",
        ef31_name: "carbon dioxide (biogenic)",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Co2Biogenic,
        compartment: Compartment::AirLongTerm,
        ef31_uuid: "08a91e70-3ddc-11dd-923f-0050c2490048",
        ef31_name: "carbon dioxide (biogenic)",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Co2Biogenic,
        compartment: Compartment::AirIndoor,
        ef31_uuid: "1e6f64b4-4077-4d2d-8185-ad5e9cd7150d",
        ef31_name: "carbon dioxide (biogenic)",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Co2Biogenic,
        compartment: Compartment::ResourceAir,
        ef31_uuid: "da174fac-e567-42d3-99b5-a688913dc88e",
        ef31_name: "carbon dioxide (biogenic)",
        target_unit: "kg",
    },
    // --- Carbon dioxide (land use change) ---
    Entry {
        flow: FlowKey::Co2LandUseChange,
        compartment: Compartment::AirUnspecified,
        ef31_uuid: "adcb79f3-89cf-45fb-b0b2-65558cb2af26",
        ef31_name: "Carbon dioxide (land use change)",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Co2LandUseChange,
        compartment: Compartment::AirUrban,
        ef31_uuid: "1bf31577-1939-49f0-9606-9c7b8fd3021c",
        ef31_name: "Carbon dioxide (land use change)",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Co2LandUseChange,
        compartment: Compartment::AirNonUrban,
        ef31_uuid: "a03c5c88-dfaa-4a2a-9a5d-b6cfc55c5cd2",
        ef31_name: "Carbon dioxide (land use change)",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Co2LandUseChange,
        compartment: Compartment::AirLongTerm,
        ef31_uuid: "9bb0ea62-4dc5-4e50-a085-1683b103f1df",
        ef31_name: "Carbon dioxide (land use change)",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Co2LandUseChange,
        compartment: Compartment::AirIndoor,
        ef31_uuid: "2430229e-2303-478b-88ec-2129890fad44",
        ef31_name: "Carbon dioxide (land use change)",
        target_unit: "kg",
    },
    // --- Methane (fossil) ---
    Entry {
        flow: FlowKey::Ch4Fossil,
        compartment: Compartment::AirUnspecified,
        ef31_uuid: "08a91e70-3ddc-11dd-9610-0050c2490048",
        ef31_name: "methane (fossil)",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Ch4Fossil,
        compartment: Compartment::AirUrban,
        ef31_uuid: "fe0acd60-3ddc-11dd-a8e5-0050c2490048",
        ef31_name: "methane (fossil)",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Ch4Fossil,
        compartment: Compartment::AirNonUrban,
        ef31_uuid: "fe0acd60-3ddc-11dd-a8e6-0050c2490048",
        ef31_name: "methane (fossil)",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Ch4Fossil,
        compartment: Compartment::AirStratosphere,
        ef31_uuid: "fe0acd60-3ddc-11dd-a8e7-0050c2490048",
        ef31_name: "methane (fossil)",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Ch4Fossil,
        compartment: Compartment::AirLongTerm,
        ef31_uuid: "08a91e70-3ddc-11dd-9611-0050c2490048",
        ef31_name: "methane (fossil)",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Ch4Fossil,
        compartment: Compartment::AirIndoor,
        ef31_uuid: "faf1f72c-95d1-4c01-a2ca-679956c491a8",
        ef31_name: "methane (fossil)",
        target_unit: "kg",
    },
    // --- Methane (biogenic) ---
    Entry {
        flow: FlowKey::Ch4Biogenic,
        compartment: Compartment::AirUnspecified,
        ef31_uuid: "fe0acd60-3ddc-11dd-a8e8-0050c2490048",
        ef31_name: "methane (biogenic)",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Ch4Biogenic,
        compartment: Compartment::AirUrban,
        ef31_uuid: "fe0acd60-3ddc-11dd-a8ea-0050c2490048",
        ef31_name: "methane (biogenic)",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Ch4Biogenic,
        compartment: Compartment::AirNonUrban,
        ef31_uuid: "fe0acd60-3ddc-11dd-a8eb-0050c2490048",
        ef31_name: "methane (biogenic)",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Ch4Biogenic,
        compartment: Compartment::AirStratosphere,
        ef31_uuid: "fe0acd60-3ddc-11dd-a8ec-0050c2490048",
        ef31_name: "methane (biogenic)",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Ch4Biogenic,
        compartment: Compartment::AirLongTerm,
        ef31_uuid: "fe0acd60-3ddc-11dd-a8e9-0050c2490048",
        ef31_name: "methane (biogenic)",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Ch4Biogenic,
        compartment: Compartment::AirIndoor,
        ef31_uuid: "be6760c7-30c9-412f-93d0-9a52dbe0c8f2",
        ef31_name: "methane (biogenic)",
        target_unit: "kg",
    },
    // --- Methane (land use change) ---
    Entry {
        flow: FlowKey::Ch4LandUseChange,
        compartment: Compartment::AirUnspecified,
        ef31_uuid: "c714e1e3-8ece-4ab8-99c9-22a903d999ec",
        ef31_name: "methane (land use change)",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Ch4LandUseChange,
        compartment: Compartment::AirUrban,
        ef31_uuid: "8fc2746f-02da-403d-8ab6-59159be34497",
        ef31_name: "methane (land use change)",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Ch4LandUseChange,
        compartment: Compartment::AirNonUrban,
        ef31_uuid: "3c6837c5-1930-4979-8163-a4c726f0a8df",
        ef31_name: "methane (land use change)",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Ch4LandUseChange,
        compartment: Compartment::AirStratosphere,
        ef31_uuid: "bf72358e-7245-4918-b014-e5aefe6a6b7e",
        ef31_name: "methane (land use change)",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Ch4LandUseChange,
        compartment: Compartment::AirLongTerm,
        ef31_uuid: "2e2343b9-91ee-42b4-9188-41f75d2a4f2e",
        ef31_name: "methane (land use change)",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Ch4LandUseChange,
        compartment: Compartment::AirIndoor,
        ef31_uuid: "5fab9188-642c-41b9-ae99-7eee2f48ba5b",
        ef31_name: "methane (land use change)",
        target_unit: "kg",
    },
    // --- Carbon monoxide (fossil) ---
    Entry {
        flow: FlowKey::CoFossil,
        compartment: Compartment::AirUnspecified,
        ef31_uuid: "08a91e70-3ddc-11dd-924e-0050c2490048",
        ef31_name: "carbon monoxide (fossil)",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::CoFossil,
        compartment: Compartment::AirUrban,
        ef31_uuid: "9f20de0e-42bf-4590-8b05-b84c325a1dc1",
        ef31_name: "carbon monoxide (fossil)",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::CoFossil,
        compartment: Compartment::AirNonUrban,
        ef31_uuid: "153f58ea-cb43-4b9d-b3fd-5280d020c114",
        ef31_name: "carbon monoxide (fossil)",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::CoFossil,
        compartment: Compartment::AirStratosphere,
        ef31_uuid: "0c86331f-bdc6-4933-a679-0664eee45d0c",
        ef31_name: "carbon monoxide (fossil)",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::CoFossil,
        compartment: Compartment::AirLongTerm,
        ef31_uuid: "02b0c94f-b234-49fd-901b-8a7f5d5410c0",
        ef31_name: "carbon monoxide (fossil)",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::CoFossil,
        compartment: Compartment::AirIndoor,
        ef31_uuid: "173c2b4f-6466-4f45-820e-02f3392a4129",
        ef31_name: "carbon monoxide (fossil)",
        target_unit: "kg",
    },
    // --- Carbon monoxide (biogenic) ---
    Entry {
        flow: FlowKey::CoBiogenic,
        compartment: Compartment::AirUnspecified,
        ef31_uuid: "8a313a02-e251-11e6-bf01-fe55135034f3",
        ef31_name: "carbon monoxide (biogenic)",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::CoBiogenic,
        compartment: Compartment::AirUrban,
        ef31_uuid: "a29f36f7-efd4-4420-867c-3aa2ecac8cba",
        ef31_name: "carbon monoxide (biogenic)",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::CoBiogenic,
        compartment: Compartment::AirNonUrban,
        ef31_uuid: "242520d7-9e70-4422-af5c-6ea7042703fb",
        ef31_name: "carbon monoxide (biogenic)",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::CoBiogenic,
        compartment: Compartment::AirStratosphere,
        ef31_uuid: "28adb254-63de-4eea-baee-1cdab96554ed",
        ef31_name: "carbon monoxide (biogenic)",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::CoBiogenic,
        compartment: Compartment::AirLongTerm,
        ef31_uuid: "63969afa-e2f6-4833-8def-32244fa4142e",
        ef31_name: "carbon monoxide (biogenic)",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::CoBiogenic,
        compartment: Compartment::AirIndoor,
        ef31_uuid: "311c77dd-a73a-4f30-ab29-b5414fc1d81f",
        ef31_name: "carbon monoxide (biogenic)",
        target_unit: "kg",
    },
    // --- Nitrous oxide (N2O) ---
    Entry {
        flow: FlowKey::N2o,
        compartment: Compartment::AirUnspecified,
        ef31_uuid: "08a91e70-3ddc-11dd-94c3-0050c2490048",
        ef31_name: "nitrous oxide",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::N2o,
        compartment: Compartment::AirUrban,
        ef31_uuid: "08a91e70-3ddc-11dd-94c5-0050c2490048",
        ef31_name: "nitrous oxide",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::N2o,
        compartment: Compartment::AirNonUrban,
        ef31_uuid: "08a91e70-3ddc-11dd-94c6-0050c2490048",
        ef31_name: "nitrous oxide",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::N2o,
        compartment: Compartment::AirStratosphere,
        ef31_uuid: "29061478-6556-11dd-ad8b-0800200c9a66",
        ef31_name: "nitrous oxide",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::N2o,
        compartment: Compartment::AirLongTerm,
        ef31_uuid: "08a91e70-3ddc-11dd-94c4-0050c2490048",
        ef31_name: "nitrous oxide",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::N2o,
        compartment: Compartment::AirIndoor,
        ef31_uuid: "0bea8c86-83f3-4ddd-b817-84cd84535d2b",
        ef31_name: "nitrous oxide",
        target_unit: "kg",
    },
    // --- Sulphur hexafluoride (SF6) ---
    Entry {
        flow: FlowKey::Sf6,
        compartment: Compartment::AirUnspecified,
        ef31_uuid: "fe0acd60-3ddc-11dd-ac51-0050c2490048",
        ef31_name: "sulphur hexafluoride",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Sf6,
        compartment: Compartment::AirUrban,
        ef31_uuid: "4d9a8790-3ddd-11dd-96ea-0050c2490048",
        ef31_name: "sulphur hexafluoride",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Sf6,
        compartment: Compartment::AirNonUrban,
        ef31_uuid: "4d9a8790-3ddd-11dd-96eb-0050c2490048",
        ef31_name: "sulphur hexafluoride",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Sf6,
        compartment: Compartment::AirStratosphere,
        ef31_uuid: "1f314b82-6556-11dd-ad8b-0800200c9a66",
        ef31_name: "sulphur hexafluoride",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Sf6,
        compartment: Compartment::AirLongTerm,
        ef31_uuid: "4d9a8790-3ddd-11dd-96e9-0050c2490048",
        ef31_name: "sulphur hexafluoride",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Sf6,
        compartment: Compartment::AirIndoor,
        ef31_uuid: "2b396256-6890-4c78-8f92-90b1d88ea748",
        ef31_name: "sulphur hexafluoride",
        target_unit: "kg",
    },
    // --- Sulfur dioxide (SO2) ---
    Entry {
        flow: FlowKey::So2,
        compartment: Compartment::AirUnspecified,
        ef31_uuid: "fe0acd60-3ddc-11dd-ac48-0050c2490048",
        ef31_name: "sulfur dioxide",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::So2,
        compartment: Compartment::AirUrban,
        ef31_uuid: "fe0acd60-3ddc-11dd-ac4a-0050c2490048",
        ef31_name: "sulfur dioxide",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::So2,
        compartment: Compartment::AirNonUrban,
        ef31_uuid: "fe0acd60-3ddc-11dd-ac4b-0050c2490048",
        ef31_name: "sulfur dioxide",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::So2,
        compartment: Compartment::AirStratosphere,
        ef31_uuid: "fe0acd60-3ddc-11dd-ac4c-0050c2490048",
        ef31_name: "sulfur dioxide",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::So2,
        compartment: Compartment::AirLongTerm,
        ef31_uuid: "fe0acd60-3ddc-11dd-ac49-0050c2490048",
        ef31_name: "sulfur dioxide",
        target_unit: "kg",
    },
    // --- Nitrogen oxides (NOx) ---
    Entry {
        flow: FlowKey::Nox,
        compartment: Compartment::AirUnspecified,
        ef31_uuid: "f79d0f8f-2b0e-49cb-bed0-b1ea0fbd8625",
        ef31_name: "Nitrogen oxides",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Nox,
        compartment: Compartment::AirUrban,
        ef31_uuid: "e575ebc3-0a3b-4c38-9a2a-13e42c72553b",
        ef31_name: "Nitrogen oxides",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Nox,
        compartment: Compartment::AirNonUrban,
        ef31_uuid: "191b44d4-90c9-465a-8802-93a651b4fd52",
        ef31_name: "Nitrogen oxides",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Nox,
        compartment: Compartment::AirStratosphere,
        ef31_uuid: "1c952836-ea05-43db-9063-0c5e1ee65fa8",
        ef31_name: "Nitrogen oxides",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Nox,
        compartment: Compartment::AirLongTerm,
        ef31_uuid: "2f89fbbd-e428-4de1-8c33-9dd66e53310c",
        ef31_name: "Nitrogen oxides",
        target_unit: "kg",
    },
    // --- Nitrogen dioxide (NO2) ---
    Entry {
        flow: FlowKey::No2,
        compartment: Compartment::AirUnspecified,
        ef31_uuid: "08a91e70-3ddc-11dd-96e5-0050c2490048",
        ef31_name: "nitrogen dioxide",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::No2,
        compartment: Compartment::AirUrban,
        ef31_uuid: "08a91e70-3ddc-11dd-96e7-0050c2490048",
        ef31_name: "nitrogen dioxide",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::No2,
        compartment: Compartment::AirNonUrban,
        ef31_uuid: "08a91e70-3ddc-11dd-96e8-0050c2490048",
        ef31_name: "nitrogen dioxide",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::No2,
        compartment: Compartment::AirStratosphere,
        ef31_uuid: "08a91e70-3ddc-11dd-96e9-0050c2490048",
        ef31_name: "nitrogen dioxide",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::No2,
        compartment: Compartment::AirLongTerm,
        ef31_uuid: "08a91e70-3ddc-11dd-96e6-0050c2490048",
        ef31_name: "nitrogen dioxide",
        target_unit: "kg",
    },
    // --- Nitrogen monoxide (NO) ---
    Entry {
        flow: FlowKey::No,
        compartment: Compartment::AirUnspecified,
        ef31_uuid: "08a91e70-3ddc-11dd-96ee-0050c2490048",
        ef31_name: "nitrogen monoxide",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::No,
        compartment: Compartment::AirUrban,
        ef31_uuid: "08a91e70-3ddc-11dd-96f0-0050c2490048",
        ef31_name: "nitrogen monoxide",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::No,
        compartment: Compartment::AirNonUrban,
        ef31_uuid: "fe0acd60-3ddc-11dd-aa19-0050c2490048",
        ef31_name: "nitrogen monoxide",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::No,
        compartment: Compartment::AirStratosphere,
        ef31_uuid: "fe0acd60-3ddc-11dd-aa1a-0050c2490048",
        ef31_name: "nitrogen monoxide",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::No,
        compartment: Compartment::AirLongTerm,
        ef31_uuid: "08a91e70-3ddc-11dd-96ef-0050c2490048",
        ef31_name: "nitrogen monoxide",
        target_unit: "kg",
    },
    // --- Ammonia (NH3) ---
    Entry {
        flow: FlowKey::Nh3,
        compartment: Compartment::AirUnspecified,
        ef31_uuid: "08a91e70-3ddc-11dd-a2a9-0050c2490048",
        ef31_name: "ammonia",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Nh3,
        compartment: Compartment::AirUrban,
        ef31_uuid: "08a91e70-3ddc-11dd-96ae-0050c2490048",
        ef31_name: "ammonia",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Nh3,
        compartment: Compartment::AirNonUrban,
        ef31_uuid: "08a91e70-3ddc-11dd-96af-0050c2490048",
        ef31_name: "ammonia",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Nh3,
        compartment: Compartment::AirStratosphere,
        ef31_uuid: "2905c64e-6556-11dd-ad8b-0800200c9a66",
        ef31_name: "ammonia",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Nh3,
        compartment: Compartment::AirLongTerm,
        ef31_uuid: "08a91e70-3ddc-11dd-a2aa-0050c2490048",
        ef31_name: "ammonia",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Nh3,
        compartment: Compartment::AirIndoor,
        ef31_uuid: "b4b34336-1832-41e7-8ca5-f08e2517b036",
        ef31_name: "ammonia",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Nh3,
        compartment: Compartment::WaterFresh,
        ef31_uuid: "08a91e70-3ddc-11dd-96b0-0050c2490048",
        ef31_name: "ammonia",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Nh3,
        compartment: Compartment::WaterSea,
        ef31_uuid: "08a91e70-3ddc-11dd-954c-0050c2490048",
        ef31_name: "ammonia",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Nh3,
        compartment: Compartment::WaterUnspecified,
        ef31_uuid: "08a91e70-3ddc-11dd-954a-0050c2490048",
        ef31_name: "ammonia",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Nh3,
        compartment: Compartment::WaterLongTerm,
        ef31_uuid: "08a91e70-3ddc-11dd-96b1-0050c2490048",
        ef31_name: "ammonia",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Nh3,
        compartment: Compartment::SoilAgricultural,
        ef31_uuid: "08a91e70-3ddc-11dd-a2a7-0050c2490048",
        ef31_name: "ammonia",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Nh3,
        compartment: Compartment::SoilNonAgricultural,
        ef31_uuid: "08a91e70-3ddc-11dd-954b-0050c2490048",
        ef31_name: "ammonia",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Nh3,
        compartment: Compartment::SoilUnspecified,
        ef31_uuid: "08a91e70-3ddc-11dd-a2a8-0050c2490048",
        ef31_name: "ammonia",
        target_unit: "kg",
    },
    // --- Particles (PM2.5) ---
    Entry {
        flow: FlowKey::Pm25,
        compartment: Compartment::AirUnspecified,
        ef31_uuid: "08a91e70-3ddc-11dd-9293-0050c2490048",
        ef31_name: "particles (PM2.5)",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Pm25,
        compartment: Compartment::AirUrban,
        ef31_uuid: "08a91e70-3ddc-11dd-9295-0050c2490048",
        ef31_name: "particles (PM2.5)",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Pm25,
        compartment: Compartment::AirNonUrban,
        ef31_uuid: "08a91e70-3ddc-11dd-9296-0050c2490048",
        ef31_name: "particles (PM2.5)",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Pm25,
        compartment: Compartment::AirStratosphere,
        ef31_uuid: "4d9a8790-3ddd-11dd-9368-0050c2490048",
        ef31_name: "particles (PM2.5)",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Pm25,
        compartment: Compartment::AirLongTerm,
        ef31_uuid: "08a91e70-3ddc-11dd-9294-0050c2490048",
        ef31_name: "particles (PM2.5)",
        target_unit: "kg",
    },
    // --- Particles (PM10) ---
    Entry {
        flow: FlowKey::Pm10,
        compartment: Compartment::AirUnspecified,
        ef31_uuid: "08a91e70-3ddc-11dd-91be-0050c2490048",
        ef31_name: "particles (PM10)",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Pm10,
        compartment: Compartment::AirUrban,
        ef31_uuid: "08a91e70-3ddc-11dd-91c0-0050c2490048",
        ef31_name: "particles (PM10)",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Pm10,
        compartment: Compartment::AirNonUrban,
        ef31_uuid: "08a91e70-3ddc-11dd-91c1-0050c2490048",
        ef31_name: "particles (PM10)",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Pm10,
        compartment: Compartment::AirStratosphere,
        ef31_uuid: "64b1f56e-6556-11dd-ad8b-0800200c9a66",
        ef31_name: "particles (PM10)",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Pm10,
        compartment: Compartment::AirLongTerm,
        ef31_uuid: "08a91e70-3ddc-11dd-91bf-0050c2490048",
        ef31_name: "particles (PM10)",
        target_unit: "kg",
    },
    // --- NMVOC ---
    Entry {
        flow: FlowKey::Nmvoc,
        compartment: Compartment::AirUnspecified,
        ef31_uuid: "08a91e70-3ddc-11dd-a302-0050c2490048",
        ef31_name: "non-methane volatile organic compounds",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Nmvoc,
        compartment: Compartment::AirUrban,
        ef31_uuid: "08a91e70-3ddc-11dd-a304-0050c2490048",
        ef31_name: "non-methane volatile organic compounds",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Nmvoc,
        compartment: Compartment::AirNonUrban,
        ef31_uuid: "08a91e70-3ddc-11dd-a305-0050c2490048",
        ef31_name: "non-methane volatile organic compounds",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Nmvoc,
        compartment: Compartment::AirStratosphere,
        ef31_uuid: "fe0acd60-3ddc-11dd-aadb-0050c2490048",
        ef31_name: "non-methane volatile organic compounds",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Nmvoc,
        compartment: Compartment::AirLongTerm,
        ef31_uuid: "08a91e70-3ddc-11dd-a303-0050c2490048",
        ef31_name: "non-methane volatile organic compounds",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Nmvoc,
        compartment: Compartment::AirIndoor,
        ef31_uuid: "3fcaafc9-57bc-4c41-a040-dcbe7dcfd2b8",
        ef31_name: "non-methane volatile organic compounds",
        target_unit: "kg",
    },
    // --- Eutrophying ions & nutrients ---
    Entry {
        flow: FlowKey::Nitrate,
        compartment: Compartment::WaterFresh,
        ef31_uuid: "4d9a8790-3ddd-11dd-8d68-0050c2490048",
        ef31_name: "nitrate",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Nitrate,
        compartment: Compartment::WaterSea,
        ef31_uuid: "fe0acd60-3ddc-11dd-aa32-0050c2490048",
        ef31_name: "nitrate",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Nitrate,
        compartment: Compartment::WaterUnspecified,
        ef31_uuid: "fe0acd60-3ddc-11dd-aa31-0050c2490048",
        ef31_name: "nitrate",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Nitrate,
        compartment: Compartment::WaterLongTerm,
        ef31_uuid: "fe0acd60-3ddc-11dd-aa30-0050c2490048",
        ef31_name: "nitrate",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Nitrate,
        compartment: Compartment::AirUnspecified,
        ef31_uuid: "08a91e70-3ddc-11dd-96d7-0050c2490048",
        ef31_name: "nitrate",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Nitrate,
        compartment: Compartment::AirUrban,
        ef31_uuid: "4d9a8790-3ddd-11dd-8d66-0050c2490048",
        ef31_name: "nitrate",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Nitrate,
        compartment: Compartment::AirNonUrban,
        ef31_uuid: "4d9a8790-3ddd-11dd-8d67-0050c2490048",
        ef31_name: "nitrate",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Phosphate,
        compartment: Compartment::WaterFresh,
        ef31_uuid: "08a91e70-3ddc-11dd-9787-0050c2490048",
        ef31_name: "phosphate",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Phosphate,
        compartment: Compartment::WaterSea,
        ef31_uuid: "08a91e70-3ddc-11dd-978a-0050c2490048",
        ef31_name: "phosphate",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Phosphate,
        compartment: Compartment::WaterUnspecified,
        ef31_uuid: "08a91e70-3ddc-11dd-9789-0050c2490048",
        ef31_name: "phosphate",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Phosphate,
        compartment: Compartment::WaterLongTerm,
        ef31_uuid: "08a91e70-3ddc-11dd-9788-0050c2490048",
        ef31_name: "phosphate",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Phosphate,
        compartment: Compartment::SoilAgricultural,
        ef31_uuid: "32ccd36b-6556-11dd-ad8b-0800200c9a66",
        ef31_name: "phosphate",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Phosphate,
        compartment: Compartment::SoilNonAgricultural,
        ef31_uuid: "32ccd36d-6556-11dd-ad8b-0800200c9a66",
        ef31_name: "phosphate",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Phosphate,
        compartment: Compartment::SoilUnspecified,
        ef31_uuid: "32ccd36e-6556-11dd-ad8b-0800200c9a66",
        ef31_name: "phosphate",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Phosphorus,
        compartment: Compartment::WaterFresh,
        ef31_uuid: "25d5cc35-2827-4541-9412-fa45c9313bbe",
        ef31_name: "Phosphorus",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Phosphorus,
        compartment: Compartment::WaterSea,
        ef31_uuid: "675f43c1-0d9b-4ce0-bc9d-45d6a0f404dc",
        ef31_name: "Phosphorus",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Phosphorus,
        compartment: Compartment::WaterUnspecified,
        ef31_uuid: "410e1215-9953-46ce-a878-2079353eb801",
        ef31_name: "Phosphorus",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Phosphorus,
        compartment: Compartment::WaterLongTerm,
        ef31_uuid: "db1c14ab-268c-45f4-9970-4a41319aa54f",
        ef31_name: "Phosphorus",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Phosphorus,
        compartment: Compartment::SoilAgricultural,
        ef31_uuid: "91d7d456-4c1f-4251-8cb9-05ead4596546",
        ef31_name: "Phosphorus",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Phosphorus,
        compartment: Compartment::SoilNonAgricultural,
        ef31_uuid: "63bdc31c-8ddf-4b10-bbe1-e27b57b9858b",
        ef31_name: "Phosphorus",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Phosphorus,
        compartment: Compartment::SoilUnspecified,
        ef31_uuid: "601311d7-4d5c-4d49-b131-69b73793ad0f",
        ef31_name: "Phosphorus",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Phosphorus,
        compartment: Compartment::ResourceGround,
        ef31_uuid: "041f5cea-6556-11dd-ad8b-0800200c9a66",
        ef31_name: "phosphorus",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Ammonium,
        compartment: Compartment::WaterFresh,
        ef31_uuid: "fe0acd60-3ddc-11dd-aaa5-0050c2490048",
        ef31_name: "ammonium",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Ammonium,
        compartment: Compartment::WaterSea,
        ef31_uuid: "08a91e70-3ddc-11dd-97d5-0050c2490048",
        ef31_name: "ammonium",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Ammonium,
        compartment: Compartment::WaterUnspecified,
        ef31_uuid: "08a91e70-3ddc-11dd-97d4-0050c2490048",
        ef31_name: "ammonium",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Ammonium,
        compartment: Compartment::WaterLongTerm,
        ef31_uuid: "08a91e70-3ddc-11dd-97d3-0050c2490048",
        ef31_name: "ammonium",
        target_unit: "kg",
    },
    // --- Water (AWARE, canonical m3) ---
    Entry {
        flow: FlowKey::WaterRiver,
        compartment: Compartment::ResourceWater,
        ef31_uuid: "805a7346-1664-4483-afe3-4b224be5e361",
        ef31_name: "river water",
        target_unit: "m3",
    },
    Entry {
        flow: FlowKey::WaterLake,
        compartment: Compartment::ResourceWater,
        ef31_uuid: "c506b970-7b92-452f-8d6f-05d4f203d958",
        ef31_name: "lake water",
        target_unit: "m3",
    },
    Entry {
        flow: FlowKey::WaterGround,
        compartment: Compartment::ResourceWater,
        ef31_uuid: "4f462198-40cd-4184-8733-86648a20dc3f",
        ef31_name: "ground water",
        target_unit: "m3",
    },
    Entry {
        flow: FlowKey::WaterCooling,
        compartment: Compartment::ResourceWater,
        ef31_uuid: "21868f36-62ab-4e8e-98ed-7106228c17be",
        ef31_name: "Water to Cooling",
        target_unit: "m3",
    },
    Entry {
        flow: FlowKey::WaterTurbine,
        compartment: Compartment::ResourceWater,
        ef31_uuid: "9575e5d0-f865-4ad1-9d98-6b0d6e275780",
        ef31_name: "Water to turbine",
        target_unit: "m3",
    },
    Entry {
        flow: FlowKey::WaterUnspecified,
        compartment: Compartment::ResourceWater,
        ef31_uuid: "419682fe-60fb-4b43-be89-bf2824b51104",
        ef31_name: "water",
        target_unit: "m3",
    },
    Entry {
        flow: FlowKey::WaterUnspecified,
        compartment: Compartment::WaterFresh,
        ef31_uuid: "5e50fc01-19c6-4377-a1cc-bc65a12498ea",
        ef31_name: "Water",
        target_unit: "m3",
    },
    Entry {
        flow: FlowKey::WaterUnspecified,
        compartment: Compartment::WaterUnspecified,
        ef31_uuid: "a3876d9b-a3e8-4680-861a-4e08642f1392",
        ef31_name: "Water",
        target_unit: "m3",
    },
    Entry {
        flow: FlowKey::WaterCooling,
        compartment: Compartment::WaterFresh,
        ef31_uuid: "e2f7117d-06a4-49d8-9f5c-ae1a1f18ffb2",
        ef31_name: "Water from cooling",
        target_unit: "m3",
    },
    Entry {
        flow: FlowKey::WaterTurbine,
        compartment: Compartment::WaterFresh,
        ef31_uuid: "73fb4dab-b979-4dcc-8616-2193fc154255",
        ef31_name: "Water from turbine",
        target_unit: "m3",
    },
    Entry {
        flow: FlowKey::WaterUnspecified,
        compartment: Compartment::AirUnspecified,
        ef31_uuid: "0342f5e5-b53e-4cec-9e67-fb197f24fff0",
        ef31_name: "Water",
        target_unit: "m3",
    },
    Entry {
        flow: FlowKey::WaterUnspecified,
        compartment: Compartment::AirUrban,
        ef31_uuid: "3960d174-95af-41ac-a7f3-a946cd237245",
        ef31_name: "Water",
        target_unit: "m3",
    },
    Entry {
        flow: FlowKey::WaterUnspecified,
        compartment: Compartment::AirNonUrban,
        ef31_uuid: "896d1d1e-2b87-4a83-b209-11a2ea997b49",
        ef31_name: "Water",
        target_unit: "m3",
    },
    Entry {
        flow: FlowKey::WaterUnspecified,
        compartment: Compartment::AirStratosphere,
        ef31_uuid: "5cfda72a-b91b-4f7c-a8d4-1f8265d8cd4c",
        ef31_name: "Water",
        target_unit: "m3",
    },
    Entry {
        flow: FlowKey::WaterUnspecified,
        compartment: Compartment::AirLongTerm,
        ef31_uuid: "2461cd99-2340-41b0-a110-1709835dea3f",
        ef31_name: "Water",
        target_unit: "m3",
    },
    // --- Acid gases & benzene ---
    Entry {
        flow: FlowKey::Benzene,
        compartment: Compartment::AirUnspecified,
        ef31_uuid: "08a91e70-3ddc-11dd-9202-0050c2490048",
        ef31_name: "benzene",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Benzene,
        compartment: Compartment::AirUrban,
        ef31_uuid: "08a91e70-3ddc-11dd-9204-0050c2490048",
        ef31_name: "benzene",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Benzene,
        compartment: Compartment::AirNonUrban,
        ef31_uuid: "08a91e70-3ddc-11dd-9205-0050c2490048",
        ef31_name: "benzene",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Benzene,
        compartment: Compartment::WaterFresh,
        ef31_uuid: "08a91e70-3ddc-11dd-9207-0050c2490048",
        ef31_name: "benzene",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Hcl,
        compartment: Compartment::AirUnspecified,
        ef31_uuid: "fe0acd60-3ddc-11dd-aab0-0050c2490048",
        ef31_name: "hydrogen chloride",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Hcl,
        compartment: Compartment::AirUrban,
        ef31_uuid: "08a91e70-3ddc-11dd-97fb-0050c2490048",
        ef31_name: "hydrogen chloride",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Hcl,
        compartment: Compartment::AirNonUrban,
        ef31_uuid: "08a91e70-3ddc-11dd-97fc-0050c2490048",
        ef31_name: "hydrogen chloride",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Hf,
        compartment: Compartment::AirUnspecified,
        ef31_uuid: "08a91e70-3ddc-11dd-9804-0050c2490048",
        ef31_name: "hydrogen fluoride",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Hf,
        compartment: Compartment::AirUrban,
        ef31_uuid: "fe0acd60-3ddc-11dd-aab1-0050c2490048",
        ef31_name: "hydrogen fluoride",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Hf,
        compartment: Compartment::AirNonUrban,
        ef31_uuid: "fe0acd60-3ddc-11dd-aab2-0050c2490048",
        ef31_name: "hydrogen fluoride",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::H2s,
        compartment: Compartment::AirUnspecified,
        ef31_uuid: "08a91e70-3ddc-11dd-94a9-0050c2490048",
        ef31_name: "hydrogen sulfide",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::H2s,
        compartment: Compartment::AirUrban,
        ef31_uuid: "08a91e70-3ddc-11dd-94ab-0050c2490048",
        ef31_name: "hydrogen sulfide",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::H2s,
        compartment: Compartment::AirNonUrban,
        ef31_uuid: "08a91e70-3ddc-11dd-94ac-0050c2490048",
        ef31_name: "hydrogen sulfide",
        target_unit: "kg",
    },
    // --- Heavy metals & elemental resources ---
    Entry {
        flow: FlowKey::Mercury,
        compartment: Compartment::AirUnspecified,
        ef31_uuid: "fe0acd60-3ddc-11dd-a8c4-0050c2490048",
        ef31_name: "mercury",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Mercury,
        compartment: Compartment::AirUrban,
        ef31_uuid: "fe0acd60-3ddc-11dd-a8c6-0050c2490048",
        ef31_name: "mercury",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Mercury,
        compartment: Compartment::AirNonUrban,
        ef31_uuid: "fe0acd60-3ddc-11dd-a8c7-0050c2490048",
        ef31_name: "mercury",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Mercury,
        compartment: Compartment::WaterFresh,
        ef31_uuid: "fe0acd60-3ddc-11dd-a8c8-0050c2490048",
        ef31_name: "mercury",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Mercury,
        compartment: Compartment::SoilAgricultural,
        ef31_uuid: "08a91e70-3ddc-11dd-95f8-0050c2490048",
        ef31_name: "mercury",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Mercury,
        compartment: Compartment::ResourceGround,
        ef31_uuid: "fe0acd60-3ddc-11dd-a8cd-0050c2490048",
        ef31_name: "mercury",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Lead,
        compartment: Compartment::AirUnspecified,
        ef31_uuid: "4d9a8790-3ddd-11dd-91dc-0050c2490048",
        ef31_name: "lead",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Lead,
        compartment: Compartment::AirUrban,
        ef31_uuid: "4d9a8790-3ddd-11dd-91de-0050c2490048",
        ef31_name: "lead",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Lead,
        compartment: Compartment::AirNonUrban,
        ef31_uuid: "4d9a8790-3ddd-11dd-91df-0050c2490048",
        ef31_name: "lead",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Lead,
        compartment: Compartment::WaterFresh,
        ef31_uuid: "4d9a8790-3ddd-11dd-91e0-0050c2490048",
        ef31_name: "lead",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Lead,
        compartment: Compartment::SoilAgricultural,
        ef31_uuid: "fe0acd60-3ddc-11dd-a97d-0050c2490048",
        ef31_name: "lead",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Lead,
        compartment: Compartment::ResourceGround,
        ef31_uuid: "fe0acd60-3ddc-11dd-ae5d-0050c2490048",
        ef31_name: "lead",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Cadmium,
        compartment: Compartment::AirUnspecified,
        ef31_uuid: "08a91e70-3ddc-11dd-9674-0050c2490048",
        ef31_name: "cadmium",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Cadmium,
        compartment: Compartment::AirUrban,
        ef31_uuid: "fe0acd60-3ddc-11dd-a28e-0050c2490048",
        ef31_name: "cadmium",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Cadmium,
        compartment: Compartment::AirNonUrban,
        ef31_uuid: "fe0acd60-3ddc-11dd-a28f-0050c2490048",
        ef31_name: "cadmium",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Cadmium,
        compartment: Compartment::WaterFresh,
        ef31_uuid: "fe0acd60-3ddc-11dd-a290-0050c2490048",
        ef31_name: "cadmium",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Cadmium,
        compartment: Compartment::SoilAgricultural,
        ef31_uuid: "08a91e70-3ddc-11dd-9672-0050c2490048",
        ef31_name: "cadmium",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Cadmium,
        compartment: Compartment::ResourceGround,
        ef31_uuid: "fe0acd60-3ddc-11dd-a295-0050c2490048",
        ef31_name: "cadmium",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Arsenic,
        compartment: Compartment::AirUnspecified,
        ef31_uuid: "08a91e70-3ddc-11dd-91d7-0050c2490048",
        ef31_name: "arsenic",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Arsenic,
        compartment: Compartment::AirUrban,
        ef31_uuid: "08a91e70-3ddc-11dd-91d9-0050c2490048",
        ef31_name: "arsenic",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Arsenic,
        compartment: Compartment::AirNonUrban,
        ef31_uuid: "08a91e70-3ddc-11dd-91de-0050c2490048",
        ef31_name: "arsenic",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Arsenic,
        compartment: Compartment::WaterFresh,
        ef31_uuid: "08a91e70-3ddc-11dd-91df-0050c2490048",
        ef31_name: "arsenic",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Arsenic,
        compartment: Compartment::SoilAgricultural,
        ef31_uuid: "08a91e70-3ddc-11dd-91dd-0050c2490048",
        ef31_name: "arsenic",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Arsenic,
        compartment: Compartment::ResourceGround,
        ef31_uuid: "08a91e70-3ddc-11dd-91e4-0050c2490048",
        ef31_name: "arsenic",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Chromium,
        compartment: Compartment::AirUnspecified,
        ef31_uuid: "08a91e70-3ddc-11dd-9acc-0050c2490048",
        ef31_name: "chromium",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Chromium,
        compartment: Compartment::AirUrban,
        ef31_uuid: "08a91e70-3ddc-11dd-9ace-0050c2490048",
        ef31_name: "chromium",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Chromium,
        compartment: Compartment::AirNonUrban,
        ef31_uuid: "08a91e70-3ddc-11dd-9f72-0050c2490048",
        ef31_name: "chromium",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Chromium,
        compartment: Compartment::WaterFresh,
        ef31_uuid: "08a91e70-3ddc-11dd-9f73-0050c2490048",
        ef31_name: "chromium",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Chromium,
        compartment: Compartment::SoilAgricultural,
        ef31_uuid: "08a91e70-3ddc-11dd-9aca-0050c2490048",
        ef31_name: "chromium",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Chromium,
        compartment: Compartment::ResourceGround,
        ef31_uuid: "08a91e70-3ddc-11dd-9f78-0050c2490048",
        ef31_name: "chromium",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Copper,
        compartment: Compartment::AirUnspecified,
        ef31_uuid: "fe0acd60-3ddc-11dd-a7a0-0050c2490048",
        ef31_name: "copper",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Copper,
        compartment: Compartment::AirUrban,
        ef31_uuid: "fe0acd60-3ddc-11dd-a7a2-0050c2490048",
        ef31_name: "copper",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Copper,
        compartment: Compartment::AirNonUrban,
        ef31_uuid: "fe0acd60-3ddc-11dd-a7a3-0050c2490048",
        ef31_name: "copper",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Copper,
        compartment: Compartment::WaterFresh,
        ef31_uuid: "fe0acd60-3ddc-11dd-a7a4-0050c2490048",
        ef31_name: "copper",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Copper,
        compartment: Compartment::SoilAgricultural,
        ef31_uuid: "fe0acd60-3ddc-11dd-a79e-0050c2490048",
        ef31_name: "copper",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Copper,
        compartment: Compartment::ResourceGround,
        ef31_uuid: "fe0acd60-3ddc-11dd-ae5c-0050c2490048",
        ef31_name: "copper",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Zinc,
        compartment: Compartment::AirUnspecified,
        ef31_uuid: "08a91e70-3ddc-11dd-94e3-0050c2490048",
        ef31_name: "zinc",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Zinc,
        compartment: Compartment::AirUrban,
        ef31_uuid: "08a91e70-3ddc-11dd-94e5-0050c2490048",
        ef31_name: "zinc",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Zinc,
        compartment: Compartment::AirNonUrban,
        ef31_uuid: "08a91e70-3ddc-11dd-94e6-0050c2490048",
        ef31_name: "zinc",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Zinc,
        compartment: Compartment::WaterFresh,
        ef31_uuid: "08a91e70-3ddc-11dd-94e7-0050c2490048",
        ef31_name: "zinc",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Zinc,
        compartment: Compartment::SoilAgricultural,
        ef31_uuid: "4d9a8790-3ddd-11dd-96a9-0050c2490048",
        ef31_name: "zinc",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Zinc,
        compartment: Compartment::SoilNonAgricultural,
        ef31_uuid: "08a91e70-3ddc-11dd-94ea-0050c2490048",
        ef31_name: "zinc",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Zinc,
        compartment: Compartment::SoilUnspecified,
        ef31_uuid: "4d9a8790-3ddd-11dd-96aa-0050c2490048",
        ef31_name: "zinc",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Zinc,
        compartment: Compartment::ResourceGround,
        ef31_uuid: "64b1ce4a-6556-11dd-ad8b-0800200c9a66",
        ef31_name: "zinc",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Nickel,
        compartment: Compartment::AirUnspecified,
        ef31_uuid: "08a91e70-3ddc-11dd-96c8-0050c2490048",
        ef31_name: "nickel",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Nickel,
        compartment: Compartment::AirUrban,
        ef31_uuid: "08a91e70-3ddc-11dd-96ca-0050c2490048",
        ef31_name: "nickel",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Nickel,
        compartment: Compartment::AirNonUrban,
        ef31_uuid: "08a91e70-3ddc-11dd-96cb-0050c2490048",
        ef31_name: "nickel",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Nickel,
        compartment: Compartment::WaterFresh,
        ef31_uuid: "08a91e70-3ddc-11dd-96cc-0050c2490048",
        ef31_name: "nickel",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Nickel,
        compartment: Compartment::SoilAgricultural,
        ef31_uuid: "08a91e70-3ddc-11dd-96c6-0050c2490048",
        ef31_name: "nickel",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Nickel,
        compartment: Compartment::ResourceGround,
        ef31_uuid: "08a91e70-3ddc-11dd-96d1-0050c2490048",
        ef31_name: "nickel",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Iron,
        compartment: Compartment::ResourceGround,
        ef31_uuid: "08a91e70-3ddc-11dd-959a-0050c2490048",
        ef31_name: "iron",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Iron,
        compartment: Compartment::AirUnspecified,
        ef31_uuid: "08a91e70-3ddc-11dd-9591-0050c2490048",
        ef31_name: "iron",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Iron,
        compartment: Compartment::WaterFresh,
        ef31_uuid: "08a91e70-3ddc-11dd-9595-0050c2490048",
        ef31_name: "iron",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Aluminium,
        compartment: Compartment::ResourceGround,
        ef31_uuid: "fe0acd60-3ddc-11dd-ab5f-0050c2490048",
        ef31_name: "aluminium",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Aluminium,
        compartment: Compartment::AirUnspecified,
        ef31_uuid: "fe0acd60-3ddc-11dd-a72e-0050c2490048",
        ef31_name: "aluminium",
        target_unit: "kg",
    },
    Entry {
        flow: FlowKey::Aluminium,
        compartment: Compartment::WaterFresh,
        ef31_uuid: "fe0acd60-3ddc-11dd-a732-0050c2490048",
        ef31_name: "aluminium",
        target_unit: "kg",
    },
    // --- Ionizing radiation (canonical kBq) ---
    Entry {
        flow: FlowKey::Carbon14,
        compartment: Compartment::AirUnspecified,
        ef31_uuid: "08a91e70-3ddc-11dd-9257-0050c2490048",
        ef31_name: "carbon-14",
        target_unit: "kBq",
    },
    Entry {
        flow: FlowKey::Carbon14,
        compartment: Compartment::AirUrban,
        ef31_uuid: "08a91e70-3ddc-11dd-9259-0050c2490048",
        ef31_name: "carbon-14",
        target_unit: "kBq",
    },
    Entry {
        flow: FlowKey::Carbon14,
        compartment: Compartment::AirNonUrban,
        ef31_uuid: "08a91e70-3ddc-11dd-925a-0050c2490048",
        ef31_name: "carbon-14",
        target_unit: "kBq",
    },
    Entry {
        flow: FlowKey::Carbon14,
        compartment: Compartment::WaterFresh,
        ef31_uuid: "08a91e70-3ddc-11dd-925b-0050c2490048",
        ef31_name: "carbon-14",
        target_unit: "kBq",
    },
    Entry {
        flow: FlowKey::Carbon14,
        compartment: Compartment::WaterSea,
        ef31_uuid: "08a91e70-3ddc-11dd-9ded-0050c2490048",
        ef31_name: "carbon-14",
        target_unit: "kBq",
    },
    Entry {
        flow: FlowKey::Radon222,
        compartment: Compartment::AirUnspecified,
        ef31_uuid: "fe0acd60-3ddc-11dd-abb0-0050c2490048",
        ef31_name: "radon-222",
        target_unit: "kBq",
    },
    Entry {
        flow: FlowKey::Radon222,
        compartment: Compartment::AirUrban,
        ef31_uuid: "fe0acd60-3ddc-11dd-abb2-0050c2490048",
        ef31_name: "radon-222",
        target_unit: "kBq",
    },
    Entry {
        flow: FlowKey::Radon222,
        compartment: Compartment::AirNonUrban,
        ef31_uuid: "fe0acd60-3ddc-11dd-abb3-0050c2490048",
        ef31_name: "radon-222",
        target_unit: "kBq",
    },
    Entry {
        flow: FlowKey::Radon222,
        compartment: Compartment::AirLongTerm,
        ef31_uuid: "fe0acd60-3ddc-11dd-abb1-0050c2490048",
        ef31_name: "radon-222",
        target_unit: "kBq",
    },
    Entry {
        flow: FlowKey::Krypton85,
        compartment: Compartment::AirUnspecified,
        ef31_uuid: "08a91e70-3ddc-11dd-95ca-0050c2490048",
        ef31_name: "krypton-85",
        target_unit: "kBq",
    },
    Entry {
        flow: FlowKey::Krypton85,
        compartment: Compartment::AirUrban,
        ef31_uuid: "08a91e70-3ddc-11dd-95cc-0050c2490048",
        ef31_name: "krypton-85",
        target_unit: "kBq",
    },
    Entry {
        flow: FlowKey::Krypton85,
        compartment: Compartment::AirNonUrban,
        ef31_uuid: "08a91e70-3ddc-11dd-95cd-0050c2490048",
        ef31_name: "krypton-85",
        target_unit: "kBq",
    },
    Entry {
        flow: FlowKey::Tritium,
        compartment: Compartment::AirUnspecified,
        ef31_uuid: "08a91e70-3ddc-11dd-94b2-0050c2490048",
        ef31_name: "hydrogen-3",
        target_unit: "kBq",
    },
    Entry {
        flow: FlowKey::Tritium,
        compartment: Compartment::AirUrban,
        ef31_uuid: "08a91e70-3ddc-11dd-94b4-0050c2490048",
        ef31_name: "hydrogen-3",
        target_unit: "kBq",
    },
    Entry {
        flow: FlowKey::Tritium,
        compartment: Compartment::AirNonUrban,
        ef31_uuid: "08a91e70-3ddc-11dd-94b5-0050c2490048",
        ef31_name: "hydrogen-3",
        target_unit: "kBq",
    },
    Entry {
        flow: FlowKey::Tritium,
        compartment: Compartment::WaterFresh,
        ef31_uuid: "08a91e70-3ddc-11dd-94b6-0050c2490048",
        ef31_name: "hydrogen-3",
        target_unit: "kBq",
    },
    Entry {
        flow: FlowKey::Tritium,
        compartment: Compartment::WaterSea,
        ef31_uuid: "08a91e70-3ddc-11dd-94b9-0050c2490048",
        ef31_name: "hydrogen-3",
        target_unit: "kBq",
    },
    Entry {
        flow: FlowKey::Iodine129,
        compartment: Compartment::AirUnspecified,
        ef31_uuid: "fe0acd60-3ddc-11dd-a7c3-0050c2490048",
        ef31_name: "iodine-129",
        target_unit: "kBq",
    },
    Entry {
        flow: FlowKey::Iodine129,
        compartment: Compartment::WaterFresh,
        ef31_uuid: "fe0acd60-3ddc-11dd-a7e8-0050c2490048",
        ef31_name: "iodine-129",
        target_unit: "kBq",
    },
    Entry {
        flow: FlowKey::Iodine129,
        compartment: Compartment::WaterSea,
        ef31_uuid: "fe0acd60-3ddc-11dd-a7eb-0050c2490048",
        ef31_name: "iodine-129",
        target_unit: "kBq",
    },
    Entry {
        flow: FlowKey::Cesium137,
        compartment: Compartment::AirUnspecified,
        ef31_uuid: "4d9a8790-3ddd-11dd-9b37-0050c2490048",
        ef31_name: "cesium-137",
        target_unit: "kBq",
    },
    Entry {
        flow: FlowKey::Cesium137,
        compartment: Compartment::WaterFresh,
        ef31_uuid: "4d9a8790-3ddd-11dd-9b3b-0050c2490048",
        ef31_name: "cesium-137",
        target_unit: "kBq",
    },
    Entry {
        flow: FlowKey::Cesium137,
        compartment: Compartment::WaterSea,
        ef31_uuid: "4d9a8790-3ddd-11dd-9b3e-0050c2490048",
        ef31_name: "cesium-137",
        target_unit: "kBq",
    },
    // --- Energy resources (canonical MJ) ---
    Entry {
        flow: FlowKey::CrudeOil,
        compartment: Compartment::ResourceGround,
        ef31_uuid: "fe0acd60-3ddc-11dd-a6f8-0050c2490048",
        ef31_name: "crude oil",
        target_unit: "MJ",
    },
    Entry {
        flow: FlowKey::NaturalGas,
        compartment: Compartment::ResourceGround,
        ef31_uuid: "fe0acd60-3ddc-11dd-a6fa-0050c2490048",
        ef31_name: "natural gas",
        target_unit: "MJ",
    },
    Entry {
        flow: FlowKey::HardCoal,
        compartment: Compartment::ResourceGround,
        ef31_uuid: "fe0acd60-3ddc-11dd-a6fc-0050c2490048",
        ef31_name: "hard coal",
        target_unit: "MJ",
    },
    Entry {
        flow: FlowKey::BrownCoal,
        compartment: Compartment::ResourceGround,
        ef31_uuid: "fe0acd60-3ddc-11dd-a6f9-0050c2490048",
        ef31_name: "brown coal",
        target_unit: "MJ",
    },
    Entry {
        flow: FlowKey::Peat,
        compartment: Compartment::ResourceGround,
        ef31_uuid: "e2fba107-6555-11dd-ad8b-0800200c9a66",
        ef31_name: "peat",
        target_unit: "MJ",
    },
    Entry {
        flow: FlowKey::Uranium,
        compartment: Compartment::ResourceGround,
        ef31_uuid: "3e4d2966-6556-11dd-ad8b-0800200c9a66",
        ef31_name: "uranium",
        target_unit: "MJ",
    },
];

#[allow(clippy::too_many_arguments)]
fn has_identifier_conflict(
    core_by_name: Option<FlowKey>,
    core_by_cas: Option<FlowKey>,
    ext_by_name: Option<&extended::ExtendedNameEntry>,
    ext_by_cas: Option<extended::ExtendedTarget>,
    ext_name_recognition: extended::ExtendedNameRecognition,
    normalized_cas: Option<&str>,
    ext_cas_recognized: bool,
) -> bool {
    use extended::ExtendedNameRecognition;

    let input_cas_recognized = core_by_cas.is_some() || ext_cas_recognized;

    // Cross-identifier conflict checks across core and extended tables, including
    // compartment-independent recognized names (with or without canonical CAS) and
    // verified speciation conflict aliases so mismatched identifiers fail closed.
    if let (Some(name_flow), Some(cas_flow)) = (core_by_name, core_by_cas) {
        if !same_chemical(name_flow, cas_flow) {
            return true;
        }
    } else if let (Some(name_flow), None) = (core_by_name, core_by_cas) {
        if let Some(cas) = normalized_cas
            && ext_cas_recognized
            && core_cas_for_flow(name_flow) != Some(cas)
        {
            return true;
        }
    } else if let (None, Some(cas_flow)) = (core_by_name, core_by_cas) {
        let cas_flow_cas = core_cas_for_flow(cas_flow);
        if ext_by_name.is_some_and(|ext_name| ext_name.canonical_cas != cas_flow_cas) {
            return true;
        }
        match ext_name_recognition {
            ExtendedNameRecognition::RecognizedWithCas(name_cas)
                if Some(name_cas) != cas_flow_cas =>
            {
                return true;
            }
            ExtendedNameRecognition::RecognizedWithAnyCas(allowed_cas)
                if !cas_flow_cas.is_some_and(|c| allowed_cas.contains(&c)) =>
            {
                return true;
            }
            ExtendedNameRecognition::RecognizedWithoutCas
            | ExtendedNameRecognition::RecognizedAmbiguousCas => return true,
            ExtendedNameRecognition::Unknown
            | ExtendedNameRecognition::RecognizedWithCas(_)
            | ExtendedNameRecognition::RecognizedWithAnyCas(_) => {}
        }
    }

    if let (Some(ext_name), Some(ext_cas)) = (ext_by_name, ext_by_cas)
        && ext_name.target.ef31_uuid != ext_cas.ef31_uuid
    {
        return true;
    }

    if input_cas_recognized && let Some(input_cas) = normalized_cas {
        match ext_name_recognition {
            ExtendedNameRecognition::RecognizedWithCas(name_cas) if name_cas != input_cas => {
                return true;
            }
            ExtendedNameRecognition::RecognizedWithAnyCas(allowed_cas)
                if !allowed_cas.contains(&input_cas) =>
            {
                return true;
            }
            ExtendedNameRecognition::RecognizedWithoutCas
            | ExtendedNameRecognition::RecognizedAmbiguousCas => return true,
            ExtendedNameRecognition::Unknown
            | ExtendedNameRecognition::RecognizedWithCas(_)
            | ExtendedNameRecognition::RecognizedWithAnyCas(_) => {}
        }
    }

    false
}

pub fn lookup(
    name: &str,
    cas_number: Option<&str>,
    leaf_category: &str,
    is_input: bool,
    raw_unit: Option<&str>,
) -> LookupOutcome {
    let normalized_name = normalize_name(name);
    let normalized_cas = cas_number.and_then(normalize_cas);
    let compartment = if is_input
        && leaf_category == "Resources from biosphere"
        && matches!(
            normalized_name.as_str(),
            "carbon dioxide, in air" | "carbon dioxide, biogenic" | "carbon dioxide (biogenic)"
        ) {
        Some(Compartment::ResourceAir)
    } else {
        Compartment::from_leaf(leaf_category, is_input)
    };

    let probe_compartment = compartment.unwrap_or(Compartment::AirUnspecified);
    let core_by_name = match_flow_by_name(&normalized_name, probe_compartment);
    let core_by_cas =
        cas_number.and_then(|cas| match_flow_by_cas(cas, &normalized_name, probe_compartment));
    let ext_by_name = compartment.and_then(|c| extended::lookup_by_name(&normalized_name, c));
    let ext_by_cas = compartment.and_then(|c| {
        normalized_cas
            .as_deref()
            .and_then(|cas| extended::lookup_by_cas(cas, c))
    });
    let ext_name_recognition = extended::recognize_extended_name(&normalized_name);
    let ext_cas_recognized = normalized_cas
        .as_deref()
        .is_some_and(extended::is_recognized_extended_cas);

    // Check compartment-independent identifier conflicts BEFORE rejecting unsupported
    // compartments so contradictory (name, CAS) pairs always emit `Conflict`.
    if has_identifier_conflict(
        core_by_name,
        core_by_cas,
        ext_by_name,
        ext_by_cas,
        ext_name_recognition,
        normalized_cas.as_deref(),
        ext_cas_recognized,
    ) {
        return LookupOutcome::Conflict;
    }

    let Some(compartment) = compartment else {
        return LookupOutcome::Unmatched;
    };

    let allow_cas_fallback = !extended::is_blocked_cas_fallback_name(&normalized_name);
    let explicit_valid_cas = normalized_cas
        .as_deref()
        .filter(|cas| is_valid_cas_checksum(cas));

    // 1. Prefer verified core entry when present for this (flow, compartment).
    // Never bind by name when the input carries a valid-checksum explicit CAS that disagrees
    // with the candidate flow's canonical CAS.
    let core_selection = match (core_by_name, core_by_cas) {
        (Some(name_flow), _)
            if explicit_valid_cas.is_none()
                || core_cas_for_flow(name_flow) == explicit_valid_cas =>
        {
            Some((name_flow, "name+compartment"))
        }
        (None, Some(cas_flow)) if allow_cas_fallback => Some((cas_flow, "cas+compartment")),
        _ => None,
    };
    if let Some((flow_id, match_basis)) = core_selection
        && let Some(entry) = ENTRIES
            .iter()
            .find(|entry| entry.flow == flow_id && entry.compartment == compartment)
    {
        return build_match(
            entry.ef31_uuid,
            entry.ef31_name,
            entry.target_unit,
            compartment,
            raw_unit,
            is_water(flow_id),
            match_basis,
        );
    }

    // 2. Fall back to verified extended EF 3.1 crosswalk table.
    let (ext_target, match_basis) = match (ext_by_name, ext_by_cas) {
        (Some(name_entry), _)
            if explicit_valid_cas.is_none() || name_entry.canonical_cas == explicit_valid_cas =>
        {
            (name_entry.target, "name+compartment")
        }
        (None, Some(cas_target)) if allow_cas_fallback => (cas_target, "cas+compartment"),
        _ => return LookupOutcome::Unmatched,
    };
    build_match(
        ext_target.ef31_uuid,
        ext_target.ef31_name,
        ext_target.target_unit,
        compartment,
        raw_unit,
        false,
        match_basis,
    )
}

fn build_match(
    ef31_uuid: &'static str,
    ef31_name: &'static str,
    target_unit: &'static str,
    compartment: Compartment,
    raw_unit: Option<&str>,
    is_water_flow: bool,
    match_basis: &'static str,
) -> LookupOutcome {
    let Some(unit) = raw_unit else {
        return LookupOutcome::Unmatched;
    };
    let Some((unit_scale_factor, cross_property)) =
        resolve_unit_conversion(unit, target_unit, is_water_flow)
    else {
        return LookupOutcome::Unmatched;
    };
    LookupOutcome::Matched(CrosswalkMatch {
        ef31_uuid,
        ef31_name,
        target_unit,
        target_category_path: compartment.canonical_category_path_for_target(target_unit),
        unit_scale_factor,
        cross_property,
        match_basis,
    })
}

fn normalize_cas(raw: &str) -> Option<String> {
    let trimmed = raw.trim().trim_start_matches('0');
    let mut parts = trimmed.split('-');
    let a = parts.next()?;
    let b = parts.next()?;
    let c = parts.next()?;
    if parts.next().is_some()
        || a.is_empty()
        || b.is_empty()
        || c.is_empty()
        || !a.bytes().all(|byte| byte.is_ascii_digit())
        || !b.bytes().all(|byte| byte.is_ascii_digit())
        || !c.bytes().all(|byte| byte.is_ascii_digit())
    {
        return None;
    }
    Some(trimmed.to_owned())
}

fn is_valid_cas_checksum(normalized_cas: &str) -> bool {
    let digits: Vec<u32> = normalized_cas
        .bytes()
        .filter(|byte| *byte != b'-')
        .filter_map(|byte| {
            if byte.is_ascii_digit() {
                Some(u32::from(byte - b'0'))
            } else {
                None
            }
        })
        .collect();
    if digits.len() < 5 {
        return false;
    }
    let Some((&check_digit, payload)) = digits.split_last() else {
        return false;
    };
    let checksum: u32 = payload
        .iter()
        .rev()
        .enumerate()
        .map(|(idx, &digit)| u32::try_from(idx + 1).unwrap_or(0) * digit)
        .sum();
    checksum % 10 == check_digit
}

fn core_cas_for_flow(flow: FlowKey) -> Option<&'static str> {
    match flow {
        FlowKey::Co2Fossil | FlowKey::Co2Biogenic | FlowKey::Co2LandUseChange => Some("124-38-9"),
        FlowKey::Ch4Fossil | FlowKey::Ch4Biogenic | FlowKey::Ch4LandUseChange => Some("74-82-8"),
        FlowKey::CoFossil | FlowKey::CoBiogenic => Some("630-08-0"),
        FlowKey::N2o => Some("10024-97-2"),
        FlowKey::Sf6 => Some("2551-62-4"),
        FlowKey::So2 => Some("7446-09-5"),
        FlowKey::Nox => Some("11104-93-1"),
        FlowKey::No2 => Some("10102-44-0"),
        FlowKey::No => Some("10102-43-9"),
        FlowKey::Nh3 => Some("7664-41-7"),
        FlowKey::Nitrate => Some("14797-55-8"),
        FlowKey::Phosphate => Some("14265-44-2"),
        FlowKey::Phosphorus => Some("7723-14-0"),
        FlowKey::Ammonium => Some("14798-03-9"),
        FlowKey::Benzene => Some("71-43-2"),
        FlowKey::Hcl => Some("7647-01-0"),
        FlowKey::Hf => Some("7664-39-3"),
        FlowKey::H2s => Some("7783-06-4"),
        FlowKey::Mercury => Some("7439-97-6"),
        FlowKey::Lead => Some("7439-92-1"),
        FlowKey::Cadmium => Some("7440-43-9"),
        FlowKey::Arsenic => Some("7440-38-2"),
        FlowKey::Chromium => Some("7440-47-3"),
        FlowKey::Copper => Some("7440-50-8"),
        FlowKey::Zinc => Some("7440-66-6"),
        FlowKey::Nickel => Some("7440-02-0"),
        FlowKey::Iron => Some("7439-89-6"),
        FlowKey::Aluminium => Some("7429-90-5"),
        FlowKey::Carbon14 => Some("14762-75-5"),
        FlowKey::Radon222 => Some("14859-67-7"),
        FlowKey::Krypton85 => Some("13983-27-2"),
        FlowKey::Tritium => Some("10028-17-8"),
        FlowKey::Iodine129 => Some("15046-84-1"),
        FlowKey::Cesium137 => Some("10045-97-3"),
        FlowKey::Uranium => Some("7440-61-1"),
        FlowKey::WaterRiver
        | FlowKey::WaterLake
        | FlowKey::WaterGround
        | FlowKey::WaterCooling
        | FlowKey::WaterTurbine
        | FlowKey::WaterUnspecified => Some("7732-18-5"),
        _ => None,
    }
}

fn same_chemical(left: FlowKey, right: FlowKey) -> bool {
    if left == right {
        return true;
    }
    matches!(
        (left, right),
        (
            FlowKey::Co2Fossil | FlowKey::Co2Biogenic | FlowKey::Co2LandUseChange,
            FlowKey::Co2Fossil | FlowKey::Co2Biogenic | FlowKey::Co2LandUseChange,
        ) | (
            FlowKey::Ch4Fossil | FlowKey::Ch4Biogenic | FlowKey::Ch4LandUseChange,
            FlowKey::Ch4Fossil | FlowKey::Ch4Biogenic | FlowKey::Ch4LandUseChange,
        ) | (
            FlowKey::CoFossil | FlowKey::CoBiogenic,
            FlowKey::CoFossil | FlowKey::CoBiogenic,
        ) | (
            FlowKey::WaterRiver
                | FlowKey::WaterLake
                | FlowKey::WaterGround
                | FlowKey::WaterCooling
                | FlowKey::WaterTurbine
                | FlowKey::WaterUnspecified,
            FlowKey::WaterRiver
                | FlowKey::WaterLake
                | FlowKey::WaterGround
                | FlowKey::WaterCooling
                | FlowKey::WaterTurbine
                | FlowKey::WaterUnspecified,
        )
    )
}

fn is_water(key: FlowKey) -> bool {
    matches!(
        key,
        FlowKey::WaterRiver
            | FlowKey::WaterLake
            | FlowKey::WaterGround
            | FlowKey::WaterCooling
            | FlowKey::WaterTurbine
            | FlowKey::WaterUnspecified
    )
}

fn normalize_name(name: &str) -> String {
    name.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_ascii_lowercase()
}

fn match_origin_carbon_by_name(name: &str, compartment: Compartment) -> Option<FlowKey> {
    match name {
        "carbon dioxide" | "carbon dioxide, fossil" | "co2" => {
            Some(if compartment == Compartment::ResourceAir {
                FlowKey::Co2Biogenic
            } else {
                FlowKey::Co2Fossil
            })
        }
        "carbon dioxide (fossil)" => Some(FlowKey::Co2Fossil),
        "carbon dioxide, in air"
        | "carbon dioxide, biogenic"
        | "carbon dioxide, non-fossil"
        | "carbon dioxide (biogenic)" => Some(FlowKey::Co2Biogenic),
        "carbon dioxide, land transformation"
        | "carbon dioxide, from soil or biomass stock"
        | "carbon dioxide, land use change"
        | "carbon dioxide (land use change)" => Some(FlowKey::Co2LandUseChange),
        "methane" | "methane, fossil" | "methane (fossil)" => Some(FlowKey::Ch4Fossil),
        "methane, biogenic" | "methane, non-fossil" | "methane (biogenic)" => {
            Some(FlowKey::Ch4Biogenic)
        }
        "methane, land transformation"
        | "methane, from soil or biomass stock"
        | "methane, land use change"
        | "methane (land use change)" => Some(FlowKey::Ch4LandUseChange),
        "carbon monoxide" | "carbon monoxide, fossil" | "carbon monoxide (fossil)" => {
            Some(FlowKey::CoFossil)
        }
        "carbon monoxide, biogenic"
        | "carbon monoxide, non-fossil"
        | "carbon monoxide (biogenic)" => Some(FlowKey::CoBiogenic),
        _ => None,
    }
}

fn match_flow_by_name(name: &str, compartment: Compartment) -> Option<FlowKey> {
    if let Some(key) = match_origin_carbon_by_name(name, compartment) {
        return Some(key);
    }
    match name {
        "dinitrogen monoxide" | "nitrous oxide" | "n2o" => Some(FlowKey::N2o),
        "sulfur hexafluoride" | "sulphur hexafluoride" | "sf6" => Some(FlowKey::Sf6),
        "sulfur dioxide" | "sulphur dioxide" | "so2" => Some(FlowKey::So2),
        "nitrogen oxides" | "nox" => Some(FlowKey::Nox),
        "nitrogen dioxide" | "no2" => Some(FlowKey::No2),
        "nitrogen monoxide" | "nitric oxide" => Some(FlowKey::No),
        "ammonia" | "nh3" => Some(FlowKey::Nh3),
        "particulates, < 2.5 um"
        | "particulates, < 2.5 µm"
        | "particles (pm2.5)"
        | "pm2.5"
        | "dust (pm2.5)" => Some(FlowKey::Pm25),
        "particulates, > 2.5 um, and < 10um"
        | "particulates, > 2.5 um, and < 10 um"
        | "particulates, > 2.5 µm, and < 10µm"
        | "particulates, > 2.5 µm, and < 10 µm"
        | "particles (pm10)"
        | "pm10" => Some(FlowKey::Pm10),
        "nmvoc"
        | "nmvoc, non-methane volatile organic compounds"
        | "nmvoc, non-methane volatile organic compounds, unspecified origin"
        | "non-methane volatile organic compounds" => Some(FlowKey::Nmvoc),
        "nitrate" => Some(FlowKey::Nitrate),
        "phosphate" => Some(FlowKey::Phosphate),
        "phosphorus" => Some(FlowKey::Phosphorus),
        "ammonium" | "ammonium, ion" => Some(FlowKey::Ammonium),
        "benzene" => Some(FlowKey::Benzene),
        "hydrogen chloride" => Some(FlowKey::Hcl),
        "hydrogen fluoride" => Some(FlowKey::Hf),
        "hydrogen sulfide" | "hydrogen sulphide" => Some(FlowKey::H2s),
        "mercury" => Some(FlowKey::Mercury),
        "lead" => Some(FlowKey::Lead),
        "cadmium" => Some(FlowKey::Cadmium),
        "arsenic" => Some(FlowKey::Arsenic),
        "chromium" => Some(FlowKey::Chromium),
        "copper" => Some(FlowKey::Copper),
        "zinc" => Some(FlowKey::Zinc),
        "nickel" => Some(FlowKey::Nickel),
        "iron" => Some(FlowKey::Iron),
        "aluminium" | "aluminum" => Some(FlowKey::Aluminium),
        "carbon-14" => Some(FlowKey::Carbon14),
        "radon-222" => Some(FlowKey::Radon222),
        "krypton-85" => Some(FlowKey::Krypton85),
        "hydrogen-3" | "hydrogen-3, tritium" | "tritium" => Some(FlowKey::Tritium),
        "iodine-129" => Some(FlowKey::Iodine129),
        "cesium-137" | "caesium-137" => Some(FlowKey::Cesium137),
        "water, river" | "river water" => Some(FlowKey::WaterRiver),
        "water, lake" | "lake water" => Some(FlowKey::WaterLake),
        "water, well, in ground" | "water, ground" | "ground water" | "groundwater" => {
            Some(FlowKey::WaterGround)
        }
        "water, cooling, unspecified natural origin"
        | "water to cooling"
        | "water from cooling" => Some(FlowKey::WaterCooling),
        "water, turbine use, unspecified natural origin"
        | "water to turbine"
        | "water from turbine" => Some(FlowKey::WaterTurbine),
        "water" | "water, unspecified natural origin" | "water, fresh" | "water vapour" => {
            Some(FlowKey::WaterUnspecified)
        }
        "crude oil" | "oil, crude" => Some(FlowKey::CrudeOil),
        "natural gas" | "gas, natural" => Some(FlowKey::NaturalGas),
        "hard coal" | "coal, hard" => Some(FlowKey::HardCoal),
        "brown coal" | "coal, brown" | "lignite" => Some(FlowKey::BrownCoal),
        "peat" => Some(FlowKey::Peat),
        "uranium" => Some(FlowKey::Uranium),
        _ => None,
    }
}

fn match_flow_by_cas(
    cas: &str,
    normalized_name: &str,
    compartment: Compartment,
) -> Option<FlowKey> {
    // Origin-sensitive carbon species share one CAS across fossil, biogenic, and land-use
    // flows; require name-level origin disambiguation so biogenic flows never bind to fossil.
    match cas.trim().trim_start_matches('0') {
        "124-38-9" => {
            if normalized_name.contains("biogenic")
                || normalized_name.contains("non-fossil")
                || compartment == Compartment::ResourceAir
            {
                Some(FlowKey::Co2Biogenic)
            } else if normalized_name.contains("land")
                || normalized_name.contains("soil or biomass")
            {
                Some(FlowKey::Co2LandUseChange)
            } else {
                Some(FlowKey::Co2Fossil)
            }
        }
        "74-82-8" => {
            if normalized_name.contains("biogenic") || normalized_name.contains("non-fossil") {
                Some(FlowKey::Ch4Biogenic)
            } else if normalized_name.contains("land")
                || normalized_name.contains("soil or biomass")
            {
                Some(FlowKey::Ch4LandUseChange)
            } else {
                Some(FlowKey::Ch4Fossil)
            }
        }
        "630-08-0" => {
            if normalized_name.contains("biogenic") || normalized_name.contains("non-fossil") {
                Some(FlowKey::CoBiogenic)
            } else {
                Some(FlowKey::CoFossil)
            }
        }
        "10024-97-2" => Some(FlowKey::N2o),
        "2551-62-4" => Some(FlowKey::Sf6),
        "7446-09-5" => Some(FlowKey::So2),
        "11104-93-1" => Some(FlowKey::Nox),
        "10102-44-0" => Some(FlowKey::No2),
        "10102-43-9" => Some(FlowKey::No),
        "7664-41-7" => Some(FlowKey::Nh3),
        "14797-55-8" => Some(FlowKey::Nitrate),
        "14265-44-2" => Some(FlowKey::Phosphate),
        "7723-14-0" => Some(FlowKey::Phosphorus),
        "14798-03-9" => Some(FlowKey::Ammonium),
        "71-43-2" => Some(FlowKey::Benzene),
        "7647-01-0" => Some(FlowKey::Hcl),
        "7664-39-3" => Some(FlowKey::Hf),
        "7783-06-4" => Some(FlowKey::H2s),
        "7439-97-6" => Some(FlowKey::Mercury),
        "7439-92-1" => Some(FlowKey::Lead),
        "7440-43-9" => Some(FlowKey::Cadmium),
        "7440-38-2" => Some(FlowKey::Arsenic),
        "7440-47-3" => Some(FlowKey::Chromium),
        "7440-50-8" => Some(FlowKey::Copper),
        "7440-66-6" => Some(FlowKey::Zinc),
        "7440-02-0" => Some(FlowKey::Nickel),
        "7439-89-6" => Some(FlowKey::Iron),
        "7429-90-5" => Some(FlowKey::Aluminium),
        "14762-75-5" => Some(FlowKey::Carbon14),
        "14859-67-7" => Some(FlowKey::Radon222),
        "13983-27-2" => Some(FlowKey::Krypton85),
        "10028-17-8" => Some(FlowKey::Tritium),
        "15046-84-1" => Some(FlowKey::Iodine129),
        "10045-97-3" => Some(FlowKey::Cesium137),
        "7732-18-5" => {
            if normalized_name.contains("river") {
                Some(FlowKey::WaterRiver)
            } else if normalized_name.contains("lake") {
                Some(FlowKey::WaterLake)
            } else if normalized_name.contains("ground") || normalized_name.contains("well") {
                Some(FlowKey::WaterGround)
            } else if normalized_name.contains("cooling") {
                Some(FlowKey::WaterCooling)
            } else if normalized_name.contains("turbine") {
                Some(FlowKey::WaterTurbine)
            } else {
                Some(FlowKey::WaterUnspecified)
            }
        }
        _ => None,
    }
}

/// Resolves exact unit conversion to `target_unit`. Returns `None` when the source
/// unit is incompatible with the EF 3.1 reference property so we never apply a
/// speculative conversion factor.
fn resolve_unit_conversion(
    raw_unit: &str,
    target_unit: &str,
    allow_water_density: bool,
) -> Option<(Option<&'static str>, bool)> {
    let trimmed = raw_unit.trim();
    match target_unit {
        "kg" => match trimmed {
            "kg" => Some((None, false)),
            "t" | "Mg" => Some((Some("1000"), false)),
            "g" => Some((Some("0.001"), false)),
            "mg" => Some((Some("0.000001"), false)),
            _ => match trimmed.to_ascii_lowercase().as_str() {
                "kg" => Some((None, false)),
                "tonne" | "tonnes" => Some((Some("1000"), false)),
                _ => None,
            },
        },
        "m3" => match trimmed {
            "m3" | "m^3" | "m³" | "Nm3" | "Nm^3" | "Nm³" => Some((None, false)),
            "l" | "L" | "dm3" | "dm^3" | "dm³" => Some((Some("0.001"), false)),
            "kg" if allow_water_density => Some((Some("0.001"), true)),
            "t" | "Mg" if allow_water_density => Some((Some("1"), true)),
            "g" if allow_water_density => Some((Some("0.000001"), true)),
            _ => match trimmed.to_ascii_lowercase().as_str() {
                "m3" | "m^3" | "m³" | "nm3" | "nm^3" | "nm³" => Some((None, false)),
                "liter" | "litre" | "liters" | "litres" | "dm3" | "dm^3" | "dm³" => {
                    Some((Some("0.001"), false))
                }
                "tonne" | "tonnes" if allow_water_density => Some((Some("1"), true)),
                _ => None,
            },
        },
        "kBq" => match trimmed {
            "kBq" | "kbq" => Some((None, false)),
            "Bq" | "bq" => Some((Some("0.001"), false)),
            "MBq" => Some((Some("1000"), false)),
            "GBq" => Some((Some("1000000"), false)),
            _ => None,
        },
        "MJ" => match trimmed {
            "MJ" => Some((None, false)),
            "kWh" | "kwh" | "KWH" | "KWh" => Some((Some("3.6"), false)),
            "MWh" | "MWH" => Some((Some("3600"), false)),
            "Wh" => Some((Some("0.0036"), false)),
            "GJ" => Some((Some("1000"), false)),
            "kJ" | "KJ" => Some((Some("0.001"), false)),
            _ => None,
        },
        "m2" => match trimmed {
            "m2" | "m^2" | "m²" => Some((None, false)),
            "ha" => Some((Some("10000"), false)),
            "km2" | "km^2" | "km²" => Some((Some("1000000"), false)),
            _ => None,
        },
        "m2*a" => match trimmed {
            "m2*a" | "m2a" | "m2*yr" | "m2*year" | "m2*y" | "m^2*a" | "m²*a" => {
                Some((None, false))
            }
            "ha*a" | "ha*yr" | "ha*year" => Some((Some("10000"), false)),
            _ => None,
        },
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use uuid::Uuid;

    use super::*;

    #[test]
    fn all_crosswalk_entries_have_valid_uuids_and_unique_flow_compartment_keys() {
        let mut seen = std::collections::BTreeSet::new();
        for (index, entry) in ENTRIES.iter().enumerate() {
            assert!(
                Uuid::parse_str(entry.ef31_uuid).is_ok(),
                "invalid crosswalk UUID at entry index {index}"
            );
            let pair = (
                format!("{:?}", entry.flow),
                format!("{:?}", entry.compartment),
            );
            assert!(
                seen.insert(pair),
                "duplicate crosswalk entry at index {index}"
            );
        }
    }

    fn expect_matched(outcome: LookupOutcome) -> CrosswalkMatch {
        match outcome {
            LookupOutcome::Matched(matched) => matched,
            LookupOutcome::Unmatched => panic!("expected crosswalk match, got unmatched"),
            LookupOutcome::Conflict => panic!("expected crosswalk match, got conflict"),
        }
    }

    #[test]
    fn crosswalk_disambiguates_co2_and_ch4_origins_and_subcompartments() {
        let fossil_urban = expect_matched(lookup(
            "Carbon dioxide, fossil",
            Some("124-38-9"),
            "Emissions to urban air close to ground",
            false,
            Some("kg"),
        ));
        let fossil_nonurban = expect_matched(lookup(
            "Carbon dioxide, fossil",
            Some("124-38-9"),
            "Emissions to non-urban air or from high stacks",
            false,
            Some("kg"),
        ));
        let biogenic_urban = expect_matched(lookup(
            "Carbon dioxide, biogenic",
            Some("124-38-9"),
            "Emissions to urban air close to ground",
            false,
            Some("kg"),
        ));
        assert_eq!(
            fossil_urban.ef31_uuid,
            "08a91e70-3ddc-11dd-9c12-0050c2490048"
        );
        assert_eq!(
            fossil_nonurban.ef31_uuid,
            "08a91e70-3ddc-11dd-9c13-0050c2490048"
        );
        assert_eq!(
            biogenic_urban.ef31_uuid,
            "08a91e70-3ddc-11dd-9240-0050c2490048"
        );
        assert_ne!(fossil_urban.ef31_uuid, biogenic_urban.ef31_uuid);
        assert_ne!(fossil_urban.ef31_uuid, fossil_nonurban.ef31_uuid);
    }

    #[test]
    fn crosswalk_applies_water_radioactivity_energy_conversions_and_rejects_incompatible_units() {
        let water_kg = expect_matched(lookup(
            "Water, river",
            Some("7732-18-5"),
            "Resources from water",
            true,
            Some("kg"),
        ));
        assert_eq!(water_kg.ef31_uuid, "805a7346-1664-4483-afe3-4b224be5e361");
        assert_eq!(water_kg.target_unit, "m3");
        assert_eq!(water_kg.unit_scale_factor, Some("0.001"));
        assert!(water_kg.cross_property);

        let radon_bq = expect_matched(lookup(
            "Radon-222",
            Some("14859-67-7"),
            "Emissions to air, unspecified",
            false,
            Some("Bq"),
        ));
        assert_eq!(radon_bq.ef31_uuid, "fe0acd60-3ddc-11dd-abb0-0050c2490048");
        assert_eq!(radon_bq.target_unit, "kBq");
        assert_eq!(radon_bq.unit_scale_factor, Some("0.001"));
        assert!(!radon_bq.cross_property);

        let coal_kwh = expect_matched(lookup(
            "Hard coal",
            None,
            "Resources from ground",
            true,
            Some("kWh"),
        ));
        assert_eq!(coal_kwh.ef31_uuid, "fe0acd60-3ddc-11dd-a6fc-0050c2490048");
        assert_eq!(coal_kwh.target_unit, "MJ");
        assert_eq!(coal_kwh.unit_scale_factor, Some("3.6"));

        // Hard coal reported in kg has no universal heating value; do not fabricate a conversion.
        assert_eq!(
            lookup("Hard coal", None, "Resources from ground", true, Some("kg")),
            LookupOutcome::Unmatched
        );
    }

    #[test]
    fn crosswalk_rejects_conflicting_name_and_cas_while_allowing_shared_origin_cas() {
        // Conflicting recognized name (Benzene) and CAS (Mercury) must fail as Conflict.
        assert_eq!(
            lookup(
                "Benzene",
                Some("7439-97-6"),
                "Emissions to air, unspecified",
                false,
                Some("kg"),
            ),
            LookupOutcome::Conflict
        );
        // Zero-padded EcoSpold1 CAS must also be detected as Conflict.
        assert_eq!(
            lookup(
                "Benzene",
                Some("007439-97-6"),
                "Emissions to air, unspecified",
                false,
                Some("kg"),
            ),
            LookupOutcome::Conflict
        );
        // CO2 name paired with CH4 CAS is a different chemical -> Conflict.
        assert_eq!(
            lookup(
                "Carbon dioxide, fossil",
                Some("74-82-8"),
                "Emissions to air, unspecified",
                false,
                Some("kg"),
            ),
            LookupOutcome::Conflict
        );

        // Shared chemical CAS across origin variants must still match cleanly.
        let co2_luc = expect_matched(lookup(
            "Carbon dioxide, land use change",
            Some("124-38-9"),
            "Emissions to air, unspecified",
            false,
            Some("kg"),
        ));
        assert_eq!(co2_luc.ef31_uuid, "adcb79f3-89cf-45fb-b0b2-65558cb2af26");

        let co2_in_air = expect_matched(lookup(
            "Carbon dioxide, in air",
            Some("124-38-9"),
            "Emissions to air, unspecified",
            false,
            Some("kg"),
        ));
        assert_eq!(co2_in_air.ef31_uuid, "08a91e70-3ddc-11dd-9c15-0050c2490048");

        let ch4_bio = expect_matched(lookup(
            "Methane, biogenic",
            Some("74-82-8"),
            "Emissions to air, unspecified",
            false,
            Some("kg"),
        ));
        assert_eq!(ch4_bio.ef31_uuid, "fe0acd60-3ddc-11dd-a8e8-0050c2490048");

        let co_bio = expect_matched(lookup(
            "Carbon monoxide, biogenic",
            Some("630-08-0"),
            "Emissions to air, unspecified",
            false,
            Some("kg"),
        ));
        assert_eq!(co_bio.ef31_uuid, "8a313a02-e251-11e6-bf01-fe55135034f3");

        // Recognized name with unrecognized CAS still matches by name.
        let benzene_unknown_cas = expect_matched(lookup(
            "Benzene",
            Some("99999-99-9"),
            "Emissions to air, unspecified",
            false,
            Some("kg"),
        ));
        assert_eq!(
            benzene_unknown_cas.ef31_uuid,
            "08a91e70-3ddc-11dd-9202-0050c2490048"
        );
    }

    #[test]
    fn extended_tables_are_strictly_sorted_and_valid() {
        for window in extended::recognized_extended_cas().windows(2) {
            assert!(
                window[0] < window[1],
                "RECOGNIZED_EXTENDED_CAS not strictly sorted at {window:?}"
            );
        }
        for (index, entry) in extended::extended_by_cas().iter().enumerate() {
            assert!(
                Uuid::parse_str(entry.target.ef31_uuid).is_ok(),
                "invalid extended CAS UUID at {index}"
            );
            assert!(
                resolve_unit_conversion(entry.target.target_unit, entry.target.target_unit, false)
                    .is_some(),
                "unsupported extended CAS target unit {}",
                entry.target.target_unit
            );
        }
        for window in extended::extended_by_cas().windows(2) {
            let left = (window[0].cas, window[0].compartment);
            let right = (window[1].cas, window[1].compartment);
            assert!(
                left < right,
                "EXTENDED_BY_CAS not strictly sorted at {left:?} vs {right:?}"
            );
        }
        for (index, entry) in extended::extended_by_name().iter().enumerate() {
            assert!(
                Uuid::parse_str(entry.target.ef31_uuid).is_ok(),
                "invalid extended name UUID at {index}"
            );
            assert!(
                resolve_unit_conversion(entry.target.target_unit, entry.target.target_unit, false)
                    .is_some(),
                "unsupported extended name target unit {}",
                entry.target.target_unit
            );
        }
        for window in extended::extended_by_name().windows(2) {
            let left = (window[0].name_key, window[0].compartment);
            let right = (window[1].name_key, window[1].compartment);
            assert!(
                left < right,
                "EXTENDED_BY_NAME not strictly sorted at {left:?} vs {right:?}"
            );
        }
    }

    #[test]
    fn extended_conflict_and_blocked_tables_are_sorted_and_exhaustive() {
        for window in extended::conflict_only_name_cas().windows(2) {
            assert!(
                window[0].0 < window[1].0,
                "CONFLICT_ONLY_NAME_CAS not strictly sorted at {:?} vs {:?}",
                window[0].0,
                window[1].0
            );
        }
        for window in extended::multi_cas_conflict_names().windows(2) {
            assert!(
                window[0].0 < window[1].0,
                "MULTI_CAS_CONFLICT_NAMES not strictly sorted at {:?} vs {:?}",
                window[0].0,
                window[1].0
            );
        }
        for (name_key, cas_list) in extended::multi_cas_conflict_names() {
            let name_key = *name_key;
            assert!(
                !cas_list.is_empty(),
                "empty MULTI_CAS_CONFLICT_NAMES for {name_key:?}"
            );
            assert!(
                extended::conflict_only_name_cas()
                    .binary_search_by_key(&name_key, |&(k, _)| k)
                    .is_err(),
                "MULTI_CAS_CONFLICT_NAMES key {name_key:?} duplicates CONFLICT_ONLY_NAME_CAS"
            );
            assert!(
                extended::extended_by_name()
                    .binary_search_by_key(&name_key, |e| e.name_key)
                    .is_err(),
                "MULTI_CAS_CONFLICT_NAMES key {name_key:?} duplicates EXTENDED_BY_NAME"
            );
            for &cas in cas_list {
                assert!(
                    extended::is_recognized_extended_cas(cas)
                        || match_flow_by_cas(cas, name_key, Compartment::AirUnspecified).is_some(),
                    "MULTI_CAS_CONFLICT_NAMES entry ({name_key:?}, {cas:?}) CAS is not recognized"
                );
            }
        }
        for &(name_key, maybe_cas) in extended::conflict_only_name_cas() {
            if let Some(cas) = maybe_cas {
                assert!(
                    extended::is_recognized_extended_cas(cas)
                        || match_flow_by_cas(cas, name_key, Compartment::AirUnspecified).is_some(),
                    "CONFLICT_ONLY_NAME_CAS entry ({name_key:?}, Some({cas:?})) CAS is not recognized"
                );
            }
        }
        for window in extended::blocked_cas_fallback_names().windows(2) {
            assert!(
                window[0] < window[1],
                "BLOCKED_CAS_FALLBACK_NAMES not strictly sorted at {window:?}"
            );
        }
        // Exhaustive invariant: every blocked CAS-fallback name must remain conflict-recognized
        // so unrelated CAS pairings emit `Conflict` instead of silently falling to `Unmatched`.
        for &blocked_name in extended::blocked_cas_fallback_names() {
            assert_ne!(
                extended::recognize_extended_name(blocked_name),
                extended::ExtendedNameRecognition::Unknown,
                "BLOCKED_CAS_FALLBACK_NAMES entry {blocked_name:?} is not recognized for conflict detection"
            );
        }
        // Exhaustive invariant (P2-3): every embedded canonical `ef31_name` in EXTENDED_BY_CAS
        // and EXTENDED_BY_NAME must be recognized for conflict detection.
        for entry in extended::extended_by_cas() {
            let norm = normalize_name(entry.target.ef31_name);
            assert_ne!(
                extended::recognize_extended_name(&norm),
                extended::ExtendedNameRecognition::Unknown,
                "EXTENDED_BY_CAS target ef31_name {:?} is not recognized for conflict detection",
                entry.target.ef31_name
            );
        }
        for entry in extended::extended_by_name() {
            let norm = normalize_name(entry.target.ef31_name);
            assert_ne!(
                extended::recognize_extended_name(&norm),
                extended::ExtendedNameRecognition::Unknown,
                "EXTENDED_BY_NAME target ef31_name {:?} is not recognized for conflict detection",
                entry.target.ef31_name
            );
        }
    }

    #[test]
    fn extended_crosswalk_maps_bafu_ghgs_biosphere_co2_industrial_soil_elements_and_land() {
        // Halogenated GHG (HFC-134a) by name + CAS.
        let hfc134a = expect_matched(lookup(
            "Ethane, 1,1,1,2-tetrafluoro-, HFC-134a",
            Some("000811-97-2"),
            "Emissions to air, unspecified",
            false,
            Some("kg"),
        ));
        assert_eq!(hfc134a.ef31_uuid, "fe0acd60-3ddc-11dd-a6d2-0050c2490048");

        // CFC-14 (tetrafluoromethane) and HCFC-22.
        let cfc14 = expect_matched(lookup(
            "Methane, tetrafluoro-, CFC-14",
            Some("000075-73-0"),
            "Emissions to air, unspecified",
            false,
            Some("kg"),
        ));
        assert!(Uuid::parse_str(cfc14.ef31_uuid).is_ok());

        // Biosphere CO2 uptake maps to canonical biogenic CO2 from air.
        let bio_co2 = expect_matched(lookup(
            "Carbon dioxide, in air",
            None,
            "Resources from biosphere",
            true,
            Some("kg"),
        ));
        assert_eq!(bio_co2.ef31_uuid, "da174fac-e567-42d3-99b5-a688913dc88e");
        assert_eq!(
            bio_co2.target_category_path,
            &[
                "Resources",
                "Resources from air",
                "Renewable material resources from air"
            ]
        );

        // Other emissions to industrial soil routes to canonical non-agricultural soil.
        let cd_ind = expect_matched(lookup(
            "Cadmium",
            Some("007440-43-9"),
            "Other emissions to industrial soil",
            false,
            Some("kg"),
        ));
        assert!(Uuid::parse_str(cd_ind.ef31_uuid).is_ok());
        assert_eq!(
            cd_ind.target_category_path,
            &[
                "Emissions",
                "Emissions to soil",
                "Emissions to non-agricultural soil"
            ]
        );

        // Land transformation (input: from forest) in m2 and land occupation in m2*a.
        let land_tr = expect_matched(lookup(
            "Transformation, from forest, extensive",
            None,
            "Land transformation",
            true,
            Some("m2"),
        ));
        assert_eq!(land_tr.target_unit, "m2");

        let land_occ = expect_matched(lookup(
            "Occupation, forest, intensive",
            None,
            "Land occupation",
            true,
            Some("m2a"),
        ));
        assert_eq!(land_occ.target_unit, "m2*a");

        // Cross-table conflict: Benzene paired with Chloroform CAS (67-66-3) must Conflict.
        assert_eq!(
            lookup(
                "Benzene",
                Some("000067-66-3"),
                "Emissions to air, unspecified",
                false,
                Some("kg"),
            ),
            LookupOutcome::Conflict
        );
    }

    #[test]
    fn extended_name_table_maintains_cross_compartment_cas_and_by_cas_invariants() {
        let mut cas_by_name = std::collections::BTreeMap::<&str, Option<&str>>::new();
        for entry in extended::extended_by_name() {
            if let Some(&prev_cas) = cas_by_name.get(entry.name_key) {
                assert_eq!(
                    prev_cas, entry.canonical_cas,
                    "name_key `{}` has inconsistent canonical_cas across compartments: {prev_cas:?} vs {:?} ({:?})",
                    entry.name_key, entry.canonical_cas, entry.compartment
                );
            } else {
                cas_by_name.insert(entry.name_key, entry.canonical_cas);
            }

            if let Some(cas) = entry.canonical_cas {
                assert!(
                    extended::is_recognized_extended_cas(cas),
                    "canonical_cas `{cas}` for `{}` ({:?}) missing from RECOGNIZED_EXTENDED_CAS",
                    entry.name_key,
                    entry.compartment
                );
                if let Some(cas_target) = extended::lookup_by_cas(cas, entry.compartment) {
                    assert_eq!(
                        cas_target, entry.target,
                        "EXTENDED_BY_NAME `{}` ({:?}) disagrees with EXTENDED_BY_CAS `{cas}`",
                        entry.name_key, entry.compartment
                    );
                }
            }

            if let Some(core_flow) = match_flow_by_name(entry.name_key, entry.compartment)
                && let Some(core_cas) = core_cas_for_flow(core_flow)
            {
                assert_eq!(
                    entry.canonical_cas,
                    Some(core_cas),
                    "EXTENDED_BY_NAME `{}` ({:?}) canonical_cas disagrees with core flow {core_flow:?}",
                    entry.name_key,
                    entry.compartment
                );
            }
        }
    }

    #[test]
    fn generic_aluminium_and_chromium_water_unspecified_resolve_generic_and_detect_speciation_conflict()
     {
        // Aluminium without CAS -> generic aluminium (not aluminium (iii))
        let al_no_cas = expect_matched(lookup(
            "Aluminium",
            None,
            "Emissions to water, unspecified",
            false,
            Some("kg"),
        ));
        assert_eq!(al_no_cas.ef31_uuid, "fe0acd60-3ddc-11dd-a734-0050c2490048");
        assert_eq!(al_no_cas.ef31_name, "aluminium");

        // Aluminium with matching generic CAS -> generic aluminium (no false conflict)
        let al_generic_cas = expect_matched(lookup(
            "Aluminium",
            Some("7429-90-5"),
            "Emissions to water, unspecified",
            false,
            Some("kg"),
        ));
        assert_eq!(
            al_generic_cas.ef31_uuid,
            "fe0acd60-3ddc-11dd-a734-0050c2490048"
        );
        assert_eq!(al_generic_cas.ef31_name, "aluminium");

        // Aluminium with Al(III) CAS -> explicit Conflict
        assert_eq!(
            lookup(
                "Aluminium",
                Some("22537-23-1"),
                "Emissions to water, unspecified",
                false,
                Some("kg"),
            ),
            LookupOutcome::Conflict
        );

        // Chromium without CAS -> generic chromium (not chromium (vi))
        let cr_no_cas = expect_matched(lookup(
            "Chromium",
            None,
            "Emissions to water, unspecified",
            false,
            Some("kg"),
        ));
        assert_eq!(cr_no_cas.ef31_uuid, "08a91e70-3ddc-11dd-9f75-0050c2490048");
        assert_eq!(cr_no_cas.ef31_name, "chromium");

        // Chromium with matching generic CAS -> generic chromium (no false conflict)
        let cr_generic_cas = expect_matched(lookup(
            "Chromium",
            Some("7440-47-3"),
            "Emissions to water, unspecified",
            false,
            Some("kg"),
        ));
        assert_eq!(
            cr_generic_cas.ef31_uuid,
            "08a91e70-3ddc-11dd-9f75-0050c2490048"
        );
        assert_eq!(cr_generic_cas.ef31_name, "chromium");

        // Chromium with Cr(VI) CAS -> explicit Conflict
        assert_eq!(
            lookup(
                "Chromium",
                Some("18540-29-9"),
                "Emissions to water, unspecified",
                false,
                Some("kg"),
            ),
            LookupOutcome::Conflict
        );
    }

    #[test]
    fn cross_compartment_extended_name_conflict_blocks_mismatched_cas_lookup() {
        // HFC-134a is only present in air compartments; pairing it with Chloroform CAS (67-66-3)
        // in fresh water must Conflict instead of silently binding to Chloroform.
        assert_eq!(
            lookup(
                "Ethane, 1,1,1,2-tetrafluoro-, HFC-134a",
                Some("67-66-3"),
                "Emissions to fresh water",
                false,
                Some("kg"),
            ),
            LookupOutcome::Conflict
        );
        assert_eq!(
            lookup(
                "Ethane, 1,1,1,2-tetrafluoro-, HFC-134a",
                Some("000067-66-3"),
                "Emissions to fresh water",
                false,
                Some("kg"),
            ),
            LookupOutcome::Conflict
        );
        // Extended air-only name paired with a core CAS (Benzene) in fresh water -> Conflict.
        assert_eq!(
            lookup(
                "Ethane, 1,1,1,2-tetrafluoro-, HFC-134a",
                Some("71-43-2"),
                "Emissions to fresh water",
                false,
                Some("kg"),
            ),
            LookupOutcome::Conflict
        );
        // Extended name paired with shared carbon CAS (CO2) -> Conflict.
        assert_eq!(
            lookup(
                "Ethane, 1,1,1,2-tetrafluoro-, HFC-134a",
                Some("124-38-9"),
                "Emissions to air, unspecified",
                false,
                Some("kg"),
            ),
            LookupOutcome::Conflict
        );
        // Extended name with unrecognized CAS still matches in its own compartment and is
        // Unmatched (not Conflict) in an absent compartment.
        let hfc_unknown_cas = expect_matched(lookup(
            "Ethane, 1,1,1,2-tetrafluoro-, HFC-134a",
            Some("99999-99-9"),
            "Emissions to air, unspecified",
            false,
            Some("kg"),
        ));
        assert_eq!(
            hfc_unknown_cas.ef31_uuid,
            "fe0acd60-3ddc-11dd-a6d2-0050c2490048"
        );
        assert_eq!(
            lookup(
                "Ethane, 1,1,1,2-tetrafluoro-, HFC-134a",
                Some("99999-99-9"),
                "Emissions to fresh water",
                false,
                Some("kg"),
            ),
            LookupOutcome::Unmatched
        );
    }

    #[test]
    fn every_compartment_canonical_category_path_resolves_in_elementary_taxonomy() {
        let all_cases = [
            (Compartment::AirUnspecified, "kg"),
            (Compartment::AirUrban, "kg"),
            (Compartment::AirNonUrban, "kg"),
            (Compartment::AirStratosphere, "kg"),
            (Compartment::AirLongTerm, "kg"),
            (Compartment::AirIndoor, "kg"),
            (Compartment::WaterFresh, "kg"),
            (Compartment::WaterSea, "kg"),
            (Compartment::WaterUnspecified, "kg"),
            (Compartment::WaterLongTerm, "kg"),
            (Compartment::SoilAgricultural, "kg"),
            (Compartment::SoilNonAgricultural, "kg"),
            (Compartment::SoilUnspecified, "kg"),
            (Compartment::ResourceGround, "kg"),
            (Compartment::ResourceGround, "MJ"),
            (Compartment::ResourceWater, "m3"),
            (Compartment::ResourceAir, "kg"),
            (Compartment::LandOccupation, "m2*a"),
            (Compartment::LandTransformation, "m2"),
        ];
        for (compartment, target_unit) in all_cases {
            let path = compartment.canonical_category_path_for_target(target_unit);
            let raw = serde_json::Map::from_iter([
                (
                    "flowType".to_owned(),
                    serde_json::Value::String("ELEMENTARY_FLOW".to_owned()),
                ),
                (
                    "elementaryCategorization".to_owned(),
                    serde_json::Value::Array(
                        path.iter()
                            .enumerate()
                            .map(|(level, text)| {
                                serde_json::json!({"level": level.to_string(), "text": text})
                            })
                            .collect(),
                    ),
                ),
            ]);
            let entity = crate::model::CanonicalEntity {
                entity_type: "flows".to_owned(),
                internal_id: "00000000-0000-4000-8000-000000000001".to_owned(),
                external_id: None,
                name: Some("test flow".to_owned()),
                category_path: Vec::new(),
                raw,
            };
            let normalized = crate::normalization::normalize_flow(&entity)
                .unwrap_or_else(|err| panic!("failed to normalize {compartment:?}: {err}"));
            assert_eq!(
                normalized.classification.match_kind, "exact-path",
                "expected exact-path classification for {compartment:?} ({target_unit})"
            );
            let actual_labels: Vec<&str> = normalized
                .classification
                .categories
                .iter()
                .map(|c| c.label.as_str())
                .collect();
            assert_eq!(
                actual_labels, path,
                "label mismatch for {compartment:?} ({target_unit})"
            );
        }
    }

    #[test]
    fn no_cas_names_canonical_aliases_metal_species_uranium_and_hydrates_fail_closed() {
        // 1. Recognized extended names without canonical CAS must Conflict when paired with any
        // recognized CAS in another compartment (never silently resolving to Chloroform / Methane).
        assert_eq!(
            lookup(
                "Aldehydes, unspecified",
                Some("67-66-3"),
                "Emissions to fresh water",
                false,
                Some("kg"),
            ),
            LookupOutcome::Conflict
        );
        assert_eq!(
            lookup(
                "Aldehydes, unspecified",
                Some("74-82-8"),
                "Emissions to fresh water",
                false,
                Some("kg"),
            ),
            LookupOutcome::Conflict
        );
        assert_eq!(
            lookup(
                "Aldehydes, unspecified",
                Some("99999-99-9"),
                "Emissions to fresh water",
                false,
                Some("kg"),
            ),
            LookupOutcome::Unmatched
        );

        // 2. Canonical EF names (parenthesized oxidation states & short refrigerant codes) must
        // never bypass speciation or cross-compartment conflict detection.
        assert_eq!(
            lookup(
                "Chromium (VI)",
                Some("7440-47-3"),
                "Emissions to water, unspecified",
                false,
                Some("kg"),
            ),
            LookupOutcome::Conflict
        );
        assert_eq!(
            lookup(
                "HFC-134a",
                Some("67-66-3"),
                "Emissions to fresh water",
                false,
                Some("kg"),
            ),
            LookupOutcome::Conflict
        );

        // 3. Verified EF 3.1 oxidation-state CAS numbers outside mappable targets must Conflict
        // with generic metal names instead of silently binding to the elemental metal.
        for (metal, species_cas) in [
            ("Copper", "15158-11-9"),
            ("Iron", "15438-31-0"),
            ("Iron", "20074-52-6"),
            ("Arsenic", "17428-41-0"),
        ] {
            assert_eq!(
                lookup(
                    metal,
                    Some(species_cas),
                    "Emissions to water, unspecified",
                    false,
                    Some("kg"),
                ),
                LookupOutcome::Conflict,
                "expected Conflict for {metal} + {species_cas}"
            );
        }
    }

    #[test]
    fn uranium_isotopes_hydrates_mixtures_and_cerium_fail_closed() {
        // Uranium resource with generic CAS 7440-61-1 stays matched, Uranium-238 matches only
        // by explicit isotope name, and Uranium alpha with 7440-61-1 fails closed (Unmatched).
        let u_res = expect_matched(lookup(
            "Uranium",
            Some("7440-61-1"),
            "Resources from ground",
            true,
            Some("MJ"),
        ));
        assert_eq!(u_res.ef31_uuid, "3e4d2966-6556-11dd-ad8b-0800200c9a66");
        assert_eq!(
            u_res.target_category_path,
            &[
                "Resources",
                "Resources from ground",
                "Non-renewable energy resources from ground"
            ]
        );
        assert_eq!(
            lookup(
                "Uranium alpha",
                Some("7440-61-1"),
                "Emissions to air, unspecified",
                false,
                Some("kBq"),
            ),
            LookupOutcome::Unmatched
        );
        let u238 = expect_matched(lookup(
            "Uranium-238",
            Some("7440-61-1"),
            "Emissions to air, unspecified",
            false,
            Some("kBq"),
        ));
        assert_eq!(u238.ef31_uuid, "08a91e70-3ddc-11dd-9c44-0050c2490048");
        assert_eq!(
            lookup(
                "Uranium-238",
                Some("67-66-3"),
                "Emissions to air, unspecified",
                false,
                Some("kBq"),
            ),
            LookupOutcome::Conflict
        );
    }

    #[test]
    fn blocked_hydrates_mixtures_cerium_and_ionic_metals_fail_closed() {
        // Unsupported hydrate/mixture mass equivalences, generic cerium, and unverified ionic
        // metal aliases fail closed to Unmatched even when paired with their former/parent CAS
        // (raw or zero-padded), and report Conflict when paired with an unrelated CAS.
        for (name, parent_cas, padded_cas, leaf, is_input, unit) in [
            (
                "Metam-sodium dihydrate",
                "137-42-8",
                "000137-42-8",
                "Emissions to agricultural soil",
                false,
                "kg",
            ),
            (
                "Azadirachtin A+B",
                "11141-17-6",
                "011141-17-6",
                "Emissions to agricultural soil",
                false,
                "kg",
            ),
            (
                "Cerium",
                "7440-45-1",
                "007440-45-1",
                "Emissions to fresh water",
                false,
                "kg",
            ),
            (
                "Uranium alpha",
                "7440-61-1",
                "007440-61-1",
                "Emissions to air, unspecified",
                false,
                "kBq",
            ),
            (
                "Arsenic, ion",
                "7440-38-2",
                "007440-38-2",
                "Emissions to air, unspecified",
                false,
                "kg",
            ),
            (
                "Iron, ion",
                "7439-89-6",
                "007439-89-6",
                "Emissions to water, unspecified",
                false,
                "kg",
            ),
            (
                "Copper ion",
                "7440-50-8",
                "007440-50-8",
                "Emissions to urban air close to ground",
                false,
                "kg",
            ),
            (
                "Rhenium(2+)",
                "7440-15-5",
                "007440-15-5",
                "Resources from ground",
                true,
                "kg",
            ),
        ] {
            for cas in [None, Some(parent_cas), Some(padded_cas)] {
                assert_eq!(
                    lookup(name, cas, leaf, is_input, Some(unit)),
                    LookupOutcome::Unmatched,
                    "{name} with cas={cas:?} must not fall back via CAS"
                );
            }
            assert_eq!(
                lookup(name, Some("67-66-3"), leaf, is_input, Some(unit)),
                LookupOutcome::Conflict,
                "{name} with unrelated CAS must report Conflict"
            );
        }
    }

    #[test]
    fn strontium_cesium_ions_short_aliases_and_unsupported_compartment_conflicts() {
        // P1-1 & P2-2: Bidirectional oxidation-state & distinct ion checks (Strontium (II),
        // Cesium (I), Sodium/Sodium ion, plus catalogued metal ions) never silently resolve.
        for (name, cas, leaf) in [
            ("Strontium", "22537-39-9", "Emissions to water, unspecified"),
            (
                "Strontium (II)",
                "7440-24-6",
                "Emissions to water, unspecified",
            ),
            ("Cesium", "18459-37-5", "Emissions to fresh water"),
            ("Cesium (I)", "7440-46-2", "Emissions to fresh water"),
            ("Sodium", "17341-25-2", "Emissions to fresh water"),
            ("Sodium, ion", "7440-23-5", "Emissions to fresh water"),
            ("Sodium, ion", "67-66-3", "Emissions to fresh water"),
            ("Lithium", "17341-24-1", "Emissions to fresh water"),
            ("Lithium, ion", "7439-93-2", "Emissions to fresh water"),
            ("Tin", "22537-50-4", "Emissions to fresh water"),
            ("Tin, ion", "7440-31-5", "Emissions to fresh water"),
            ("Vanadium", "22541-77-1", "Emissions to fresh water"),
            ("Vanadium, ion", "7440-62-2", "Emissions to fresh water"),
        ] {
            assert_eq!(
                lookup(name, Some(cas), leaf, false, Some("kg")),
                LookupOutcome::Conflict,
                "{name} + {cas} in {leaf} must fail closed to Conflict"
            );
        }

        // P1-2 & P1-3: Space-separated and hyphenated short halon/refrigerant/PFC/FC/HCC aliases
        // plus embedded canonical ef31_names fail closed against unrelated extended and core CAS.
        for alias in [
            "Halon 1211",
            "Halon-1211",
            "Halon-2402",
            "Halon 2402",
            "FC 14",
            "FC-14",
            "FC 13B1",
            "CFC 13B1",
            "FC 114B2",
            "CFC-212ca",
            "HCFC-226da",
            "HFC-227ea",
            "R-142b",
            "PFC-14",
            "PFC 14",
            "PFC-116",
            "PFC 116",
            "HCC-30",
            "HCC 30",
            "HFC 134a",
            "CFC 11",
            "Halon 1301",
            "4-amino-3,5,6-trichloropyridine-2-carboxylic acid",
        ] {
            assert_eq!(
                lookup(
                    alias,
                    Some("67-66-3"),
                    "Emissions to fresh water",
                    false,
                    Some("kg"),
                ),
                LookupOutcome::Conflict,
                "{alias} + chloroform CAS must fail closed to Conflict"
            );
            assert_eq!(
                lookup(
                    alias,
                    Some("74-82-8"),
                    "Emissions to air, unspecified",
                    false,
                    Some("kg"),
                ),
                LookupOutcome::Conflict,
                "{alias} + methane CAS must fail closed to Conflict"
            );
        }

        // P2-1: Unsupported compartments still detect compartment-independent identifier conflicts
        // while keeping valid/consistent pairs Unmatched.
    }

    #[test]
    fn unsupported_compartments_still_detect_identifier_conflicts() {
        assert_eq!(
            lookup(
                "HFC-134a",
                Some("67-66-3"),
                "Emissions to soil, unspecified (long-term)",
                false,
                Some("kg"),
            ),
            LookupOutcome::Conflict
        );
        assert_eq!(
            lookup(
                "Methane",
                Some("124-38-9"),
                "Emissions to soil, unspecified (long-term)",
                false,
                Some("kg"),
            ),
            LookupOutcome::Conflict
        );
        assert_eq!(
            lookup(
                "Carbon dioxide",
                Some("124-38-9"),
                "Emissions to soil, unspecified (long-term)",
                false,
                Some("kg"),
            ),
            LookupOutcome::Unmatched
        );
    }

    #[test]
    fn multi_cas_paraquat_and_mecoprop_p_disambiguate_by_explicit_cas() {
        // P1 (multi-CAS agricultural soil disambiguation): Paraquat and Mecoprop-p require
        // explicit matching CAS and fail closed when given the distinct catalogued salt/racemate
        // CAS or absent CAS, while still emitting Conflict on unrelated CAS.
        let paraquat_cation = expect_matched(lookup(
            "Paraquat",
            Some("4685-14-7"),
            "Emissions to agricultural soil",
            false,
            Some("kg"),
        ));
        assert_eq!(paraquat_cation.ef31_name, "1,1'-dimethyl-4,4'-bipyridinium");
        assert_eq!(
            lookup(
                "Paraquat",
                Some("1910-42-5"),
                "Emissions to agricultural soil",
                false,
                Some("kg"),
            ),
            LookupOutcome::Unmatched
        );
        assert_eq!(
            lookup(
                "Paraquat",
                None,
                "Emissions to agricultural soil",
                false,
                Some("kg"),
            ),
            LookupOutcome::Unmatched
        );
        assert_eq!(
            lookup(
                "Paraquat",
                Some("67-66-3"),
                "Emissions to agricultural soil",
                false,
                Some("kg"),
            ),
            LookupOutcome::Conflict
        );

        let mecoprop_r = expect_matched(lookup(
            "Mecoprop-p",
            Some("16484-77-8"),
            "Emissions to agricultural soil",
            false,
            Some("kg"),
        ));
        assert_eq!(
            mecoprop_r.ef31_name,
            "(R)-2-(4-chloro-2-methylphenoxy)propionic acid"
        );
        assert_eq!(
            lookup(
                "Mecoprop-p",
                Some("7085-19-0"),
                "Emissions to agricultural soil",
                false,
                Some("kg"),
            ),
            LookupOutcome::Unmatched
        );
        assert_eq!(
            lookup(
                "Mecoprop-p",
                None,
                "Emissions to agricultural soil",
                false,
                Some("kg"),
            ),
            LookupOutcome::Unmatched
        );
        assert_eq!(
            lookup(
                "Mecoprop-p",
                Some("67-66-3"),
                "Emissions to agricultural soil",
                false,
                Some("kg"),
            ),
            LookupOutcome::Conflict
        );
    }

    #[test]
    fn additional_short_code_aliases_fail_closed_on_unrelated_cas() {
        for alias in [
            "HCC 1130t",
            "R 270aa",
            "R 270fa",
            "R 270fb",
            "R 31",
            "HCFC-224",
            "Halon-2404",
            "HBFC-22B1",
            "HFO-1234yf",
            "HFE-125",
            "Freon 11",
            "Freon 12-B2",
            "Freon R-22",
            "Refrigerant R134a",
            "HFA 134a",
            "R-C 318",
            "PFC-9-1-18",
            "Fluorocarbon 12-B2",
            "Arcton 134a",
            "Frigen 11",
            "refrigerantr134a",
            "refrigerantr22",
            "refrigerantgasr1150",
            "Freon(R) 11",
            "Genetron(R) 113",
            "algofrene(r)22",
            "forane\u{00e2}\u{00ae}134a",
            "solkane\u{00e2}\u{00ae}134a",
            "suva\u{00e2}\u{00ae}236fa",
        ] {
            assert_eq!(
                lookup(
                    alias,
                    Some("74-82-8"),
                    "Emissions to air, unspecified",
                    false,
                    Some("kg"),
                ),
                LookupOutcome::Conflict,
                "{alias} + methane CAS must fail closed to Conflict"
            );
            assert_eq!(
                lookup(
                    alias,
                    Some("67-66-3"),
                    "Emissions to fresh water",
                    false,
                    Some("kg"),
                ),
                LookupOutcome::Conflict,
                "{alias} + chloroform CAS must fail closed to Conflict"
            );
            assert_eq!(
                lookup(alias, Some("74-82-8"), "Unsupported", false, Some("kg")),
                LookupOutcome::Conflict,
                "{alias} + methane CAS in unsupported category must fail closed to Conflict"
            );
            assert_eq!(
                lookup(alias, Some("67-66-3"), "", false, Some("kg")),
                LookupOutcome::Conflict,
                "{alias} + chloroform CAS in missing category must fail closed to Conflict"
            );
        }
        // Refrigerant R20 legitimately identifies chloroform (67-66-3) and conflicts with methane.
        assert_eq!(
            lookup(
                "Refrigerant R20",
                Some("74-82-8"),
                "Emissions to air, unspecified",
                false,
                Some("kg"),
            ),
            LookupOutcome::Conflict
        );
        let r20_chloroform = expect_matched(lookup(
            "Refrigerant R20",
            Some("67-66-3"),
            "Emissions to fresh water",
            false,
            Some("kg"),
        ));
        assert_eq!(r20_chloroform.ef31_name, "chloroform");
    }

    #[test]
    fn synonym_collisions_and_valid_checksum_cas_mismatches_fail_closed() {
        // Explicit-CAS disambiguation for catalog acid/salt and isomer synonym collisions.
        let acid_24d = expect_matched(lookup(
            "2,4-D",
            Some("94-75-7"),
            "Emissions to agricultural soil",
            false,
            Some("kg"),
        ));
        assert_eq!(acid_24d.ef31_uuid, "08a91e70-3ddc-11dd-918a-0050c2490048");
        assert_eq!(
            lookup(
                "2,4-D",
                Some("2702-72-9"),
                "Emissions to agricultural soil",
                false,
                Some("kg"),
            ),
            LookupOutcome::Unmatched
        );
        assert_eq!(
            lookup(
                "2,4-D",
                None,
                "Emissions to agricultural soil",
                false,
                Some("kg"),
            ),
            LookupOutcome::Unmatched
        );
        assert_eq!(
            lookup(
                "2,4-D",
                Some("67-66-3"),
                "Emissions to agricultural soil",
                false,
                Some("kg"),
            ),
            LookupOutcome::Conflict
        );

        let dcp = expect_matched(lookup(
            "Phenol, 2,4-dichloro-",
            Some("120-83-2"),
            "Emissions to urban air close to ground",
            false,
            Some("kg"),
        ));
        assert_eq!(dcp.ef31_name, "2,4-dichlorophenol");
        assert_eq!(
            lookup(
                "Phenol, 2,4-dichloro-",
                Some("3757-76-4"),
                "Emissions to urban air close to ground",
                false,
                Some("kg"),
            ),
            LookupOutcome::Unmatched
        );

        let dce = expect_matched(lookup(
            "Ethene, 1,2-dichloro-",
            Some("540-59-0"),
            "Emissions to air, unspecified",
            false,
            Some("kg"),
        ));
        assert_eq!(dce.ef31_name, "1,2-dichloroethylene");
        for isomer_cas in ["156-59-2", "156-60-5"] {
            assert_eq!(
                lookup(
                    "Ethene, 1,2-dichloro-",
                    Some(isomer_cas),
                    "Emissions to air, unspecified",
                    false,
                    Some("kg"),
                ),
                LookupOutcome::Unmatched
            );
        }
    }

    #[test]
    fn valid_checksum_explicit_cas_mismatch_blocks_name_fallback() {
        // Valid-checksum explicit CAS that disagrees with a name's canonical CAS must never
        // bind to the wrong chemical (even when the alternative CAS is not in RECOGNIZED_EXTENDED_CAS).
        for (name, alt_cas, leaf) in [
            ("Xylene", "106-42-3", "Emissions to air, unspecified"),
            ("Butane", "87741-01-3", "Emissions to air, unspecified"),
            (
                "Sulfuric acid",
                "39156-41-7",
                "Emissions to urban air close to ground",
            ),
            ("Chloride", "563-41-7", "Emissions to fresh water"),
            (
                "Aldehydes, unspecified",
                "106-42-3",
                "Emissions to air, unspecified",
            ),
            ("Benzene", "106-42-3", "Emissions to air, unspecified"),
        ] {
            assert_eq!(
                lookup(name, Some(alt_cas), leaf, false, Some("kg")),
                LookupOutcome::Unmatched,
                "{name} with valid alternative CAS {alt_cas} must fail closed"
            );
        }
        // Known conflicting catalog CAS numbers still emit explicit Conflict.
        assert_eq!(
            lookup(
                "1-Propanol",
                Some("78-83-1"),
                "Emissions to air, unspecified",
                false,
                Some("kg"),
            ),
            LookupOutcome::Conflict
        );
        assert_eq!(
            lookup(
                "Benzene, 1,2-dichloro-",
                Some("25321-22-6"),
                "Emissions to air, unspecified",
                false,
                Some("kg"),
            ),
            LookupOutcome::Conflict
        );
    }
}

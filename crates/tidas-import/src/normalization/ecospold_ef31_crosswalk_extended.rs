//! Verified extended `EcoSpold` v1 / BAFU -> EF 3.1 elementary flow crosswalk tables.
//!
//! Every UUID, compartment, direction, and target unit is verified against the canonical
//! EF 3.1 / TIDAS elementary flow catalog and static LCIA factor bundle. Tables are
//! strictly sorted by `(key, compartment)` for deterministic binary-search lookup.

use super::Compartment;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct ExtendedTarget {
    pub(super) ef31_uuid: &'static str,
    pub(super) ef31_name: &'static str,
    pub(super) target_unit: &'static str,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct ExtendedCasEntry {
    pub(super) cas: &'static str,
    pub(super) compartment: Compartment,
    pub(super) target: ExtendedTarget,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct ExtendedNameEntry {
    pub(super) name_key: &'static str,
    pub(super) compartment: Compartment,
    pub(super) canonical_cas: Option<&'static str>,
    pub(super) target: ExtendedTarget,
}

pub(super) fn lookup_by_cas(cas: &str, compartment: Compartment) -> Option<ExtendedTarget> {
    EXTENDED_BY_CAS
        .binary_search_by(|entry| {
            entry
                .cas
                .cmp(cas)
                .then_with(|| entry.compartment.cmp(&compartment))
        })
        .ok()
        .map(|idx| EXTENDED_BY_CAS[idx].target)
}

pub(super) fn lookup_by_name(
    normalized_name: &str,
    compartment: Compartment,
) -> Option<&'static ExtendedNameEntry> {
    EXTENDED_BY_NAME
        .binary_search_by(|entry| {
            entry
                .name_key
                .cmp(normalized_name)
                .then_with(|| entry.compartment.cmp(&compartment))
        })
        .ok()
        .map(|idx| &EXTENDED_BY_NAME[idx])
}

/// Returns the canonical CAS for `normalized_name` if it appears in `EXTENDED_BY_NAME`
/// in any compartment with a single consistent `canonical_cas`.
pub(super) fn recognized_canonical_cas_for_name(normalized_name: &str) -> Option<&'static str> {
    let idx = EXTENDED_BY_NAME.partition_point(|entry| entry.name_key < normalized_name);
    let mut cas: Option<&'static str> = None;
    for entry in &EXTENDED_BY_NAME[idx..] {
        if entry.name_key != normalized_name {
            break;
        }
        if let Some(entry_cas) = entry.canonical_cas {
            match cas {
                None => cas = Some(entry_cas),
                Some(existing) if existing == entry_cas => {}
                Some(_) => return None,
            }
        }
    }
    cas
}

pub(super) fn is_recognized_extended_cas(cas: &str) -> bool {
    RECOGNIZED_EXTENDED_CAS.binary_search(&cas).is_ok()
}

pub(super) const RECOGNIZED_EXTENDED_CAS: &[&str] = &[
    "100-41-4",
    "100-42-5",
    "100-51-6",
    "100-52-7",
    "10034-85-2",
    "10035-10-6",
    "10043-35-3",
    "10043-66-0",
    "10045-97-3",
    "10049-04-4",
    "100784-20-1",
    "10098-97-2",
    "101200-48-0",
    "101205-02-1",
    "10198-40-0",
    "10265-92-6",
    "103361-09-7",
    "104206-82-8",
    "105-60-2",
    "105512-06-9",
    "10599-90-3",
    "106-48-9",
    "106-93-4",
    "106-97-8",
    "106-99-0",
    "10605-21-7",
    "106325-08-0",
    "107-02-8",
    "107-06-2",
    "107-10-8",
    "107-13-1",
    "107-15-3",
    "107-21-1",
    "107-31-3",
    "107-83-5",
    "1071-83-6",
    "108-05-4",
    "108-10-1",
    "108-11-2",
    "108-38-3",
    "108-39-4",
    "108-59-8",
    "108-62-3",
    "108-83-8",
    "108-88-3",
    "108-90-7",
    "108-95-2",
    "109-66-0",
    "109-67-1",
    "109-89-7",
    "109293-98-3",
    "110-00-9",
    "110-54-3",
    "110-63-4",
    "110-80-5",
    "110-82-7",
    "110488-70-5",
    "111-30-8",
    "111-46-6",
    "111-65-9",
    "11141-17-6",
    "111479-05-1",
    "111991-09-4",
    "112-27-6",
    "112410-23-8",
    "113136-77-9",
    "114311-32-9",
    "114369-43-6",
    "115-07-1",
    "115-10-6",
    "115-11-7",
    "115-25-3",
    "115-29-7",
    "115-32-2",
    "116-06-3",
    "116255-48-2",
    "117428-22-5",
    "118-74-1",
    "118-92-3",
    "118134-30-8",
    "119446-68-3",
    "120-12-7",
    "120-83-2",
    "120068-37-3",
    "120923-37-7",
    "121-43-7",
    "121-75-5",
    "121552-61-2",
    "122-34-9",
    "122836-35-5",
    "122931-48-0",
    "123-33-1",
    "123-38-6",
    "123-51-3",
    "123-86-4",
    "123312-89-0",
    "123343-16-8",
    "124-09-4",
    "124-18-5",
    "124-40-3",
    "12427-38-2",
    "125116-23-6",
    "126833-17-8",
    "127-18-4",
    "127277-53-6",
    "128639-02-1",
    "13071-79-9",
    "1309-60-0",
    "1310-73-2",
    "131341-86-1",
    "1314-13-2",
    "131860-33-8",
    "1319-77-3",
    "13194-48-4",
    "1327-53-3",
    "1330-20-7",
    "1332-29-2",
    "1336-36-3",
    "13494-80-9",
    "135590-91-9",
    "136426-54-5",
    "13684-63-4",
    "137-26-8",
    "137-42-8",
    "138261-41-3",
    "139528-85-1",
    "13966-29-5",
    "13966-31-9",
    "13967-48-1",
    "13967-70-9",
    "13981-16-3",
    "13981-38-9",
    "13981-52-7",
    "13982-63-3",
    "141-43-5",
    "141-53-7",
    "141-66-2",
    "141-78-6",
    "141112-29-0",
    "141776-32-1",
    "142-82-5",
    "142-84-7",
    "14234-35-6",
    "142459-58-3",
    "14255-04-0",
    "14265-44-2",
    "14269-63-7",
    "14280-50-3",
    "14302-87-5",
    "143390-89-0",
    "14391-76-5",
    "144550-36-7",
    "144740-54-5",
    "145-73-3",
    "145701-23-1",
    "14683-10-4",
    "14701-22-5",
    "14762-75-5",
    "14797-55-8",
    "14797-65-0",
    "14834-67-4",
    "14866-68-3",
    "14932-42-4",
    "15046-84-1",
    "15117-96-1",
    "15165-67-0",
    "15299-99-7",
    "153719-23-4",
    "15541-45-4",
    "15545-48-9",
    "1563-66-2",
    "158062-67-0",
    "1582-09-8",
    "15972-60-8",
    "16065-83-1",
    "16118-49-3",
    "1634-04-4",
    "16397-91-4",
    "16484-77-8",
    "16672-87-0",
    "16752-77-5",
    "16887-00-6",
    "1689-83-4",
    "1689-84-5",
    "1698-60-8",
    "16984-48-8",
    "1702-17-6",
    "173159-57-4",
    "173584-44-6",
    "1746-01-6",
    "175013-18-0",
    "175217-20-6",
    "17804-35-2",
    "178928-70-6",
    "181274-15-7",
    "18540-29-9",
    "1897-45-6",
    "1912-24-9",
    "1918-00-9",
    "1918-02-1",
    "193-39-5",
    "20461-54-5",
    "206-44-0",
    "207-08-9",
    "208-96-8",
    "208465-21-8",
    "21087-64-9",
    "2163-80-6",
    "2164-17-2",
    "21725-46-2",
    "218-01-9",
    "2212-67-1",
    "22537-23-1",
    "22537-48-0",
    "22541-90-8",
    "2303-17-5",
    "23103-98-2",
    "2312-35-8",
    "23135-22-0",
    "23713-49-7",
    "23950-58-5",
    "24307-26-4",
    "24959-67-9",
    "25057-89-0",
    "25167-67-3",
    "25321-22-6",
    "25323-89-1",
    "25606-41-1",
    "2593-15-9",
    "26225-79-6",
    "27314-13-2",
    "28249-77-6",
    "2837-89-0",
    "2921-88-2",
    "2950-43-8",
    "298-02-2",
    "298-04-4",
    "300-76-5",
    "301-12-2",
    "30560-19-1",
    "309-00-2",
    "32809-16-8",
    "330-54-1",
    "330-55-2",
    "333-41-5",
    "3337-71-1",
    "3347-22-6",
    "34123-59-6",
    "34256-82-1",
    "34622-58-7",
    "353-59-3",
    "35367-38-5",
    "354-33-6",
    "36734-19-7",
    "372-09-8",
    "39148-24-8",
    "39515-41-8",
    "40487-42-1",
    "41198-08-7",
    "41394-05-2",
    "41483-43-6",
    "42576-02-3",
    "42874-03-3",
    "430-66-0",
    "4685-14-7",
    "50-00-0",
    "50-21-5",
    "50-32-8",
    "50471-44-8",
    "50563-36-5",
    "506-87-6",
    "51-03-6",
    "51218-45-2",
    "513-35-9",
    "51338-27-3",
    "51707-55-2",
    "52-68-6",
    "52315-07-8",
    "5234-68-4",
    "52645-53-1",
    "52918-63-5",
    "53-70-3",
    "540-59-0",
    "547-64-8",
    "55179-31-2",
    "55219-65-3",
    "55283-68-6",
    "55290-64-7",
    "55335-06-3",
    "5598-13-0",
    "56-23-5",
    "56-35-9",
    "56-38-2",
    "56-55-3",
    "57-12-5",
    "57-13-6",
    "57837-19-1",
    "57966-95-7",
    "60-29-7",
    "60-35-5",
    "60-51-5",
    "60207-90-1",
    "608-93-5",
    "62-53-3",
    "63-25-2",
    "64-17-5",
    "64-18-6",
    "64-19-7",
    "64902-72-3",
    "66230-04-4",
    "66246-88-6",
    "66332-96-5",
    "66441-23-4",
    "66841-25-6",
    "67-48-1",
    "67-56-1",
    "67-63-0",
    "67-64-1",
    "67-66-3",
    "67129-08-2",
    "67306-00-7",
    "67747-09-5",
    "678-26-2",
    "68-12-2",
    "68359-37-5",
    "688-73-3",
    "6923-22-4",
    "69327-76-0",
    "69377-81-7",
    "70630-17-0",
    "709-98-8",
    "71-23-8",
    "71-36-3",
    "71-41-0",
    "71-43-2",
    "71-55-6",
    "71283-80-2",
    "72178-02-0",
    "7287-19-6",
    "732-11-6",
    "74-83-9",
    "74-84-0",
    "74-85-1",
    "74-86-2",
    "74-87-3",
    "74-89-5",
    "74-90-8",
    "74-93-1",
    "74-98-6",
    "74051-80-2",
    "74070-46-5",
    "74223-64-6",
    "7429-90-5",
    "7439-89-6",
    "7439-92-1",
    "7439-93-2",
    "7439-95-4",
    "7439-96-5",
    "7439-97-6",
    "7439-98-7",
    "7440-02-0",
    "7440-05-3",
    "7440-06-4",
    "7440-07-5",
    "7440-09-7",
    "7440-15-5",
    "7440-21-3",
    "7440-22-4",
    "7440-24-6",
    "7440-25-7",
    "7440-28-0",
    "7440-31-5",
    "7440-32-6",
    "7440-33-7",
    "7440-36-0",
    "7440-38-2",
    "7440-39-3",
    "7440-41-7",
    "7440-42-8",
    "7440-43-9",
    "7440-45-1",
    "7440-46-2",
    "7440-47-3",
    "7440-48-4",
    "7440-50-8",
    "7440-55-3",
    "7440-57-5",
    "7440-61-1",
    "7440-62-2",
    "7440-66-6",
    "7440-67-7",
    "7440-70-2",
    "7440-74-6",
    "7446-11-9",
    "74738-17-3",
    "75-00-3",
    "75-01-4",
    "75-04-7",
    "75-05-8",
    "75-07-0",
    "75-09-2",
    "75-10-5",
    "75-12-7",
    "75-21-8",
    "75-28-5",
    "75-31-0",
    "75-34-3",
    "75-35-4",
    "75-36-5",
    "75-37-6",
    "75-43-4",
    "75-45-6",
    "75-46-7",
    "75-50-3",
    "75-56-9",
    "75-59-2",
    "75-63-8",
    "75-64-9",
    "75-69-4",
    "75-71-8",
    "75-72-9",
    "75-73-0",
    "75-75-2",
    "75-77-4",
    "7553-56-2",
    "7572-29-4",
    "759-94-4",
    "76-13-1",
    "76-14-2",
    "76-16-4",
    "76-87-9",
    "7647-01-0",
    "7647-14-5",
    "76578-14-8",
    "7664-38-2",
    "7664-39-3",
    "7664-41-7",
    "7664-93-9",
    "767-00-0",
    "7697-37-2",
    "7704-34-9",
    "7719-12-2",
    "7722-84-1",
    "7723-14-0",
    "7726-95-6",
    "7727-43-7",
    "77501-63-4",
    "7775-09-9",
    "7782-41-4",
    "7782-49-2",
    "7782-50-5",
    "7783-06-4",
    "7783-54-2",
    "7790-94-5",
    "78-48-8",
    "78-79-5",
    "78-83-1",
    "78-87-5",
    "78-93-3",
    "7803-51-2",
    "79-01-6",
    "79-04-9",
    "79-09-4",
    "79-10-7",
    "79-11-8",
    "79-20-9",
    "79-34-5",
    "79241-46-6",
    "79277-27-3",
    "79538-32-2",
    "80-62-6",
    "8002-74-2",
    "8018-01-7",
    "811-97-2",
    "81334-34-1",
    "81335-77-5",
    "81777-89-1",
    "82-68-8",
    "82097-50-5",
    "82657-04-3",
    "83-32-9",
    "83055-99-6",
    "83121-18-0",
    "83164-33-4",
    "84-65-1",
    "84087-01-4",
    "85-01-8",
    "85509-19-9",
    "86-50-0",
    "86-73-7",
    "86290-81-5",
    "86954-36-1",
    "87-68-3",
    "87-86-5",
    "872-50-4",
    "87674-68-8",
    "87820-88-0",
    "88-72-2",
    "88671-89-0",
    "9006-42-2",
    "91-20-3",
    "91465-08-6",
    "92-52-4",
    "92-88-6",
    "94-74-6",
    "94-75-7",
    "94-81-5",
    "94125-34-5",
    "94361-06-5",
    "95-47-6",
    "95-49-8",
    "95-50-1",
    "95-57-8",
    "95-63-6",
    "95266-40-3",
    "95737-68-1",
    "96-33-3",
    "96-48-0",
    "96182-53-5",
    "96525-23-4",
    "98-82-8",
    "98-95-3",
    "98967-40-9",
    "99129-21-2",
    "99607-70-2",
];

pub(super) const EXTENDED_BY_CAS: &[ExtendedCasEntry] = &[
    ExtendedCasEntry {
        cas: "100-41-4",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a2eb-0050c2490048",
            ef31_name: "ethyl benzene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "100-41-4",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a2ed-0050c2490048",
            ef31_name: "ethyl benzene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "100-41-4",
        compartment: Compartment::AirNonUrban,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a2ee-0050c2490048",
            ef31_name: "ethyl benzene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "100-41-4",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a2ef-0050c2490048",
            ef31_name: "ethyl benzene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "100-41-4",
        compartment: Compartment::WaterSea,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-a2f8-0050c2490048",
            ef31_name: "ethyl benzene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "100-41-4",
        compartment: Compartment::WaterUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-a2f6-0050c2490048",
            ef31_name: "ethyl benzene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "100-42-5",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9910-0050c2490048",
            ef31_name: "styrene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "100-42-5",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9912-0050c2490048",
            ef31_name: "styrene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "100-42-5",
        compartment: Compartment::AirNonUrban,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9913-0050c2490048",
            ef31_name: "styrene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "100-42-5",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9915-0050c2490048",
            ef31_name: "styrene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "100-51-6",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "8ce8b2f0-f0ca-4409-9f4a-5b204132953a",
            ef31_name: "benzyl alcohol",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "100-52-7",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-91f7-0050c2490048",
            ef31_name: "benzaldehyde",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "100-52-7",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-91f9-0050c2490048",
            ef31_name: "benzaldehyde",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "100-52-7",
        compartment: Compartment::AirNonUrban,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-91fa-0050c2490048",
            ef31_name: "benzaldehyde",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "10034-85-2",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a95a-0050c2490048",
            ef31_name: "hydrogen iodide",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "10035-10-6",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-aaaa-0050c2490048",
            ef31_name: "hydrogen bromide",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "10043-35-3",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "f66e5500-77f8-468a-973c-54248ef0b40c",
            ef31_name: "Boric acid",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "10043-66-0",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a7ec-0050c2490048",
            ef31_name: "iodine-131",
            target_unit: "kBq",
        },
    },
    ExtendedCasEntry {
        cas: "10043-66-0",
        compartment: Compartment::AirNonUrban,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a7ef-0050c2490048",
            ef31_name: "iodine-131",
            target_unit: "kBq",
        },
    },
    ExtendedCasEntry {
        cas: "10043-66-0",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a7f0-0050c2490048",
            ef31_name: "iodine-131",
            target_unit: "kBq",
        },
    },
    ExtendedCasEntry {
        cas: "10043-66-0",
        compartment: Compartment::WaterSea,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9586-0050c2490048",
            ef31_name: "iodine-131",
            target_unit: "kBq",
        },
    },
    ExtendedCasEntry {
        cas: "10043-66-0",
        compartment: Compartment::WaterUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9585-0050c2490048",
            ef31_name: "iodine-131",
            target_unit: "kBq",
        },
    },
    ExtendedCasEntry {
        cas: "10045-97-3",
        compartment: Compartment::AirNonUrban,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9b3a-0050c2490048",
            ef31_name: "cesium-137",
            target_unit: "kBq",
        },
    },
    ExtendedCasEntry {
        cas: "10045-97-3",
        compartment: Compartment::WaterUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9b3d-0050c2490048",
            ef31_name: "cesium-137",
            target_unit: "kBq",
        },
    },
    ExtendedCasEntry {
        cas: "10049-04-4",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "c378beea-5bf3-4385-a602-fbc79ac93204",
            ef31_name: "chlorine dioxide",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "100784-20-1",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9c05-0050c2490048",
            ef31_name: "halosulfuron-methyl",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "10098-97-2",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-926c-0050c2490048",
            ef31_name: "strontium-90",
            target_unit: "kBq",
        },
    },
    ExtendedCasEntry {
        cas: "10098-97-2",
        compartment: Compartment::WaterSea,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-9f07-0050c2490048",
            ef31_name: "strontium-90",
            target_unit: "kBq",
        },
    },
    ExtendedCasEntry {
        cas: "101200-48-0",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-93c8-0050c2490048",
            ef31_name: "tribenuron-methyl",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "101205-02-1",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "e9347753-50dc-4b48-b0ba-0bfc946c0e70",
            ef31_name: "cycloxydim",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "10198-40-0",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-969e-0050c2490048",
            ef31_name: "cobalt-60",
            target_unit: "kBq",
        },
    },
    ExtendedCasEntry {
        cas: "10198-40-0",
        compartment: Compartment::AirNonUrban,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-96a1-0050c2490048",
            ef31_name: "cobalt-60",
            target_unit: "kBq",
        },
    },
    ExtendedCasEntry {
        cas: "10198-40-0",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a79a-0050c2490048",
            ef31_name: "cobalt-60",
            target_unit: "kBq",
        },
    },
    ExtendedCasEntry {
        cas: "10198-40-0",
        compartment: Compartment::WaterSea,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a79d-0050c2490048",
            ef31_name: "cobalt-60",
            target_unit: "kBq",
        },
    },
    ExtendedCasEntry {
        cas: "10198-40-0",
        compartment: Compartment::WaterUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a79c-0050c2490048",
            ef31_name: "cobalt-60",
            target_unit: "kBq",
        },
    },
    ExtendedCasEntry {
        cas: "10265-92-6",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-a20a-0050c2490048",
            ef31_name: "methamidophos",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "103361-09-7",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "8d17358d-676e-43c9-9ed6-83e189bb7cde",
            ef31_name: "flumioxazin",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "104206-82-8",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "aa74fbea-4268-423c-ab40-41b2d38aa56c",
            ef31_name: "mesotrione (iso); 2-[4-(methylsulfonyl)-2-nitrobenzoyl]-1,3-cyclohexanedione",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "105-60-2",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-9fcf-0050c2490048",
            ef31_name: "caprolactam",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "105512-06-9",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "71e3e774-b14c-40a2-980c-079e8a9da900",
            ef31_name: "clodinafop-propargyl",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "10599-90-3",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "12767da0-91a5-41d3-bd80-e0e5bdc0ea31",
            ef31_name: "chloramide",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "10599-90-3",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "b58d235e-0da5-4128-8200-2298b9b18a6d",
            ef31_name: "chloramide",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "106-48-9",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a014-0050c2490048",
            ef31_name: "4-chlorophenol",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "106-93-4",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9313-0050c2490048",
            ef31_name: "1,2-dibromoethane",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "106-97-8",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-94c2-0050c2490048",
            ef31_name: "n-butane",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "106-97-8",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-94c4-0050c2490048",
            ef31_name: "n-butane",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "106-97-8",
        compartment: Compartment::AirNonUrban,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-94c5-0050c2490048",
            ef31_name: "n-butane",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "106-99-0",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-98e7-0050c2490048",
            ef31_name: "butadiene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "106-99-0",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-98e9-0050c2490048",
            ef31_name: "butadiene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "106-99-0",
        compartment: Compartment::AirNonUrban,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-98ea-0050c2490048",
            ef31_name: "butadiene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "106-99-0",
        compartment: Compartment::AirStratosphere,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-98eb-0050c2490048",
            ef31_name: "butadiene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "10605-21-7",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a812-0050c2490048",
            ef31_name: "carbendazim",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "106325-08-0",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "6b45dd11-4805-498d-9c73-b75fdfc613ca",
            ef31_name: "bas 480f",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "107-02-8",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-91a4-0050c2490048",
            ef31_name: "acrolein",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "107-02-8",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-91a6-0050c2490048",
            ef31_name: "acrolein",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "107-02-8",
        compartment: Compartment::AirNonUrban,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a26b-0050c2490048",
            ef31_name: "acrolein",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "107-02-8",
        compartment: Compartment::AirStratosphere,
        target: ExtendedTarget {
            ef31_uuid: "f2145ffa-6555-11dd-ad8b-0800200c9a66",
            ef31_name: "acrolein",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "107-06-2",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a745-0050c2490048",
            ef31_name: "1,2-dichloroethane",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "107-06-2",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a747-0050c2490048",
            ef31_name: "1,2-dichloroethane",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "107-06-2",
        compartment: Compartment::AirNonUrban,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a748-0050c2490048",
            ef31_name: "1,2-dichloroethane",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "107-06-2",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a749-0050c2490048",
            ef31_name: "1,2-dichloroethane",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "107-06-2",
        compartment: Compartment::WaterUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a74b-0050c2490048",
            ef31_name: "1,2-dichloroethane",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "107-10-8",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "c75c7ec4-8e33-442e-aaa7-117c0cfbc6e5",
            ef31_name: "propylamine",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "107-10-8",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "a5582986-7f28-49ea-a279-5e443c09f713",
            ef31_name: "propylamine",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "107-13-1",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-91ae-0050c2490048",
            ef31_name: "acryolonitrile",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "107-13-1",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-91b2-0050c2490048",
            ef31_name: "acryolonitrile",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "107-15-3",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-97e7-0050c2490048",
            ef31_name: "ethylenediamine",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "107-15-3",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-97e9-0050c2490048",
            ef31_name: "ethylenediamine",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "107-15-3",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-97eb-0050c2490048",
            ef31_name: "ethylenediamine",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "107-15-3",
        compartment: Compartment::WaterUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9dd5-0050c2490048",
            ef31_name: "ethylenediamine",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "107-21-1",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-938a-0050c2490048",
            ef31_name: "ethylene glycol",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "107-31-3",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-afcf-0050c2490048",
            ef31_name: "methyl formate",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "107-31-3",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a98a-0050c2490048",
            ef31_name: "methyl formate",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "107-31-3",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "f214600d-6555-11dd-ad8b-0800200c9a66",
            ef31_name: "methyl formate",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "107-83-5",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-a01f-0050c2490048",
            ef31_name: "2-methylpentane",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "1071-83-6",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a646-0050c2490048",
            ef31_name: "glyphosate",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "1071-83-6",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a64a-0050c2490048",
            ef31_name: "glyphosate",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "1071-83-6",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a644-0050c2490048",
            ef31_name: "glyphosate",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "1071-83-6",
        compartment: Compartment::SoilNonAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a64d-0050c2490048",
            ef31_name: "glyphosate",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "108-05-4",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-8dc4-0050c2490048",
            ef31_name: "vinyl acetate",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "108-05-4",
        compartment: Compartment::WaterUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9092-0050c2490048",
            ef31_name: "vinyl acetate",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "108-10-1",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a994-0050c2490048",
            ef31_name: "methyl isobutyl ketone",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "108-10-1",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a996-0050c2490048",
            ef31_name: "methyl isobutyl ketone",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "108-10-1",
        compartment: Compartment::WaterUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a998-0050c2490048",
            ef31_name: "methyl isobutyl ketone",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "108-11-2",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "fc279678-a1fe-429e-8d32-08f3277a1f17",
            ef31_name: "4-methylpentan-2-ol",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "108-38-3",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-96c1-0050c2490048",
            ef31_name: "m-xylene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "108-38-3",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-96fb-0050c2490048",
            ef31_name: "m-xylene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "108-38-3",
        compartment: Compartment::AirNonUrban,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-96f3-0050c2490048",
            ef31_name: "m-xylene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "108-38-3",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-9eff-0050c2490048",
            ef31_name: "m-xylene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "108-38-3",
        compartment: Compartment::WaterUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9467-0050c2490048",
            ef31_name: "m-xylene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "108-39-4",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-8f57-0050c2490048",
            ef31_name: "m-cresol",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "108-59-8",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "658ab93a-edff-463e-8137-6a3239281129",
            ef31_name: "dimethyl malonate",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "108-62-3",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "deeb7d56-80f6-475a-8d80-925ab0704687",
            ef31_name: "2,4,6,8-tetramethyl-1,3,5,7-tetraoxacyclooctane",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "108-83-8",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "866cc973-10aa-4fa2-9cac-514c7399e3cf",
            ef31_name: "2,6-dimethylheptan-4-one",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "108-88-3",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9bb5-0050c2490048",
            ef31_name: "toluene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "108-88-3",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9bb7-0050c2490048",
            ef31_name: "toluene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "108-88-3",
        compartment: Compartment::AirNonUrban,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9bb8-0050c2490048",
            ef31_name: "toluene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "108-88-3",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9988-0050c2490048",
            ef31_name: "toluene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "108-88-3",
        compartment: Compartment::WaterSea,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-99a6-0050c2490048",
            ef31_name: "toluene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "108-88-3",
        compartment: Compartment::WaterUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-998a-0050c2490048",
            ef31_name: "toluene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "108-90-7",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a2e0-0050c2490048",
            ef31_name: "chlorobenzene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "108-90-7",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a2e4-0050c2490048",
            ef31_name: "chlorobenzene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "108-90-7",
        compartment: Compartment::WaterUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a2e6-0050c2490048",
            ef31_name: "chlorobenzene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "108-90-7",
        compartment: Compartment::WaterLongTerm,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a2e5-0050c2490048",
            ef31_name: "chlorobenzene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "108-95-2",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-aa41-0050c2490048",
            ef31_name: "phenol",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "108-95-2",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9759-0050c2490048",
            ef31_name: "phenol",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "108-95-2",
        compartment: Compartment::AirNonUrban,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-975a-0050c2490048",
            ef31_name: "phenol",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "108-95-2",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-975b-0050c2490048",
            ef31_name: "phenol",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "108-95-2",
        compartment: Compartment::WaterSea,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-975f-0050c2490048",
            ef31_name: "phenol",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "108-95-2",
        compartment: Compartment::WaterUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-975d-0050c2490048",
            ef31_name: "phenol",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "109-66-0",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-a02e-0050c2490048",
            ef31_name: "pentane",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "109-66-0",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-a030-0050c2490048",
            ef31_name: "pentane",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "109-66-0",
        compartment: Compartment::AirNonUrban,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-a031-0050c2490048",
            ef31_name: "pentane",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "109-67-1",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-9fe2-0050c2490048",
            ef31_name: "1-pentene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "109-67-1",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-9fe4-0050c2490048",
            ef31_name: "1-pentene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "109-67-1",
        compartment: Compartment::AirNonUrban,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-9fe5-0050c2490048",
            ef31_name: "1-pentene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "109-67-1",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "f214d52e-6555-11dd-ad8b-0800200c9a66",
            ef31_name: "1-pentene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "109-89-7",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a40f-0050c2490048",
            ef31_name: "diethylamine",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "109-89-7",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-92d6-0050c2490048",
            ef31_name: "diethylamine",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "109-89-7",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "f214fc33-6555-11dd-ad8b-0800200c9a66",
            ef31_name: "diethylamine",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "109293-98-3",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "2c5f9b04-96da-4be1-bcf6-60541113746e",
            ef31_name: "Diflufenzopyr-sodium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "110-00-9",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a632-0050c2490048",
            ef31_name: "furan",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "110-00-9",
        compartment: Compartment::AirNonUrban,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a635-0050c2490048",
            ef31_name: "furan",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "110-54-3",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-947d-0050c2490048",
            ef31_name: "hexane",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "110-54-3",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-947f-0050c2490048",
            ef31_name: "hexane",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "110-54-3",
        compartment: Compartment::AirNonUrban,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a692-0050c2490048",
            ef31_name: "hexane",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "110-54-3",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a694-0050c2490048",
            ef31_name: "hexane",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "110-54-3",
        compartment: Compartment::WaterSea,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a698-0050c2490048",
            ef31_name: "hexane",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "110-63-4",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a8a7-0050c2490048",
            ef31_name: "butylene glycol",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "110-63-4",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a8a9-0050c2490048",
            ef31_name: "butylene glycol",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "110-63-4",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a8ab-0050c2490048",
            ef31_name: "butylene glycol",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "110-80-5",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-97b6-0050c2490048",
            ef31_name: "2-ethoxyethanol",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "110-80-5",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-aaf7-0050c2490048",
            ef31_name: "2-ethoxyethanol",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "110-82-7",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a7e0-0050c2490048",
            ef31_name: "cyclohexane",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "110-82-7",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a7e2-0050c2490048",
            ef31_name: "cyclohexane",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "110-82-7",
        compartment: Compartment::AirNonUrban,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a7e3-0050c2490048",
            ef31_name: "cyclohexane",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "110-82-7",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a7e4-0050c2490048",
            ef31_name: "cyclohexane",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "110488-70-5",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-8f62-0050c2490048",
            ef31_name: "dimethomorph",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "111-30-8",
        compartment: Compartment::WaterSea,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a63f-0050c2490048",
            ef31_name: "glutaraldehyde",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "111-46-6",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-914e-0050c2490048",
            ef31_name: "diethylene glycol",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "111-46-6",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9150-0050c2490048",
            ef31_name: "diethylene glycol",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "111-65-9",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9734-0050c2490048",
            ef31_name: "octane",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "11141-17-6",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "7bd8c14d-910d-434a-8e18-944dfbd6d547",
            ef31_name: "azadirachtin",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "111479-05-1",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-ab3a-0050c2490048",
            ef31_name: "propaquizafop",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "111991-09-4",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "0a51e24a-6201-47bb-b8f2-eb52bca60c83",
            ef31_name: "nicosulfuron",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "112-27-6",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9b1c-0050c2490048",
            ef31_name: "triethylene glycol",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "112-27-6",
        compartment: Compartment::WaterSea,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9b1f-0050c2490048",
            ef31_name: "triethylene glycol",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "112410-23-8",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a228-0050c2490048",
            ef31_name: "tebufenozide",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "113136-77-9",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-aec4-0050c2490048",
            ef31_name: "cyclanilide",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "114311-32-9",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-92e2-0050c2490048",
            ef31_name: "imazamox",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "114369-43-6",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-a07b-0050c2490048",
            ef31_name: "fenbuconazole",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "115-07-1",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-ab3d-0050c2490048",
            ef31_name: "propene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "115-07-1",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-ab3f-0050c2490048",
            ef31_name: "propene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "115-07-1",
        compartment: Compartment::AirNonUrban,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-ab40-0050c2490048",
            ef31_name: "propene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "115-07-1",
        compartment: Compartment::AirStratosphere,
        target: ExtendedTarget {
            ef31_uuid: "f2154a53-6555-11dd-ad8b-0800200c9a66",
            ef31_name: "propene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "115-07-1",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-ab41-0050c2490048",
            ef31_name: "propene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "115-10-6",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "f2154a55-6555-11dd-ad8b-0800200c9a66",
            ef31_name: "methyl ether",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "115-11-7",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-ab44-0050c2490048",
            ef31_name: "2-methyl-1-propene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "115-25-3",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "a19c0c30-e251-11e6-bf01-fe55135034f3",
            ef31_name: "PFC-318",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "115-29-7",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a66b-0050c2490048",
            ef31_name: "endosulfan",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "115-32-2",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-8ea5-0050c2490048",
            ef31_name: "dicofol",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "116-06-3",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-91bc-0050c2490048",
            ef31_name: "aldicarb",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "116255-48-2",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-b1a2-0050c2490048",
            ef31_name: "bromuconazole",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "117428-22-5",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "f94bd30c-b337-49e3-871e-4d3a9d01cf51",
            ef31_name: "Picoxystrobin",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "118-74-1",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-a2fb-0050c2490048",
            ef31_name: "hexachlorobenzene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "118-74-1",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-a2fd-0050c2490048",
            ef31_name: "hexachlorobenzene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "118-74-1",
        compartment: Compartment::AirNonUrban,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-a2fe-0050c2490048",
            ef31_name: "hexachlorobenzene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "118-74-1",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-a2ff-0050c2490048",
            ef31_name: "hexachlorobenzene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "118-74-1",
        compartment: Compartment::WaterUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a2ba-0050c2490048",
            ef31_name: "hexachlorobenzene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "118-92-3",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "af92ae94-16d9-4d12-b94f-55e756bc86df",
            ef31_name: "Anthranilic acid",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "118134-30-8",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "379d2362-2896-4d93-a459-c879b3bbdab5",
            ef31_name: "Spiroxamine",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "119446-68-3",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9134-0050c2490048",
            ef31_name: "difenoconazole",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "120-12-7",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a300-0050c2490048",
            ef31_name: "anthracene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "120-12-7",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a302-0050c2490048",
            ef31_name: "anthracene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "120-12-7",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a304-0050c2490048",
            ef31_name: "anthracene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "120-12-7",
        compartment: Compartment::WaterSea,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9686-0050c2490048",
            ef31_name: "anthracene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "120-83-2",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-976f-0050c2490048",
            ef31_name: "2,4-dichlorophenol",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "120068-37-3",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-a088-0050c2490048",
            ef31_name: "fipronil",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "120068-37-3",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-a08c-0050c2490048",
            ef31_name: "fipronil",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "120068-37-3",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-a086-0050c2490048",
            ef31_name: "fipronil",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "120923-37-7",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-92d7-0050c2490048",
            ef31_name: "amidosulfuron",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "121-43-7",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "24dc1383-a758-4909-92fc-44ad22fb64d8",
            ef31_name: "methyl borate",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "121-43-7",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "dc1c11e2-4bc8-45aa-8819-a3d20b22f807",
            ef31_name: "Methyl borate",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "121-75-5",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a865-0050c2490048",
            ef31_name: "malathion",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "121552-61-2",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9410-0050c2490048",
            ef31_name: "cyprodinil",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "122-34-9",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-98e2-0050c2490048",
            ef31_name: "simazine",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "122836-35-5",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9b89-0050c2490048",
            ef31_name: "sulfentrazone",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "122931-48-0",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-abbd-0050c2490048",
            ef31_name: "rimsulfuron",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "123-33-1",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-90ca-0050c2490048",
            ef31_name: "maleic hydrazide acid",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "123-38-6",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-9f05-0050c2490048",
            ef31_name: "propanal",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "123-38-6",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-aae2-0050c2490048",
            ef31_name: "propanal",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "123-38-6",
        compartment: Compartment::AirNonUrban,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-aae3-0050c2490048",
            ef31_name: "propanal",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "123-38-6",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-aae4-0050c2490048",
            ef31_name: "propanal",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "123-51-3",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "ea525a04-4052-44d6-863d-a7bceda36927",
            ef31_name: "3-methylbutan-1-ol",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "123-51-3",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "a0325e14-30ca-43b6-a479-d67679b2b9a9",
            ef31_name: "3-methylbutan-1-ol",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "123-86-4",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-97df-0050c2490048",
            ef31_name: "n-butyl-acetate",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "123-86-4",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-97e3-0050c2490048",
            ef31_name: "n-butyl-acetate",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "123312-89-0",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9a24-0050c2490048",
            ef31_name: "pymetrozine",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "123343-16-8",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9a62-0050c2490048",
            ef31_name: "pyrithiobac-sodium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "124-09-4",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9473-0050c2490048",
            ef31_name: "hexamethylene diamine",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "124-18-5",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9808-0050c2490048",
            ef31_name: "decane",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "124-18-5",
        compartment: Compartment::WaterSea,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-980c-0050c2490048",
            ef31_name: "decane",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "124-18-5",
        compartment: Compartment::SoilNonAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-980b-0050c2490048",
            ef31_name: "decane",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "124-40-3",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a590-0050c2490048",
            ef31_name: "dimethylamine",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "124-40-3",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-ac1a-0050c2490048",
            ef31_name: "dimethylamine",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "124-40-3",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9ea6-0050c2490048",
            ef31_name: "dimethylamine",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "124-40-3",
        compartment: Compartment::WaterUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9ea8-0050c2490048",
            ef31_name: "dimethylamine",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "12427-38-2",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a460-0050c2490048",
            ef31_name: "maneb",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "125116-23-6",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "4ec68631-75ce-4d0d-a501-15e7d53e4132",
            ef31_name: "metconazole",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "126833-17-8",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "2bbc8a79-08c6-4252-8b42-d0ea63d39018",
            ef31_name: "n-(2,3-dichloro-4-hydroxyphenyl)-1-methylcyclohexanecarboxamide",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "127-18-4",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a3fc-0050c2490048",
            ef31_name: "tetrachloroethene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "127-18-4",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a3fe-0050c2490048",
            ef31_name: "tetrachloroethene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "127-18-4",
        compartment: Compartment::AirNonUrban,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a3ff-0050c2490048",
            ef31_name: "tetrachloroethene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "127-18-4",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a400-0050c2490048",
            ef31_name: "tetrachloroethene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "127-18-4",
        compartment: Compartment::WaterSea,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a404-0050c2490048",
            ef31_name: "tetrachloroethene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "127-18-4",
        compartment: Compartment::WaterUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a402-0050c2490048",
            ef31_name: "tetrachloroethene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "127277-53-6",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "ba727a53-2c10-4993-b4a6-18b6257fe74e",
            ef31_name: "Prohexadione-calcium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "128639-02-1",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "6707f57c-9a1c-4809-91bf-c3fc3eaf5288",
            ef31_name: "carfentrazone-ethyl",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "13071-79-9",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a255-0050c2490048",
            ef31_name: "terbufos",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "13071-79-9",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a259-0050c2490048",
            ef31_name: "terbufos",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "13071-79-9",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a429-0050c2490048",
            ef31_name: "terbufos",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "1309-60-0",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-9f5a-0050c2490048",
            ef31_name: "lead dioxide",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "1310-73-2",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "72848d23-c462-4f5b-ae59-34e6fa16103e",
            ef31_name: "sodium hydroxide",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "1310-73-2",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "4e3055e7-440f-43ee-899b-9cc87fe5f58c",
            ef31_name: "Sodium hydroxide",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "131341-86-1",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-a0a6-0050c2490048",
            ef31_name: "fludioxonil",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "1314-13-2",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9448-0050c2490048",
            ef31_name: "zinc oxide",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "131860-33-8",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9a8e-0050c2490048",
            ef31_name: "azoxystrobin",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "1319-77-3",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-8f53-0050c2490048",
            ef31_name: "cresol",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "1319-77-3",
        compartment: Compartment::WaterSea,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-8f56-0050c2490048",
            ef31_name: "cresol",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "13194-48-4",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9360-0050c2490048",
            ef31_name: "ethoprophos",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "1327-53-3",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-97d8-0050c2490048",
            ef31_name: "arsenic trioxide",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "1330-20-7",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-ad91-0050c2490048",
            ef31_name: "xylene (all isomers)",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "1330-20-7",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-ad93-0050c2490048",
            ef31_name: "xylene (all isomers)",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "1330-20-7",
        compartment: Compartment::AirNonUrban,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-ad94-0050c2490048",
            ef31_name: "xylene (all isomers)",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "1330-20-7",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-ad96-0050c2490048",
            ef31_name: "xylene (all isomers)",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "1330-20-7",
        compartment: Compartment::WaterSea,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-ad9a-0050c2490048",
            ef31_name: "xylene (all isomers)",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "1330-20-7",
        compartment: Compartment::WaterUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-ad98-0050c2490048",
            ef31_name: "xylene (all isomers)",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "1332-29-2",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9578-0050c2490048",
            ef31_name: "tin oxide",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "1336-36-3",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-97e4-0050c2490048",
            ef31_name: "polychlorinated biphenyls",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "1336-36-3",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-97e6-0050c2490048",
            ef31_name: "polychlorinated biphenyls",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "1336-36-3",
        compartment: Compartment::AirNonUrban,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-97e7-0050c2490048",
            ef31_name: "polychlorinated biphenyls",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "1336-36-3",
        compartment: Compartment::WaterUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-97ea-0050c2490048",
            ef31_name: "polychlorinated biphenyls",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "13494-80-9",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-ac69-0050c2490048",
            ef31_name: "tellurium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "13494-80-9",
        compartment: Compartment::ResourceGround,
        target: ExtendedTarget {
            ef31_uuid: "1f31999a-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "tellurium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "135590-91-9",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "a4c10ace-f34b-4d76-960d-0c1f5581aec8",
            ef31_name: "Mefenpyr-diethyl",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "136426-54-5",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "aa8f0b67-2fef-4b84-a6d9-3acc8d88cfb2",
            ef31_name: "Fluquinconazole",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "13684-63-4",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-aa38-0050c2490048",
            ef31_name: "phenmedipham",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "137-26-8",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-ac79-0050c2490048",
            ef31_name: "thiram",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "137-42-8",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "a561f3ba-df5c-4160-9776-431d6c39bced",
            ef31_name: "metam-sodium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "138261-41-3",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "f1266d9a-a062-4c3c-80cf-191c61912911",
            ef31_name: "imidacloprid",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "139528-85-1",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "ebee5f8e-9bcc-4cfd-9ea5-b555946efea6",
            ef31_name: "Metosulam",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "13966-29-5",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-8daf-0050c2490048",
            ef31_name: "uranium-234",
            target_unit: "kBq",
        },
    },
    ExtendedCasEntry {
        cas: "13966-29-5",
        compartment: Compartment::AirNonUrban,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-8db2-0050c2490048",
            ef31_name: "uranium-234",
            target_unit: "kBq",
        },
    },
    ExtendedCasEntry {
        cas: "13966-29-5",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-ae3f-0050c2490048",
            ef31_name: "uranium-234",
            target_unit: "kBq",
        },
    },
    ExtendedCasEntry {
        cas: "13966-29-5",
        compartment: Compartment::WaterSea,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-ae42-0050c2490048",
            ef31_name: "uranium-234",
            target_unit: "kBq",
        },
    },
    ExtendedCasEntry {
        cas: "13966-29-5",
        compartment: Compartment::WaterUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-ae41-0050c2490048",
            ef31_name: "uranium-234",
            target_unit: "kBq",
        },
    },
    ExtendedCasEntry {
        cas: "13966-31-9",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-9e61-0050c2490048",
            ef31_name: "manganese-54",
            target_unit: "kBq",
        },
    },
    ExtendedCasEntry {
        cas: "13966-31-9",
        compartment: Compartment::WaterUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-9e63-0050c2490048",
            ef31_name: "manganese-54",
            target_unit: "kBq",
        },
    },
    ExtendedCasEntry {
        cas: "13967-48-1",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-abdb-0050c2490048",
            ef31_name: "ruthenium-106",
            target_unit: "kBq",
        },
    },
    ExtendedCasEntry {
        cas: "13967-48-1",
        compartment: Compartment::WaterSea,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-abde-0050c2490048",
            ef31_name: "ruthenium-106",
            target_unit: "kBq",
        },
    },
    ExtendedCasEntry {
        cas: "13967-70-9",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9b2c-0050c2490048",
            ef31_name: "cesium-134",
            target_unit: "kBq",
        },
    },
    ExtendedCasEntry {
        cas: "13967-70-9",
        compartment: Compartment::AirNonUrban,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9b2f-0050c2490048",
            ef31_name: "cesium-134",
            target_unit: "kBq",
        },
    },
    ExtendedCasEntry {
        cas: "13967-70-9",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9b30-0050c2490048",
            ef31_name: "cesium-134",
            target_unit: "kBq",
        },
    },
    ExtendedCasEntry {
        cas: "13967-70-9",
        compartment: Compartment::WaterSea,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9b33-0050c2490048",
            ef31_name: "cesium-134",
            target_unit: "kBq",
        },
    },
    ExtendedCasEntry {
        cas: "13967-70-9",
        compartment: Compartment::WaterUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9b32-0050c2490048",
            ef31_name: "cesium-134",
            target_unit: "kBq",
        },
    },
    ExtendedCasEntry {
        cas: "13981-16-3",
        compartment: Compartment::AirNonUrban,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-99d3-0050c2490048",
            ef31_name: "plutonium-238",
            target_unit: "kBq",
        },
    },
    ExtendedCasEntry {
        cas: "13981-38-9",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a4f7-0050c2490048",
            ef31_name: "cobalt-58",
            target_unit: "kBq",
        },
    },
    ExtendedCasEntry {
        cas: "13981-38-9",
        compartment: Compartment::AirNonUrban,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9699-0050c2490048",
            ef31_name: "cobalt-58",
            target_unit: "kBq",
        },
    },
    ExtendedCasEntry {
        cas: "13981-38-9",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-969a-0050c2490048",
            ef31_name: "cobalt-58",
            target_unit: "kBq",
        },
    },
    ExtendedCasEntry {
        cas: "13981-38-9",
        compartment: Compartment::WaterUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-969c-0050c2490048",
            ef31_name: "cobalt-58",
            target_unit: "kBq",
        },
    },
    ExtendedCasEntry {
        cas: "13981-52-7",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-aa99-0050c2490048",
            ef31_name: "polonium-210",
            target_unit: "kBq",
        },
    },
    ExtendedCasEntry {
        cas: "13981-52-7",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-97bd-0050c2490048",
            ef31_name: "polonium-210",
            target_unit: "kBq",
        },
    },
    ExtendedCasEntry {
        cas: "13981-52-7",
        compartment: Compartment::AirNonUrban,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-97be-0050c2490048",
            ef31_name: "polonium-210",
            target_unit: "kBq",
        },
    },
    ExtendedCasEntry {
        cas: "13982-63-3",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-aba6-0050c2490048",
            ef31_name: "radium-226",
            target_unit: "kBq",
        },
    },
    ExtendedCasEntry {
        cas: "13982-63-3",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-98bd-0050c2490048",
            ef31_name: "radium-226",
            target_unit: "kBq",
        },
    },
    ExtendedCasEntry {
        cas: "13982-63-3",
        compartment: Compartment::AirNonUrban,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-98be-0050c2490048",
            ef31_name: "radium-226",
            target_unit: "kBq",
        },
    },
    ExtendedCasEntry {
        cas: "13982-63-3",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-98bf-0050c2490048",
            ef31_name: "radium-226",
            target_unit: "kBq",
        },
    },
    ExtendedCasEntry {
        cas: "13982-63-3",
        compartment: Compartment::WaterSea,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-98c2-0050c2490048",
            ef31_name: "radium-226",
            target_unit: "kBq",
        },
    },
    ExtendedCasEntry {
        cas: "13982-63-3",
        compartment: Compartment::WaterUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-98c1-0050c2490048",
            ef31_name: "radium-226",
            target_unit: "kBq",
        },
    },
    ExtendedCasEntry {
        cas: "141-43-5",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a9d1-0050c2490048",
            ef31_name: "monoethanolamine",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "141-43-5",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a9d3-0050c2490048",
            ef31_name: "monoethanolamine",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "141-53-7",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "34707459-0ff3-4713-8334-9f63b4cbf68c",
            ef31_name: "sodium formate",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "141-53-7",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "9b3eb5cd-1799-420f-a3e5-3a81bd2fb579",
            ef31_name: "sodium formate",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "141-66-2",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-b125-0050c2490048",
            ef31_name: "Bidrin",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "141-78-6",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-97ba-0050c2490048",
            ef31_name: "ethyl acetate",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "141-78-6",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-97bc-0050c2490048",
            ef31_name: "ethyl acetate",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "141-78-6",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-97be-0050c2490048",
            ef31_name: "ethyl acetate",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "141112-29-0",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9d1b-0050c2490048",
            ef31_name: "isoxaflutole",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "141776-32-1",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9baa-0050c2490048",
            ef31_name: "sulfosulfuron",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "142-82-5",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a663-0050c2490048",
            ef31_name: "heptane",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "142-82-5",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a665-0050c2490048",
            ef31_name: "heptane",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "142-82-5",
        compartment: Compartment::AirNonUrban,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a666-0050c2490048",
            ef31_name: "heptane",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "142-84-7",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "24532755-869f-4d6e-a6a5-be6772d3f4ea",
            ef31_name: "dipropylamine",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "142-84-7",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "af198fd4-56b9-42d0-b3a8-7623cc56045c",
            ef31_name: "dipropylamine",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "14234-35-6",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "32cc855e-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "antimony-125",
            target_unit: "kBq",
        },
    },
    ExtendedCasEntry {
        cas: "14234-35-6",
        compartment: Compartment::WaterUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "32ccac7e-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "antimony-125",
            target_unit: "kBq",
        },
    },
    ExtendedCasEntry {
        cas: "142459-58-3",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9105-0050c2490048",
            ef31_name: "flufenacet",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "14255-04-0",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-91e5-0050c2490048",
            ef31_name: "lead-210",
            target_unit: "kBq",
        },
    },
    ExtendedCasEntry {
        cas: "14255-04-0",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-95d2-0050c2490048",
            ef31_name: "lead-210",
            target_unit: "kBq",
        },
    },
    ExtendedCasEntry {
        cas: "14255-04-0",
        compartment: Compartment::AirNonUrban,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-95d3-0050c2490048",
            ef31_name: "lead-210",
            target_unit: "kBq",
        },
    },
    ExtendedCasEntry {
        cas: "14265-44-2",
        compartment: Compartment::SoilNonAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "32ccd36d-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "phosphate",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "14269-63-7",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9976-0050c2490048",
            ef31_name: "thorium-230",
            target_unit: "kBq",
        },
    },
    ExtendedCasEntry {
        cas: "14269-63-7",
        compartment: Compartment::AirNonUrban,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9979-0050c2490048",
            ef31_name: "thorium-230",
            target_unit: "kBq",
        },
    },
    ExtendedCasEntry {
        cas: "14280-50-3",
        compartment: Compartment::WaterUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "4a763efe-793f-49d4-82c1-20ae97db1b2a",
            ef31_name: "lead (ii)",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "14302-87-5",
        compartment: Compartment::WaterUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "36e8f97f-c030-4d46-9d7c-ed7acb9dfa9d",
            ef31_name: "mercury (ii)",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "143390-89-0",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-95c2-0050c2490048",
            ef31_name: "kresoxim methyl",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "14391-76-5",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-98de-0050c2490048",
            ef31_name: "silver-110",
            target_unit: "kBq",
        },
    },
    ExtendedCasEntry {
        cas: "144550-36-7",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "bfa27e9c-788d-4a61-9ada-298f6232ea7f",
            ef31_name: "Iodosulfuron-methyl-sodium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "144740-54-5",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "bc79942f-dc4d-4c83-a58c-d9774c508802",
            ef31_name: "Flupyrsulfuron-methyl",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "145-73-3",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-8e84-0050c2490048",
            ef31_name: "endothall",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "145701-23-1",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "22db948c-cea0-43df-a2b0-a82fb222c4b3",
            ef31_name: "Florasulam",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "14683-10-4",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-977f-0050c2490048",
            ef31_name: "antimony-124",
            target_unit: "kBq",
        },
    },
    ExtendedCasEntry {
        cas: "14683-10-4",
        compartment: Compartment::WaterUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9781-0050c2490048",
            ef31_name: "antimony-124",
            target_unit: "kBq",
        },
    },
    ExtendedCasEntry {
        cas: "14701-22-5",
        compartment: Compartment::WaterUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "d79f903e-a73d-4156-95ce-0b094512e74e",
            ef31_name: "nickel (ii)",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "14762-75-5",
        compartment: Compartment::WaterUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-925d-0050c2490048",
            ef31_name: "carbon-14",
            target_unit: "kBq",
        },
    },
    ExtendedCasEntry {
        cas: "14797-55-8",
        compartment: Compartment::AirLongTerm,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-96d8-0050c2490048",
            ef31_name: "nitrate",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "14797-65-0",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-96e0-0050c2490048",
            ef31_name: "nitrite",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "14797-65-0",
        compartment: Compartment::WaterSea,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-96e3-0050c2490048",
            ef31_name: "nitrite",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "14797-65-0",
        compartment: Compartment::WaterUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-96e2-0050c2490048",
            ef31_name: "nitrite",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "14797-65-0",
        compartment: Compartment::WaterLongTerm,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-96e1-0050c2490048",
            ef31_name: "nitrite",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "14834-67-4",
        compartment: Compartment::AirNonUrban,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-958a-0050c2490048",
            ef31_name: "iodine-133",
            target_unit: "kBq",
        },
    },
    ExtendedCasEntry {
        cas: "14866-68-3",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9b3f-0050c2490048",
            ef31_name: "chlorate",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "14866-68-3",
        compartment: Compartment::WaterUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9263-0050c2490048",
            ef31_name: "chlorate",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "14932-42-4",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-94dd-0050c2490048",
            ef31_name: "xenon-133",
            target_unit: "kBq",
        },
    },
    ExtendedCasEntry {
        cas: "14932-42-4",
        compartment: Compartment::AirNonUrban,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-94e0-0050c2490048",
            ef31_name: "xenon-133",
            target_unit: "kBq",
        },
    },
    ExtendedCasEntry {
        cas: "15046-84-1",
        compartment: Compartment::AirNonUrban,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a7e7-0050c2490048",
            ef31_name: "iodine-129",
            target_unit: "kBq",
        },
    },
    ExtendedCasEntry {
        cas: "15046-84-1",
        compartment: Compartment::WaterUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a7ea-0050c2490048",
            ef31_name: "iodine-129",
            target_unit: "kBq",
        },
    },
    ExtendedCasEntry {
        cas: "15117-96-1",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9c3c-0050c2490048",
            ef31_name: "uranium-235",
            target_unit: "kBq",
        },
    },
    ExtendedCasEntry {
        cas: "15117-96-1",
        compartment: Compartment::AirNonUrban,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9c3f-0050c2490048",
            ef31_name: "uranium-235",
            target_unit: "kBq",
        },
    },
    ExtendedCasEntry {
        cas: "15117-96-1",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9c40-0050c2490048",
            ef31_name: "uranium-235",
            target_unit: "kBq",
        },
    },
    ExtendedCasEntry {
        cas: "15117-96-1",
        compartment: Compartment::WaterUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9c42-0050c2490048",
            ef31_name: "uranium-235",
            target_unit: "kBq",
        },
    },
    ExtendedCasEntry {
        cas: "15165-67-0",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "20cefd2c-4475-4cd2-9fd2-6bebaadb6ba2",
            ef31_name: "Dichlorprop-P",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "15299-99-7",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a9e6-0050c2490048",
            ef31_name: "napropamide",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "153719-23-4",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "7f67f3c2-f63d-44b3-ae69-c4ba4cd38079",
            ef31_name: "Thiamethoxam",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "15541-45-4",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-a0ff-0050c2490048",
            ef31_name: "bromate",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "15541-45-4",
        compartment: Compartment::WaterUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-8ddf-0050c2490048",
            ef31_name: "bromate",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "15545-48-9",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9ac8-0050c2490048",
            ef31_name: "chlortoluron",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "1563-66-2",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9238-0050c2490048",
            ef31_name: "carbofuran",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "158062-67-0",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "72fc65c0-4af9-4bfb-be56-034b82341644",
            ef31_name: "n-(cyanomethyl)-4-(trifluoromethyl)pyridine-3-carboxamide",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "1582-09-8",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9782-0050c2490048",
            ef31_name: "trifluralin",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "1582-09-8",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9b34-0050c2490048",
            ef31_name: "trifluralin",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "1582-09-8",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9b20-0050c2490048",
            ef31_name: "trifluralin",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "15972-60-8",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-91a5-0050c2490048",
            ef31_name: "lasso",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "15972-60-8",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-98d4-0050c2490048",
            ef31_name: "lasso",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "16065-83-1",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9f7b-0050c2490048",
            ef31_name: "chromium (iii)",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "16065-83-1",
        compartment: Compartment::WaterUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-8fd2-0050c2490048",
            ef31_name: "chromium (iii)",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "16118-49-3",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-98a2-0050c2490048",
            ef31_name: "carbetamide",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "1634-04-4",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9934-0050c2490048",
            ef31_name: "tert-butyl methyl ether",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "1634-04-4",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9936-0050c2490048",
            ef31_name: "tert-butyl methyl ether",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "1634-04-4",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9938-0050c2490048",
            ef31_name: "tert-butyl methyl ether",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "1634-04-4",
        compartment: Compartment::WaterSea,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-993b-0050c2490048",
            ef31_name: "tert-butyl methyl ether",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "1634-04-4",
        compartment: Compartment::WaterUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-993a-0050c2490048",
            ef31_name: "tert-butyl methyl ether",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "16397-91-4",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "8926e6d1-baea-45f1-a70d-552790f493eb",
            ef31_name: "manganese (ii)",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "16484-77-8",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "5fb3229a-3f82-4bb9-b2cd-fccf9d7be7e5",
            ef31_name: "(R)-2-(4-chloro-2-methylphenoxy)propionic acid",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "16672-87-0",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a41b-0050c2490048",
            ef31_name: "ethephon",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "16752-77-5",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a940-0050c2490048",
            ef31_name: "methomyl",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "16752-77-5",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a944-0050c2490048",
            ef31_name: "methomyl",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "16752-77-5",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a93e-0050c2490048",
            ef31_name: "methomyl",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "16887-00-6",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9444-0050c2490048",
            ef31_name: "chloride",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "16887-00-6",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9508-0050c2490048",
            ef31_name: "chloride",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "16887-00-6",
        compartment: Compartment::WaterSea,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-aa2f-0050c2490048",
            ef31_name: "chloride",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "16887-00-6",
        compartment: Compartment::WaterUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-950a-0050c2490048",
            ef31_name: "chloride",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "16887-00-6",
        compartment: Compartment::WaterLongTerm,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9509-0050c2490048",
            ef31_name: "chloride",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "16887-00-6",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "3e4c8d3d-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "chloride",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "16887-00-6",
        compartment: Compartment::SoilNonAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a959-0050c2490048",
            ef31_name: "chloride",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "16887-00-6",
        compartment: Compartment::SoilUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "3e4c8d3f-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "chloride",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "1689-83-4",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-958e-0050c2490048",
            ef31_name: "ioxynil",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "1689-84-5",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-b09e-0050c2490048",
            ef31_name: "bromoxynil",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "1698-60-8",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-90a1-0050c2490048",
            ef31_name: "chloridazon",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "16984-48-8",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-93f7-0050c2490048",
            ef31_name: "fluoride",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "16984-48-8",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-93f9-0050c2490048",
            ef31_name: "fluoride",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "16984-48-8",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-93fb-0050c2490048",
            ef31_name: "fluoride",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "16984-48-8",
        compartment: Compartment::WaterSea,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-93ff-0050c2490048",
            ef31_name: "fluoride",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "16984-48-8",
        compartment: Compartment::WaterUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-93fd-0050c2490048",
            ef31_name: "fluoride",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "16984-48-8",
        compartment: Compartment::WaterLongTerm,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-93fc-0050c2490048",
            ef31_name: "fluoride",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "16984-48-8",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a5e8-0050c2490048",
            ef31_name: "fluoride",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "16984-48-8",
        compartment: Compartment::SoilNonAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-93fe-0050c2490048",
            ef31_name: "fluoride",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "16984-48-8",
        compartment: Compartment::SoilUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a5e9-0050c2490048",
            ef31_name: "fluoride",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "1702-17-6",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-927a-0050c2490048",
            ef31_name: "clopyralid",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "173159-57-4",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "5f20dcd8-edf1-4b56-a49c-f8329b733e1d",
            ef31_name: "Foramsulfuron",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "173584-44-6",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a84c-0050c2490048",
            ef31_name: "indoxacarb",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "1746-01-6",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-ab67-0050c2490048",
            ef31_name: "2,3,7,8-tetrachlorodibenzo-p-dioxin",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "1746-01-6",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-ab69-0050c2490048",
            ef31_name: "2,3,7,8-tetrachlorodibenzo-p-dioxin",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "1746-01-6",
        compartment: Compartment::AirNonUrban,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-ab6a-0050c2490048",
            ef31_name: "2,3,7,8-tetrachlorodibenzo-p-dioxin",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "1746-01-6",
        compartment: Compartment::AirIndoor,
        target: ExtendedTarget {
            ef31_uuid: "77d2a10a-f49d-4204-bbb1-79ef1901e2ee",
            ef31_name: "2,3,7,8-tetrachlorodibenzo-p-dioxin",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "175013-18-0",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "d5bd7d7d-552f-42c3-a531-bc51e2e67ccd",
            ef31_name: "Pyraclostrobin (prop)",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "175217-20-6",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "088101f4-16a0-41cf-a64c-a9fafd7e582c",
            ef31_name: "Silthiofam",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "17804-35-2",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-978e-0050c2490048",
            ef31_name: "benomyl",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "17804-35-2",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a9ee-0050c2490048",
            ef31_name: "benomyl",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "17804-35-2",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-978c-0050c2490048",
            ef31_name: "benomyl",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "178928-70-6",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "a75721cb-85d6-48ef-a6dd-b89bf5ef7358",
            ef31_name: "Prothioconazol",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "181274-15-7",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "aa50f9ca-306a-42fc-ab6a-edf719c4a289",
            ef31_name: "Propoxycarbazone-sodium (prop)",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "18540-29-9",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-950b-0050c2490048",
            ef31_name: "chromium (vi)",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "18540-29-9",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a70c-0050c2490048",
            ef31_name: "chromium (vi)",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "18540-29-9",
        compartment: Compartment::AirNonUrban,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a70d-0050c2490048",
            ef31_name: "chromium (vi)",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "18540-29-9",
        compartment: Compartment::AirLongTerm,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a70b-0050c2490048",
            ef31_name: "chromium (vi)",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "18540-29-9",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-8fd7-0050c2490048",
            ef31_name: "chromium (vi)",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "18540-29-9",
        compartment: Compartment::WaterSea,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9c1f-0050c2490048",
            ef31_name: "chromium (vi)",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "18540-29-9",
        compartment: Compartment::WaterUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9c1d-0050c2490048",
            ef31_name: "chromium (vi)",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "18540-29-9",
        compartment: Compartment::WaterLongTerm,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-8fd8-0050c2490048",
            ef31_name: "chromium (vi)",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "18540-29-9",
        compartment: Compartment::SoilUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-8fd6-0050c2490048",
            ef31_name: "chromium (vi)",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "1897-45-6",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-920e-0050c2490048",
            ef31_name: "chlorothalonil",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "1912-24-9",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a3cc-0050c2490048",
            ef31_name: "atrazine",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "1912-24-9",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-962f-0050c2490048",
            ef31_name: "atrazine",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "1912-24-9",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a3ca-0050c2490048",
            ef31_name: "atrazine",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "1918-00-9",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a984-0050c2490048",
            ef31_name: "dicamba",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "1918-00-9",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a988-0050c2490048",
            ef31_name: "dicamba",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "1918-00-9",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a982-0050c2490048",
            ef31_name: "dicamba",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "1918-02-1",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "d30218b2-2308-4f2a-a014-73437a69c537",
            ef31_name: "4-amino-3,5,6-trichloropyridine-2-carboxylic acid",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "193-39-5",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-ab8b-0050c2490048",
            ef31_name: "indeno(1,2,3-cd)pyrene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "20461-54-5",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-94d6-0050c2490048",
            ef31_name: "iodide",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "20461-54-5",
        compartment: Compartment::WaterSea,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a7bc-0050c2490048",
            ef31_name: "iodide",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "20461-54-5",
        compartment: Compartment::WaterUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a7bb-0050c2490048",
            ef31_name: "iodide",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "20461-54-5",
        compartment: Compartment::WaterLongTerm,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-94d7-0050c2490048",
            ef31_name: "iodide",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "20461-54-5",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "3e4cb442-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "iodide",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "206-44-0",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-9ee1-0050c2490048",
            ef31_name: "fluoranthene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "206-44-0",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a5df-0050c2490048",
            ef31_name: "fluoranthene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "206-44-0",
        compartment: Compartment::WaterSea,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a5e3-0050c2490048",
            ef31_name: "fluoranthene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "207-08-9",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-94a1-0050c2490048",
            ef31_name: "benzo[k]fluoranthene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "207-08-9",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-94a5-0050c2490048",
            ef31_name: "benzo[k]fluoranthene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "207-08-9",
        compartment: Compartment::WaterSea,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-94a9-0050c2490048",
            ef31_name: "benzo[k]fluoranthene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "208-96-8",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-ad00-0050c2490048",
            ef31_name: "acenaphthylene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "208-96-8",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9199-0050c2490048",
            ef31_name: "acenaphthylene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "208-96-8",
        compartment: Compartment::WaterSea,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-919c-0050c2490048",
            ef31_name: "acenaphthylene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "208465-21-8",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "21525e5e-c36d-4c3d-8f24-b00055fa6f5e",
            ef31_name: "Mesosulfuron-methyl (prop)",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "21087-64-9",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-afd4-0050c2490048",
            ef31_name: "metribuzin",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "2163-80-6",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "2f044334-11c9-47a2-a440-678c2da52113",
            ef31_name: "sodium methylarsonate",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "2164-17-2",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9c4a-0050c2490048",
            ef31_name: "fluometuron",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "21725-46-2",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9894-0050c2490048",
            ef31_name: "cyanazine",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "218-01-9",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a7b1-0050c2490048",
            ef31_name: "chrysene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "218-01-9",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a7b5-0050c2490048",
            ef31_name: "chrysene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "218-01-9",
        compartment: Compartment::WaterSea,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a7b9-0050c2490048",
            ef31_name: "chrysene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "2212-67-1",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a892-0050c2490048",
            ef31_name: "molinate",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "22537-23-1",
        compartment: Compartment::WaterUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "c9b156f3-7d47-4bb2-ad51-385b54c8612a",
            ef31_name: "aluminium (iii)",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "22537-48-0",
        compartment: Compartment::WaterUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "8574e214-55f9-4b11-97e9-c1a5c3ce8788",
            ef31_name: "cadmium (ii)",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "22541-90-8",
        compartment: Compartment::WaterUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "021dfb46-b3b6-4700-b6c2-d430c7cd86ef",
            ef31_name: "tin (ii)",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "2303-17-5",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-93aa-0050c2490048",
            ef31_name: "triallate",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "23103-98-2",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-aa8b-0050c2490048",
            ef31_name: "pirimicarb",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "2312-35-8",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-99b6-0050c2490048",
            ef31_name: "propargite",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "23135-22-0",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-973a-0050c2490048",
            ef31_name: "oxamyl",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "23713-49-7",
        compartment: Compartment::WaterUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "55395941-31d1-4ba7-954d-e7cf55e30416",
            ef31_name: "zinc (ii)",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "23950-58-5",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-981d-0050c2490048",
            ef31_name: "pronamide",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "24307-26-4",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9112-0050c2490048",
            ef31_name: "mepiquat chloride",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "24959-67-9",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "3e4cdb4a-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "bromide",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "24959-67-9",
        compartment: Compartment::SoilNonAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-931a-0050c2490048",
            ef31_name: "bromide",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "25057-89-0",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a9f3-0050c2490048",
            ef31_name: "bentazone",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "25167-67-3",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9b16-0050c2490048",
            ef31_name: "butene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "25167-67-3",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9b18-0050c2490048",
            ef31_name: "butene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "25167-67-3",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9b1b-0050c2490048",
            ef31_name: "butene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "25321-22-6",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "5816d9eb-5546-48dc-8f68-5d485e37d3a1",
            ef31_name: "dichlorobenzene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "25323-89-1",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "946840f9-710b-4be7-9446-0e3aabe80372",
            ef31_name: "trichloroethane",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "25606-41-1",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "25eded36-bad4-429e-af33-0bc5ecf66bd1",
            ef31_name: "propyl [3-(dimethylamino)propyl]carbamate monohydrochloride",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "2593-15-9",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9fe8-0050c2490048",
            ef31_name: "etridiazole",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "26225-79-6",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9359-0050c2490048",
            ef31_name: "ethofumesate",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "27314-13-2",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9569-0050c2490048",
            ef31_name: "norflurazon",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "28249-77-6",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-95a4-0050c2490048",
            ef31_name: "thiobencarb",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "2837-89-0",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-ab9c-0050c2490048",
            ef31_name: "HCFC-124",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "2921-88-2",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9273-0050c2490048",
            ef31_name: "chlorpyrifos",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "2950-43-8",
        compartment: Compartment::SoilNonAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "32a05179-e4cf-4cb1-aea1-15516aa7d9a6",
            ef31_name: "(aminooxy)(hydroxy)sulfane dioxide",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "298-02-2",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9825-0050c2490048",
            ef31_name: "phorate",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "298-04-4",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a59a-0050c2490048",
            ef31_name: "disulfoton",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "300-76-5",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-a278-0050c2490048",
            ef31_name: "naled",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "301-12-2",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-92ac-0050c2490048",
            ef31_name: "demeton-s-methyl sulfoxide",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "30560-19-1",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-919d-0050c2490048",
            ef31_name: "acephate",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "309-00-2",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9904-0050c2490048",
            ef31_name: "aldrin",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "32809-16-8",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "87353ad1-06e8-47a1-91d1-c9df8f0ecfd6",
            ef31_name: "3-(3,5-dichlorophenyl)-1,5-dimethyl-3-azabicyclo[3.1.0]hexane-2,4-dione",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "330-54-1",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a2f4-0050c2490048",
            ef31_name: "diuron",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "330-55-2",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a6c4-0050c2490048",
            ef31_name: "linuron",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "333-41-5",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-af84-0050c2490048",
            ef31_name: "diazinon",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "3337-71-1",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-91e5-0050c2490048",
            ef31_name: "asulam",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "3347-22-6",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "904ce552-a7dd-4a9f-8770-dbe0f587051f",
            ef31_name: "dithianon",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "34123-59-6",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a3d5-0050c2490048",
            ef31_name: "isoproturon",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "34256-82-1",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9248-0050c2490048",
            ef31_name: "acetochlor",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "34256-82-1",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-924c-0050c2490048",
            ef31_name: "acetochlor",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "34256-82-1",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9246-0050c2490048",
            ef31_name: "acetochlor",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "34622-58-7",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9737-0050c2490048",
            ef31_name: "orbencarb",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "353-59-3",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a8f8-0050c2490048",
            ef31_name: "Halon-1211",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "353-59-3",
        compartment: Compartment::AirNonUrban,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a8fb-0050c2490048",
            ef31_name: "Halon-1211",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "35367-38-5",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9c9a-0050c2490048",
            ef31_name: "diflubenzuron",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "354-33-6",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a3ea-0050c2490048",
            ef31_name: "HFC-125",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "354-33-6",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a3ec-0050c2490048",
            ef31_name: "HFC-125",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "354-33-6",
        compartment: Compartment::AirNonUrban,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a3ed-0050c2490048",
            ef31_name: "HFC-125",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "36734-19-7",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9583-0050c2490048",
            ef31_name: "iprodione",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "372-09-8",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "349b532c-6a9c-418d-a063-8eadb4d0f3b8",
            ef31_name: "Cyanoacetic acid",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "39148-24-8",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9433-0050c2490048",
            ef31_name: "fosetyl-aluminum",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "39515-41-8",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-90db-0050c2490048",
            ef31_name: "fenpropathrin",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "40487-42-1",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-ae39-0050c2490048",
            ef31_name: "pendimethalin",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "41198-08-7",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "8e813e5a-151b-481d-95b1-07874b005438",
            ef31_name: "O-(4-bromo-2-chlorophenyl) O-ethyl S-propyl phosphorothioate",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "41394-05-2",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-95fd-0050c2490048",
            ef31_name: "metamitron",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "41483-43-6",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "bbf674e3-25c7-4a70-aaa1-44ec595e1a96",
            ef31_name: "5-butyl-2-ethylamino-6-methylpyrimidin-4-yldimethylsulphamate",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "42576-02-3",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-b130-0050c2490048",
            ef31_name: "bifenox",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "42874-03-3",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-9ef3-0050c2490048",
            ef31_name: "oxyfluorofen",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "430-66-0",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9305-0050c2490048",
            ef31_name: "HFC-143",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "4685-14-7",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "e1baa14e-3363-4e99-91cb-a93aa8d295a7",
            ef31_name: "1,1'-dimethyl-4,4'-bipyridinium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "50-00-0",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-941b-0050c2490048",
            ef31_name: "formaldehyde",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "50-00-0",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-941d-0050c2490048",
            ef31_name: "formaldehyde",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "50-00-0",
        compartment: Compartment::AirNonUrban,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-941e-0050c2490048",
            ef31_name: "formaldehyde",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "50-00-0",
        compartment: Compartment::AirStratosphere,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-941f-0050c2490048",
            ef31_name: "formaldehyde",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "50-00-0",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-9ee6-0050c2490048",
            ef31_name: "formaldehyde",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "50-00-0",
        compartment: Compartment::WaterUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9421-0050c2490048",
            ef31_name: "formaldehyde",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "50-21-5",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "2c45d112-aee5-4d3e-a252-1895687dc2ec",
            ef31_name: "Lactic acid",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "50-32-8",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9221-0050c2490048",
            ef31_name: "benzo[a]pyrene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "50-32-8",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9223-0050c2490048",
            ef31_name: "benzo[a]pyrene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "50-32-8",
        compartment: Compartment::AirNonUrban,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9224-0050c2490048",
            ef31_name: "benzo[a]pyrene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "50-32-8",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9225-0050c2490048",
            ef31_name: "benzo[a]pyrene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "50-32-8",
        compartment: Compartment::WaterUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9227-0050c2490048",
            ef31_name: "benzo[a]pyrene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "50471-44-8",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9083-0050c2490048",
            ef31_name: "vinclozolin",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "50563-36-5",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "5a0ebfe5-b556-41f1-8997-3380aa09b1ef",
            ef31_name: "2-chloro-N-(2,6-dimethylphenyl)-N-(2-methoxyethyl)acetamide",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "506-87-6",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "bb7d51f4-7cfc-499c-9c92-10db0d4c18a2",
            ef31_name: "Ammonium carbonate",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "51-03-6",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "c04dff59-9caf-47de-89bb-c5217dba1f11",
            ef31_name: "2-(2-butoxyethoxy)ethyl 6-propylpiperonyl ether",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "51218-45-2",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-afea-0050c2490048",
            ef31_name: "metolachlor",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "513-35-9",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a30c-0050c2490048",
            ef31_name: "2-methyl-2-butene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "513-35-9",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a30e-0050c2490048",
            ef31_name: "2-methyl-2-butene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "513-35-9",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "0d79ecc9-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "2-methyl-2-butene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "51338-27-3",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-8e9a-0050c2490048",
            ef31_name: "diclofop-methyl",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "51707-55-2",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-aed3-0050c2490048",
            ef31_name: "thidiazuron",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "52-68-6",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-92ff-0050c2490048",
            ef31_name: "trichlorofon",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "52315-07-8",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-ad72-0050c2490048",
            ef31_name: "cypermethrin",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "5234-68-4",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-975d-0050c2490048",
            ef31_name: "carboxin",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "52645-53-1",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-9fe7-0050c2490048",
            ef31_name: "permethrin",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "52918-63-5",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9389-0050c2490048",
            ef31_name: "deltamethrin",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "52918-63-5",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-938d-0050c2490048",
            ef31_name: "deltamethrin",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "52918-63-5",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-92a1-0050c2490048",
            ef31_name: "deltamethrin",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "53-70-3",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-92b1-0050c2490048",
            ef31_name: "dibenz[a,h]anthracene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "540-59-0",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-995a-0050c2490048",
            ef31_name: "1,2-dichloroethylene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "547-64-8",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "7068ccbf-9303-4a94-b63c-e8da4fb18afb",
            ef31_name: "methyl lactate",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "55179-31-2",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "50284652-846d-4ddf-9548-9d992469a13e",
            ef31_name: "β-([1,1'-biphenyl]-4-yloxy)-α-tert-butyl-1H-1,2,4-triazol-1-ethanol",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "55219-65-3",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a82b-0050c2490048",
            ef31_name: "triadimenol",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "55283-68-6",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-8fb8-0050c2490048",
            ef31_name: "ethalfluralin",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "55290-64-7",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9e78-0050c2490048",
            ef31_name: "dimethipin",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "55335-06-3",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "9e51fc0f-7fc8-44b6-ac64-c11e7f7de4de",
            ef31_name: "[(3,5,6-trichloropyridin-2-yl)oxy]acetic acid",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "5598-13-0",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "fd009330-fb96-4fa4-a68b-60750db4707a",
            ef31_name: "chlorpyrifos-methyl",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "56-23-5",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a929-0050c2490048",
            ef31_name: "CFC-10",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "56-23-5",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a92b-0050c2490048",
            ef31_name: "CFC-10",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "56-23-5",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a92d-0050c2490048",
            ef31_name: "CFC-10",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "56-23-5",
        compartment: Compartment::WaterUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a92f-0050c2490048",
            ef31_name: "CFC-10",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "56-23-5",
        compartment: Compartment::WaterLongTerm,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a92e-0050c2490048",
            ef31_name: "CFC-10",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "56-35-9",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a6ed-0050c2490048",
            ef31_name: "tributyltin oxide",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "56-38-2",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-909d-0050c2490048",
            ef31_name: "parathion",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "56-55-3",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a2b0-0050c2490048",
            ef31_name: "benzo[a]anthracene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "56-55-3",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a2b4-0050c2490048",
            ef31_name: "benzo[a]anthracene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "56-55-3",
        compartment: Compartment::WaterSea,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a2b8-0050c2490048",
            ef31_name: "benzo[a]anthracene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "57-12-5",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "d86c61e4-6555-11dd-ad8b-0800200c9a66",
            ef31_name: "cyanide",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "57-12-5",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "d86c88c0-6555-11dd-ad8b-0800200c9a66",
            ef31_name: "cyanide",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "57-12-5",
        compartment: Compartment::AirNonUrban,
        target: ExtendedTarget {
            ef31_uuid: "d86c61e8-6555-11dd-ad8b-0800200c9a66",
            ef31_name: "cyanide",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "57-12-5",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a7d8-0050c2490048",
            ef31_name: "cyanide",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "57-12-5",
        compartment: Compartment::WaterSea,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a7db-0050c2490048",
            ef31_name: "cyanide",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "57-12-5",
        compartment: Compartment::WaterUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a7da-0050c2490048",
            ef31_name: "cyanide",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "57-13-6",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "9abf6aa9-c299-47ae-b9d7-539d65107fd8",
            ef31_name: "urea",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "57837-19-1",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a8ce-0050c2490048",
            ef31_name: "metalaxil",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "57966-95-7",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-8cfc-0050c2490048",
            ef31_name: "cymoxanil",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "60-29-7",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a445-0050c2490048",
            ef31_name: "diethyl ether",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "60-35-5",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-93c3-0050c2490048",
            ef31_name: "acetamide",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "60-51-5",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9b7c-0050c2490048",
            ef31_name: "dimethoate",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "60207-90-1",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-ab48-0050c2490048",
            ef31_name: "propiconazole",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "608-93-5",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a29a-0050c2490048",
            ef31_name: "pentachlorobenzene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "608-93-5",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a29c-0050c2490048",
            ef31_name: "pentachlorobenzene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "608-93-5",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a29e-0050c2490048",
            ef31_name: "pentachlorobenzene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "608-93-5",
        compartment: Compartment::WaterUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a2a0-0050c2490048",
            ef31_name: "pentachlorobenzene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "62-53-3",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-8e2a-0050c2490048",
            ef31_name: "aniline",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "62-53-3",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9af4-0050c2490048",
            ef31_name: "aniline",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "63-25-2",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-aa6e-0050c2490048",
            ef31_name: "carbaryl",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "64-17-5",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9349-0050c2490048",
            ef31_name: "ethanol",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "64-17-5",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-934b-0050c2490048",
            ef31_name: "ethanol",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "64-17-5",
        compartment: Compartment::AirNonUrban,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a3f0-0050c2490048",
            ef31_name: "ethanol",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "64-17-5",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a3f1-0050c2490048",
            ef31_name: "ethanol",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "64-18-6",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9424-0050c2490048",
            ef31_name: "formic acid",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "64-18-6",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9426-0050c2490048",
            ef31_name: "formic acid",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "64-18-6",
        compartment: Compartment::AirNonUrban,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9427-0050c2490048",
            ef31_name: "formic acid",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "64-18-6",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "d86c88e9-6555-11dd-ad8b-0800200c9a66",
            ef31_name: "formic acid",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "64-19-7",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-92c3-0050c2490048",
            ef31_name: "acetic acid",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "64-19-7",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-92c5-0050c2490048",
            ef31_name: "acetic acid",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "64-19-7",
        compartment: Compartment::AirNonUrban,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-92c6-0050c2490048",
            ef31_name: "acetic acid",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "64-19-7",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-92c7-0050c2490048",
            ef31_name: "acetic acid",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "64-19-7",
        compartment: Compartment::WaterSea,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-951d-0050c2490048",
            ef31_name: "acetic acid",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "64902-72-3",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9dab-0050c2490048",
            ef31_name: "chlorsulfuron",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "66230-04-4",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a31a-0050c2490048",
            ef31_name: "esfenvalerate",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "66246-88-6",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "6614a56b-f554-45e1-bed2-16fac9da24e0",
            ef31_name: "1-[2-(2,4-dichlorophenyl)pentyl]-1H-1,2,4-triazole",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "66332-96-5",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-8e08-0050c2490048",
            ef31_name: "flutolanil",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "66441-23-4",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-90f1-0050c2490048",
            ef31_name: "fenoxaprop-ethyl",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "66841-25-6",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9bbe-0050c2490048",
            ef31_name: "tralomethrin",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "67-48-1",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "4c97ead3-db45-422d-ab51-66601b9b1ee0",
            ef31_name: "choline chloride",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "67-56-1",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a935-0050c2490048",
            ef31_name: "methanol",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "67-56-1",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a937-0050c2490048",
            ef31_name: "methanol",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "67-56-1",
        compartment: Compartment::AirNonUrban,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a938-0050c2490048",
            ef31_name: "methanol",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "67-56-1",
        compartment: Compartment::AirStratosphere,
        target: ExtendedTarget {
            ef31_uuid: "d86c88f5-6555-11dd-ad8b-0800200c9a66",
            ef31_name: "methanol",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "67-56-1",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a939-0050c2490048",
            ef31_name: "methanol",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "67-56-1",
        compartment: Compartment::WaterSea,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a93d-0050c2490048",
            ef31_name: "methanol",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "67-56-1",
        compartment: Compartment::WaterUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a93b-0050c2490048",
            ef31_name: "methanol",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "67-63-0",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a843-0050c2490048",
            ef31_name: "isopropanol",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "67-63-0",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a845-0050c2490048",
            ef31_name: "isopropanol",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "67-63-0",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a847-0050c2490048",
            ef31_name: "isopropanol",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "67-64-1",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9520-0050c2490048",
            ef31_name: "acetone",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "67-64-1",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9522-0050c2490048",
            ef31_name: "acetone",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "67-64-1",
        compartment: Compartment::AirNonUrban,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9523-0050c2490048",
            ef31_name: "acetone",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "67-64-1",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9524-0050c2490048",
            ef31_name: "acetone",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "67-64-1",
        compartment: Compartment::WaterUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-919f-0050c2490048",
            ef31_name: "acetone",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "67-66-3",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-af00-0050c2490048",
            ef31_name: "chloroform",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "67-66-3",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-af02-0050c2490048",
            ef31_name: "chloroform",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "67-66-3",
        compartment: Compartment::AirNonUrban,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9642-0050c2490048",
            ef31_name: "chloroform",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "67-66-3",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9643-0050c2490048",
            ef31_name: "chloroform",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "67-66-3",
        compartment: Compartment::WaterUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9645-0050c2490048",
            ef31_name: "chloroform",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "67129-08-2",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-a009-0050c2490048",
            ef31_name: "metazachlor",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "67306-00-7",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-93b6-0050c2490048",
            ef31_name: "fenpropidin",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "67747-09-5",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-97d1-0050c2490048",
            ef31_name: "prochloraz",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "678-26-2",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "a19c0cee-e251-11e6-bf01-fe55135034f3",
            ef31_name: "PFC-41-12",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "68-12-2",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-acdb-0050c2490048",
            ef31_name: "dimethyl formamide",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "68359-37-5",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-a03e-0050c2490048",
            ef31_name: "cyfluthrin",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "688-73-3",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a3b6-0050c2490048",
            ef31_name: "tributyltin",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "688-73-3",
        compartment: Compartment::WaterUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a3b8-0050c2490048",
            ef31_name: "tributyltin",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "6923-22-4",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "ca40df09-f9a7-410f-b878-3e549667d1c9",
            ef31_name: "monocrotophos",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "69327-76-0",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "afc27706-328f-4ff0-8b52-d877d4174361",
            ef31_name: "buprofezin",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "69377-81-7",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9409-0050c2490048",
            ef31_name: "fluroxypyr",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "70630-17-0",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-932a-0050c2490048",
            ef31_name: "mefenoxam",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "709-98-8",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9d16-0050c2490048",
            ef31_name: "propanil",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "71-23-8",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-ab36-0050c2490048",
            ef31_name: "n-propanol",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "71-23-8",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-ab38-0050c2490048",
            ef31_name: "n-propanol",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "71-23-8",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "d86cafd6-6555-11dd-ad8b-0800200c9a66",
            ef31_name: "n-propanol",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "71-36-3",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "d86b9e88-6555-11dd-ad8b-0800200c9a66",
            ef31_name: "butanol",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "71-36-3",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "d86c3aa7-6555-11dd-ad8b-0800200c9a66",
            ef31_name: "butanol",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "71-36-3",
        compartment: Compartment::AirNonUrban,
        target: ExtendedTarget {
            ef31_uuid: "d86becac-6555-11dd-ad8b-0800200c9a66",
            ef31_name: "butanol",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "71-36-3",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-90e6-0050c2490048",
            ef31_name: "butanol",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "71-41-0",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "9758dad7-53a4-4b38-9404-b6db9cb28c8b",
            ef31_name: "pentan-1-ol",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "71-41-0",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "09183939-8fb4-4c8a-835f-85026db3cd78",
            ef31_name: "pentan-1-ol",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "71-43-2",
        compartment: Compartment::AirStratosphere,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9206-0050c2490048",
            ef31_name: "benzene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "71-43-2",
        compartment: Compartment::WaterSea,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9ccb-0050c2490048",
            ef31_name: "benzene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "71-43-2",
        compartment: Compartment::WaterUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9cc9-0050c2490048",
            ef31_name: "benzene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "71-55-6",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "d86cafdf-6555-11dd-ad8b-0800200c9a66",
            ef31_name: "HCFC-140",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "71-55-6",
        compartment: Compartment::AirNonUrban,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-925c-0050c2490048",
            ef31_name: "HCFC-140",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "71-55-6",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-925d-0050c2490048",
            ef31_name: "HCFC-140",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "71-55-6",
        compartment: Compartment::WaterUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-925f-0050c2490048",
            ef31_name: "HCFC-140",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "71283-80-2",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-93a9-0050c2490048",
            ef31_name: "fenoxaprop-p-ethyl",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "72178-02-0",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "5b31de49-56f1-4b52-ab9f-3b811e091eb2",
            ef31_name: "5-[2-chloro-4-(trifluoromethyl)phenoxy]-N-(methylsulphonyl)-2-nitrobenzamide",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7287-19-6",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a0bb-0050c2490048",
            ef31_name: "prometryn",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "732-11-6",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-984a-0050c2490048",
            ef31_name: "phosmet",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "74-83-9",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a8ef-0050c2490048",
            ef31_name: "Halon-1001",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "74-84-0",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9219-0050c2490048",
            ef31_name: "ethane",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "74-84-0",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-921b-0050c2490048",
            ef31_name: "ethane",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "74-84-0",
        compartment: Compartment::AirNonUrban,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-921c-0050c2490048",
            ef31_name: "ethane",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "74-85-1",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a47d-0050c2490048",
            ef31_name: "ethylene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "74-85-1",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-9ee0-0050c2490048",
            ef31_name: "ethylene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "74-85-1",
        compartment: Compartment::AirNonUrban,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9381-0050c2490048",
            ef31_name: "ethylene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "74-85-1",
        compartment: Compartment::AirStratosphere,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9382-0050c2490048",
            ef31_name: "ethylene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "74-85-1",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9383-0050c2490048",
            ef31_name: "ethylene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "74-85-1",
        compartment: Compartment::WaterUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9385-0050c2490048",
            ef31_name: "ethylene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "74-86-2",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-911f-0050c2490048",
            ef31_name: "acetylene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "74-86-2",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9121-0050c2490048",
            ef31_name: "acetylene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "74-86-2",
        compartment: Compartment::AirNonUrban,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9122-0050c2490048",
            ef31_name: "acetylene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "74-86-2",
        compartment: Compartment::AirStratosphere,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9123-0050c2490048",
            ef31_name: "acetylene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "74-87-3",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9677-0050c2490048",
            ef31_name: "chloromethane",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "74-87-3",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9679-0050c2490048",
            ef31_name: "chloromethane",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "74-87-3",
        compartment: Compartment::AirNonUrban,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-967a-0050c2490048",
            ef31_name: "chloromethane",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "74-87-3",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-967b-0050c2490048",
            ef31_name: "chloromethane",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "74-87-3",
        compartment: Compartment::WaterUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-967d-0050c2490048",
            ef31_name: "chloromethane",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "74-89-5",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a954-0050c2490048",
            ef31_name: "methylamine",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "74-89-5",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a956-0050c2490048",
            ef31_name: "methylamine",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "74-89-5",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "d86cd6e1-6555-11dd-ad8b-0800200c9a66",
            ef31_name: "methylamine",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "74-89-5",
        compartment: Compartment::WaterUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "d86cd6e6-6555-11dd-ad8b-0800200c9a66",
            ef31_name: "methylamine",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "74-90-8",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a6ba-0050c2490048",
            ef31_name: "hydrocyanic acid",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "74-90-8",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a6be-0050c2490048",
            ef31_name: "hydrocyanic acid",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "74-93-1",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-9e59-0050c2490048",
            ef31_name: "methyl mercaptan",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "74-98-6",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-aae9-0050c2490048",
            ef31_name: "propane",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "74-98-6",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-aaeb-0050c2490048",
            ef31_name: "propane",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "74-98-6",
        compartment: Compartment::AirNonUrban,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9124-0050c2490048",
            ef31_name: "propane",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "74051-80-2",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a4e9-0050c2490048",
            ef31_name: "sethoxydim",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "74070-46-5",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-abcc-0050c2490048",
            ef31_name: "aclonifen",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "74223-64-6",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-afdf-0050c2490048",
            ef31_name: "metsulfuron-methyl",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7429-90-5",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a730-0050c2490048",
            ef31_name: "aluminium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7429-90-5",
        compartment: Compartment::AirNonUrban,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a731-0050c2490048",
            ef31_name: "aluminium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7429-90-5",
        compartment: Compartment::AirLongTerm,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a72f-0050c2490048",
            ef31_name: "aluminium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7429-90-5",
        compartment: Compartment::WaterSea,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a736-0050c2490048",
            ef31_name: "aluminium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7429-90-5",
        compartment: Compartment::WaterUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a734-0050c2490048",
            ef31_name: "aluminium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7429-90-5",
        compartment: Compartment::WaterLongTerm,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a733-0050c2490048",
            ef31_name: "aluminium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7429-90-5",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a72c-0050c2490048",
            ef31_name: "aluminium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7429-90-5",
        compartment: Compartment::SoilNonAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a735-0050c2490048",
            ef31_name: "aluminium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7429-90-5",
        compartment: Compartment::SoilUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a72d-0050c2490048",
            ef31_name: "aluminium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7439-89-6",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9593-0050c2490048",
            ef31_name: "iron",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7439-89-6",
        compartment: Compartment::AirNonUrban,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9594-0050c2490048",
            ef31_name: "iron",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7439-89-6",
        compartment: Compartment::AirLongTerm,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9592-0050c2490048",
            ef31_name: "iron",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7439-89-6",
        compartment: Compartment::WaterSea,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9599-0050c2490048",
            ef31_name: "iron",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7439-89-6",
        compartment: Compartment::WaterUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9597-0050c2490048",
            ef31_name: "iron",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7439-89-6",
        compartment: Compartment::WaterLongTerm,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9596-0050c2490048",
            ef31_name: "iron",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7439-89-6",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a7fc-0050c2490048",
            ef31_name: "iron",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7439-89-6",
        compartment: Compartment::SoilNonAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9598-0050c2490048",
            ef31_name: "iron",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7439-89-6",
        compartment: Compartment::SoilUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9590-0050c2490048",
            ef31_name: "iron",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7439-92-1",
        compartment: Compartment::AirStratosphere,
        target: ExtendedTarget {
            ef31_uuid: "290550fd-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "lead",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7439-92-1",
        compartment: Compartment::AirLongTerm,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-91dd-0050c2490048",
            ef31_name: "lead",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7439-92-1",
        compartment: Compartment::WaterSea,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-91e4-0050c2490048",
            ef31_name: "lead",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7439-92-1",
        compartment: Compartment::WaterUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-91e2-0050c2490048",
            ef31_name: "lead",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7439-92-1",
        compartment: Compartment::WaterLongTerm,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-91e1-0050c2490048",
            ef31_name: "lead",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7439-92-1",
        compartment: Compartment::SoilNonAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-91e3-0050c2490048",
            ef31_name: "lead",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7439-92-1",
        compartment: Compartment::SoilUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a97e-0050c2490048",
            ef31_name: "lead",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7439-93-2",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a85c-0050c2490048",
            ef31_name: "lithium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7439-93-2",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a85e-0050c2490048",
            ef31_name: "lithium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7439-93-2",
        compartment: Compartment::WaterSea,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a862-0050c2490048",
            ef31_name: "lithium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7439-93-2",
        compartment: Compartment::WaterUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a860-0050c2490048",
            ef31_name: "lithium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7439-93-2",
        compartment: Compartment::SoilUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a859-0050c2490048",
            ef31_name: "lithium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7439-93-2",
        compartment: Compartment::ResourceGround,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-aa34-0050c2490048",
            ef31_name: "lithium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7439-95-4",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "29055100-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "magnesium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7439-95-4",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "29055106-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "magnesium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7439-95-4",
        compartment: Compartment::AirNonUrban,
        target: ExtendedTarget {
            ef31_uuid: "29055104-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "magnesium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7439-95-4",
        compartment: Compartment::AirLongTerm,
        target: ExtendedTarget {
            ef31_uuid: "29055101-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "magnesium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7439-95-4",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-aabf-0050c2490048",
            ef31_name: "magnesium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7439-95-4",
        compartment: Compartment::WaterSea,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-aac2-0050c2490048",
            ef31_name: "magnesium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7439-95-4",
        compartment: Compartment::WaterUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-aac1-0050c2490048",
            ef31_name: "magnesium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7439-95-4",
        compartment: Compartment::WaterLongTerm,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-aac0-0050c2490048",
            ef31_name: "magnesium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7439-95-4",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "290550ff-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "magnesium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7439-95-4",
        compartment: Compartment::SoilNonAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "29055103-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "magnesium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7439-95-4",
        compartment: Compartment::ResourceGround,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-aac3-0050c2490048",
            ef31_name: "magnesium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7439-96-5",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9bc7-0050c2490048",
            ef31_name: "manganese",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7439-96-5",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9bc9-0050c2490048",
            ef31_name: "manganese",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7439-96-5",
        compartment: Compartment::AirNonUrban,
        target: ExtendedTarget {
            ef31_uuid: "29055108-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "manganese",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7439-96-5",
        compartment: Compartment::AirLongTerm,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9bc8-0050c2490048",
            ef31_name: "manganese",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7439-96-5",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9bca-0050c2490048",
            ef31_name: "manganese",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7439-96-5",
        compartment: Compartment::WaterSea,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-af15-0050c2490048",
            ef31_name: "manganese",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7439-96-5",
        compartment: Compartment::WaterUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9bcc-0050c2490048",
            ef31_name: "manganese",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7439-96-5",
        compartment: Compartment::WaterLongTerm,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9bcb-0050c2490048",
            ef31_name: "manganese",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7439-96-5",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9bc5-0050c2490048",
            ef31_name: "manganese",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7439-96-5",
        compartment: Compartment::SoilNonAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9bcd-0050c2490048",
            ef31_name: "manganese",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7439-96-5",
        compartment: Compartment::SoilUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9bc6-0050c2490048",
            ef31_name: "manganese",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7439-96-5",
        compartment: Compartment::ResourceGround,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-9e5c-0050c2490048",
            ef31_name: "manganese",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7439-97-6",
        compartment: Compartment::AirStratosphere,
        target: ExtendedTarget {
            ef31_uuid: "29055109-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "mercury",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7439-97-6",
        compartment: Compartment::AirLongTerm,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a8c5-0050c2490048",
            ef31_name: "mercury",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7439-97-6",
        compartment: Compartment::WaterSea,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a8cc-0050c2490048",
            ef31_name: "mercury",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7439-97-6",
        compartment: Compartment::WaterUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a8ca-0050c2490048",
            ef31_name: "mercury",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7439-97-6",
        compartment: Compartment::WaterLongTerm,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a8c9-0050c2490048",
            ef31_name: "mercury",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7439-97-6",
        compartment: Compartment::SoilNonAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a8cb-0050c2490048",
            ef31_name: "mercury",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7439-97-6",
        compartment: Compartment::SoilUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-95f9-0050c2490048",
            ef31_name: "mercury",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7439-98-7",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a75d-0050c2490048",
            ef31_name: "molybdenum",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7439-98-7",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a75f-0050c2490048",
            ef31_name: "molybdenum",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7439-98-7",
        compartment: Compartment::AirNonUrban,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a760-0050c2490048",
            ef31_name: "molybdenum",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7439-98-7",
        compartment: Compartment::AirLongTerm,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a75e-0050c2490048",
            ef31_name: "molybdenum",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7439-98-7",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a761-0050c2490048",
            ef31_name: "molybdenum",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7439-98-7",
        compartment: Compartment::WaterSea,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-ac33-0050c2490048",
            ef31_name: "molybdenum",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7439-98-7",
        compartment: Compartment::WaterUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-ac31-0050c2490048",
            ef31_name: "molybdenum",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7439-98-7",
        compartment: Compartment::WaterLongTerm,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a762-0050c2490048",
            ef31_name: "molybdenum",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7439-98-7",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a75b-0050c2490048",
            ef31_name: "molybdenum",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7439-98-7",
        compartment: Compartment::SoilNonAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-ac32-0050c2490048",
            ef31_name: "molybdenum",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7439-98-7",
        compartment: Compartment::SoilUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a75c-0050c2490048",
            ef31_name: "molybdenum",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7439-98-7",
        compartment: Compartment::ResourceGround,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a2be-0050c2490048",
            ef31_name: "molybdenum",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-02-0",
        compartment: Compartment::AirStratosphere,
        target: ExtendedTarget {
            ef31_uuid: "2905510b-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "nickel",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-02-0",
        compartment: Compartment::AirLongTerm,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-96c9-0050c2490048",
            ef31_name: "nickel",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-02-0",
        compartment: Compartment::WaterSea,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-96d0-0050c2490048",
            ef31_name: "nickel",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-02-0",
        compartment: Compartment::WaterUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-96ce-0050c2490048",
            ef31_name: "nickel",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-02-0",
        compartment: Compartment::WaterLongTerm,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-96cd-0050c2490048",
            ef31_name: "nickel",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-02-0",
        compartment: Compartment::SoilNonAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-96cf-0050c2490048",
            ef31_name: "nickel",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-02-0",
        compartment: Compartment::SoilUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-96c7-0050c2490048",
            ef31_name: "nickel",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-05-3",
        compartment: Compartment::ResourceGround,
        target: ExtendedTarget {
            ef31_uuid: "e2fb2bc2-6555-11dd-ad8b-0800200c9a66",
            ef31_name: "palladium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-06-4",
        compartment: Compartment::ResourceGround,
        target: ExtendedTarget {
            ef31_uuid: "041fab30-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "platinum",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-07-5",
        compartment: Compartment::AirNonUrban,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-aa93-0050c2490048",
            ef31_name: "plutonium",
            target_unit: "kBq",
        },
    },
    ExtendedCasEntry {
        cas: "7440-09-7",
        compartment: Compartment::ResourceGround,
        target: ExtendedTarget {
            ef31_uuid: "041ff933-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "potassium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-15-5",
        compartment: Compartment::ResourceGround,
        target: ExtendedTarget {
            ef31_uuid: "1729c87c-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "rhenium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-21-3",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "af9bb66c-6341-4df4-8fbb-9820b6988016",
            ef31_name: "Silicon",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-21-3",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "380a7a76-9788-4246-b256-6940922549b6",
            ef31_name: "Silicon",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-21-3",
        compartment: Compartment::AirNonUrban,
        target: ExtendedTarget {
            ef31_uuid: "dd57e0e5-dc8d-4489-a752-4a756d5bb880",
            ef31_name: "Silicon",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-21-3",
        compartment: Compartment::AirLongTerm,
        target: ExtendedTarget {
            ef31_uuid: "28369627-b2d2-4e79-a86c-0a0b3b06dfb0",
            ef31_name: "Silicon",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-21-3",
        compartment: Compartment::WaterSea,
        target: ExtendedTarget {
            ef31_uuid: "8b2a2059-9415-47c3-af53-4b62968240f5",
            ef31_name: "Silicon",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-21-3",
        compartment: Compartment::WaterUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "960cfc2d-d4b3-4f9b-8e81-b01fd84ad85a",
            ef31_name: "Silicon",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-21-3",
        compartment: Compartment::WaterLongTerm,
        target: ExtendedTarget {
            ef31_uuid: "33c7b302-b29b-4a19-b8dc-0a8999f15419",
            ef31_name: "Silicon",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-21-3",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "079ae29a-6951-4332-b6fa-ecb7bcab4b9c",
            ef31_name: "Silicon",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-21-3",
        compartment: Compartment::SoilNonAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "a6ac16db-de27-4dae-86f2-26ceeaeb582d",
            ef31_name: "Silicon",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-21-3",
        compartment: Compartment::SoilUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "af3d89b4-b895-4b9b-a3b6-47093c49c368",
            ef31_name: "Silicon",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-21-3",
        compartment: Compartment::ResourceGround,
        target: ExtendedTarget {
            ef31_uuid: "172a8bf6-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "silicon",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-22-4",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-abf6-0050c2490048",
            ef31_name: "silver",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-22-4",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-abf8-0050c2490048",
            ef31_name: "silver",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-22-4",
        compartment: Compartment::AirNonUrban,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-abf9-0050c2490048",
            ef31_name: "silver",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-22-4",
        compartment: Compartment::AirLongTerm,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-abf7-0050c2490048",
            ef31_name: "silver",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-22-4",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-abfa-0050c2490048",
            ef31_name: "silver",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-22-4",
        compartment: Compartment::WaterSea,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-abfe-0050c2490048",
            ef31_name: "silver",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-22-4",
        compartment: Compartment::WaterUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-abfc-0050c2490048",
            ef31_name: "silver",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-22-4",
        compartment: Compartment::WaterLongTerm,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-abfb-0050c2490048",
            ef31_name: "silver",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-22-4",
        compartment: Compartment::SoilUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-abf5-0050c2490048",
            ef31_name: "silver",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-22-4",
        compartment: Compartment::ResourceGround,
        target: ExtendedTarget {
            ef31_uuid: "172ab2d8-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "silver",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-24-6",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-ac0a-0050c2490048",
            ef31_name: "strontium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-24-6",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-ac0c-0050c2490048",
            ef31_name: "strontium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-24-6",
        compartment: Compartment::AirNonUrban,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-ac0d-0050c2490048",
            ef31_name: "strontium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-24-6",
        compartment: Compartment::AirLongTerm,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-ac0b-0050c2490048",
            ef31_name: "strontium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-24-6",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-ac0e-0050c2490048",
            ef31_name: "strontium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-24-6",
        compartment: Compartment::WaterSea,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9267-0050c2490048",
            ef31_name: "strontium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-24-6",
        compartment: Compartment::WaterUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9265-0050c2490048",
            ef31_name: "strontium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-24-6",
        compartment: Compartment::WaterLongTerm,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9264-0050c2490048",
            ef31_name: "strontium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-24-6",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-ac08-0050c2490048",
            ef31_name: "strontium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-24-6",
        compartment: Compartment::SoilNonAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9266-0050c2490048",
            ef31_name: "strontium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-24-6",
        compartment: Compartment::SoilUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-ac09-0050c2490048",
            ef31_name: "strontium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-25-7",
        compartment: Compartment::ResourceGround,
        target: ExtendedTarget {
            ef31_uuid: "1f314b75-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "tantalum",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-28-0",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9963-0050c2490048",
            ef31_name: "thallium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-28-0",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9965-0050c2490048",
            ef31_name: "thallium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-28-0",
        compartment: Compartment::AirNonUrban,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9966-0050c2490048",
            ef31_name: "thallium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-28-0",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9967-0050c2490048",
            ef31_name: "thallium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-28-0",
        compartment: Compartment::WaterUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9969-0050c2490048",
            ef31_name: "thallium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-28-0",
        compartment: Compartment::WaterLongTerm,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9968-0050c2490048",
            ef31_name: "thallium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-31-5",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-99bb-0050c2490048",
            ef31_name: "tin",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-31-5",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-998d-0050c2490048",
            ef31_name: "tin",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-31-5",
        compartment: Compartment::AirNonUrban,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-998e-0050c2490048",
            ef31_name: "tin",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-31-5",
        compartment: Compartment::AirLongTerm,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-998c-0050c2490048",
            ef31_name: "tin",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-31-5",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-998f-0050c2490048",
            ef31_name: "tin",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-31-5",
        compartment: Compartment::WaterSea,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9993-0050c2490048",
            ef31_name: "tin",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-31-5",
        compartment: Compartment::WaterUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9991-0050c2490048",
            ef31_name: "tin",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-31-5",
        compartment: Compartment::WaterLongTerm,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9990-0050c2490048",
            ef31_name: "tin",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-31-5",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-99b9-0050c2490048",
            ef31_name: "tin",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-31-5",
        compartment: Compartment::SoilUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-99ba-0050c2490048",
            ef31_name: "tin",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-31-5",
        compartment: Compartment::ResourceGround,
        target: ExtendedTarget {
            ef31_uuid: "29068976-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "tin",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-32-6",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9996-0050c2490048",
            ef31_name: "titanium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-32-6",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9998-0050c2490048",
            ef31_name: "titanium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-32-6",
        compartment: Compartment::AirNonUrban,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9999-0050c2490048",
            ef31_name: "titanium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-32-6",
        compartment: Compartment::AirLongTerm,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9997-0050c2490048",
            ef31_name: "titanium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-32-6",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-999a-0050c2490048",
            ef31_name: "titanium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-32-6",
        compartment: Compartment::WaterSea,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-999e-0050c2490048",
            ef31_name: "titanium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-32-6",
        compartment: Compartment::WaterUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-999c-0050c2490048",
            ef31_name: "titanium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-32-6",
        compartment: Compartment::WaterLongTerm,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-999b-0050c2490048",
            ef31_name: "titanium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-32-6",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9994-0050c2490048",
            ef31_name: "titanium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-32-6",
        compartment: Compartment::SoilUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9995-0050c2490048",
            ef31_name: "titanium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-32-6",
        compartment: Compartment::ResourceGround,
        target: ExtendedTarget {
            ef31_uuid: "2906898f-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "titanium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-33-7",
        compartment: Compartment::AirNonUrban,
        target: ExtendedTarget {
            ef31_uuid: "29057833-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "tungsten",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-33-7",
        compartment: Compartment::AirLongTerm,
        target: ExtendedTarget {
            ef31_uuid: "29057830-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "tungsten",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-33-7",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-969d-0050c2490048",
            ef31_name: "tungsten",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-33-7",
        compartment: Compartment::WaterLongTerm,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-969e-0050c2490048",
            ef31_name: "tungsten",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-36-0",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9689-0050c2490048",
            ef31_name: "antimony",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-36-0",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-968b-0050c2490048",
            ef31_name: "antimony",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-36-0",
        compartment: Compartment::AirNonUrban,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-968c-0050c2490048",
            ef31_name: "antimony",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-36-0",
        compartment: Compartment::AirLongTerm,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-968a-0050c2490048",
            ef31_name: "antimony",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-36-0",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-968d-0050c2490048",
            ef31_name: "antimony",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-36-0",
        compartment: Compartment::WaterUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-91d2-0050c2490048",
            ef31_name: "antimony",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-36-0",
        compartment: Compartment::WaterLongTerm,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-968e-0050c2490048",
            ef31_name: "antimony",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-36-0",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9687-0050c2490048",
            ef31_name: "antimony",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-36-0",
        compartment: Compartment::SoilNonAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-91d3-0050c2490048",
            ef31_name: "antimony",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-36-0",
        compartment: Compartment::SoilUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9688-0050c2490048",
            ef31_name: "antimony",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-36-0",
        compartment: Compartment::ResourceGround,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-91d5-0050c2490048",
            ef31_name: "antimony",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-38-2",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-91d7-0050c2490048",
            ef31_name: "arsenic",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-38-2",
        compartment: Compartment::AirLongTerm,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-91d8-0050c2490048",
            ef31_name: "arsenic",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-38-2",
        compartment: Compartment::WaterSea,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-91e3-0050c2490048",
            ef31_name: "arsenic",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-38-2",
        compartment: Compartment::WaterUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-91e1-0050c2490048",
            ef31_name: "arsenic",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-38-2",
        compartment: Compartment::WaterLongTerm,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-91e0-0050c2490048",
            ef31_name: "arsenic",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-38-2",
        compartment: Compartment::SoilNonAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-91e2-0050c2490048",
            ef31_name: "arsenic",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-38-2",
        compartment: Compartment::SoilUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-91d6-0050c2490048",
            ef31_name: "arsenic",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-39-3",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a800-0050c2490048",
            ef31_name: "barium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-39-3",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a802-0050c2490048",
            ef31_name: "barium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-39-3",
        compartment: Compartment::AirNonUrban,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a803-0050c2490048",
            ef31_name: "barium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-39-3",
        compartment: Compartment::AirLongTerm,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a801-0050c2490048",
            ef31_name: "barium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-39-3",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a804-0050c2490048",
            ef31_name: "barium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-39-3",
        compartment: Compartment::WaterSea,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-96ca-0050c2490048",
            ef31_name: "barium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-39-3",
        compartment: Compartment::WaterUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a806-0050c2490048",
            ef31_name: "barium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-39-3",
        compartment: Compartment::WaterLongTerm,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a805-0050c2490048",
            ef31_name: "barium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-39-3",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a7fe-0050c2490048",
            ef31_name: "barium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-39-3",
        compartment: Compartment::SoilNonAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a807-0050c2490048",
            ef31_name: "barium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-39-3",
        compartment: Compartment::SoilUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a7ff-0050c2490048",
            ef31_name: "barium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-41-7",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9d8b-0050c2490048",
            ef31_name: "beryllium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-41-7",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9d8d-0050c2490048",
            ef31_name: "beryllium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-41-7",
        compartment: Compartment::AirNonUrban,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9d8e-0050c2490048",
            ef31_name: "beryllium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-41-7",
        compartment: Compartment::AirLongTerm,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9d8c-0050c2490048",
            ef31_name: "beryllium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-41-7",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a78f-0050c2490048",
            ef31_name: "beryllium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-41-7",
        compartment: Compartment::WaterSea,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a793-0050c2490048",
            ef31_name: "beryllium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-41-7",
        compartment: Compartment::WaterUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a791-0050c2490048",
            ef31_name: "beryllium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-41-7",
        compartment: Compartment::WaterLongTerm,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a790-0050c2490048",
            ef31_name: "beryllium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-41-7",
        compartment: Compartment::SoilNonAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a792-0050c2490048",
            ef31_name: "beryllium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-42-8",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-a0f7-0050c2490048",
            ef31_name: "boron",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-42-8",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-a0f9-0050c2490048",
            ef31_name: "boron",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-42-8",
        compartment: Compartment::AirNonUrban,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-a0fa-0050c2490048",
            ef31_name: "boron",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-42-8",
        compartment: Compartment::AirLongTerm,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-a0f8-0050c2490048",
            ef31_name: "boron",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-42-8",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-a0fb-0050c2490048",
            ef31_name: "boron",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-42-8",
        compartment: Compartment::WaterSea,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-a0fe-0050c2490048",
            ef31_name: "boron",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-42-8",
        compartment: Compartment::WaterUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-a0fd-0050c2490048",
            ef31_name: "boron",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-42-8",
        compartment: Compartment::WaterLongTerm,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-a0fc-0050c2490048",
            ef31_name: "boron",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-42-8",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "29059f1d-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "boron",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-42-8",
        compartment: Compartment::SoilNonAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "29059f1f-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "boron",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-42-8",
        compartment: Compartment::SoilUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "29059f20-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "boron",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-42-8",
        compartment: Compartment::ResourceGround,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-ae95-0050c2490048",
            ef31_name: "boron",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-43-9",
        compartment: Compartment::AirStratosphere,
        target: ExtendedTarget {
            ef31_uuid: "29059f21-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "cadmium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-43-9",
        compartment: Compartment::AirLongTerm,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a28d-0050c2490048",
            ef31_name: "cadmium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-43-9",
        compartment: Compartment::WaterSea,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a294-0050c2490048",
            ef31_name: "cadmium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-43-9",
        compartment: Compartment::WaterUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a292-0050c2490048",
            ef31_name: "cadmium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-43-9",
        compartment: Compartment::WaterLongTerm,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a291-0050c2490048",
            ef31_name: "cadmium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-43-9",
        compartment: Compartment::SoilNonAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a293-0050c2490048",
            ef31_name: "cadmium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-43-9",
        compartment: Compartment::SoilUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9673-0050c2490048",
            ef31_name: "cadmium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-45-1",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "e8b8a559-cc1b-402f-89e2-36436d718707",
            ef31_name: "cerium(3+)",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-46-2",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9b27-0050c2490048",
            ef31_name: "cesium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-46-2",
        compartment: Compartment::WaterSea,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9b2a-0050c2490048",
            ef31_name: "cesium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-47-3",
        compartment: Compartment::AirStratosphere,
        target: ExtendedTarget {
            ef31_uuid: "29059f2a-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "chromium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-47-3",
        compartment: Compartment::WaterSea,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9f77-0050c2490048",
            ef31_name: "chromium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-47-3",
        compartment: Compartment::WaterUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9f75-0050c2490048",
            ef31_name: "chromium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-47-3",
        compartment: Compartment::SoilNonAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9f76-0050c2490048",
            ef31_name: "chromium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-47-3",
        compartment: Compartment::SoilUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9acb-0050c2490048",
            ef31_name: "chromium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-48-4",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9283-0050c2490048",
            ef31_name: "cobalt",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-48-4",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9285-0050c2490048",
            ef31_name: "cobalt",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-48-4",
        compartment: Compartment::AirNonUrban,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a4ed-0050c2490048",
            ef31_name: "cobalt",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-48-4",
        compartment: Compartment::AirLongTerm,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9284-0050c2490048",
            ef31_name: "cobalt",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-48-4",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a4ee-0050c2490048",
            ef31_name: "cobalt",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-48-4",
        compartment: Compartment::WaterSea,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a4f2-0050c2490048",
            ef31_name: "cobalt",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-48-4",
        compartment: Compartment::WaterUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a4f0-0050c2490048",
            ef31_name: "cobalt",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-48-4",
        compartment: Compartment::WaterLongTerm,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a4ef-0050c2490048",
            ef31_name: "cobalt",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-48-4",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-a28e-0050c2490048",
            ef31_name: "cobalt",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-48-4",
        compartment: Compartment::SoilNonAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a4f1-0050c2490048",
            ef31_name: "cobalt",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-48-4",
        compartment: Compartment::SoilUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9282-0050c2490048",
            ef31_name: "cobalt",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-48-4",
        compartment: Compartment::ResourceGround,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a4f3-0050c2490048",
            ef31_name: "cobalt",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-50-8",
        compartment: Compartment::AirStratosphere,
        target: ExtendedTarget {
            ef31_uuid: "29059f2c-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "copper",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-50-8",
        compartment: Compartment::AirLongTerm,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a7a1-0050c2490048",
            ef31_name: "copper",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-50-8",
        compartment: Compartment::WaterSea,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-96d1-0050c2490048",
            ef31_name: "copper",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-50-8",
        compartment: Compartment::WaterUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-96cf-0050c2490048",
            ef31_name: "copper",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-50-8",
        compartment: Compartment::WaterLongTerm,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-96ce-0050c2490048",
            ef31_name: "copper",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-50-8",
        compartment: Compartment::SoilNonAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-96d0-0050c2490048",
            ef31_name: "copper",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-50-8",
        compartment: Compartment::SoilUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a79f-0050c2490048",
            ef31_name: "copper",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-55-3",
        compartment: Compartment::ResourceGround,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9438-0050c2490048",
            ef31_name: "gallium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-57-5",
        compartment: Compartment::ResourceGround,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a2bf-0050c2490048",
            ef31_name: "gold",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-61-1",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9c44-0050c2490048",
            ef31_name: "uranium-238",
            target_unit: "kBq",
        },
    },
    ExtendedCasEntry {
        cas: "7440-61-1",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-af96-0050c2490048",
            ef31_name: "uranium-238",
            target_unit: "kBq",
        },
    },
    ExtendedCasEntry {
        cas: "7440-61-1",
        compartment: Compartment::AirNonUrban,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-8db3-0050c2490048",
            ef31_name: "uranium-238",
            target_unit: "kBq",
        },
    },
    ExtendedCasEntry {
        cas: "7440-61-1",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-8db4-0050c2490048",
            ef31_name: "uranium-238",
            target_unit: "kBq",
        },
    },
    ExtendedCasEntry {
        cas: "7440-61-1",
        compartment: Compartment::WaterSea,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-8db7-0050c2490048",
            ef31_name: "uranium-238",
            target_unit: "kBq",
        },
    },
    ExtendedCasEntry {
        cas: "7440-61-1",
        compartment: Compartment::WaterUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-8db6-0050c2490048",
            ef31_name: "uranium-238",
            target_unit: "kBq",
        },
    },
    ExtendedCasEntry {
        cas: "7440-62-2",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-8dba-0050c2490048",
            ef31_name: "vanadium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-62-2",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-8dbc-0050c2490048",
            ef31_name: "vanadium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-62-2",
        compartment: Compartment::AirNonUrban,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-8dbd-0050c2490048",
            ef31_name: "vanadium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-62-2",
        compartment: Compartment::AirLongTerm,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-8dbb-0050c2490048",
            ef31_name: "vanadium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-62-2",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-8dbe-0050c2490048",
            ef31_name: "vanadium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-62-2",
        compartment: Compartment::WaterSea,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-8dc2-0050c2490048",
            ef31_name: "vanadium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-62-2",
        compartment: Compartment::WaterUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-8dc0-0050c2490048",
            ef31_name: "vanadium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-62-2",
        compartment: Compartment::WaterLongTerm,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-8dbf-0050c2490048",
            ef31_name: "vanadium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-62-2",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-8db8-0050c2490048",
            ef31_name: "vanadium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-62-2",
        compartment: Compartment::SoilNonAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-8dc1-0050c2490048",
            ef31_name: "vanadium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-62-2",
        compartment: Compartment::SoilUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-8db9-0050c2490048",
            ef31_name: "vanadium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-62-2",
        compartment: Compartment::ResourceGround,
        target: ExtendedTarget {
            ef31_uuid: "3e4d5086-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "vanadium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-66-6",
        compartment: Compartment::AirStratosphere,
        target: ExtendedTarget {
            ef31_uuid: "2905c623-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "zinc",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-66-6",
        compartment: Compartment::AirLongTerm,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-94e4-0050c2490048",
            ef31_name: "zinc",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-66-6",
        compartment: Compartment::WaterSea,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-94eb-0050c2490048",
            ef31_name: "zinc",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-66-6",
        compartment: Compartment::WaterUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-94e9-0050c2490048",
            ef31_name: "zinc",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-66-6",
        compartment: Compartment::WaterLongTerm,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-94e8-0050c2490048",
            ef31_name: "zinc",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-66-6",
        compartment: Compartment::SoilNonAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-94ea-0050c2490048",
            ef31_name: "zinc",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-67-7",
        compartment: Compartment::AirNonUrban,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-94f7-0050c2490048",
            ef31_name: "zirconium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-67-7",
        compartment: Compartment::ResourceGround,
        target: ExtendedTarget {
            ef31_uuid: "64b1f56c-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "zirconium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-70-2",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "2905c62d-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "calcium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-70-2",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "2905c632-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "calcium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-70-2",
        compartment: Compartment::AirNonUrban,
        target: ExtendedTarget {
            ef31_uuid: "2905c630-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "calcium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-70-2",
        compartment: Compartment::AirLongTerm,
        target: ExtendedTarget {
            ef31_uuid: "2905c62e-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "calcium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-70-2",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a296-0050c2490048",
            ef31_name: "calcium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-70-2",
        compartment: Compartment::WaterSea,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9234-0050c2490048",
            ef31_name: "calcium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-70-2",
        compartment: Compartment::WaterUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9233-0050c2490048",
            ef31_name: "calcium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-70-2",
        compartment: Compartment::WaterLongTerm,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a297-0050c2490048",
            ef31_name: "calcium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-70-2",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "2905c62c-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "calcium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-70-2",
        compartment: Compartment::SoilNonAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-a307-0050c2490048",
            ef31_name: "calcium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-70-2",
        compartment: Compartment::SoilUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "2905c631-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "calcium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7440-74-6",
        compartment: Compartment::ResourceGround,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-94d5-0050c2490048",
            ef31_name: "indium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7446-11-9",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-96ec-0050c2490048",
            ef31_name: "sulfur trioxide",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7446-11-9",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-ac53-0050c2490048",
            ef31_name: "sulfur trioxide",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7446-11-9",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-ac55-0050c2490048",
            ef31_name: "sulfur trioxide",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "74738-17-3",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-93b4-0050c2490048",
            ef31_name: "fenpiclonil",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "75-00-3",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a3a4-0050c2490048",
            ef31_name: "chloroethane",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "75-00-3",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a3a6-0050c2490048",
            ef31_name: "chloroethane",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "75-00-3",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-8fcb-0050c2490048",
            ef31_name: "chloroethane",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "75-00-3",
        compartment: Compartment::WaterUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9f55-0050c2490048",
            ef31_name: "chloroethane",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "75-01-4",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a492-0050c2490048",
            ef31_name: "vinyl chloride",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "75-01-4",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a494-0050c2490048",
            ef31_name: "vinyl chloride",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "75-01-4",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a496-0050c2490048",
            ef31_name: "vinyl chloride",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "75-01-4",
        compartment: Compartment::WaterUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a498-0050c2490048",
            ef31_name: "vinyl chloride",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "75-01-4",
        compartment: Compartment::WaterLongTerm,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a497-0050c2490048",
            ef31_name: "vinyl chloride",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "75-04-7",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-936e-0050c2490048",
            ef31_name: "ethyl amine",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "75-04-7",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "e2fa6871-6555-11dd-ad8b-0800200c9a66",
            ef31_name: "ethyl amine",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "75-05-8",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-ad7e-0050c2490048",
            ef31_name: "acetonitrile",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "75-05-8",
        compartment: Compartment::AirNonUrban,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-ad81-0050c2490048",
            ef31_name: "acetonitrile",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "75-05-8",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-ad82-0050c2490048",
            ef31_name: "acetonitrile",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "75-07-0",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a7a5-0050c2490048",
            ef31_name: "acetaldehyde",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "75-07-0",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a7a7-0050c2490048",
            ef31_name: "acetaldehyde",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "75-07-0",
        compartment: Compartment::AirNonUrban,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a7a8-0050c2490048",
            ef31_name: "acetaldehyde",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "75-07-0",
        compartment: Compartment::AirStratosphere,
        target: ExtendedTarget {
            ef31_uuid: "e2fa6879-6555-11dd-ad8b-0800200c9a66",
            ef31_name: "acetaldehyde",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "75-07-0",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a7a9-0050c2490048",
            ef31_name: "acetaldehyde",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "75-07-0",
        compartment: Compartment::WaterUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a7ab-0050c2490048",
            ef31_name: "acetaldehyde",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "75-09-2",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9618-0050c2490048",
            ef31_name: "dichloromethane",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "75-09-2",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-961a-0050c2490048",
            ef31_name: "dichloromethane",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "75-09-2",
        compartment: Compartment::AirNonUrban,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-961b-0050c2490048",
            ef31_name: "dichloromethane",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "75-09-2",
        compartment: Compartment::AirLongTerm,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9619-0050c2490048",
            ef31_name: "dichloromethane",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "75-09-2",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-961c-0050c2490048",
            ef31_name: "dichloromethane",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "75-09-2",
        compartment: Compartment::WaterUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-9efb-0050c2490048",
            ef31_name: "dichloromethane",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "75-10-5",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9ca4-0050c2490048",
            ef31_name: "HFC-32",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "75-10-5",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9ca6-0050c2490048",
            ef31_name: "HFC-32",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "75-12-7",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "e8a1d6f2-af35-4a52-8912-cc5961ecdb83",
            ef31_name: "formamide",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "75-12-7",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "1997e873-51d5-40cf-a997-06620ca1cbf7",
            ef31_name: "formamide",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "75-21-8",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a488-0050c2490048",
            ef31_name: "ethylene oxide",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "75-21-8",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-938c-0050c2490048",
            ef31_name: "ethylene oxide",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "75-21-8",
        compartment: Compartment::AirNonUrban,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-938d-0050c2490048",
            ef31_name: "ethylene oxide",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "75-21-8",
        compartment: Compartment::AirStratosphere,
        target: ExtendedTarget {
            ef31_uuid: "e2fa688e-6555-11dd-ad8b-0800200c9a66",
            ef31_name: "ethylene oxide",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "75-21-8",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-938e-0050c2490048",
            ef31_name: "ethylene oxide",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "75-21-8",
        compartment: Compartment::WaterUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9390-0050c2490048",
            ef31_name: "ethylene oxide",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "75-28-5",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9355-0050c2490048",
            ef31_name: "isobutane",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "75-31-0",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "341f67d4-0eda-42d8-9aca-ca6b9af04233",
            ef31_name: "isopropylamine",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "75-31-0",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "478f031d-d257-4036-ad59-9b5eaefc244a",
            ef31_name: "isopropylamine",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "75-34-3",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "db0ffca1-d7ef-43c8-b0c6-621ef4154f6b",
            ef31_name: "1,1-dichloroethane",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "75-34-3",
        compartment: Compartment::WaterUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "6de33424-d082-4ef2-8cd8-b17078b12eb8",
            ef31_name: "1,1-dichloroethane",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "75-35-4",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9395-0050c2490048",
            ef31_name: "1,1-dichloroethylene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "75-36-5",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "343c6bab-3b25-4d43-ba73-e2b3cd413fc4",
            ef31_name: "acetyl chloride",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "75-37-6",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9309-0050c2490048",
            ef31_name: "HFC-152a",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "75-37-6",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-930b-0050c2490048",
            ef31_name: "HFC-152a",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "75-37-6",
        compartment: Compartment::AirNonUrban,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-930c-0050c2490048",
            ef31_name: "HFC-152a",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "75-43-4",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-965c-0050c2490048",
            ef31_name: "HCFC-21",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "75-43-4",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a919-0050c2490048",
            ef31_name: "HCFC-21",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "75-45-6",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a90d-0050c2490048",
            ef31_name: "HCFC-22",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "75-45-6",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a90f-0050c2490048",
            ef31_name: "HCFC-22",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "75-45-6",
        compartment: Compartment::AirNonUrban,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a910-0050c2490048",
            ef31_name: "HCFC-22",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "75-46-7",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-9e55-0050c2490048",
            ef31_name: "HFC-23",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "75-46-7",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-9e57-0050c2490048",
            ef31_name: "HFC-23",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "75-46-7",
        compartment: Compartment::AirNonUrban,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-9e58-0050c2490048",
            ef31_name: "HFC-23",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "75-46-7",
        compartment: Compartment::AirLongTerm,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-9e56-0050c2490048",
            ef31_name: "HFC-23",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "75-50-3",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9b45-0050c2490048",
            ef31_name: "trimethylamine",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "75-50-3",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "e2fa8f80-6555-11dd-ad8b-0800200c9a66",
            ef31_name: "trimethylamine",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "75-56-9",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-989f-0050c2490048",
            ef31_name: "propylene oxide",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "75-56-9",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-98a1-0050c2490048",
            ef31_name: "propylene oxide",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "75-56-9",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-98a3-0050c2490048",
            ef31_name: "propylene oxide",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "75-56-9",
        compartment: Compartment::WaterUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-ab6b-0050c2490048",
            ef31_name: "propylene oxide",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "75-59-2",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "5a30a797-1a37-4fc3-9fd3-304949516f80",
            ef31_name: "Tetramethyl ammonium hydroxide",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "75-63-8",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a909-0050c2490048",
            ef31_name: "Halon-1301",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "75-63-8",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a90b-0050c2490048",
            ef31_name: "Halon-1301",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "75-63-8",
        compartment: Compartment::AirNonUrban,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a90c-0050c2490048",
            ef31_name: "Halon-1301",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "75-64-9",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "4a035aac-c6e9-43b6-96a6-9f45c93ce28a",
            ef31_name: "tert-butylamine",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "75-64-9",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "cff12f64-4450-4c71-a35c-1fb1ba3e2d87",
            ef31_name: "tert-butylamine",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "75-69-4",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-9e51-0050c2490048",
            ef31_name: "CFC-11",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "75-69-4",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-9e53-0050c2490048",
            ef31_name: "CFC-11",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "75-71-8",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-9efe-0050c2490048",
            ef31_name: "CFC-12",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "75-71-8",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9656-0050c2490048",
            ef31_name: "CFC-12",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "75-71-8",
        compartment: Compartment::AirNonUrban,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9657-0050c2490048",
            ef31_name: "CFC-12",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "75-72-9",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9612-0050c2490048",
            ef31_name: "CFC-13",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "75-73-0",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9680-0050c2490048",
            ef31_name: "FC-14",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "75-73-0",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9682-0050c2490048",
            ef31_name: "FC-14",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "75-75-2",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "3d792c3e-d67c-4539-83a5-0f7b6b238b1c",
            ef31_name: "Methanesulfonic acid",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "75-77-4",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "d569e915-a72b-4ddb-93a7-7843324ed4d4",
            ef31_name: "chlorosilane, trimethyl-",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "75-77-4",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "61da7b3d-f0a1-4600-8079-83551b71e423",
            ef31_name: "Chlorosilane, trimethyl-",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "75-77-4",
        compartment: Compartment::AirLongTerm,
        target: ExtendedTarget {
            ef31_uuid: "7ba77124-a0e2-4c8d-9f77-cc8d83c5916e",
            ef31_name: "Chlorosilane, trimethyl-",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7553-56-2",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a7bd-0050c2490048",
            ef31_name: "iodine",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7553-56-2",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a7bf-0050c2490048",
            ef31_name: "iodine",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7553-56-2",
        compartment: Compartment::AirNonUrban,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a7c0-0050c2490048",
            ef31_name: "iodine",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7572-29-4",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9a79-0050c2490048",
            ef31_name: "dichloroacetylene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7572-29-4",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9a7b-0050c2490048",
            ef31_name: "dichloroacetylene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "759-94-4",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-972a-0050c2490048",
            ef31_name: "s-ethyl dipropylthiocarbamate",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "76-13-1",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "a3fe3630-a497-45c3-a1ed-7b20f9d6e51a",
            ef31_name: "1,1,2-trichlorotrifluoroethane",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "76-13-1",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "ad6ce603-d4a9-4064-80e7-5a6acc818057",
            ef31_name: "1,1,2-trichlorotrifluoroethane",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "76-14-2",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-98b3-0050c2490048",
            ef31_name: "CFC-114",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "76-14-2",
        compartment: Compartment::AirNonUrban,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-ab9b-0050c2490048",
            ef31_name: "CFC-114",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "76-16-4",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-933e-0050c2490048",
            ef31_name: "HFC-116",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "76-16-4",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9340-0050c2490048",
            ef31_name: "HFC-116",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "76-87-9",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-93df-0050c2490048",
            ef31_name: "fentin hydroxide",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7647-01-0",
        compartment: Compartment::AirStratosphere,
        target: ExtendedTarget {
            ef31_uuid: "2905c64b-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "hydrogen chloride",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7647-01-0",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-97fd-0050c2490048",
            ef31_name: "hydrogen chloride",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7647-14-5",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "6ac6aa34-734e-4128-b6a0-ed90dfa233f7",
            ef31_name: "sodium chloride",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7647-14-5",
        compartment: Compartment::WaterUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "4c2fea71-c33e-4819-b549-8f577cfb0481",
            ef31_name: "sodium chloride",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "76578-14-8",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9a87-0050c2490048",
            ef31_name: "quizalofop-ethyl",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7664-38-2",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "09b39ba3-2ed7-451f-aa90-527d87fe1b67",
            ef31_name: "phosphoric acid",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7664-39-3",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-aab3-0050c2490048",
            ef31_name: "hydrogen fluoride",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7664-41-7",
        compartment: Compartment::SoilNonAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-954b-0050c2490048",
            ef31_name: "ammonia",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7664-93-9",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "1f75e701-83a5-40fd-bc72-e65c3c3458a8",
            ef31_name: "sulphuric acid",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7664-93-9",
        compartment: Compartment::AirNonUrban,
        target: ExtendedTarget {
            ef31_uuid: "d73b7194-595b-4ff5-9080-21f5a979059b",
            ef31_name: "sulphuric acid",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7664-93-9",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "5648a1a0-ac6b-42f2-a2ef-d10aec10ed19",
            ef31_name: "sulphuric acid",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "767-00-0",
        compartment: Compartment::SoilNonAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "36d9a388-bbf2-487f-8194-6daaa8d0d2be",
            ef31_name: "4-hydroxybenzonitrile",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7697-37-2",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "fe89e0fa-8754-4699-bd86-9e0a727e952b",
            ef31_name: "nitric acid",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7697-37-2",
        compartment: Compartment::WaterUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "b0f52c57-88d8-4f30-b121-50a8aa1d3cc9",
            ef31_name: "nitric acid",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7704-34-9",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "2905c658-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "sulfur",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7704-34-9",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9926-0050c2490048",
            ef31_name: "sulfur",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7704-34-9",
        compartment: Compartment::WaterSea,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-9e69-0050c2490048",
            ef31_name: "sulfur",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7704-34-9",
        compartment: Compartment::WaterUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-9e67-0050c2490048",
            ef31_name: "sulfur",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7704-34-9",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9924-0050c2490048",
            ef31_name: "sulfur",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7704-34-9",
        compartment: Compartment::SoilNonAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-9e68-0050c2490048",
            ef31_name: "sulfur",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7704-34-9",
        compartment: Compartment::SoilUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9925-0050c2490048",
            ef31_name: "sulfur",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7704-34-9",
        compartment: Compartment::ResourceGround,
        target: ExtendedTarget {
            ef31_uuid: "1f30fd77-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "sulfur",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7719-12-2",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "9719ddd9-861d-43e6-8ff3-b38ff03541f9",
            ef31_name: "Phosphorus trichloride",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7722-84-1",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9239-0050c2490048",
            ef31_name: "hydrogen peroxide",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7722-84-1",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-94a4-0050c2490048",
            ef31_name: "hydrogen peroxide",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7723-14-0",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "c322c9e3-e37c-416a-9bf1-216a18506386",
            ef31_name: "Phosphorus",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7723-14-0",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "e95d5dcf-1b81-4e2c-b4c9-76bb77acd56b",
            ef31_name: "Phosphorus",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7723-14-0",
        compartment: Compartment::AirNonUrban,
        target: ExtendedTarget {
            ef31_uuid: "3cdb5ab0-ab62-44d8-9d3a-52e6e228a581",
            ef31_name: "Phosphorus",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7723-14-0",
        compartment: Compartment::AirLongTerm,
        target: ExtendedTarget {
            ef31_uuid: "e35c0ce1-25df-4436-b462-e8c68197719d",
            ef31_name: "Phosphorus",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7723-14-0",
        compartment: Compartment::SoilNonAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "63bdc31c-8ddf-4b10-bbe1-e27b57b9858b",
            ef31_name: "Phosphorus",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7726-95-6",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-8de0-0050c2490048",
            ef31_name: "bromine",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7726-95-6",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-8de2-0050c2490048",
            ef31_name: "bromine",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7726-95-6",
        compartment: Compartment::AirNonUrban,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-8de3-0050c2490048",
            ef31_name: "bromine",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7726-95-6",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-8de4-0050c2490048",
            ef31_name: "bromine",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7726-95-6",
        compartment: Compartment::WaterSea,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-8de7-0050c2490048",
            ef31_name: "bromine",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7726-95-6",
        compartment: Compartment::WaterUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-8de6-0050c2490048",
            ef31_name: "bromine",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7726-95-6",
        compartment: Compartment::WaterLongTerm,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-8de5-0050c2490048",
            ef31_name: "bromine",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7726-95-6",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "2905ed34-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "bromine",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7726-95-6",
        compartment: Compartment::SoilUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "2905ed37-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "bromine",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7727-43-7",
        compartment: Compartment::WaterSea,
        target: ExtendedTarget {
            ef31_uuid: "2265c073-5b72-4cee-9d1d-6ec71aa59d61",
            ef31_name: "barium sulphate",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "77501-63-4",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-95d6-0050c2490048",
            ef31_name: "lactofen",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7775-09-9",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "460a32ad-85d2-4717-847e-6a8a5d213d5d",
            ef31_name: "Sodium chlorate",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7782-41-4",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9400-0050c2490048",
            ef31_name: "fluorine",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7782-41-4",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9402-0050c2490048",
            ef31_name: "fluorine",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7782-41-4",
        compartment: Compartment::AirNonUrban,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9403-0050c2490048",
            ef31_name: "fluorine",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7782-41-4",
        compartment: Compartment::AirLongTerm,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9401-0050c2490048",
            ef31_name: "fluorine",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7782-41-4",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9404-0050c2490048",
            ef31_name: "fluorine",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7782-49-2",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-abf3-0050c2490048",
            ef31_name: "selenium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7782-49-2",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-98d3-0050c2490048",
            ef31_name: "selenium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7782-49-2",
        compartment: Compartment::AirNonUrban,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-98d4-0050c2490048",
            ef31_name: "selenium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7782-49-2",
        compartment: Compartment::AirStratosphere,
        target: ExtendedTarget {
            ef31_uuid: "2905ed4f-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "selenium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7782-49-2",
        compartment: Compartment::AirLongTerm,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-abf4-0050c2490048",
            ef31_name: "selenium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7782-49-2",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-98d5-0050c2490048",
            ef31_name: "selenium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7782-49-2",
        compartment: Compartment::WaterSea,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-98d9-0050c2490048",
            ef31_name: "selenium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7782-49-2",
        compartment: Compartment::WaterUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-98d7-0050c2490048",
            ef31_name: "selenium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7782-49-2",
        compartment: Compartment::WaterLongTerm,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-98d6-0050c2490048",
            ef31_name: "selenium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7782-49-2",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-abf1-0050c2490048",
            ef31_name: "selenium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7782-49-2",
        compartment: Compartment::SoilNonAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-98d8-0050c2490048",
            ef31_name: "selenium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7782-49-2",
        compartment: Compartment::SoilUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-abf2-0050c2490048",
            ef31_name: "selenium",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7782-50-5",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9b45-0050c2490048",
            ef31_name: "chlorine",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7782-50-5",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9b47-0050c2490048",
            ef31_name: "chlorine",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7782-50-5",
        compartment: Compartment::AirNonUrban,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9b48-0050c2490048",
            ef31_name: "chlorine",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7782-50-5",
        compartment: Compartment::AirLongTerm,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9b46-0050c2490048",
            ef31_name: "chlorine",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7782-50-5",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9b49-0050c2490048",
            ef31_name: "chlorine",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7782-50-5",
        compartment: Compartment::WaterUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9b4b-0050c2490048",
            ef31_name: "chlorine",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7782-50-5",
        compartment: Compartment::SoilNonAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-b143-0050c2490048",
            ef31_name: "chlorine",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7782-50-5",
        compartment: Compartment::SoilUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9b44-0050c2490048",
            ef31_name: "chlorine",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7783-06-4",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-94ad-0050c2490048",
            ef31_name: "hydrogen sulfide",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7783-06-4",
        compartment: Compartment::WaterUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-94af-0050c2490048",
            ef31_name: "hydrogen sulfide",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7783-06-4",
        compartment: Compartment::WaterLongTerm,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-94ae-0050c2490048",
            ef31_name: "hydrogen sulfide",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7783-54-2",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "23bfd19e-9751-4b06-81f4-93b069a3fd56",
            ef31_name: "nitrogen trifluoride",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7783-54-2",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "db7982d3-297b-453d-a310-99f2f1ee5cf1",
            ef31_name: "nitrogen trifluoride",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7790-94-5",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "457356e4-1d42-4bbc-ac66-cf9274711920",
            ef31_name: "chlorosulphuric acid",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7790-94-5",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "091d05f6-f902-425a-a56f-cbc6392418d5",
            ef31_name: "chlorosulphuric acid",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "78-48-8",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a066-0050c2490048",
            ef31_name: "tributylphosphorotrithioate",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "78-79-5",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-95b9-0050c2490048",
            ef31_name: "isoprene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "78-79-5",
        compartment: Compartment::AirNonUrban,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a840-0050c2490048",
            ef31_name: "isoprene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "78-83-1",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-95a4-0050c2490048",
            ef31_name: "isobutanol",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "78-83-1",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a432-0050c2490048",
            ef31_name: "isobutanol",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "78-83-1",
        compartment: Compartment::AirLongTerm,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-95a5-0050c2490048",
            ef31_name: "isobutanol",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "78-83-1",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a434-0050c2490048",
            ef31_name: "isobutanol",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "78-87-5",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-ab1f-0050c2490048",
            ef31_name: "1,2-dichloropropane",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "78-93-3",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-afc7-0050c2490048",
            ef31_name: "methyl ethyl ketone",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "78-93-3",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-afc9-0050c2490048",
            ef31_name: "methyl ethyl ketone",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "78-93-3",
        compartment: Compartment::AirNonUrban,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-afca-0050c2490048",
            ef31_name: "methyl ethyl ketone",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7803-51-2",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-978b-0050c2490048",
            ef31_name: "phosphine",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "7803-51-2",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-978d-0050c2490048",
            ef31_name: "phosphine",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "79-01-6",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a412-0050c2490048",
            ef31_name: "trichloroethene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "79-01-6",
        compartment: Compartment::WaterUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a418-0050c2490048",
            ef31_name: "trichloroethene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "79-04-9",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "d7836a50-0ae6-4443-8350-52cfb935e3ea",
            ef31_name: "chloroacetyl chloride",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "79-09-4",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-ab4f-0050c2490048",
            ef31_name: "propionic acid",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "79-09-4",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-ab51-0050c2490048",
            ef31_name: "propionic acid",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "79-09-4",
        compartment: Compartment::AirNonUrban,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-987d-0050c2490048",
            ef31_name: "propionic acid",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "79-09-4",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "e2fb04c7-6555-11dd-ad8b-0800200c9a66",
            ef31_name: "propionic acid",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "79-10-7",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a26f-0050c2490048",
            ef31_name: "acrylic acid",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "79-10-7",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a271-0050c2490048",
            ef31_name: "acrylic acid",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "79-11-8",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "c5891744-aa6b-448f-8cfc-661e757a4f60",
            ef31_name: "chloroacetic acid",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "79-11-8",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "d00f228e-f157-4c8d-87fe-f785723f6128",
            ef31_name: "chloroacetic acid",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "79-20-9",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9690-0050c2490048",
            ef31_name: "methyl acetate",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "79-20-9",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9692-0050c2490048",
            ef31_name: "methyl acetate",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "79-20-9",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "e2fb04d0-6555-11dd-ad8b-0800200c9a66",
            ef31_name: "methyl acetate",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "79-34-5",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a311-0050c2490048",
            ef31_name: "1,1,2,2-tetrachloroethane",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "79-34-5",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a315-0050c2490048",
            ef31_name: "1,1,2,2-tetrachloroethane",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "79-34-5",
        compartment: Compartment::WaterUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a317-0050c2490048",
            ef31_name: "1,1,2,2-tetrachloroethane",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "79241-46-6",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a5da-0050c2490048",
            ef31_name: "fluazifop-p-butyl",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "79277-27-3",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-996d-0050c2490048",
            ef31_name: "thifensulfuron-methyl",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "79538-32-2",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9105-0050c2490048",
            ef31_name: "tefluthrin",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "80-62-6",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a9a5-0050c2490048",
            ef31_name: "methyl methacrylate",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "8002-74-2",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "96cf4087-68f9-431f-9ef0-3185cc1449e1",
            ef31_name: "Paraffins",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "8018-01-7",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-9f59-0050c2490048",
            ef31_name: "mancozeb",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "8018-01-7",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-95ed-0050c2490048",
            ef31_name: "mancozeb",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "8018-01-7",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-95eb-0050c2490048",
            ef31_name: "mancozeb",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "811-97-2",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a6d2-0050c2490048",
            ef31_name: "HFC-134a",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "811-97-2",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a6d4-0050c2490048",
            ef31_name: "HFC-134a",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "811-97-2",
        compartment: Compartment::AirNonUrban,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a6d5-0050c2490048",
            ef31_name: "HFC-134a",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "81334-34-1",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a513-0050c2490048",
            ef31_name: "imazapyr",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "81335-77-5",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a197-0050c2490048",
            ef31_name: "pursuit",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "81777-89-1",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9277-0050c2490048",
            ef31_name: "clomazone",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "82-68-8",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a2cf-0050c2490048",
            ef31_name: "pentachloronitrobenzene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "82097-50-5",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9211-0050c2490048",
            ef31_name: "triasulfuron",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "82657-04-3",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9232-0050c2490048",
            ef31_name: "bifenthrin",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "83-32-9",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9a04-0050c2490048",
            ef31_name: "acenaphthene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "83-32-9",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9a06-0050c2490048",
            ef31_name: "acenaphthene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "83-32-9",
        compartment: Compartment::AirNonUrban,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9a07-0050c2490048",
            ef31_name: "acenaphthene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "83-32-9",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9195-0050c2490048",
            ef31_name: "acenaphthene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "83-32-9",
        compartment: Compartment::WaterSea,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9198-0050c2490048",
            ef31_name: "acenaphthene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "83055-99-6",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-91aa-0050c2490048",
            ef31_name: "londax",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "83121-18-0",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9948-0050c2490048",
            ef31_name: "teflubenzuron",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "83164-33-4",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-902f-0050c2490048",
            ef31_name: "diflufenican",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "84-65-1",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "9b7dada3-42a7-4493-9f82-f618f52452fa",
            ef31_name: "anthraquinone",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "84087-01-4",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "1a291e1b-5570-4124-bc49-09266548ba10",
            ef31_name: "quinclorac",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "85-01-8",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-9fdc-0050c2490048",
            ef31_name: "phenanthrene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "85509-19-9",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-a101-0050c2490048",
            ef31_name: "flusilazole",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "86-50-0",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-a2dd-0050c2490048",
            ef31_name: "azinphos-methyl",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "86-73-7",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a5e4-0050c2490048",
            ef31_name: "fluorene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "86290-81-5",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "cb8212a3-62e9-446a-b8b1-62f4a59b5897",
            ef31_name: "gasoline",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "86954-36-1",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-acd4-0050c2490048",
            ef31_name: "americium-241",
            target_unit: "kBq",
        },
    },
    ExtendedCasEntry {
        cas: "86954-36-1",
        compartment: Compartment::WaterUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-acd6-0050c2490048",
            ef31_name: "americium-241",
            target_unit: "kBq",
        },
    },
    ExtendedCasEntry {
        cas: "87-68-3",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9b11-0050c2490048",
            ef31_name: "hexachlorobutadiene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "87-68-3",
        compartment: Compartment::WaterUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9b13-0050c2490048",
            ef31_name: "hexachlorobutadiene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "87-86-5",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9127-0050c2490048",
            ef31_name: "pentachlorophenol",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "87-86-5",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9129-0050c2490048",
            ef31_name: "pentachlorophenol",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "87-86-5",
        compartment: Compartment::AirNonUrban,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-a099-0050c2490048",
            ef31_name: "pentachlorophenol",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "87-86-5",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-aa59-0050c2490048",
            ef31_name: "pentachlorophenol",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "872-50-4",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a784-0050c2490048",
            ef31_name: "1-methyl-2-pyrrolidone",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "87674-68-8",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-8efe-0050c2490048",
            ef31_name: "dimethenamid",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "87674-68-8",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-8f02-0050c2490048",
            ef31_name: "dimethenamid",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "87674-68-8",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-8efc-0050c2490048",
            ef31_name: "dimethenamid",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "87820-88-0",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "d55334c1-b547-4fe6-8302-7f9ce6f33044",
            ef31_name: "Tralkoxydim",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "88-72-2",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "032e4a55-0321-4eb6-8639-898465746de4",
            ef31_name: "2-nitrotoluene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "88671-89-0",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a216-0050c2490048",
            ef31_name: "systhane",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "9006-42-2",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "d9870081-955d-4395-90b3-105da0195477",
            ef31_name: "metiram",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "91-20-3",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a682-0050c2490048",
            ef31_name: "naphthalene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "91-20-3",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a684-0050c2490048",
            ef31_name: "naphthalene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "91-20-3",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a686-0050c2490048",
            ef31_name: "naphthalene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "91-20-3",
        compartment: Compartment::WaterSea,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a9e5-0050c2490048",
            ef31_name: "naphthalene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "91465-08-6",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9de7-0050c2490048",
            ef31_name: "lambda-cyhalothrin",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "92-52-4",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9bd1-0050c2490048",
            ef31_name: "biphenyl",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "92-88-6",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "961cccb8-863f-4952-b048-30fbbfdd0f75",
            ef31_name: "biphenyl-4,4'-diol",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "94-74-6",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-9e65-0050c2490048",
            ef31_name: "2-methyl-4-chlorophenoxyacetic acid",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "94-75-7",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-918a-0050c2490048",
            ef31_name: "(2,4-dichlorophenoxy)acetic acid",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "94-81-5",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-93da-0050c2490048",
            ef31_name: "MCPB",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "94125-34-5",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9a17-0050c2490048",
            ef31_name: "prosulfuron",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "94361-06-5",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-940e-0050c2490048",
            ef31_name: "cyproconazole",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "95-47-6",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-974c-0050c2490048",
            ef31_name: "o-xylene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "95-47-6",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-974e-0050c2490048",
            ef31_name: "o-xylene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "95-47-6",
        compartment: Compartment::AirNonUrban,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-974f-0050c2490048",
            ef31_name: "o-xylene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "95-47-6",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9751-0050c2490048",
            ef31_name: "o-xylene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "95-47-6",
        compartment: Compartment::WaterUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9753-0050c2490048",
            ef31_name: "o-xylene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "95-49-8",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-ac8f-0050c2490048",
            ef31_name: "o-chlorotoluene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "95-49-8",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-ac91-0050c2490048",
            ef31_name: "o-chlorotoluene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "95-50-1",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9bc9-0050c2490048",
            ef31_name: "1,2-dichlorobenzene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "95-50-1",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9bcb-0050c2490048",
            ef31_name: "1,2-dichlorobenzene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "95-50-1",
        compartment: Compartment::WaterUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9bcd-0050c2490048",
            ef31_name: "1,2-dichlorobenzene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "95-57-8",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9778-0050c2490048",
            ef31_name: "2-chlorophenol",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "95-57-8",
        compartment: Compartment::WaterUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-90e3-0050c2490048",
            ef31_name: "2-chlorophenol",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "95-63-6",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9cdb-0050c2490048",
            ef31_name: "1,2,4-trimethylbenzene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "95266-40-3",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9b47-0050c2490048",
            ef31_name: "trinexapac-ethyl",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "95737-68-1",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a1ae-0050c2490048",
            ef31_name: "pyriproxyfen",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "96-33-3",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a8d7-0050c2490048",
            ef31_name: "methyl acrylate",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "96-33-3",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a8d9-0050c2490048",
            ef31_name: "methyl acrylate",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "96-33-3",
        compartment: Compartment::AirLongTerm,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a8d8-0050c2490048",
            ef31_name: "methyl acrylate",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "96-33-3",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "e2fb79ef-6555-11dd-ad8b-0800200c9a66",
            ef31_name: "methyl acrylate",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "96-48-0",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "68835ece-e71a-45cf-94c4-4cce0c3c97fb",
            ef31_name: "γ-butyrolactone",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "96-48-0",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "8e6b16e4-12df-438c-815e-764e8c119df1",
            ef31_name: "γ-butyrolactone",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "96-48-0",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "a59c2637-c8f6-421e-9e18-caaafce31960",
            ef31_name: "γ-butyrolactone",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "96182-53-5",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "685f0af6-4a95-4d7a-8a95-1e378e451c56",
            ef31_name: "tebupirimfos",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "96525-23-4",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "326b517d-5b5b-45dc-80f4-86f4bd9cdf73",
            ef31_name: "Flurtamone",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "98-82-8",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-a2a2-0050c2490048",
            ef31_name: "cumene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "98-82-8",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-928b-0050c2490048",
            ef31_name: "cumene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "98-82-8",
        compartment: Compartment::AirNonUrban,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-928c-0050c2490048",
            ef31_name: "cumene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "98-82-8",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-928e-0050c2490048",
            ef31_name: "cumene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "98-95-3",
        compartment: Compartment::AirUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-aa10-0050c2490048",
            ef31_name: "nitrobenzene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "98-95-3",
        compartment: Compartment::AirUrban,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-aa12-0050c2490048",
            ef31_name: "nitrobenzene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "98-95-3",
        compartment: Compartment::WaterFresh,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-aa14-0050c2490048",
            ef31_name: "nitrobenzene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "98-95-3",
        compartment: Compartment::WaterUnspecified,
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-aa16-0050c2490048",
            ef31_name: "nitrobenzene",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "98967-40-9",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-a0c8-0050c2490048",
            ef31_name: "flumetsulam",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "99129-21-2",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "a80a2e62-3aa3-4efd-8071-5ee9a75d6ccf",
            ef31_name: "clethodim",
            target_unit: "kg",
        },
    },
    ExtendedCasEntry {
        cas: "99607-70-2",
        compartment: Compartment::SoilAgricultural,
        target: ExtendedTarget {
            ef31_uuid: "567b0d1b-8922-4b35-b0cc-4d229082c1f6",
            ef31_name: "cloquintocet-mexyl",
            target_unit: "kg",
        },
    },
];

pub(super) const EXTENDED_BY_NAME: &[ExtendedNameEntry] = &[
    ExtendedNameEntry {
        name_key: "(aminooxy)(hydroxy)sulfane dioxide",
        compartment: Compartment::SoilNonAgricultural,
        canonical_cas: Some("2950-43-8"),
        target: ExtendedTarget {
            ef31_uuid: "32a05179-e4cf-4cb1-aea1-15516aa7d9a6",
            ef31_name: "(aminooxy)(hydroxy)sulfane dioxide",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "1,4-butanediol",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("110-63-4"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a8a7-0050c2490048",
            ef31_name: "butylene glycol",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "1,4-butanediol",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("110-63-4"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a8a9-0050c2490048",
            ef31_name: "butylene glycol",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "1,4-butanediol",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("110-63-4"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a8ab-0050c2490048",
            ef31_name: "butylene glycol",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "1-butanol",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("71-36-3"),
        target: ExtendedTarget {
            ef31_uuid: "d86b9e88-6555-11dd-ad8b-0800200c9a66",
            ef31_name: "butanol",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "1-butanol",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("71-36-3"),
        target: ExtendedTarget {
            ef31_uuid: "d86c3aa7-6555-11dd-ad8b-0800200c9a66",
            ef31_name: "butanol",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "1-butanol",
        compartment: Compartment::AirNonUrban,
        canonical_cas: Some("71-36-3"),
        target: ExtendedTarget {
            ef31_uuid: "d86becac-6555-11dd-ad8b-0800200c9a66",
            ef31_name: "butanol",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "1-butanol",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("71-36-3"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-90e6-0050c2490048",
            ef31_name: "butanol",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "1-methyl-2-pyrrolidinone",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("872-50-4"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a784-0050c2490048",
            ef31_name: "1-methyl-2-pyrrolidone",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "1-pentanol",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("71-41-0"),
        target: ExtendedTarget {
            ef31_uuid: "9758dad7-53a4-4b38-9404-b6db9cb28c8b",
            ef31_name: "pentan-1-ol",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "1-pentanol",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("71-41-0"),
        target: ExtendedTarget {
            ef31_uuid: "09183939-8fb4-4c8a-835f-85026db3cd78",
            ef31_name: "pentan-1-ol",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "1-pentene",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("109-67-1"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-9fe2-0050c2490048",
            ef31_name: "1-pentene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "1-pentene",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("109-67-1"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-9fe4-0050c2490048",
            ef31_name: "1-pentene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "1-pentene",
        compartment: Compartment::AirNonUrban,
        canonical_cas: Some("109-67-1"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-9fe5-0050c2490048",
            ef31_name: "1-pentene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "1-pentene",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("109-67-1"),
        target: ExtendedTarget {
            ef31_uuid: "f214d52e-6555-11dd-ad8b-0800200c9a66",
            ef31_name: "1-pentene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "1-propanol",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("71-23-8"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-ab36-0050c2490048",
            ef31_name: "n-propanol",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "1-propanol",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("71-23-8"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-ab38-0050c2490048",
            ef31_name: "n-propanol",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "1-propanol",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("71-23-8"),
        target: ExtendedTarget {
            ef31_uuid: "d86cafd6-6555-11dd-ad8b-0800200c9a66",
            ef31_name: "n-propanol",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "2,4-d",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("94-75-7"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-918a-0050c2490048",
            ef31_name: "(2,4-dichlorophenoxy)acetic acid",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "2-butene, 2-methyl-",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("513-35-9"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a30c-0050c2490048",
            ef31_name: "2-methyl-2-butene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "2-butene, 2-methyl-",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("513-35-9"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a30e-0050c2490048",
            ef31_name: "2-methyl-2-butene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "2-butene, 2-methyl-",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("513-35-9"),
        target: ExtendedTarget {
            ef31_uuid: "0d79ecc9-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "2-methyl-2-butene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "2-methyl-1-propanol",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("78-83-1"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-95a4-0050c2490048",
            ef31_name: "isobutanol",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "2-methyl-1-propanol",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("78-83-1"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a432-0050c2490048",
            ef31_name: "isobutanol",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "2-methyl-1-propanol",
        compartment: Compartment::AirLongTerm,
        canonical_cas: Some("78-83-1"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-95a5-0050c2490048",
            ef31_name: "isobutanol",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "2-methyl-1-propanol",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("78-83-1"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a434-0050c2490048",
            ef31_name: "isobutanol",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "2-methyl-4-chlorophenoxyacetic acid",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("94-74-6"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-9e65-0050c2490048",
            ef31_name: "2-methyl-4-chlorophenoxyacetic acid",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "2-propanol",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("67-63-0"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a843-0050c2490048",
            ef31_name: "isopropanol",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "2-propanol",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("67-63-0"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a845-0050c2490048",
            ef31_name: "isopropanol",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "2-propanol",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("67-63-0"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a847-0050c2490048",
            ef31_name: "isopropanol",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "3-methyl-1-butanol",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("123-51-3"),
        target: ExtendedTarget {
            ef31_uuid: "ea525a04-4052-44d6-863d-a7bceda36927",
            ef31_name: "3-methylbutan-1-ol",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "3-methyl-1-butanol",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("123-51-3"),
        target: ExtendedTarget {
            ef31_uuid: "a0325e14-30ca-43b6-a479-d67679b2b9a9",
            ef31_name: "3-methylbutan-1-ol",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "4,4'-biphenol",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("92-88-6"),
        target: ExtendedTarget {
            ef31_uuid: "961cccb8-863f-4952-b048-30fbbfdd0f75",
            ef31_name: "biphenyl-4,4'-diol",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "4-methyl-2-pentanol",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("108-11-2"),
        target: ExtendedTarget {
            ef31_uuid: "fc279678-a1fe-429e-8d32-08f3277a1f17",
            ef31_name: "4-methylpentan-2-ol",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "4-methyl-2-pentanone",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("108-10-1"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a994-0050c2490048",
            ef31_name: "methyl isobutyl ketone",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "4-methyl-2-pentanone",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("108-10-1"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a996-0050c2490048",
            ef31_name: "methyl isobutyl ketone",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "4-methyl-2-pentanone",
        compartment: Compartment::WaterUnspecified,
        canonical_cas: Some("108-10-1"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a998-0050c2490048",
            ef31_name: "methyl isobutyl ketone",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "acenaphthene",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("83-32-9"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9a04-0050c2490048",
            ef31_name: "acenaphthene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "acenaphthene",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("83-32-9"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9a06-0050c2490048",
            ef31_name: "acenaphthene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "acenaphthene",
        compartment: Compartment::AirNonUrban,
        canonical_cas: Some("83-32-9"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9a07-0050c2490048",
            ef31_name: "acenaphthene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "acenaphthene",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("83-32-9"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9195-0050c2490048",
            ef31_name: "acenaphthene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "acenaphthene",
        compartment: Compartment::WaterSea,
        canonical_cas: Some("83-32-9"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9198-0050c2490048",
            ef31_name: "acenaphthene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "acenaphthylene",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("208-96-8"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-ad00-0050c2490048",
            ef31_name: "acenaphthylene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "acenaphthylene",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("208-96-8"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9199-0050c2490048",
            ef31_name: "acenaphthylene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "acenaphthylene",
        compartment: Compartment::WaterSea,
        canonical_cas: Some("208-96-8"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-919c-0050c2490048",
            ef31_name: "acenaphthylene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "acephate",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("30560-19-1"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-919d-0050c2490048",
            ef31_name: "acephate",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "acetaldehyde",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("75-07-0"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a7a5-0050c2490048",
            ef31_name: "acetaldehyde",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "acetaldehyde",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("75-07-0"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a7a7-0050c2490048",
            ef31_name: "acetaldehyde",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "acetaldehyde",
        compartment: Compartment::AirNonUrban,
        canonical_cas: Some("75-07-0"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a7a8-0050c2490048",
            ef31_name: "acetaldehyde",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "acetaldehyde",
        compartment: Compartment::AirStratosphere,
        canonical_cas: Some("75-07-0"),
        target: ExtendedTarget {
            ef31_uuid: "e2fa6879-6555-11dd-ad8b-0800200c9a66",
            ef31_name: "acetaldehyde",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "acetaldehyde",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("75-07-0"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a7a9-0050c2490048",
            ef31_name: "acetaldehyde",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "acetaldehyde",
        compartment: Compartment::WaterUnspecified,
        canonical_cas: Some("75-07-0"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a7ab-0050c2490048",
            ef31_name: "acetaldehyde",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "acetamide",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("60-35-5"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-93c3-0050c2490048",
            ef31_name: "acetamide",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "acetic acid",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("64-19-7"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-92c3-0050c2490048",
            ef31_name: "acetic acid",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "acetic acid",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("64-19-7"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-92c5-0050c2490048",
            ef31_name: "acetic acid",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "acetic acid",
        compartment: Compartment::AirNonUrban,
        canonical_cas: Some("64-19-7"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-92c6-0050c2490048",
            ef31_name: "acetic acid",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "acetic acid",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("64-19-7"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-92c7-0050c2490048",
            ef31_name: "acetic acid",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "acetic acid",
        compartment: Compartment::WaterSea,
        canonical_cas: Some("64-19-7"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-951d-0050c2490048",
            ef31_name: "acetic acid",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "acetochlor",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("34256-82-1"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9248-0050c2490048",
            ef31_name: "acetochlor",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "acetochlor",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("34256-82-1"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-924c-0050c2490048",
            ef31_name: "acetochlor",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "acetochlor",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("34256-82-1"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9246-0050c2490048",
            ef31_name: "acetochlor",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "acetone",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("67-64-1"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9520-0050c2490048",
            ef31_name: "acetone",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "acetone",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("67-64-1"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9522-0050c2490048",
            ef31_name: "acetone",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "acetone",
        compartment: Compartment::AirNonUrban,
        canonical_cas: Some("67-64-1"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9523-0050c2490048",
            ef31_name: "acetone",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "acetone",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("67-64-1"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9524-0050c2490048",
            ef31_name: "acetone",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "acetone",
        compartment: Compartment::WaterUnspecified,
        canonical_cas: Some("67-64-1"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-919f-0050c2490048",
            ef31_name: "acetone",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "acetonitrile",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("75-05-8"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-ad7e-0050c2490048",
            ef31_name: "acetonitrile",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "acetonitrile",
        compartment: Compartment::AirNonUrban,
        canonical_cas: Some("75-05-8"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-ad81-0050c2490048",
            ef31_name: "acetonitrile",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "acetonitrile",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("75-05-8"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-ad82-0050c2490048",
            ef31_name: "acetonitrile",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "acetyl chloride",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("75-36-5"),
        target: ExtendedTarget {
            ef31_uuid: "343c6bab-3b25-4d43-ba73-e2b3cd413fc4",
            ef31_name: "acetyl chloride",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "acetylene, dichloro-",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("7572-29-4"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9a79-0050c2490048",
            ef31_name: "dichloroacetylene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "acetylene, dichloro-",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("7572-29-4"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9a7b-0050c2490048",
            ef31_name: "dichloroacetylene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "aclonifen",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("74070-46-5"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-abcc-0050c2490048",
            ef31_name: "aclonifen",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "acrolein",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("107-02-8"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-91a4-0050c2490048",
            ef31_name: "acrolein",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "acrolein",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("107-02-8"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-91a6-0050c2490048",
            ef31_name: "acrolein",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "acrolein",
        compartment: Compartment::AirNonUrban,
        canonical_cas: Some("107-02-8"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a26b-0050c2490048",
            ef31_name: "acrolein",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "acrolein",
        compartment: Compartment::AirStratosphere,
        canonical_cas: Some("107-02-8"),
        target: ExtendedTarget {
            ef31_uuid: "f2145ffa-6555-11dd-ad8b-0800200c9a66",
            ef31_name: "acrolein",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "acrylic acid",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("79-10-7"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a26f-0050c2490048",
            ef31_name: "acrylic acid",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "acrylic acid",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("79-10-7"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a271-0050c2490048",
            ef31_name: "acrylic acid",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "acrylonitrile",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("107-13-1"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-91ae-0050c2490048",
            ef31_name: "acryolonitrile",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "acrylonitrile",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("107-13-1"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-91b2-0050c2490048",
            ef31_name: "acryolonitrile",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "alachlor",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("15972-60-8"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-91a5-0050c2490048",
            ef31_name: "lasso",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "alachlor",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("15972-60-8"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-98d4-0050c2490048",
            ef31_name: "lasso",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "aldehydes, unspecified",
        compartment: Compartment::AirUnspecified,
        canonical_cas: None,
        target: ExtendedTarget {
            ef31_uuid: "c272c3fb-b732-48fb-8eaf-b89f8c67e8ce",
            ef31_name: "Aldehydes, unspecified",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "aldehydes, unspecified",
        compartment: Compartment::AirUrban,
        canonical_cas: None,
        target: ExtendedTarget {
            ef31_uuid: "0062c37d-093f-4bec-81fe-e1467c9dbd0e",
            ef31_name: "Aldehydes, unspecified",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "aldehydes, unspecified",
        compartment: Compartment::AirNonUrban,
        canonical_cas: None,
        target: ExtendedTarget {
            ef31_uuid: "289ce09d-2aca-4d43-890d-c50ae0a6d8e1",
            ef31_name: "Aldehydes, unspecified",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "aldicarb",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("116-06-3"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-91bc-0050c2490048",
            ef31_name: "aldicarb",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "aldrin",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("309-00-2"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9904-0050c2490048",
            ef31_name: "aldrin",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "aluminium",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("7429-90-5"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a730-0050c2490048",
            ef31_name: "aluminium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "aluminium",
        compartment: Compartment::AirNonUrban,
        canonical_cas: Some("7429-90-5"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a731-0050c2490048",
            ef31_name: "aluminium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "aluminium",
        compartment: Compartment::AirLongTerm,
        canonical_cas: Some("7429-90-5"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a72f-0050c2490048",
            ef31_name: "aluminium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "aluminium",
        compartment: Compartment::WaterSea,
        canonical_cas: Some("7429-90-5"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a736-0050c2490048",
            ef31_name: "aluminium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "aluminium",
        compartment: Compartment::WaterUnspecified,
        canonical_cas: Some("7429-90-5"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a734-0050c2490048",
            ef31_name: "aluminium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "aluminium",
        compartment: Compartment::WaterLongTerm,
        canonical_cas: Some("7429-90-5"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a733-0050c2490048",
            ef31_name: "aluminium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "aluminium",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("7429-90-5"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a72c-0050c2490048",
            ef31_name: "aluminium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "aluminium",
        compartment: Compartment::SoilNonAgricultural,
        canonical_cas: Some("7429-90-5"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a735-0050c2490048",
            ef31_name: "aluminium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "aluminium",
        compartment: Compartment::SoilUnspecified,
        canonical_cas: Some("7429-90-5"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a72d-0050c2490048",
            ef31_name: "aluminium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "americium-241",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("86954-36-1"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-acd4-0050c2490048",
            ef31_name: "americium-241",
            target_unit: "kBq",
        },
    },
    ExtendedNameEntry {
        name_key: "americium-241",
        compartment: Compartment::WaterUnspecified,
        canonical_cas: Some("86954-36-1"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-acd6-0050c2490048",
            ef31_name: "americium-241",
            target_unit: "kBq",
        },
    },
    ExtendedNameEntry {
        name_key: "amidosulfuron",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("120923-37-7"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-92d7-0050c2490048",
            ef31_name: "amidosulfuron",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "ammonia",
        compartment: Compartment::SoilNonAgricultural,
        canonical_cas: Some("7664-41-7"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-954b-0050c2490048",
            ef31_name: "ammonia",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "ammonium carbonate",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("506-87-6"),
        target: ExtendedTarget {
            ef31_uuid: "bb7d51f4-7cfc-499c-9c92-10db0d4c18a2",
            ef31_name: "Ammonium carbonate",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "aniline",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("62-53-3"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-8e2a-0050c2490048",
            ef31_name: "aniline",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "aniline",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("62-53-3"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9af4-0050c2490048",
            ef31_name: "aniline",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "anthracene",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("120-12-7"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a300-0050c2490048",
            ef31_name: "anthracene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "anthracene",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("120-12-7"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a302-0050c2490048",
            ef31_name: "anthracene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "anthracene",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("120-12-7"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a304-0050c2490048",
            ef31_name: "anthracene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "anthracene",
        compartment: Compartment::WaterSea,
        canonical_cas: Some("120-12-7"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9686-0050c2490048",
            ef31_name: "anthracene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "anthranilic acid",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("118-92-3"),
        target: ExtendedTarget {
            ef31_uuid: "af92ae94-16d9-4d12-b94f-55e756bc86df",
            ef31_name: "Anthranilic acid",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "anthraquinone",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("84-65-1"),
        target: ExtendedTarget {
            ef31_uuid: "9b7dada3-42a7-4493-9f82-f618f52452fa",
            ef31_name: "anthraquinone",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "antimony",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("7440-36-0"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9689-0050c2490048",
            ef31_name: "antimony",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "antimony",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("7440-36-0"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-968b-0050c2490048",
            ef31_name: "antimony",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "antimony",
        compartment: Compartment::AirNonUrban,
        canonical_cas: Some("7440-36-0"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-968c-0050c2490048",
            ef31_name: "antimony",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "antimony",
        compartment: Compartment::AirLongTerm,
        canonical_cas: Some("7440-36-0"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-968a-0050c2490048",
            ef31_name: "antimony",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "antimony",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("7440-36-0"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-968d-0050c2490048",
            ef31_name: "antimony",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "antimony",
        compartment: Compartment::WaterUnspecified,
        canonical_cas: Some("7440-36-0"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-91d2-0050c2490048",
            ef31_name: "antimony",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "antimony",
        compartment: Compartment::WaterLongTerm,
        canonical_cas: Some("7440-36-0"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-968e-0050c2490048",
            ef31_name: "antimony",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "antimony",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("7440-36-0"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9687-0050c2490048",
            ef31_name: "antimony",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "antimony",
        compartment: Compartment::SoilNonAgricultural,
        canonical_cas: Some("7440-36-0"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-91d3-0050c2490048",
            ef31_name: "antimony",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "antimony",
        compartment: Compartment::SoilUnspecified,
        canonical_cas: Some("7440-36-0"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9688-0050c2490048",
            ef31_name: "antimony",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "antimony",
        compartment: Compartment::ResourceGround,
        canonical_cas: Some("7440-36-0"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-91d5-0050c2490048",
            ef31_name: "antimony",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "antimony-124",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("14683-10-4"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-977f-0050c2490048",
            ef31_name: "antimony-124",
            target_unit: "kBq",
        },
    },
    ExtendedNameEntry {
        name_key: "antimony-124",
        compartment: Compartment::WaterUnspecified,
        canonical_cas: Some("14683-10-4"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9781-0050c2490048",
            ef31_name: "antimony-124",
            target_unit: "kBq",
        },
    },
    ExtendedNameEntry {
        name_key: "antimony-125",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("14234-35-6"),
        target: ExtendedTarget {
            ef31_uuid: "32cc855e-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "antimony-125",
            target_unit: "kBq",
        },
    },
    ExtendedNameEntry {
        name_key: "antimony-125",
        compartment: Compartment::WaterUnspecified,
        canonical_cas: Some("14234-35-6"),
        target: ExtendedTarget {
            ef31_uuid: "32ccac7e-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "antimony-125",
            target_unit: "kBq",
        },
    },
    ExtendedNameEntry {
        name_key: "arsenic",
        compartment: Compartment::AirLongTerm,
        canonical_cas: Some("7440-38-2"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-91d8-0050c2490048",
            ef31_name: "arsenic",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "arsenic",
        compartment: Compartment::WaterSea,
        canonical_cas: Some("7440-38-2"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-91e3-0050c2490048",
            ef31_name: "arsenic",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "arsenic",
        compartment: Compartment::WaterUnspecified,
        canonical_cas: Some("7440-38-2"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-91e1-0050c2490048",
            ef31_name: "arsenic",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "arsenic",
        compartment: Compartment::WaterLongTerm,
        canonical_cas: Some("7440-38-2"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-91e0-0050c2490048",
            ef31_name: "arsenic",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "arsenic",
        compartment: Compartment::SoilNonAgricultural,
        canonical_cas: Some("7440-38-2"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-91e2-0050c2490048",
            ef31_name: "arsenic",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "arsenic",
        compartment: Compartment::SoilUnspecified,
        canonical_cas: Some("7440-38-2"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-91d6-0050c2490048",
            ef31_name: "arsenic",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "arsenic trioxide",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("1327-53-3"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-97d8-0050c2490048",
            ef31_name: "arsenic trioxide",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "arsenic, ion",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("7440-38-2"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-91d7-0050c2490048",
            ef31_name: "arsenic",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "asulam",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("3337-71-1"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-91e5-0050c2490048",
            ef31_name: "asulam",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "atrazine",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("1912-24-9"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a3cc-0050c2490048",
            ef31_name: "atrazine",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "atrazine",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("1912-24-9"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-962f-0050c2490048",
            ef31_name: "atrazine",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "atrazine",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("1912-24-9"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a3ca-0050c2490048",
            ef31_name: "atrazine",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "azadirachtin a+b",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("11141-17-6"),
        target: ExtendedTarget {
            ef31_uuid: "7bd8c14d-910d-434a-8e18-944dfbd6d547",
            ef31_name: "azadirachtin",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "azinphos-methyl",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("86-50-0"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-a2dd-0050c2490048",
            ef31_name: "azinphos-methyl",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "azoxystrobin",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("131860-33-8"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9a8e-0050c2490048",
            ef31_name: "azoxystrobin",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "barite",
        compartment: Compartment::WaterSea,
        canonical_cas: Some("7727-43-7"),
        target: ExtendedTarget {
            ef31_uuid: "2265c073-5b72-4cee-9d1d-6ec71aa59d61",
            ef31_name: "barium sulphate",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "barium",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("7440-39-3"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a800-0050c2490048",
            ef31_name: "barium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "barium",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("7440-39-3"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a802-0050c2490048",
            ef31_name: "barium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "barium",
        compartment: Compartment::AirNonUrban,
        canonical_cas: Some("7440-39-3"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a803-0050c2490048",
            ef31_name: "barium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "barium",
        compartment: Compartment::AirLongTerm,
        canonical_cas: Some("7440-39-3"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a801-0050c2490048",
            ef31_name: "barium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "barium",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("7440-39-3"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a804-0050c2490048",
            ef31_name: "barium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "barium",
        compartment: Compartment::WaterSea,
        canonical_cas: Some("7440-39-3"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-96ca-0050c2490048",
            ef31_name: "barium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "barium",
        compartment: Compartment::WaterUnspecified,
        canonical_cas: Some("7440-39-3"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a806-0050c2490048",
            ef31_name: "barium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "barium",
        compartment: Compartment::WaterLongTerm,
        canonical_cas: Some("7440-39-3"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a805-0050c2490048",
            ef31_name: "barium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "barium",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("7440-39-3"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a7fe-0050c2490048",
            ef31_name: "barium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "barium",
        compartment: Compartment::SoilNonAgricultural,
        canonical_cas: Some("7440-39-3"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a807-0050c2490048",
            ef31_name: "barium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "barium",
        compartment: Compartment::SoilUnspecified,
        canonical_cas: Some("7440-39-3"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a7ff-0050c2490048",
            ef31_name: "barium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "benomyl",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("17804-35-2"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-978e-0050c2490048",
            ef31_name: "benomyl",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "benomyl",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("17804-35-2"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a9ee-0050c2490048",
            ef31_name: "benomyl",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "benomyl",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("17804-35-2"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-978c-0050c2490048",
            ef31_name: "benomyl",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "bensulfuron methyl ester",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("83055-99-6"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-91aa-0050c2490048",
            ef31_name: "londax",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "bentazone",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("25057-89-0"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a9f3-0050c2490048",
            ef31_name: "bentazone",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "benzaldehyde",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("100-52-7"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-91f7-0050c2490048",
            ef31_name: "benzaldehyde",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "benzaldehyde",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("100-52-7"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-91f9-0050c2490048",
            ef31_name: "benzaldehyde",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "benzaldehyde",
        compartment: Compartment::AirNonUrban,
        canonical_cas: Some("100-52-7"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-91fa-0050c2490048",
            ef31_name: "benzaldehyde",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "benzene",
        compartment: Compartment::AirStratosphere,
        canonical_cas: Some("71-43-2"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9206-0050c2490048",
            ef31_name: "benzene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "benzene",
        compartment: Compartment::WaterSea,
        canonical_cas: Some("71-43-2"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9ccb-0050c2490048",
            ef31_name: "benzene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "benzene",
        compartment: Compartment::WaterUnspecified,
        canonical_cas: Some("71-43-2"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9cc9-0050c2490048",
            ef31_name: "benzene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "benzene, 1,2,4-trimethyl-",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("95-63-6"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9cdb-0050c2490048",
            ef31_name: "1,2,4-trimethylbenzene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "benzene, 1,2-dichloro-",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("95-50-1"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9bc9-0050c2490048",
            ef31_name: "1,2-dichlorobenzene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "benzene, 1,2-dichloro-",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("95-50-1"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9bcb-0050c2490048",
            ef31_name: "1,2-dichlorobenzene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "benzene, 1,2-dichloro-",
        compartment: Compartment::WaterUnspecified,
        canonical_cas: Some("95-50-1"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9bcd-0050c2490048",
            ef31_name: "1,2-dichlorobenzene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "benzene, 1-methyl-2-nitro-",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("88-72-2"),
        target: ExtendedTarget {
            ef31_uuid: "032e4a55-0321-4eb6-8639-898465746de4",
            ef31_name: "2-nitrotoluene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "benzene, chloro-",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("108-90-7"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a2e0-0050c2490048",
            ef31_name: "chlorobenzene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "benzene, chloro-",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("108-90-7"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a2e4-0050c2490048",
            ef31_name: "chlorobenzene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "benzene, chloro-",
        compartment: Compartment::WaterUnspecified,
        canonical_cas: Some("108-90-7"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a2e6-0050c2490048",
            ef31_name: "chlorobenzene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "benzene, chloro-",
        compartment: Compartment::WaterLongTerm,
        canonical_cas: Some("108-90-7"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a2e5-0050c2490048",
            ef31_name: "chlorobenzene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "benzene, dichloro-",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("25321-22-6"),
        target: ExtendedTarget {
            ef31_uuid: "5816d9eb-5546-48dc-8f68-5d485e37d3a1",
            ef31_name: "dichlorobenzene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "benzene, ethyl-",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("100-41-4"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a2eb-0050c2490048",
            ef31_name: "ethyl benzene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "benzene, ethyl-",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("100-41-4"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a2ed-0050c2490048",
            ef31_name: "ethyl benzene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "benzene, ethyl-",
        compartment: Compartment::AirNonUrban,
        canonical_cas: Some("100-41-4"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a2ee-0050c2490048",
            ef31_name: "ethyl benzene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "benzene, ethyl-",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("100-41-4"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a2ef-0050c2490048",
            ef31_name: "ethyl benzene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "benzene, ethyl-",
        compartment: Compartment::WaterSea,
        canonical_cas: Some("100-41-4"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-a2f8-0050c2490048",
            ef31_name: "ethyl benzene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "benzene, ethyl-",
        compartment: Compartment::WaterUnspecified,
        canonical_cas: Some("100-41-4"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-a2f6-0050c2490048",
            ef31_name: "ethyl benzene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "benzene, hexachloro-",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("118-74-1"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-a2fb-0050c2490048",
            ef31_name: "hexachlorobenzene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "benzene, hexachloro-",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("118-74-1"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-a2fd-0050c2490048",
            ef31_name: "hexachlorobenzene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "benzene, hexachloro-",
        compartment: Compartment::AirNonUrban,
        canonical_cas: Some("118-74-1"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-a2fe-0050c2490048",
            ef31_name: "hexachlorobenzene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "benzene, hexachloro-",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("118-74-1"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-a2ff-0050c2490048",
            ef31_name: "hexachlorobenzene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "benzene, hexachloro-",
        compartment: Compartment::WaterUnspecified,
        canonical_cas: Some("118-74-1"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a2ba-0050c2490048",
            ef31_name: "hexachlorobenzene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "benzene, pentachloro-",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("608-93-5"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a29a-0050c2490048",
            ef31_name: "pentachlorobenzene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "benzene, pentachloro-",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("608-93-5"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a29c-0050c2490048",
            ef31_name: "pentachlorobenzene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "benzene, pentachloro-",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("608-93-5"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a29e-0050c2490048",
            ef31_name: "pentachlorobenzene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "benzene, pentachloro-",
        compartment: Compartment::WaterUnspecified,
        canonical_cas: Some("608-93-5"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a2a0-0050c2490048",
            ef31_name: "pentachlorobenzene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "benzene, pentachloronitro-",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("82-68-8"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a2cf-0050c2490048",
            ef31_name: "pentachloronitrobenzene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "benzo(a)anthracene",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("56-55-3"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a2b0-0050c2490048",
            ef31_name: "benzo[a]anthracene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "benzo(a)anthracene",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("56-55-3"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a2b4-0050c2490048",
            ef31_name: "benzo[a]anthracene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "benzo(a)anthracene",
        compartment: Compartment::WaterSea,
        canonical_cas: Some("56-55-3"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a2b8-0050c2490048",
            ef31_name: "benzo[a]anthracene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "benzo(a)pyrene",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("50-32-8"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9221-0050c2490048",
            ef31_name: "benzo[a]pyrene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "benzo(a)pyrene",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("50-32-8"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9223-0050c2490048",
            ef31_name: "benzo[a]pyrene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "benzo(a)pyrene",
        compartment: Compartment::AirNonUrban,
        canonical_cas: Some("50-32-8"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9224-0050c2490048",
            ef31_name: "benzo[a]pyrene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "benzo(a)pyrene",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("50-32-8"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9225-0050c2490048",
            ef31_name: "benzo[a]pyrene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "benzo(a)pyrene",
        compartment: Compartment::WaterUnspecified,
        canonical_cas: Some("50-32-8"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9227-0050c2490048",
            ef31_name: "benzo[a]pyrene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "benzo(k)fluoranthene",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("207-08-9"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-94a1-0050c2490048",
            ef31_name: "benzo[k]fluoranthene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "benzo(k)fluoranthene",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("207-08-9"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-94a5-0050c2490048",
            ef31_name: "benzo[k]fluoranthene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "benzo(k)fluoranthene",
        compartment: Compartment::WaterSea,
        canonical_cas: Some("207-08-9"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-94a9-0050c2490048",
            ef31_name: "benzo[k]fluoranthene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "benzyl alcohol",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("100-51-6"),
        target: ExtendedTarget {
            ef31_uuid: "8ce8b2f0-f0ca-4409-9f4a-5b204132953a",
            ef31_name: "benzyl alcohol",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "beryllium",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("7440-41-7"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9d8b-0050c2490048",
            ef31_name: "beryllium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "beryllium",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("7440-41-7"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9d8d-0050c2490048",
            ef31_name: "beryllium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "beryllium",
        compartment: Compartment::AirNonUrban,
        canonical_cas: Some("7440-41-7"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9d8e-0050c2490048",
            ef31_name: "beryllium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "beryllium",
        compartment: Compartment::AirLongTerm,
        canonical_cas: Some("7440-41-7"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9d8c-0050c2490048",
            ef31_name: "beryllium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "beryllium",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("7440-41-7"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a78f-0050c2490048",
            ef31_name: "beryllium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "beryllium",
        compartment: Compartment::WaterSea,
        canonical_cas: Some("7440-41-7"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a793-0050c2490048",
            ef31_name: "beryllium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "beryllium",
        compartment: Compartment::WaterUnspecified,
        canonical_cas: Some("7440-41-7"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a791-0050c2490048",
            ef31_name: "beryllium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "beryllium",
        compartment: Compartment::WaterLongTerm,
        canonical_cas: Some("7440-41-7"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a790-0050c2490048",
            ef31_name: "beryllium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "beryllium",
        compartment: Compartment::SoilNonAgricultural,
        canonical_cas: Some("7440-41-7"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a792-0050c2490048",
            ef31_name: "beryllium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "bifenox",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("42576-02-3"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-b130-0050c2490048",
            ef31_name: "bifenox",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "bifenthrin",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("82657-04-3"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9232-0050c2490048",
            ef31_name: "bifenthrin",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "biphenyl",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("92-52-4"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9bd1-0050c2490048",
            ef31_name: "biphenyl",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "bitertanol",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("55179-31-2"),
        target: ExtendedTarget {
            ef31_uuid: "50284652-846d-4ddf-9548-9d992469a13e",
            ef31_name: "β-([1,1'-biphenyl]-4-yloxy)-α-tert-butyl-1H-1,2,4-triazol-1-ethanol",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "boric acid",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("10043-35-3"),
        target: ExtendedTarget {
            ef31_uuid: "f66e5500-77f8-468a-973c-54248ef0b40c",
            ef31_name: "Boric acid",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "boron",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("7440-42-8"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-a0f7-0050c2490048",
            ef31_name: "boron",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "boron",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("7440-42-8"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-a0f9-0050c2490048",
            ef31_name: "boron",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "boron",
        compartment: Compartment::AirNonUrban,
        canonical_cas: Some("7440-42-8"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-a0fa-0050c2490048",
            ef31_name: "boron",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "boron",
        compartment: Compartment::AirLongTerm,
        canonical_cas: Some("7440-42-8"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-a0f8-0050c2490048",
            ef31_name: "boron",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "boron",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("7440-42-8"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-a0fb-0050c2490048",
            ef31_name: "boron",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "boron",
        compartment: Compartment::WaterSea,
        canonical_cas: Some("7440-42-8"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-a0fe-0050c2490048",
            ef31_name: "boron",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "boron",
        compartment: Compartment::WaterUnspecified,
        canonical_cas: Some("7440-42-8"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-a0fd-0050c2490048",
            ef31_name: "boron",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "boron",
        compartment: Compartment::WaterLongTerm,
        canonical_cas: Some("7440-42-8"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-a0fc-0050c2490048",
            ef31_name: "boron",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "boron",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("7440-42-8"),
        target: ExtendedTarget {
            ef31_uuid: "29059f1d-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "boron",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "boron",
        compartment: Compartment::SoilNonAgricultural,
        canonical_cas: Some("7440-42-8"),
        target: ExtendedTarget {
            ef31_uuid: "29059f1f-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "boron",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "boron",
        compartment: Compartment::SoilUnspecified,
        canonical_cas: Some("7440-42-8"),
        target: ExtendedTarget {
            ef31_uuid: "29059f20-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "boron",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "boron",
        compartment: Compartment::ResourceGround,
        canonical_cas: Some("7440-42-8"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-ae95-0050c2490048",
            ef31_name: "boron",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "bromate",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("15541-45-4"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-a0ff-0050c2490048",
            ef31_name: "bromate",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "bromate",
        compartment: Compartment::WaterUnspecified,
        canonical_cas: Some("15541-45-4"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-8ddf-0050c2490048",
            ef31_name: "bromate",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "bromide",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("24959-67-9"),
        target: ExtendedTarget {
            ef31_uuid: "3e4cdb4a-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "bromide",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "bromide",
        compartment: Compartment::SoilNonAgricultural,
        canonical_cas: Some("24959-67-9"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-931a-0050c2490048",
            ef31_name: "bromide",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "bromine",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("7726-95-6"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-8de0-0050c2490048",
            ef31_name: "bromine",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "bromine",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("7726-95-6"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-8de2-0050c2490048",
            ef31_name: "bromine",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "bromine",
        compartment: Compartment::AirNonUrban,
        canonical_cas: Some("7726-95-6"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-8de3-0050c2490048",
            ef31_name: "bromine",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "bromine",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("7726-95-6"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-8de4-0050c2490048",
            ef31_name: "bromine",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "bromine",
        compartment: Compartment::WaterSea,
        canonical_cas: Some("7726-95-6"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-8de7-0050c2490048",
            ef31_name: "bromine",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "bromine",
        compartment: Compartment::WaterUnspecified,
        canonical_cas: Some("7726-95-6"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-8de6-0050c2490048",
            ef31_name: "bromine",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "bromine",
        compartment: Compartment::WaterLongTerm,
        canonical_cas: Some("7726-95-6"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-8de5-0050c2490048",
            ef31_name: "bromine",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "bromine",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("7726-95-6"),
        target: ExtendedTarget {
            ef31_uuid: "2905ed34-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "bromine",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "bromine",
        compartment: Compartment::SoilUnspecified,
        canonical_cas: Some("7726-95-6"),
        target: ExtendedTarget {
            ef31_uuid: "2905ed37-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "bromine",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "bromoxynil",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("1689-84-5"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-b09e-0050c2490048",
            ef31_name: "bromoxynil",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "bromuconazole",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("116255-48-2"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-b1a2-0050c2490048",
            ef31_name: "bromuconazole",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "bupirimate",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("41483-43-6"),
        target: ExtendedTarget {
            ef31_uuid: "bbf674e3-25c7-4a70-aaa1-44ec595e1a96",
            ef31_name: "5-butyl-2-ethylamino-6-methylpyrimidin-4-yldimethylsulphamate",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "buprofezin",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("69327-76-0"),
        target: ExtendedTarget {
            ef31_uuid: "afc27706-328f-4ff0-8b52-d877d4174361",
            ef31_name: "buprofezin",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "butadiene",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("106-99-0"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-98e7-0050c2490048",
            ef31_name: "butadiene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "butadiene",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("106-99-0"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-98e9-0050c2490048",
            ef31_name: "butadiene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "butadiene",
        compartment: Compartment::AirNonUrban,
        canonical_cas: Some("106-99-0"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-98ea-0050c2490048",
            ef31_name: "butadiene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "butadiene",
        compartment: Compartment::AirStratosphere,
        canonical_cas: Some("106-99-0"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-98eb-0050c2490048",
            ef31_name: "butadiene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "butadiene, hexachloro-",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("87-68-3"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9b11-0050c2490048",
            ef31_name: "hexachlorobutadiene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "butadiene, hexachloro-",
        compartment: Compartment::WaterUnspecified,
        canonical_cas: Some("87-68-3"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9b13-0050c2490048",
            ef31_name: "hexachlorobutadiene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "butane",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("106-97-8"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-94c2-0050c2490048",
            ef31_name: "n-butane",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "butane",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("106-97-8"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-94c4-0050c2490048",
            ef31_name: "n-butane",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "butane",
        compartment: Compartment::AirNonUrban,
        canonical_cas: Some("106-97-8"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-94c5-0050c2490048",
            ef31_name: "n-butane",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "butane, perfluorocyclo-, pfc-318",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("115-25-3"),
        target: ExtendedTarget {
            ef31_uuid: "a19c0c30-e251-11e6-bf01-fe55135034f3",
            ef31_name: "PFC-318",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "butene",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("25167-67-3"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9b16-0050c2490048",
            ef31_name: "butene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "butene",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("25167-67-3"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9b18-0050c2490048",
            ef31_name: "butene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "butene",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("25167-67-3"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9b1b-0050c2490048",
            ef31_name: "butene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "butyl acetate",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("123-86-4"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-97df-0050c2490048",
            ef31_name: "n-butyl-acetate",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "butyl acetate",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("123-86-4"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-97e3-0050c2490048",
            ef31_name: "n-butyl-acetate",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "butyrolactone",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("96-48-0"),
        target: ExtendedTarget {
            ef31_uuid: "68835ece-e71a-45cf-94c4-4cce0c3c97fb",
            ef31_name: "γ-butyrolactone",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "butyrolactone",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("96-48-0"),
        target: ExtendedTarget {
            ef31_uuid: "8e6b16e4-12df-438c-815e-764e8c119df1",
            ef31_name: "γ-butyrolactone",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "butyrolactone",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("96-48-0"),
        target: ExtendedTarget {
            ef31_uuid: "a59c2637-c8f6-421e-9e18-caaafce31960",
            ef31_name: "γ-butyrolactone",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "cadmium",
        compartment: Compartment::AirStratosphere,
        canonical_cas: Some("7440-43-9"),
        target: ExtendedTarget {
            ef31_uuid: "29059f21-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "cadmium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "cadmium",
        compartment: Compartment::AirLongTerm,
        canonical_cas: Some("7440-43-9"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a28d-0050c2490048",
            ef31_name: "cadmium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "cadmium",
        compartment: Compartment::WaterSea,
        canonical_cas: Some("7440-43-9"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a294-0050c2490048",
            ef31_name: "cadmium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "cadmium",
        compartment: Compartment::WaterUnspecified,
        canonical_cas: Some("7440-43-9"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a292-0050c2490048",
            ef31_name: "cadmium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "cadmium",
        compartment: Compartment::WaterLongTerm,
        canonical_cas: Some("7440-43-9"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a291-0050c2490048",
            ef31_name: "cadmium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "cadmium",
        compartment: Compartment::SoilNonAgricultural,
        canonical_cas: Some("7440-43-9"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a293-0050c2490048",
            ef31_name: "cadmium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "cadmium",
        compartment: Compartment::SoilUnspecified,
        canonical_cas: Some("7440-43-9"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9673-0050c2490048",
            ef31_name: "cadmium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "calcium",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("7440-70-2"),
        target: ExtendedTarget {
            ef31_uuid: "2905c62d-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "calcium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "calcium",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("7440-70-2"),
        target: ExtendedTarget {
            ef31_uuid: "2905c632-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "calcium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "calcium",
        compartment: Compartment::AirNonUrban,
        canonical_cas: Some("7440-70-2"),
        target: ExtendedTarget {
            ef31_uuid: "2905c630-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "calcium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "calcium",
        compartment: Compartment::AirLongTerm,
        canonical_cas: Some("7440-70-2"),
        target: ExtendedTarget {
            ef31_uuid: "2905c62e-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "calcium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "calcium",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("7440-70-2"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a296-0050c2490048",
            ef31_name: "calcium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "calcium",
        compartment: Compartment::WaterSea,
        canonical_cas: Some("7440-70-2"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9234-0050c2490048",
            ef31_name: "calcium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "calcium",
        compartment: Compartment::WaterUnspecified,
        canonical_cas: Some("7440-70-2"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9233-0050c2490048",
            ef31_name: "calcium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "calcium",
        compartment: Compartment::WaterLongTerm,
        canonical_cas: Some("7440-70-2"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a297-0050c2490048",
            ef31_name: "calcium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "calcium",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("7440-70-2"),
        target: ExtendedTarget {
            ef31_uuid: "2905c62c-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "calcium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "calcium",
        compartment: Compartment::SoilNonAgricultural,
        canonical_cas: Some("7440-70-2"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-a307-0050c2490048",
            ef31_name: "calcium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "calcium",
        compartment: Compartment::SoilUnspecified,
        canonical_cas: Some("7440-70-2"),
        target: ExtendedTarget {
            ef31_uuid: "2905c631-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "calcium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "caprolactam",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("105-60-2"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-9fcf-0050c2490048",
            ef31_name: "caprolactam",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "carbaryl",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("63-25-2"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-aa6e-0050c2490048",
            ef31_name: "carbaryl",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "carbendazim",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("10605-21-7"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a812-0050c2490048",
            ef31_name: "carbendazim",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "carbetamide",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("16118-49-3"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-98a2-0050c2490048",
            ef31_name: "carbetamide",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "carbofuran",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("1563-66-2"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9238-0050c2490048",
            ef31_name: "carbofuran",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "carbon-14",
        compartment: Compartment::WaterUnspecified,
        canonical_cas: Some("14762-75-5"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-925d-0050c2490048",
            ef31_name: "carbon-14",
            target_unit: "kBq",
        },
    },
    ExtendedNameEntry {
        name_key: "carboxin",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("5234-68-4"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-975d-0050c2490048",
            ef31_name: "carboxin",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "carfentrazone-ethyl",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("128639-02-1"),
        target: ExtendedTarget {
            ef31_uuid: "6707f57c-9a1c-4809-91bf-c3fc3eaf5288",
            ef31_name: "carfentrazone-ethyl",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "cerium",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("7440-45-1"),
        target: ExtendedTarget {
            ef31_uuid: "e8b8a559-cc1b-402f-89e2-36436d718707",
            ef31_name: "cerium(3+)",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "cesium",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("7440-46-2"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9b27-0050c2490048",
            ef31_name: "cesium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "cesium",
        compartment: Compartment::WaterSea,
        canonical_cas: Some("7440-46-2"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9b2a-0050c2490048",
            ef31_name: "cesium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "cesium-134",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("13967-70-9"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9b2c-0050c2490048",
            ef31_name: "cesium-134",
            target_unit: "kBq",
        },
    },
    ExtendedNameEntry {
        name_key: "cesium-134",
        compartment: Compartment::AirNonUrban,
        canonical_cas: Some("13967-70-9"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9b2f-0050c2490048",
            ef31_name: "cesium-134",
            target_unit: "kBq",
        },
    },
    ExtendedNameEntry {
        name_key: "cesium-134",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("13967-70-9"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9b30-0050c2490048",
            ef31_name: "cesium-134",
            target_unit: "kBq",
        },
    },
    ExtendedNameEntry {
        name_key: "cesium-134",
        compartment: Compartment::WaterSea,
        canonical_cas: Some("13967-70-9"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9b33-0050c2490048",
            ef31_name: "cesium-134",
            target_unit: "kBq",
        },
    },
    ExtendedNameEntry {
        name_key: "cesium-134",
        compartment: Compartment::WaterUnspecified,
        canonical_cas: Some("13967-70-9"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9b32-0050c2490048",
            ef31_name: "cesium-134",
            target_unit: "kBq",
        },
    },
    ExtendedNameEntry {
        name_key: "cesium-137",
        compartment: Compartment::AirNonUrban,
        canonical_cas: Some("10045-97-3"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9b3a-0050c2490048",
            ef31_name: "cesium-137",
            target_unit: "kBq",
        },
    },
    ExtendedNameEntry {
        name_key: "cesium-137",
        compartment: Compartment::WaterUnspecified,
        canonical_cas: Some("10045-97-3"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9b3d-0050c2490048",
            ef31_name: "cesium-137",
            target_unit: "kBq",
        },
    },
    ExtendedNameEntry {
        name_key: "chloramine",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("10599-90-3"),
        target: ExtendedTarget {
            ef31_uuid: "12767da0-91a5-41d3-bd80-e0e5bdc0ea31",
            ef31_name: "chloramide",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "chloramine",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("10599-90-3"),
        target: ExtendedTarget {
            ef31_uuid: "b58d235e-0da5-4128-8200-2298b9b18a6d",
            ef31_name: "chloramide",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "chlorate",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("14866-68-3"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9b3f-0050c2490048",
            ef31_name: "chlorate",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "chlorate",
        compartment: Compartment::WaterUnspecified,
        canonical_cas: Some("14866-68-3"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9263-0050c2490048",
            ef31_name: "chlorate",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "chloridazon",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("1698-60-8"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-90a1-0050c2490048",
            ef31_name: "chloridazon",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "chloride",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("16887-00-6"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9444-0050c2490048",
            ef31_name: "chloride",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "chloride",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("16887-00-6"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9508-0050c2490048",
            ef31_name: "chloride",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "chloride",
        compartment: Compartment::WaterSea,
        canonical_cas: Some("16887-00-6"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-aa2f-0050c2490048",
            ef31_name: "chloride",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "chloride",
        compartment: Compartment::WaterUnspecified,
        canonical_cas: Some("16887-00-6"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-950a-0050c2490048",
            ef31_name: "chloride",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "chloride",
        compartment: Compartment::WaterLongTerm,
        canonical_cas: Some("16887-00-6"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9509-0050c2490048",
            ef31_name: "chloride",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "chloride",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("16887-00-6"),
        target: ExtendedTarget {
            ef31_uuid: "3e4c8d3d-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "chloride",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "chloride",
        compartment: Compartment::SoilNonAgricultural,
        canonical_cas: Some("16887-00-6"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a959-0050c2490048",
            ef31_name: "chloride",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "chloride",
        compartment: Compartment::SoilUnspecified,
        canonical_cas: Some("16887-00-6"),
        target: ExtendedTarget {
            ef31_uuid: "3e4c8d3f-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "chloride",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "chlorine",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("7782-50-5"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9b45-0050c2490048",
            ef31_name: "chlorine",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "chlorine",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("7782-50-5"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9b47-0050c2490048",
            ef31_name: "chlorine",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "chlorine",
        compartment: Compartment::AirNonUrban,
        canonical_cas: Some("7782-50-5"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9b48-0050c2490048",
            ef31_name: "chlorine",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "chlorine",
        compartment: Compartment::AirLongTerm,
        canonical_cas: Some("7782-50-5"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9b46-0050c2490048",
            ef31_name: "chlorine",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "chlorine",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("7782-50-5"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9b49-0050c2490048",
            ef31_name: "chlorine",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "chlorine",
        compartment: Compartment::WaterUnspecified,
        canonical_cas: Some("7782-50-5"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9b4b-0050c2490048",
            ef31_name: "chlorine",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "chlorine",
        compartment: Compartment::SoilNonAgricultural,
        canonical_cas: Some("7782-50-5"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-b143-0050c2490048",
            ef31_name: "chlorine",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "chlorine",
        compartment: Compartment::SoilUnspecified,
        canonical_cas: Some("7782-50-5"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9b44-0050c2490048",
            ef31_name: "chlorine",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "chlorine dioxide",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("10049-04-4"),
        target: ExtendedTarget {
            ef31_uuid: "c378beea-5bf3-4385-a602-fbc79ac93204",
            ef31_name: "chlorine dioxide",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "chloroacetic acid",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("79-11-8"),
        target: ExtendedTarget {
            ef31_uuid: "c5891744-aa6b-448f-8cfc-661e757a4f60",
            ef31_name: "chloroacetic acid",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "chloroacetic acid",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("79-11-8"),
        target: ExtendedTarget {
            ef31_uuid: "d00f228e-f157-4c8d-87fe-f785723f6128",
            ef31_name: "chloroacetic acid",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "chloroacetyl chloride",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("79-04-9"),
        target: ExtendedTarget {
            ef31_uuid: "d7836a50-0ae6-4443-8350-52cfb935e3ea",
            ef31_name: "chloroacetyl chloride",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "chloroform",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("67-66-3"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-af00-0050c2490048",
            ef31_name: "chloroform",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "chloroform",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("67-66-3"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-af02-0050c2490048",
            ef31_name: "chloroform",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "chloroform",
        compartment: Compartment::AirNonUrban,
        canonical_cas: Some("67-66-3"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9642-0050c2490048",
            ef31_name: "chloroform",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "chloroform",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("67-66-3"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9643-0050c2490048",
            ef31_name: "chloroform",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "chloroform",
        compartment: Compartment::WaterUnspecified,
        canonical_cas: Some("67-66-3"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9645-0050c2490048",
            ef31_name: "chloroform",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "chlorosilane, trimethyl-",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("75-77-4"),
        target: ExtendedTarget {
            ef31_uuid: "d569e915-a72b-4ddb-93a7-7843324ed4d4",
            ef31_name: "chlorosilane, trimethyl-",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "chlorosilane, trimethyl-",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("75-77-4"),
        target: ExtendedTarget {
            ef31_uuid: "61da7b3d-f0a1-4600-8079-83551b71e423",
            ef31_name: "Chlorosilane, trimethyl-",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "chlorosilane, trimethyl-",
        compartment: Compartment::AirLongTerm,
        canonical_cas: Some("75-77-4"),
        target: ExtendedTarget {
            ef31_uuid: "7ba77124-a0e2-4c8d-9f77-cc8d83c5916e",
            ef31_name: "Chlorosilane, trimethyl-",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "chlorosulfonic acid",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("7790-94-5"),
        target: ExtendedTarget {
            ef31_uuid: "457356e4-1d42-4bbc-ac66-cf9274711920",
            ef31_name: "chlorosulphuric acid",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "chlorosulfonic acid",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("7790-94-5"),
        target: ExtendedTarget {
            ef31_uuid: "091d05f6-f902-425a-a56f-cbc6392418d5",
            ef31_name: "chlorosulphuric acid",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "chlorothalonil",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("1897-45-6"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-920e-0050c2490048",
            ef31_name: "chlorothalonil",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "chlorpyrifos",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("2921-88-2"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9273-0050c2490048",
            ef31_name: "chlorpyrifos",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "chlorpyrifos methyl",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("5598-13-0"),
        target: ExtendedTarget {
            ef31_uuid: "fd009330-fb96-4fa4-a68b-60750db4707a",
            ef31_name: "chlorpyrifos-methyl",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "chlorsulfuron",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("64902-72-3"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9dab-0050c2490048",
            ef31_name: "chlorsulfuron",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "chlortoluron",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("15545-48-9"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9ac8-0050c2490048",
            ef31_name: "chlortoluron",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "choline chloride",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("67-48-1"),
        target: ExtendedTarget {
            ef31_uuid: "4c97ead3-db45-422d-ab51-66601b9b1ee0",
            ef31_name: "choline chloride",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "chromium",
        compartment: Compartment::AirStratosphere,
        canonical_cas: Some("7440-47-3"),
        target: ExtendedTarget {
            ef31_uuid: "29059f2a-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "chromium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "chromium",
        compartment: Compartment::WaterSea,
        canonical_cas: Some("7440-47-3"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9f77-0050c2490048",
            ef31_name: "chromium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "chromium",
        compartment: Compartment::WaterUnspecified,
        canonical_cas: Some("7440-47-3"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9f75-0050c2490048",
            ef31_name: "chromium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "chromium",
        compartment: Compartment::SoilNonAgricultural,
        canonical_cas: Some("7440-47-3"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9f76-0050c2490048",
            ef31_name: "chromium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "chromium",
        compartment: Compartment::SoilUnspecified,
        canonical_cas: Some("7440-47-3"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9acb-0050c2490048",
            ef31_name: "chromium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "chromium iii",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("16065-83-1"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9f7b-0050c2490048",
            ef31_name: "chromium (iii)",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "chromium iii",
        compartment: Compartment::WaterUnspecified,
        canonical_cas: Some("16065-83-1"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-8fd2-0050c2490048",
            ef31_name: "chromium (iii)",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "chromium vi",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("18540-29-9"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-950b-0050c2490048",
            ef31_name: "chromium (vi)",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "chromium vi",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("18540-29-9"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a70c-0050c2490048",
            ef31_name: "chromium (vi)",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "chromium vi",
        compartment: Compartment::AirNonUrban,
        canonical_cas: Some("18540-29-9"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a70d-0050c2490048",
            ef31_name: "chromium (vi)",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "chromium vi",
        compartment: Compartment::AirLongTerm,
        canonical_cas: Some("18540-29-9"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a70b-0050c2490048",
            ef31_name: "chromium (vi)",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "chromium vi",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("18540-29-9"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-8fd7-0050c2490048",
            ef31_name: "chromium (vi)",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "chromium vi",
        compartment: Compartment::WaterSea,
        canonical_cas: Some("18540-29-9"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9c1f-0050c2490048",
            ef31_name: "chromium (vi)",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "chromium vi",
        compartment: Compartment::WaterUnspecified,
        canonical_cas: Some("18540-29-9"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9c1d-0050c2490048",
            ef31_name: "chromium (vi)",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "chromium vi",
        compartment: Compartment::WaterLongTerm,
        canonical_cas: Some("18540-29-9"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-8fd8-0050c2490048",
            ef31_name: "chromium (vi)",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "chromium vi",
        compartment: Compartment::SoilUnspecified,
        canonical_cas: Some("18540-29-9"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-8fd6-0050c2490048",
            ef31_name: "chromium (vi)",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "chrysene",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("218-01-9"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a7b1-0050c2490048",
            ef31_name: "chrysene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "chrysene",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("218-01-9"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a7b5-0050c2490048",
            ef31_name: "chrysene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "chrysene",
        compartment: Compartment::WaterSea,
        canonical_cas: Some("218-01-9"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a7b9-0050c2490048",
            ef31_name: "chrysene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "clethodim",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("99129-21-2"),
        target: ExtendedTarget {
            ef31_uuid: "a80a2e62-3aa3-4efd-8071-5ee9a75d6ccf",
            ef31_name: "clethodim",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "clodinafop-propargyl",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("105512-06-9"),
        target: ExtendedTarget {
            ef31_uuid: "71e3e774-b14c-40a2-980c-079e8a9da900",
            ef31_name: "clodinafop-propargyl",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "clomazone",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("81777-89-1"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9277-0050c2490048",
            ef31_name: "clomazone",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "clopyralid",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("1702-17-6"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-927a-0050c2490048",
            ef31_name: "clopyralid",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "cloquintocet-mexyl",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("99607-70-2"),
        target: ExtendedTarget {
            ef31_uuid: "567b0d1b-8922-4b35-b0cc-4d229082c1f6",
            ef31_name: "cloquintocet-mexyl",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "cobalt",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("7440-48-4"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9283-0050c2490048",
            ef31_name: "cobalt",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "cobalt",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("7440-48-4"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9285-0050c2490048",
            ef31_name: "cobalt",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "cobalt",
        compartment: Compartment::AirNonUrban,
        canonical_cas: Some("7440-48-4"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a4ed-0050c2490048",
            ef31_name: "cobalt",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "cobalt",
        compartment: Compartment::AirLongTerm,
        canonical_cas: Some("7440-48-4"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9284-0050c2490048",
            ef31_name: "cobalt",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "cobalt",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("7440-48-4"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a4ee-0050c2490048",
            ef31_name: "cobalt",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "cobalt",
        compartment: Compartment::WaterSea,
        canonical_cas: Some("7440-48-4"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a4f2-0050c2490048",
            ef31_name: "cobalt",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "cobalt",
        compartment: Compartment::WaterUnspecified,
        canonical_cas: Some("7440-48-4"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a4f0-0050c2490048",
            ef31_name: "cobalt",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "cobalt",
        compartment: Compartment::WaterLongTerm,
        canonical_cas: Some("7440-48-4"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a4ef-0050c2490048",
            ef31_name: "cobalt",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "cobalt",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("7440-48-4"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-a28e-0050c2490048",
            ef31_name: "cobalt",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "cobalt",
        compartment: Compartment::SoilNonAgricultural,
        canonical_cas: Some("7440-48-4"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a4f1-0050c2490048",
            ef31_name: "cobalt",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "cobalt",
        compartment: Compartment::SoilUnspecified,
        canonical_cas: Some("7440-48-4"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9282-0050c2490048",
            ef31_name: "cobalt",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "cobalt",
        compartment: Compartment::ResourceGround,
        canonical_cas: Some("7440-48-4"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a4f3-0050c2490048",
            ef31_name: "cobalt",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "cobalt-58",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("13981-38-9"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a4f7-0050c2490048",
            ef31_name: "cobalt-58",
            target_unit: "kBq",
        },
    },
    ExtendedNameEntry {
        name_key: "cobalt-58",
        compartment: Compartment::AirNonUrban,
        canonical_cas: Some("13981-38-9"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9699-0050c2490048",
            ef31_name: "cobalt-58",
            target_unit: "kBq",
        },
    },
    ExtendedNameEntry {
        name_key: "cobalt-58",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("13981-38-9"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-969a-0050c2490048",
            ef31_name: "cobalt-58",
            target_unit: "kBq",
        },
    },
    ExtendedNameEntry {
        name_key: "cobalt-58",
        compartment: Compartment::WaterUnspecified,
        canonical_cas: Some("13981-38-9"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-969c-0050c2490048",
            ef31_name: "cobalt-58",
            target_unit: "kBq",
        },
    },
    ExtendedNameEntry {
        name_key: "cobalt-60",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("10198-40-0"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-969e-0050c2490048",
            ef31_name: "cobalt-60",
            target_unit: "kBq",
        },
    },
    ExtendedNameEntry {
        name_key: "cobalt-60",
        compartment: Compartment::AirNonUrban,
        canonical_cas: Some("10198-40-0"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-96a1-0050c2490048",
            ef31_name: "cobalt-60",
            target_unit: "kBq",
        },
    },
    ExtendedNameEntry {
        name_key: "cobalt-60",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("10198-40-0"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a79a-0050c2490048",
            ef31_name: "cobalt-60",
            target_unit: "kBq",
        },
    },
    ExtendedNameEntry {
        name_key: "cobalt-60",
        compartment: Compartment::WaterSea,
        canonical_cas: Some("10198-40-0"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a79d-0050c2490048",
            ef31_name: "cobalt-60",
            target_unit: "kBq",
        },
    },
    ExtendedNameEntry {
        name_key: "cobalt-60",
        compartment: Compartment::WaterUnspecified,
        canonical_cas: Some("10198-40-0"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a79c-0050c2490048",
            ef31_name: "cobalt-60",
            target_unit: "kBq",
        },
    },
    ExtendedNameEntry {
        name_key: "copper",
        compartment: Compartment::AirStratosphere,
        canonical_cas: Some("7440-50-8"),
        target: ExtendedTarget {
            ef31_uuid: "29059f2c-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "copper",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "copper",
        compartment: Compartment::AirLongTerm,
        canonical_cas: Some("7440-50-8"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a7a1-0050c2490048",
            ef31_name: "copper",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "copper",
        compartment: Compartment::WaterSea,
        canonical_cas: Some("7440-50-8"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-96d1-0050c2490048",
            ef31_name: "copper",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "copper",
        compartment: Compartment::WaterUnspecified,
        canonical_cas: Some("7440-50-8"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-96cf-0050c2490048",
            ef31_name: "copper",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "copper",
        compartment: Compartment::WaterLongTerm,
        canonical_cas: Some("7440-50-8"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-96ce-0050c2490048",
            ef31_name: "copper",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "copper",
        compartment: Compartment::SoilNonAgricultural,
        canonical_cas: Some("7440-50-8"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-96d0-0050c2490048",
            ef31_name: "copper",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "copper",
        compartment: Compartment::SoilUnspecified,
        canonical_cas: Some("7440-50-8"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a79f-0050c2490048",
            ef31_name: "copper",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "cresol",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("1319-77-3"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-8f53-0050c2490048",
            ef31_name: "cresol",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "cresol",
        compartment: Compartment::WaterSea,
        canonical_cas: Some("1319-77-3"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-8f56-0050c2490048",
            ef31_name: "cresol",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "cumene",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("98-82-8"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-a2a2-0050c2490048",
            ef31_name: "cumene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "cumene",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("98-82-8"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-928b-0050c2490048",
            ef31_name: "cumene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "cumene",
        compartment: Compartment::AirNonUrban,
        canonical_cas: Some("98-82-8"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-928c-0050c2490048",
            ef31_name: "cumene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "cumene",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("98-82-8"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-928e-0050c2490048",
            ef31_name: "cumene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "cyanazine",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("21725-46-2"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9894-0050c2490048",
            ef31_name: "cyanazine",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "cyanide",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("57-12-5"),
        target: ExtendedTarget {
            ef31_uuid: "d86c61e4-6555-11dd-ad8b-0800200c9a66",
            ef31_name: "cyanide",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "cyanide",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("57-12-5"),
        target: ExtendedTarget {
            ef31_uuid: "d86c88c0-6555-11dd-ad8b-0800200c9a66",
            ef31_name: "cyanide",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "cyanide",
        compartment: Compartment::AirNonUrban,
        canonical_cas: Some("57-12-5"),
        target: ExtendedTarget {
            ef31_uuid: "d86c61e8-6555-11dd-ad8b-0800200c9a66",
            ef31_name: "cyanide",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "cyanide",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("57-12-5"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a7d8-0050c2490048",
            ef31_name: "cyanide",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "cyanide",
        compartment: Compartment::WaterSea,
        canonical_cas: Some("57-12-5"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a7db-0050c2490048",
            ef31_name: "cyanide",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "cyanide",
        compartment: Compartment::WaterUnspecified,
        canonical_cas: Some("57-12-5"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a7da-0050c2490048",
            ef31_name: "cyanide",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "cyanoacetic acid",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("372-09-8"),
        target: ExtendedTarget {
            ef31_uuid: "349b532c-6a9c-418d-a063-8eadb4d0f3b8",
            ef31_name: "Cyanoacetic acid",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "cyclanilide",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("113136-77-9"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-aec4-0050c2490048",
            ef31_name: "cyclanilide",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "cyclohexane",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("110-82-7"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a7e0-0050c2490048",
            ef31_name: "cyclohexane",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "cyclohexane",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("110-82-7"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a7e2-0050c2490048",
            ef31_name: "cyclohexane",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "cyclohexane",
        compartment: Compartment::AirNonUrban,
        canonical_cas: Some("110-82-7"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a7e3-0050c2490048",
            ef31_name: "cyclohexane",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "cyclohexane",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("110-82-7"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a7e4-0050c2490048",
            ef31_name: "cyclohexane",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "cycloxydim",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("101205-02-1"),
        target: ExtendedTarget {
            ef31_uuid: "e9347753-50dc-4b48-b0ba-0bfc946c0e70",
            ef31_name: "cycloxydim",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "cyfluthrin",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("68359-37-5"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-a03e-0050c2490048",
            ef31_name: "cyfluthrin",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "cymoxanil",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("57966-95-7"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-8cfc-0050c2490048",
            ef31_name: "cymoxanil",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "cypermethrin",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("52315-07-8"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-ad72-0050c2490048",
            ef31_name: "cypermethrin",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "cyproconazole",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("94361-06-5"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-940e-0050c2490048",
            ef31_name: "cyproconazole",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "cyprodinil",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("121552-61-2"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9410-0050c2490048",
            ef31_name: "cyprodinil",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "decane",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("124-18-5"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9808-0050c2490048",
            ef31_name: "decane",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "decane",
        compartment: Compartment::WaterSea,
        canonical_cas: Some("124-18-5"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-980c-0050c2490048",
            ef31_name: "decane",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "decane",
        compartment: Compartment::SoilNonAgricultural,
        canonical_cas: Some("124-18-5"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-980b-0050c2490048",
            ef31_name: "decane",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "deltamethrin",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("52918-63-5"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9389-0050c2490048",
            ef31_name: "deltamethrin",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "deltamethrin",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("52918-63-5"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-938d-0050c2490048",
            ef31_name: "deltamethrin",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "deltamethrin",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("52918-63-5"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-92a1-0050c2490048",
            ef31_name: "deltamethrin",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "diazinon",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("333-41-5"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-af84-0050c2490048",
            ef31_name: "diazinon",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "dibenz(a,h)anthracene",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("53-70-3"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-92b1-0050c2490048",
            ef31_name: "dibenz[a,h]anthracene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "dicamba",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("1918-00-9"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a984-0050c2490048",
            ef31_name: "dicamba",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "dicamba",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("1918-00-9"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a988-0050c2490048",
            ef31_name: "dicamba",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "dicamba",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("1918-00-9"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a982-0050c2490048",
            ef31_name: "dicamba",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "dichlorprop-p",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("15165-67-0"),
        target: ExtendedTarget {
            ef31_uuid: "20cefd2c-4475-4cd2-9fd2-6bebaadb6ba2",
            ef31_name: "Dichlorprop-P",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "diclofop-methyl",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("51338-27-3"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-8e9a-0050c2490048",
            ef31_name: "diclofop-methyl",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "dicofol",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("115-32-2"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-8ea5-0050c2490048",
            ef31_name: "dicofol",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "dicrotophos",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("141-66-2"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-b125-0050c2490048",
            ef31_name: "Bidrin",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "diethyl ether",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("60-29-7"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a445-0050c2490048",
            ef31_name: "diethyl ether",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "diethylamine",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("109-89-7"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a40f-0050c2490048",
            ef31_name: "diethylamine",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "diethylamine",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("109-89-7"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-92d6-0050c2490048",
            ef31_name: "diethylamine",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "diethylamine",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("109-89-7"),
        target: ExtendedTarget {
            ef31_uuid: "f214fc33-6555-11dd-ad8b-0800200c9a66",
            ef31_name: "diethylamine",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "diethylene glycol",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("111-46-6"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-914e-0050c2490048",
            ef31_name: "diethylene glycol",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "diethylene glycol",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("111-46-6"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9150-0050c2490048",
            ef31_name: "diethylene glycol",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "difenoconazole",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("119446-68-3"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9134-0050c2490048",
            ef31_name: "difenoconazole",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "diflubenzuron",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("35367-38-5"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9c9a-0050c2490048",
            ef31_name: "diflubenzuron",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "diflufenican",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("83164-33-4"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-902f-0050c2490048",
            ef31_name: "diflufenican",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "diflufenzopyr-sodium",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("109293-98-3"),
        target: ExtendedTarget {
            ef31_uuid: "2c5f9b04-96da-4be1-bcf6-60541113746e",
            ef31_name: "Diflufenzopyr-sodium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "diisobutyl ketone",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("108-83-8"),
        target: ExtendedTarget {
            ef31_uuid: "866cc973-10aa-4fa2-9cac-514c7399e3cf",
            ef31_name: "2,6-dimethylheptan-4-one",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "dimethachlor",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("50563-36-5"),
        target: ExtendedTarget {
            ef31_uuid: "5a0ebfe5-b556-41f1-8997-3380aa09b1ef",
            ef31_name: "2-chloro-N-(2,6-dimethylphenyl)-N-(2-methoxyethyl)acetamide",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "dimethenamid",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("87674-68-8"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-8efe-0050c2490048",
            ef31_name: "dimethenamid",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "dimethenamid",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("87674-68-8"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-8f02-0050c2490048",
            ef31_name: "dimethenamid",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "dimethenamid",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("87674-68-8"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-8efc-0050c2490048",
            ef31_name: "dimethenamid",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "dimethipin",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("55290-64-7"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9e78-0050c2490048",
            ef31_name: "dimethipin",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "dimethoate",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("60-51-5"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9b7c-0050c2490048",
            ef31_name: "dimethoate",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "dimethomorph",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("110488-70-5"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-8f62-0050c2490048",
            ef31_name: "dimethomorph",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "dimethyl ether",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("115-10-6"),
        target: ExtendedTarget {
            ef31_uuid: "f2154a55-6555-11dd-ad8b-0800200c9a66",
            ef31_name: "methyl ether",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "dimethyl formamide",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("68-12-2"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-acdb-0050c2490048",
            ef31_name: "dimethyl formamide",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "dimethyl malonate",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("108-59-8"),
        target: ExtendedTarget {
            ef31_uuid: "658ab93a-edff-463e-8137-6a3239281129",
            ef31_name: "dimethyl malonate",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "dimethylamine",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("124-40-3"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a590-0050c2490048",
            ef31_name: "dimethylamine",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "dimethylamine",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("124-40-3"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-ac1a-0050c2490048",
            ef31_name: "dimethylamine",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "dimethylamine",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("124-40-3"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9ea6-0050c2490048",
            ef31_name: "dimethylamine",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "dimethylamine",
        compartment: Compartment::WaterUnspecified,
        canonical_cas: Some("124-40-3"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9ea8-0050c2490048",
            ef31_name: "dimethylamine",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "dioxin, 2,3,7,8 tetrachlorodibenzo-p-",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("1746-01-6"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-ab67-0050c2490048",
            ef31_name: "2,3,7,8-tetrachlorodibenzo-p-dioxin",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "dioxin, 2,3,7,8 tetrachlorodibenzo-p-",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("1746-01-6"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-ab69-0050c2490048",
            ef31_name: "2,3,7,8-tetrachlorodibenzo-p-dioxin",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "dioxin, 2,3,7,8 tetrachlorodibenzo-p-",
        compartment: Compartment::AirNonUrban,
        canonical_cas: Some("1746-01-6"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-ab6a-0050c2490048",
            ef31_name: "2,3,7,8-tetrachlorodibenzo-p-dioxin",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "dioxin, 2,3,7,8 tetrachlorodibenzo-p-",
        compartment: Compartment::AirIndoor,
        canonical_cas: Some("1746-01-6"),
        target: ExtendedTarget {
            ef31_uuid: "77d2a10a-f49d-4204-bbb1-79ef1901e2ee",
            ef31_name: "2,3,7,8-tetrachlorodibenzo-p-dioxin",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "dipropylamine",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("142-84-7"),
        target: ExtendedTarget {
            ef31_uuid: "24532755-869f-4d6e-a6a5-be6772d3f4ea",
            ef31_name: "dipropylamine",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "dipropylamine",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("142-84-7"),
        target: ExtendedTarget {
            ef31_uuid: "af198fd4-56b9-42d0-b3a8-7623cc56045c",
            ef31_name: "dipropylamine",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "dipropylthiocarbamic acid s-ethyl ester",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("759-94-4"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-972a-0050c2490048",
            ef31_name: "s-ethyl dipropylthiocarbamate",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "disulfoton",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("298-04-4"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a59a-0050c2490048",
            ef31_name: "disulfoton",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "dithianone",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("3347-22-6"),
        target: ExtendedTarget {
            ef31_uuid: "904ce552-a7dd-4a9f-8770-dbe0f587051f",
            ef31_name: "dithianon",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "diuron",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("330-54-1"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a2f4-0050c2490048",
            ef31_name: "diuron",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "endosulfan",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("115-29-7"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a66b-0050c2490048",
            ef31_name: "endosulfan",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "endothall",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("145-73-3"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-8e84-0050c2490048",
            ef31_name: "endothall",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "epoxiconazole",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("106325-08-0"),
        target: ExtendedTarget {
            ef31_uuid: "6b45dd11-4805-498d-9c73-b75fdfc613ca",
            ef31_name: "bas 480f",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "esfenvalerate",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("66230-04-4"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a31a-0050c2490048",
            ef31_name: "esfenvalerate",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "ethalfluralin",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("55283-68-6"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-8fb8-0050c2490048",
            ef31_name: "ethalfluralin",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "ethane",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("74-84-0"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9219-0050c2490048",
            ef31_name: "ethane",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "ethane",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("74-84-0"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-921b-0050c2490048",
            ef31_name: "ethane",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "ethane",
        compartment: Compartment::AirNonUrban,
        canonical_cas: Some("74-84-0"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-921c-0050c2490048",
            ef31_name: "ethane",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "ethane, 1,1,1,2-tetrafluoro-, hfc-134a",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("811-97-2"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a6d2-0050c2490048",
            ef31_name: "HFC-134a",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "ethane, 1,1,1,2-tetrafluoro-, hfc-134a",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("811-97-2"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a6d4-0050c2490048",
            ef31_name: "HFC-134a",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "ethane, 1,1,1,2-tetrafluoro-, hfc-134a",
        compartment: Compartment::AirNonUrban,
        canonical_cas: Some("811-97-2"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a6d5-0050c2490048",
            ef31_name: "HFC-134a",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "ethane, 1,1,1-trichloro-, hcfc-140",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("71-55-6"),
        target: ExtendedTarget {
            ef31_uuid: "d86cafdf-6555-11dd-ad8b-0800200c9a66",
            ef31_name: "HCFC-140",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "ethane, 1,1,1-trichloro-, hcfc-140",
        compartment: Compartment::AirNonUrban,
        canonical_cas: Some("71-55-6"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-925c-0050c2490048",
            ef31_name: "HCFC-140",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "ethane, 1,1,1-trichloro-, hcfc-140",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("71-55-6"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-925d-0050c2490048",
            ef31_name: "HCFC-140",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "ethane, 1,1,1-trichloro-, hcfc-140",
        compartment: Compartment::WaterUnspecified,
        canonical_cas: Some("71-55-6"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-925f-0050c2490048",
            ef31_name: "HCFC-140",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "ethane, 1,1,2,2-tetrachloro-",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("79-34-5"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a311-0050c2490048",
            ef31_name: "1,1,2,2-tetrachloroethane",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "ethane, 1,1,2,2-tetrachloro-",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("79-34-5"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a315-0050c2490048",
            ef31_name: "1,1,2,2-tetrachloroethane",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "ethane, 1,1,2,2-tetrachloro-",
        compartment: Compartment::WaterUnspecified,
        canonical_cas: Some("79-34-5"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a317-0050c2490048",
            ef31_name: "1,1,2,2-tetrachloroethane",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "ethane, 1,1,2-trichloro-1,2,2-trifluoro-, cfc-113",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("76-13-1"),
        target: ExtendedTarget {
            ef31_uuid: "a3fe3630-a497-45c3-a1ed-7b20f9d6e51a",
            ef31_name: "1,1,2-trichlorotrifluoroethane",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "ethane, 1,1,2-trichloro-1,2,2-trifluoro-, cfc-113",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("76-13-1"),
        target: ExtendedTarget {
            ef31_uuid: "ad6ce603-d4a9-4064-80e7-5a6acc818057",
            ef31_name: "1,1,2-trichlorotrifluoroethane",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "ethane, 1,1,2-trifluoro-, hfc-143",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("430-66-0"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9305-0050c2490048",
            ef31_name: "HFC-143",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "ethane, 1,1-dichloro-",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("75-34-3"),
        target: ExtendedTarget {
            ef31_uuid: "db0ffca1-d7ef-43c8-b0c6-621ef4154f6b",
            ef31_name: "1,1-dichloroethane",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "ethane, 1,1-dichloro-",
        compartment: Compartment::WaterUnspecified,
        canonical_cas: Some("75-34-3"),
        target: ExtendedTarget {
            ef31_uuid: "6de33424-d082-4ef2-8cd8-b17078b12eb8",
            ef31_name: "1,1-dichloroethane",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "ethane, 1,1-difluoro-, hfc-152a",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("75-37-6"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9309-0050c2490048",
            ef31_name: "HFC-152a",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "ethane, 1,1-difluoro-, hfc-152a",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("75-37-6"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-930b-0050c2490048",
            ef31_name: "HFC-152a",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "ethane, 1,1-difluoro-, hfc-152a",
        compartment: Compartment::AirNonUrban,
        canonical_cas: Some("75-37-6"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-930c-0050c2490048",
            ef31_name: "HFC-152a",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "ethane, 1,2-dibromo-",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("106-93-4"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9313-0050c2490048",
            ef31_name: "1,2-dibromoethane",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "ethane, 1,2-dichloro-",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("107-06-2"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a745-0050c2490048",
            ef31_name: "1,2-dichloroethane",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "ethane, 1,2-dichloro-",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("107-06-2"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a747-0050c2490048",
            ef31_name: "1,2-dichloroethane",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "ethane, 1,2-dichloro-",
        compartment: Compartment::AirNonUrban,
        canonical_cas: Some("107-06-2"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a748-0050c2490048",
            ef31_name: "1,2-dichloroethane",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "ethane, 1,2-dichloro-",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("107-06-2"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a749-0050c2490048",
            ef31_name: "1,2-dichloroethane",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "ethane, 1,2-dichloro-",
        compartment: Compartment::WaterUnspecified,
        canonical_cas: Some("107-06-2"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a74b-0050c2490048",
            ef31_name: "1,2-dichloroethane",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "ethane, 1,2-dichloro-1,1,2,2-tetrafluoro-, cfc-114",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("76-14-2"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-98b3-0050c2490048",
            ef31_name: "CFC-114",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "ethane, 1,2-dichloro-1,1,2,2-tetrafluoro-, cfc-114",
        compartment: Compartment::AirNonUrban,
        canonical_cas: Some("76-14-2"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-ab9b-0050c2490048",
            ef31_name: "CFC-114",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "ethane, 2-chloro-1,1,1,2-tetrafluoro-, hcfc-124",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("2837-89-0"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-ab9c-0050c2490048",
            ef31_name: "HCFC-124",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "ethane, chloro-",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("75-00-3"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a3a4-0050c2490048",
            ef31_name: "chloroethane",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "ethane, chloro-",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("75-00-3"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a3a6-0050c2490048",
            ef31_name: "chloroethane",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "ethane, chloro-",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("75-00-3"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-8fcb-0050c2490048",
            ef31_name: "chloroethane",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "ethane, chloro-",
        compartment: Compartment::WaterUnspecified,
        canonical_cas: Some("75-00-3"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9f55-0050c2490048",
            ef31_name: "chloroethane",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "ethane, hexafluoro-, hfc-116",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("76-16-4"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-933e-0050c2490048",
            ef31_name: "HFC-116",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "ethane, hexafluoro-, hfc-116",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("76-16-4"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9340-0050c2490048",
            ef31_name: "HFC-116",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "ethane, pentafluoro-, hfc-125",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("354-33-6"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a3ea-0050c2490048",
            ef31_name: "HFC-125",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "ethane, pentafluoro-, hfc-125",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("354-33-6"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a3ec-0050c2490048",
            ef31_name: "HFC-125",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "ethane, pentafluoro-, hfc-125",
        compartment: Compartment::AirNonUrban,
        canonical_cas: Some("354-33-6"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a3ed-0050c2490048",
            ef31_name: "HFC-125",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "ethanol",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("64-17-5"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9349-0050c2490048",
            ef31_name: "ethanol",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "ethanol",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("64-17-5"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-934b-0050c2490048",
            ef31_name: "ethanol",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "ethanol",
        compartment: Compartment::AirNonUrban,
        canonical_cas: Some("64-17-5"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a3f0-0050c2490048",
            ef31_name: "ethanol",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "ethanol",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("64-17-5"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a3f1-0050c2490048",
            ef31_name: "ethanol",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "ethanol, 2-ethoxy-",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("110-80-5"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-97b6-0050c2490048",
            ef31_name: "2-ethoxyethanol",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "ethanol, 2-ethoxy-",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("110-80-5"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-aaf7-0050c2490048",
            ef31_name: "2-ethoxyethanol",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "ethene",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("74-85-1"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a47d-0050c2490048",
            ef31_name: "ethylene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "ethene",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("74-85-1"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-9ee0-0050c2490048",
            ef31_name: "ethylene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "ethene",
        compartment: Compartment::AirNonUrban,
        canonical_cas: Some("74-85-1"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9381-0050c2490048",
            ef31_name: "ethylene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "ethene",
        compartment: Compartment::AirStratosphere,
        canonical_cas: Some("74-85-1"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9382-0050c2490048",
            ef31_name: "ethylene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "ethene",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("74-85-1"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9383-0050c2490048",
            ef31_name: "ethylene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "ethene",
        compartment: Compartment::WaterUnspecified,
        canonical_cas: Some("74-85-1"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9385-0050c2490048",
            ef31_name: "ethylene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "ethene, 1,1-dichloro-",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("75-35-4"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9395-0050c2490048",
            ef31_name: "1,1-dichloroethylene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "ethene, 1,2-dichloro-",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("540-59-0"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-995a-0050c2490048",
            ef31_name: "1,2-dichloroethylene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "ethene, chloro-",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("75-01-4"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a492-0050c2490048",
            ef31_name: "vinyl chloride",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "ethene, chloro-",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("75-01-4"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a494-0050c2490048",
            ef31_name: "vinyl chloride",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "ethene, chloro-",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("75-01-4"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a496-0050c2490048",
            ef31_name: "vinyl chloride",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "ethene, chloro-",
        compartment: Compartment::WaterUnspecified,
        canonical_cas: Some("75-01-4"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a498-0050c2490048",
            ef31_name: "vinyl chloride",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "ethene, chloro-",
        compartment: Compartment::WaterLongTerm,
        canonical_cas: Some("75-01-4"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a497-0050c2490048",
            ef31_name: "vinyl chloride",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "ethene, tetrachloro-",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("127-18-4"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a3fc-0050c2490048",
            ef31_name: "tetrachloroethene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "ethene, tetrachloro-",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("127-18-4"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a3fe-0050c2490048",
            ef31_name: "tetrachloroethene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "ethene, tetrachloro-",
        compartment: Compartment::AirNonUrban,
        canonical_cas: Some("127-18-4"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a3ff-0050c2490048",
            ef31_name: "tetrachloroethene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "ethene, tetrachloro-",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("127-18-4"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a400-0050c2490048",
            ef31_name: "tetrachloroethene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "ethene, tetrachloro-",
        compartment: Compartment::WaterSea,
        canonical_cas: Some("127-18-4"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a404-0050c2490048",
            ef31_name: "tetrachloroethene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "ethene, tetrachloro-",
        compartment: Compartment::WaterUnspecified,
        canonical_cas: Some("127-18-4"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a402-0050c2490048",
            ef31_name: "tetrachloroethene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "ethene, trichloro-",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("79-01-6"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a412-0050c2490048",
            ef31_name: "trichloroethene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "ethene, trichloro-",
        compartment: Compartment::WaterUnspecified,
        canonical_cas: Some("79-01-6"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a418-0050c2490048",
            ef31_name: "trichloroethene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "ethephon",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("16672-87-0"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a41b-0050c2490048",
            ef31_name: "ethephon",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "ethofumesate",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("26225-79-6"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9359-0050c2490048",
            ef31_name: "ethofumesate",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "ethoprop",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("13194-48-4"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9360-0050c2490048",
            ef31_name: "ethoprophos",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "ethyl acetate",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("141-78-6"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-97ba-0050c2490048",
            ef31_name: "ethyl acetate",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "ethyl acetate",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("141-78-6"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-97bc-0050c2490048",
            ef31_name: "ethyl acetate",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "ethyl acetate",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("141-78-6"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-97be-0050c2490048",
            ef31_name: "ethyl acetate",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "ethylamine",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("75-04-7"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-936e-0050c2490048",
            ef31_name: "ethyl amine",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "ethylamine",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("75-04-7"),
        target: ExtendedTarget {
            ef31_uuid: "e2fa6871-6555-11dd-ad8b-0800200c9a66",
            ef31_name: "ethyl amine",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "ethylene diamine",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("107-15-3"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-97e7-0050c2490048",
            ef31_name: "ethylenediamine",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "ethylene diamine",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("107-15-3"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-97e9-0050c2490048",
            ef31_name: "ethylenediamine",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "ethylene diamine",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("107-15-3"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-97eb-0050c2490048",
            ef31_name: "ethylenediamine",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "ethylene diamine",
        compartment: Compartment::WaterUnspecified,
        canonical_cas: Some("107-15-3"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9dd5-0050c2490048",
            ef31_name: "ethylenediamine",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "ethylene glycol",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("107-21-1"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-938a-0050c2490048",
            ef31_name: "ethylene glycol",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "ethylene oxide",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("75-21-8"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a488-0050c2490048",
            ef31_name: "ethylene oxide",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "ethylene oxide",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("75-21-8"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-938c-0050c2490048",
            ef31_name: "ethylene oxide",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "ethylene oxide",
        compartment: Compartment::AirNonUrban,
        canonical_cas: Some("75-21-8"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-938d-0050c2490048",
            ef31_name: "ethylene oxide",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "ethylene oxide",
        compartment: Compartment::AirStratosphere,
        canonical_cas: Some("75-21-8"),
        target: ExtendedTarget {
            ef31_uuid: "e2fa688e-6555-11dd-ad8b-0800200c9a66",
            ef31_name: "ethylene oxide",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "ethylene oxide",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("75-21-8"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-938e-0050c2490048",
            ef31_name: "ethylene oxide",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "ethylene oxide",
        compartment: Compartment::WaterUnspecified,
        canonical_cas: Some("75-21-8"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9390-0050c2490048",
            ef31_name: "ethylene oxide",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "ethyne",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("74-86-2"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-911f-0050c2490048",
            ef31_name: "acetylene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "ethyne",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("74-86-2"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9121-0050c2490048",
            ef31_name: "acetylene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "ethyne",
        compartment: Compartment::AirNonUrban,
        canonical_cas: Some("74-86-2"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9122-0050c2490048",
            ef31_name: "acetylene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "ethyne",
        compartment: Compartment::AirStratosphere,
        canonical_cas: Some("74-86-2"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9123-0050c2490048",
            ef31_name: "acetylene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "etridiazole",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("2593-15-9"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9fe8-0050c2490048",
            ef31_name: "etridiazole",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "fenbuconazole",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("114369-43-6"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-a07b-0050c2490048",
            ef31_name: "fenbuconazole",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "fenoxaprop ethyl ester",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("66441-23-4"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-90f1-0050c2490048",
            ef31_name: "fenoxaprop-ethyl",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "fenoxaprop-p ethyl ester",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("71283-80-2"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-93a9-0050c2490048",
            ef31_name: "fenoxaprop-p-ethyl",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "fenpiclonil",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("74738-17-3"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-93b4-0050c2490048",
            ef31_name: "fenpiclonil",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "fenpropathrin",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("39515-41-8"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-90db-0050c2490048",
            ef31_name: "fenpropathrin",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "fenpropidin",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("67306-00-7"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-93b6-0050c2490048",
            ef31_name: "fenpropidin",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "fentin hydroxide",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("76-87-9"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-93df-0050c2490048",
            ef31_name: "fentin hydroxide",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "fipronil",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("120068-37-3"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-a088-0050c2490048",
            ef31_name: "fipronil",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "fipronil",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("120068-37-3"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-a08c-0050c2490048",
            ef31_name: "fipronil",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "fipronil",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("120068-37-3"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-a086-0050c2490048",
            ef31_name: "fipronil",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "flonicamid",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("158062-67-0"),
        target: ExtendedTarget {
            ef31_uuid: "72fc65c0-4af9-4bfb-be56-034b82341644",
            ef31_name: "n-(cyanomethyl)-4-(trifluoromethyl)pyridine-3-carboxamide",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "florasulam",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("145701-23-1"),
        target: ExtendedTarget {
            ef31_uuid: "22db948c-cea0-43df-a2b0-a82fb222c4b3",
            ef31_name: "Florasulam",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "fluazifop-p-butyl",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("79241-46-6"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a5da-0050c2490048",
            ef31_name: "fluazifop-p-butyl",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "fludioxonil",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("131341-86-1"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-a0a6-0050c2490048",
            ef31_name: "fludioxonil",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "flufenacet",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("142459-58-3"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9105-0050c2490048",
            ef31_name: "flufenacet",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "flumetsulam",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("98967-40-9"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-a0c8-0050c2490048",
            ef31_name: "flumetsulam",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "flumioxazin",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("103361-09-7"),
        target: ExtendedTarget {
            ef31_uuid: "8d17358d-676e-43c9-9ed6-83e189bb7cde",
            ef31_name: "flumioxazin",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "fluometuron",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("2164-17-2"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9c4a-0050c2490048",
            ef31_name: "fluometuron",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "fluoranthene",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("206-44-0"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-9ee1-0050c2490048",
            ef31_name: "fluoranthene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "fluoranthene",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("206-44-0"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a5df-0050c2490048",
            ef31_name: "fluoranthene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "fluoranthene",
        compartment: Compartment::WaterSea,
        canonical_cas: Some("206-44-0"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a5e3-0050c2490048",
            ef31_name: "fluoranthene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "fluorene",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("86-73-7"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a5e4-0050c2490048",
            ef31_name: "fluorene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "fluoride",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("16984-48-8"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-93f7-0050c2490048",
            ef31_name: "fluoride",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "fluoride",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("16984-48-8"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-93f9-0050c2490048",
            ef31_name: "fluoride",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "fluoride",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("16984-48-8"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-93fb-0050c2490048",
            ef31_name: "fluoride",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "fluoride",
        compartment: Compartment::WaterSea,
        canonical_cas: Some("16984-48-8"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-93ff-0050c2490048",
            ef31_name: "fluoride",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "fluoride",
        compartment: Compartment::WaterUnspecified,
        canonical_cas: Some("16984-48-8"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-93fd-0050c2490048",
            ef31_name: "fluoride",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "fluoride",
        compartment: Compartment::WaterLongTerm,
        canonical_cas: Some("16984-48-8"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-93fc-0050c2490048",
            ef31_name: "fluoride",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "fluoride",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("16984-48-8"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a5e8-0050c2490048",
            ef31_name: "fluoride",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "fluoride",
        compartment: Compartment::SoilNonAgricultural,
        canonical_cas: Some("16984-48-8"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-93fe-0050c2490048",
            ef31_name: "fluoride",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "fluoride",
        compartment: Compartment::SoilUnspecified,
        canonical_cas: Some("16984-48-8"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a5e9-0050c2490048",
            ef31_name: "fluoride",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "fluorine",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("7782-41-4"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9400-0050c2490048",
            ef31_name: "fluorine",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "fluorine",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("7782-41-4"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9402-0050c2490048",
            ef31_name: "fluorine",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "fluorine",
        compartment: Compartment::AirNonUrban,
        canonical_cas: Some("7782-41-4"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9403-0050c2490048",
            ef31_name: "fluorine",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "fluorine",
        compartment: Compartment::AirLongTerm,
        canonical_cas: Some("7782-41-4"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9401-0050c2490048",
            ef31_name: "fluorine",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "fluorine",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("7782-41-4"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9404-0050c2490048",
            ef31_name: "fluorine",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "flupyrsulfuron-methyl",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("144740-54-5"),
        target: ExtendedTarget {
            ef31_uuid: "bc79942f-dc4d-4c83-a58c-d9774c508802",
            ef31_name: "Flupyrsulfuron-methyl",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "fluquinconazole",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("136426-54-5"),
        target: ExtendedTarget {
            ef31_uuid: "aa8f0b67-2fef-4b84-a6d9-3acc8d88cfb2",
            ef31_name: "Fluquinconazole",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "fluroxypyr",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("69377-81-7"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9409-0050c2490048",
            ef31_name: "fluroxypyr",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "flurtamone",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("96525-23-4"),
        target: ExtendedTarget {
            ef31_uuid: "326b517d-5b5b-45dc-80f4-86f4bd9cdf73",
            ef31_name: "Flurtamone",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "flusilazole",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("85509-19-9"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-a101-0050c2490048",
            ef31_name: "flusilazole",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "flutolanil",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("66332-96-5"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-8e08-0050c2490048",
            ef31_name: "flutolanil",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "fomesafen",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("72178-02-0"),
        target: ExtendedTarget {
            ef31_uuid: "5b31de49-56f1-4b52-ab9f-3b811e091eb2",
            ef31_name: "5-[2-chloro-4-(trifluoromethyl)phenoxy]-N-(methylsulphonyl)-2-nitrobenzamide",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "foramsulfuron",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("173159-57-4"),
        target: ExtendedTarget {
            ef31_uuid: "5f20dcd8-edf1-4b56-a49c-f8329b733e1d",
            ef31_name: "Foramsulfuron",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "formaldehyde",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("50-00-0"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-941b-0050c2490048",
            ef31_name: "formaldehyde",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "formaldehyde",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("50-00-0"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-941d-0050c2490048",
            ef31_name: "formaldehyde",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "formaldehyde",
        compartment: Compartment::AirNonUrban,
        canonical_cas: Some("50-00-0"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-941e-0050c2490048",
            ef31_name: "formaldehyde",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "formaldehyde",
        compartment: Compartment::AirStratosphere,
        canonical_cas: Some("50-00-0"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-941f-0050c2490048",
            ef31_name: "formaldehyde",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "formaldehyde",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("50-00-0"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-9ee6-0050c2490048",
            ef31_name: "formaldehyde",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "formaldehyde",
        compartment: Compartment::WaterUnspecified,
        canonical_cas: Some("50-00-0"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9421-0050c2490048",
            ef31_name: "formaldehyde",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "formamide",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("75-12-7"),
        target: ExtendedTarget {
            ef31_uuid: "e8a1d6f2-af35-4a52-8912-cc5961ecdb83",
            ef31_name: "formamide",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "formamide",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("75-12-7"),
        target: ExtendedTarget {
            ef31_uuid: "1997e873-51d5-40cf-a997-06620ca1cbf7",
            ef31_name: "formamide",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "formic acid",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("64-18-6"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9424-0050c2490048",
            ef31_name: "formic acid",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "formic acid",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("64-18-6"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9426-0050c2490048",
            ef31_name: "formic acid",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "formic acid",
        compartment: Compartment::AirNonUrban,
        canonical_cas: Some("64-18-6"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9427-0050c2490048",
            ef31_name: "formic acid",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "formic acid",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("64-18-6"),
        target: ExtendedTarget {
            ef31_uuid: "d86c88e9-6555-11dd-ad8b-0800200c9a66",
            ef31_name: "formic acid",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "fosetyl-aluminium",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("39148-24-8"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9433-0050c2490048",
            ef31_name: "fosetyl-aluminum",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "fungicides, unspecified",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: None,
        target: ExtendedTarget {
            ef31_uuid: "67f600f6-a63d-4138-ba9f-3d931140e062",
            ef31_name: "Fungicides, unspecified",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "furan",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("110-00-9"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a632-0050c2490048",
            ef31_name: "furan",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "furan",
        compartment: Compartment::AirNonUrban,
        canonical_cas: Some("110-00-9"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a635-0050c2490048",
            ef31_name: "furan",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "gallium",
        compartment: Compartment::ResourceGround,
        canonical_cas: Some("7440-55-3"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9438-0050c2490048",
            ef31_name: "gallium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "glutaraldehyde",
        compartment: Compartment::WaterSea,
        canonical_cas: Some("111-30-8"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a63f-0050c2490048",
            ef31_name: "glutaraldehyde",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "glyphosate",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("1071-83-6"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a646-0050c2490048",
            ef31_name: "glyphosate",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "glyphosate",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("1071-83-6"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a64a-0050c2490048",
            ef31_name: "glyphosate",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "glyphosate",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("1071-83-6"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a644-0050c2490048",
            ef31_name: "glyphosate",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "glyphosate",
        compartment: Compartment::SoilNonAgricultural,
        canonical_cas: Some("1071-83-6"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a64d-0050c2490048",
            ef31_name: "glyphosate",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "gold",
        compartment: Compartment::ResourceGround,
        canonical_cas: Some("7440-57-5"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a2bf-0050c2490048",
            ef31_name: "gold",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "gold, au 1.1e-4%, ag 4.2e-3%, in ore",
        compartment: Compartment::ResourceGround,
        canonical_cas: Some("7440-57-5"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a2bf-0050c2490048",
            ef31_name: "gold",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "gold, au 1.3e-4%, ag 4.6e-5%, in ore",
        compartment: Compartment::ResourceGround,
        canonical_cas: Some("7440-57-5"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a2bf-0050c2490048",
            ef31_name: "gold",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "gold, au 2.1e-4%, ag 2.1e-4%, in ore",
        compartment: Compartment::ResourceGround,
        canonical_cas: Some("7440-57-5"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a2bf-0050c2490048",
            ef31_name: "gold",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "gold, au 4.3e-4%, in ore",
        compartment: Compartment::ResourceGround,
        canonical_cas: Some("7440-57-5"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a2bf-0050c2490048",
            ef31_name: "gold",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "gold, au 4.9e-5%, in ore",
        compartment: Compartment::ResourceGround,
        canonical_cas: Some("7440-57-5"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a2bf-0050c2490048",
            ef31_name: "gold",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "gold, au 6.7e-4%, in ore",
        compartment: Compartment::ResourceGround,
        canonical_cas: Some("7440-57-5"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a2bf-0050c2490048",
            ef31_name: "gold",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "gold, au 7.1e-4%, in ore",
        compartment: Compartment::ResourceGround,
        canonical_cas: Some("7440-57-5"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a2bf-0050c2490048",
            ef31_name: "gold",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "gold, au 9.7e-4%, ag 9.7e-4%, zn 0.63%, cu 0.38%, pb 0.014%, in ore",
        compartment: Compartment::ResourceGround,
        canonical_cas: Some("7440-57-5"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a2bf-0050c2490048",
            ef31_name: "gold",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "halosulfuron-methyl",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("100784-20-1"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9c05-0050c2490048",
            ef31_name: "halosulfuron-methyl",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "heptane",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("142-82-5"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a663-0050c2490048",
            ef31_name: "heptane",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "heptane",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("142-82-5"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a665-0050c2490048",
            ef31_name: "heptane",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "heptane",
        compartment: Compartment::AirNonUrban,
        canonical_cas: Some("142-82-5"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a666-0050c2490048",
            ef31_name: "heptane",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "hexamethylene diamine",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("124-09-4"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9473-0050c2490048",
            ef31_name: "hexamethylene diamine",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "hexane",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("110-54-3"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-947d-0050c2490048",
            ef31_name: "hexane",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "hexane",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("110-54-3"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-947f-0050c2490048",
            ef31_name: "hexane",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "hexane",
        compartment: Compartment::AirNonUrban,
        canonical_cas: Some("110-54-3"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a692-0050c2490048",
            ef31_name: "hexane",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "hexane",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("110-54-3"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a694-0050c2490048",
            ef31_name: "hexane",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "hexane",
        compartment: Compartment::WaterSea,
        canonical_cas: Some("110-54-3"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a698-0050c2490048",
            ef31_name: "hexane",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "hydrocarbons, aromatic",
        compartment: Compartment::AirUnspecified,
        canonical_cas: None,
        target: ExtendedTarget {
            ef31_uuid: "eaa753fd-5e72-4c93-9117-290cd6b11fbb",
            ef31_name: "Hydrocarbons, aromatic",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "hydrocarbons, aromatic",
        compartment: Compartment::AirUrban,
        canonical_cas: None,
        target: ExtendedTarget {
            ef31_uuid: "156894e0-6fe8-4ce8-98d9-49adcaf64718",
            ef31_name: "Hydrocarbons, aromatic",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "hydrocarbons, aromatic",
        compartment: Compartment::AirNonUrban,
        canonical_cas: None,
        target: ExtendedTarget {
            ef31_uuid: "a03df797-82bf-4e49-86ca-d15f0a0885af",
            ef31_name: "Hydrocarbons, aromatic",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "hydrocarbons, aromatic",
        compartment: Compartment::WaterFresh,
        canonical_cas: None,
        target: ExtendedTarget {
            ef31_uuid: "295ad714-fefa-4420-85f2-07d8cd4ab556",
            ef31_name: "Hydrocarbons, aromatic",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "hydrocarbons, aromatic",
        compartment: Compartment::WaterSea,
        canonical_cas: None,
        target: ExtendedTarget {
            ef31_uuid: "82beec95-fd5e-4fb3-a27d-8614e4a11403",
            ef31_name: "Hydrocarbons, aromatic",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "hydrocarbons, aromatic",
        compartment: Compartment::WaterUnspecified,
        canonical_cas: None,
        target: ExtendedTarget {
            ef31_uuid: "09a3ee53-7daf-441d-aa1b-3f1934b80471",
            ef31_name: "Hydrocarbons, aromatic",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "hydrogen bromide",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("10035-10-6"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-aaaa-0050c2490048",
            ef31_name: "hydrogen bromide",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "hydrogen chloride",
        compartment: Compartment::AirStratosphere,
        canonical_cas: Some("7647-01-0"),
        target: ExtendedTarget {
            ef31_uuid: "2905c64b-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "hydrogen chloride",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "hydrogen chloride",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("7647-01-0"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-97fd-0050c2490048",
            ef31_name: "hydrogen chloride",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "hydrogen cyanide",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("74-90-8"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a6ba-0050c2490048",
            ef31_name: "hydrocyanic acid",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "hydrogen cyanide",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("74-90-8"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a6be-0050c2490048",
            ef31_name: "hydrocyanic acid",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "hydrogen fluoride",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("7664-39-3"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-aab3-0050c2490048",
            ef31_name: "hydrogen fluoride",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "hydrogen iodide",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("10034-85-2"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a95a-0050c2490048",
            ef31_name: "hydrogen iodide",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "hydrogen peroxide",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("7722-84-1"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9239-0050c2490048",
            ef31_name: "hydrogen peroxide",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "hydrogen peroxide",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("7722-84-1"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-94a4-0050c2490048",
            ef31_name: "hydrogen peroxide",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "hydrogen sulfide",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("7783-06-4"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-94ad-0050c2490048",
            ef31_name: "hydrogen sulfide",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "hydrogen sulfide",
        compartment: Compartment::WaterUnspecified,
        canonical_cas: Some("7783-06-4"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-94af-0050c2490048",
            ef31_name: "hydrogen sulfide",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "hydrogen sulfide",
        compartment: Compartment::WaterLongTerm,
        canonical_cas: Some("7783-06-4"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-94ae-0050c2490048",
            ef31_name: "hydrogen sulfide",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "imazamox",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("114311-32-9"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-92e2-0050c2490048",
            ef31_name: "imazamox",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "imazapyr",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("81334-34-1"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a513-0050c2490048",
            ef31_name: "imazapyr",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "imazethapyr",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("81335-77-5"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a197-0050c2490048",
            ef31_name: "pursuit",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "imidacloprid",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("138261-41-3"),
        target: ExtendedTarget {
            ef31_uuid: "f1266d9a-a062-4c3c-80cf-191c61912911",
            ef31_name: "imidacloprid",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "indeno(1,2,3-cd)pyrene",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("193-39-5"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-ab8b-0050c2490048",
            ef31_name: "indeno(1,2,3-cd)pyrene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "indium",
        compartment: Compartment::ResourceGround,
        canonical_cas: Some("7440-74-6"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-94d5-0050c2490048",
            ef31_name: "indium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "indoxacarb",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("173584-44-6"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a84c-0050c2490048",
            ef31_name: "indoxacarb",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "iodide",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("20461-54-5"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-94d6-0050c2490048",
            ef31_name: "iodide",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "iodide",
        compartment: Compartment::WaterSea,
        canonical_cas: Some("20461-54-5"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a7bc-0050c2490048",
            ef31_name: "iodide",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "iodide",
        compartment: Compartment::WaterUnspecified,
        canonical_cas: Some("20461-54-5"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a7bb-0050c2490048",
            ef31_name: "iodide",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "iodide",
        compartment: Compartment::WaterLongTerm,
        canonical_cas: Some("20461-54-5"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-94d7-0050c2490048",
            ef31_name: "iodide",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "iodide",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("20461-54-5"),
        target: ExtendedTarget {
            ef31_uuid: "3e4cb442-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "iodide",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "iodine",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("7553-56-2"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a7bd-0050c2490048",
            ef31_name: "iodine",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "iodine",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("7553-56-2"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a7bf-0050c2490048",
            ef31_name: "iodine",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "iodine",
        compartment: Compartment::AirNonUrban,
        canonical_cas: Some("7553-56-2"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a7c0-0050c2490048",
            ef31_name: "iodine",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "iodine-129",
        compartment: Compartment::AirNonUrban,
        canonical_cas: Some("15046-84-1"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a7e7-0050c2490048",
            ef31_name: "iodine-129",
            target_unit: "kBq",
        },
    },
    ExtendedNameEntry {
        name_key: "iodine-129",
        compartment: Compartment::WaterUnspecified,
        canonical_cas: Some("15046-84-1"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a7ea-0050c2490048",
            ef31_name: "iodine-129",
            target_unit: "kBq",
        },
    },
    ExtendedNameEntry {
        name_key: "iodine-131",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("10043-66-0"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a7ec-0050c2490048",
            ef31_name: "iodine-131",
            target_unit: "kBq",
        },
    },
    ExtendedNameEntry {
        name_key: "iodine-131",
        compartment: Compartment::AirNonUrban,
        canonical_cas: Some("10043-66-0"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a7ef-0050c2490048",
            ef31_name: "iodine-131",
            target_unit: "kBq",
        },
    },
    ExtendedNameEntry {
        name_key: "iodine-131",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("10043-66-0"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a7f0-0050c2490048",
            ef31_name: "iodine-131",
            target_unit: "kBq",
        },
    },
    ExtendedNameEntry {
        name_key: "iodine-131",
        compartment: Compartment::WaterSea,
        canonical_cas: Some("10043-66-0"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9586-0050c2490048",
            ef31_name: "iodine-131",
            target_unit: "kBq",
        },
    },
    ExtendedNameEntry {
        name_key: "iodine-131",
        compartment: Compartment::WaterUnspecified,
        canonical_cas: Some("10043-66-0"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9585-0050c2490048",
            ef31_name: "iodine-131",
            target_unit: "kBq",
        },
    },
    ExtendedNameEntry {
        name_key: "iodine-133",
        compartment: Compartment::AirNonUrban,
        canonical_cas: Some("14834-67-4"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-958a-0050c2490048",
            ef31_name: "iodine-133",
            target_unit: "kBq",
        },
    },
    ExtendedNameEntry {
        name_key: "iodosulfuron-methyl-sodium",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("144550-36-7"),
        target: ExtendedTarget {
            ef31_uuid: "bfa27e9c-788d-4a61-9ada-298f6232ea7f",
            ef31_name: "Iodosulfuron-methyl-sodium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "ioxynil",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("1689-83-4"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-958e-0050c2490048",
            ef31_name: "ioxynil",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "iprodione",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("36734-19-7"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9583-0050c2490048",
            ef31_name: "iprodione",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "iron",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("7439-89-6"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9593-0050c2490048",
            ef31_name: "iron",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "iron",
        compartment: Compartment::AirNonUrban,
        canonical_cas: Some("7439-89-6"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9594-0050c2490048",
            ef31_name: "iron",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "iron",
        compartment: Compartment::AirLongTerm,
        canonical_cas: Some("7439-89-6"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9592-0050c2490048",
            ef31_name: "iron",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "iron",
        compartment: Compartment::WaterSea,
        canonical_cas: Some("7439-89-6"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9599-0050c2490048",
            ef31_name: "iron",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "iron",
        compartment: Compartment::WaterUnspecified,
        canonical_cas: Some("7439-89-6"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9597-0050c2490048",
            ef31_name: "iron",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "iron",
        compartment: Compartment::WaterLongTerm,
        canonical_cas: Some("7439-89-6"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9596-0050c2490048",
            ef31_name: "iron",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "iron",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("7439-89-6"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a7fc-0050c2490048",
            ef31_name: "iron",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "iron",
        compartment: Compartment::SoilNonAgricultural,
        canonical_cas: Some("7439-89-6"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9598-0050c2490048",
            ef31_name: "iron",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "iron",
        compartment: Compartment::SoilUnspecified,
        canonical_cas: Some("7439-89-6"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9590-0050c2490048",
            ef31_name: "iron",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "iron, ion",
        compartment: Compartment::WaterUnspecified,
        canonical_cas: Some("7439-89-6"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9597-0050c2490048",
            ef31_name: "iron",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "isobutane",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("75-28-5"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9355-0050c2490048",
            ef31_name: "isobutane",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "isobutene",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("115-11-7"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-ab44-0050c2490048",
            ef31_name: "2-methyl-1-propene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "isoprene",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("78-79-5"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-95b9-0050c2490048",
            ef31_name: "isoprene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "isoprene",
        compartment: Compartment::AirNonUrban,
        canonical_cas: Some("78-79-5"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a840-0050c2490048",
            ef31_name: "isoprene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "isopropylamine",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("75-31-0"),
        target: ExtendedTarget {
            ef31_uuid: "341f67d4-0eda-42d8-9aca-ca6b9af04233",
            ef31_name: "isopropylamine",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "isopropylamine",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("75-31-0"),
        target: ExtendedTarget {
            ef31_uuid: "478f031d-d257-4036-ad59-9b5eaefc244a",
            ef31_name: "isopropylamine",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "isoproturon",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("34123-59-6"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a3d5-0050c2490048",
            ef31_name: "isoproturon",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "isoxaflutole",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("141112-29-0"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9d1b-0050c2490048",
            ef31_name: "isoxaflutole",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "kresoxim-methyl",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("143390-89-0"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-95c2-0050c2490048",
            ef31_name: "kresoxim methyl",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "lactic acid",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("50-21-5"),
        target: ExtendedTarget {
            ef31_uuid: "2c45d112-aee5-4d3e-a252-1895687dc2ec",
            ef31_name: "Lactic acid",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "lactofen",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("77501-63-4"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-95d6-0050c2490048",
            ef31_name: "lactofen",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "lambda-cyhalothrin",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("91465-08-6"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9de7-0050c2490048",
            ef31_name: "lambda-cyhalothrin",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "lead",
        compartment: Compartment::AirStratosphere,
        canonical_cas: Some("7439-92-1"),
        target: ExtendedTarget {
            ef31_uuid: "290550fd-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "lead",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "lead",
        compartment: Compartment::AirLongTerm,
        canonical_cas: Some("7439-92-1"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-91dd-0050c2490048",
            ef31_name: "lead",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "lead",
        compartment: Compartment::WaterSea,
        canonical_cas: Some("7439-92-1"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-91e4-0050c2490048",
            ef31_name: "lead",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "lead",
        compartment: Compartment::WaterUnspecified,
        canonical_cas: Some("7439-92-1"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-91e2-0050c2490048",
            ef31_name: "lead",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "lead",
        compartment: Compartment::WaterLongTerm,
        canonical_cas: Some("7439-92-1"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-91e1-0050c2490048",
            ef31_name: "lead",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "lead",
        compartment: Compartment::SoilNonAgricultural,
        canonical_cas: Some("7439-92-1"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-91e3-0050c2490048",
            ef31_name: "lead",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "lead",
        compartment: Compartment::SoilUnspecified,
        canonical_cas: Some("7439-92-1"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a97e-0050c2490048",
            ef31_name: "lead",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "lead dioxide",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("1309-60-0"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-9f5a-0050c2490048",
            ef31_name: "lead dioxide",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "lead-210",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("14255-04-0"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-91e5-0050c2490048",
            ef31_name: "lead-210",
            target_unit: "kBq",
        },
    },
    ExtendedNameEntry {
        name_key: "lead-210",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("14255-04-0"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-95d2-0050c2490048",
            ef31_name: "lead-210",
            target_unit: "kBq",
        },
    },
    ExtendedNameEntry {
        name_key: "lead-210",
        compartment: Compartment::AirNonUrban,
        canonical_cas: Some("14255-04-0"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-95d3-0050c2490048",
            ef31_name: "lead-210",
            target_unit: "kBq",
        },
    },
    ExtendedNameEntry {
        name_key: "linuron",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("330-55-2"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a6c4-0050c2490048",
            ef31_name: "linuron",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "lithium",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("7439-93-2"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a85c-0050c2490048",
            ef31_name: "lithium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "lithium",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("7439-93-2"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a85e-0050c2490048",
            ef31_name: "lithium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "lithium",
        compartment: Compartment::WaterSea,
        canonical_cas: Some("7439-93-2"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a862-0050c2490048",
            ef31_name: "lithium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "lithium",
        compartment: Compartment::WaterUnspecified,
        canonical_cas: Some("7439-93-2"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a860-0050c2490048",
            ef31_name: "lithium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "lithium",
        compartment: Compartment::SoilUnspecified,
        canonical_cas: Some("7439-93-2"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a859-0050c2490048",
            ef31_name: "lithium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "lithium",
        compartment: Compartment::ResourceGround,
        canonical_cas: Some("7439-93-2"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-aa34-0050c2490048",
            ef31_name: "lithium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "m-cresol",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("108-39-4"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-8f57-0050c2490048",
            ef31_name: "m-cresol",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "m-xylene",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("108-38-3"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-96c1-0050c2490048",
            ef31_name: "m-xylene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "m-xylene",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("108-38-3"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-96fb-0050c2490048",
            ef31_name: "m-xylene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "m-xylene",
        compartment: Compartment::AirNonUrban,
        canonical_cas: Some("108-38-3"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-96f3-0050c2490048",
            ef31_name: "m-xylene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "m-xylene",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("108-38-3"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-9eff-0050c2490048",
            ef31_name: "m-xylene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "m-xylene",
        compartment: Compartment::WaterUnspecified,
        canonical_cas: Some("108-38-3"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9467-0050c2490048",
            ef31_name: "m-xylene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "magnesium",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("7439-95-4"),
        target: ExtendedTarget {
            ef31_uuid: "29055100-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "magnesium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "magnesium",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("7439-95-4"),
        target: ExtendedTarget {
            ef31_uuid: "29055106-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "magnesium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "magnesium",
        compartment: Compartment::AirNonUrban,
        canonical_cas: Some("7439-95-4"),
        target: ExtendedTarget {
            ef31_uuid: "29055104-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "magnesium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "magnesium",
        compartment: Compartment::AirLongTerm,
        canonical_cas: Some("7439-95-4"),
        target: ExtendedTarget {
            ef31_uuid: "29055101-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "magnesium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "magnesium",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("7439-95-4"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-aabf-0050c2490048",
            ef31_name: "magnesium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "magnesium",
        compartment: Compartment::WaterSea,
        canonical_cas: Some("7439-95-4"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-aac2-0050c2490048",
            ef31_name: "magnesium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "magnesium",
        compartment: Compartment::WaterUnspecified,
        canonical_cas: Some("7439-95-4"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-aac1-0050c2490048",
            ef31_name: "magnesium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "magnesium",
        compartment: Compartment::WaterLongTerm,
        canonical_cas: Some("7439-95-4"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-aac0-0050c2490048",
            ef31_name: "magnesium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "magnesium",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("7439-95-4"),
        target: ExtendedTarget {
            ef31_uuid: "290550ff-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "magnesium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "magnesium",
        compartment: Compartment::SoilNonAgricultural,
        canonical_cas: Some("7439-95-4"),
        target: ExtendedTarget {
            ef31_uuid: "29055103-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "magnesium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "magnesium",
        compartment: Compartment::ResourceGround,
        canonical_cas: Some("7439-95-4"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-aac3-0050c2490048",
            ef31_name: "magnesium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "malathion",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("121-75-5"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a865-0050c2490048",
            ef31_name: "malathion",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "maleic hydrazide",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("123-33-1"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-90ca-0050c2490048",
            ef31_name: "maleic hydrazide acid",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "mancozeb",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("8018-01-7"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-9f59-0050c2490048",
            ef31_name: "mancozeb",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "mancozeb",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("8018-01-7"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-95ed-0050c2490048",
            ef31_name: "mancozeb",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "mancozeb",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("8018-01-7"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-95eb-0050c2490048",
            ef31_name: "mancozeb",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "maneb",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("12427-38-2"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a460-0050c2490048",
            ef31_name: "maneb",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "manganese",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("7439-96-5"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9bc7-0050c2490048",
            ef31_name: "manganese",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "manganese",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("7439-96-5"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9bc9-0050c2490048",
            ef31_name: "manganese",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "manganese",
        compartment: Compartment::AirNonUrban,
        canonical_cas: Some("7439-96-5"),
        target: ExtendedTarget {
            ef31_uuid: "29055108-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "manganese",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "manganese",
        compartment: Compartment::AirLongTerm,
        canonical_cas: Some("7439-96-5"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9bc8-0050c2490048",
            ef31_name: "manganese",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "manganese",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("7439-96-5"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9bca-0050c2490048",
            ef31_name: "manganese",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "manganese",
        compartment: Compartment::WaterSea,
        canonical_cas: Some("7439-96-5"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-af15-0050c2490048",
            ef31_name: "manganese",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "manganese",
        compartment: Compartment::WaterUnspecified,
        canonical_cas: Some("7439-96-5"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9bcc-0050c2490048",
            ef31_name: "manganese",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "manganese",
        compartment: Compartment::WaterLongTerm,
        canonical_cas: Some("7439-96-5"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9bcb-0050c2490048",
            ef31_name: "manganese",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "manganese",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("7439-96-5"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9bc5-0050c2490048",
            ef31_name: "manganese",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "manganese",
        compartment: Compartment::SoilNonAgricultural,
        canonical_cas: Some("7439-96-5"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9bcd-0050c2490048",
            ef31_name: "manganese",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "manganese",
        compartment: Compartment::SoilUnspecified,
        canonical_cas: Some("7439-96-5"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9bc6-0050c2490048",
            ef31_name: "manganese",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "manganese",
        compartment: Compartment::ResourceGround,
        canonical_cas: Some("7439-96-5"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-9e5c-0050c2490048",
            ef31_name: "manganese",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "manganese-54",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("13966-31-9"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-9e61-0050c2490048",
            ef31_name: "manganese-54",
            target_unit: "kBq",
        },
    },
    ExtendedNameEntry {
        name_key: "manganese-54",
        compartment: Compartment::WaterUnspecified,
        canonical_cas: Some("13966-31-9"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-9e63-0050c2490048",
            ef31_name: "manganese-54",
            target_unit: "kBq",
        },
    },
    ExtendedNameEntry {
        name_key: "mcpb",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("94-81-5"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-93da-0050c2490048",
            ef31_name: "MCPB",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "mecoprop-p",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("16484-77-8"),
        target: ExtendedTarget {
            ef31_uuid: "5fb3229a-3f82-4bb9-b2cd-fccf9d7be7e5",
            ef31_name: "(R)-2-(4-chloro-2-methylphenoxy)propionic acid",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "mefenpyr-diethyl",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("135590-91-9"),
        target: ExtendedTarget {
            ef31_uuid: "a4c10ace-f34b-4d76-960d-0c1f5581aec8",
            ef31_name: "Mefenpyr-diethyl",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "mepiquat chloride",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("24307-26-4"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9112-0050c2490048",
            ef31_name: "mepiquat chloride",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "mercury",
        compartment: Compartment::AirStratosphere,
        canonical_cas: Some("7439-97-6"),
        target: ExtendedTarget {
            ef31_uuid: "29055109-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "mercury",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "mercury",
        compartment: Compartment::AirLongTerm,
        canonical_cas: Some("7439-97-6"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a8c5-0050c2490048",
            ef31_name: "mercury",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "mercury",
        compartment: Compartment::WaterSea,
        canonical_cas: Some("7439-97-6"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a8cc-0050c2490048",
            ef31_name: "mercury",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "mercury",
        compartment: Compartment::WaterUnspecified,
        canonical_cas: Some("7439-97-6"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a8ca-0050c2490048",
            ef31_name: "mercury",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "mercury",
        compartment: Compartment::WaterLongTerm,
        canonical_cas: Some("7439-97-6"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a8c9-0050c2490048",
            ef31_name: "mercury",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "mercury",
        compartment: Compartment::SoilNonAgricultural,
        canonical_cas: Some("7439-97-6"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a8cb-0050c2490048",
            ef31_name: "mercury",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "mercury",
        compartment: Compartment::SoilUnspecified,
        canonical_cas: Some("7439-97-6"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-95f9-0050c2490048",
            ef31_name: "mercury",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "mesosulfuron-methyl (prop)",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("208465-21-8"),
        target: ExtendedTarget {
            ef31_uuid: "21525e5e-c36d-4c3d-8f24-b00055fa6f5e",
            ef31_name: "Mesosulfuron-methyl (prop)",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "mesotrione",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("104206-82-8"),
        target: ExtendedTarget {
            ef31_uuid: "aa74fbea-4268-423c-ab40-41b2d38aa56c",
            ef31_name: "mesotrione (iso); 2-[4-(methylsulfonyl)-2-nitrobenzoyl]-1,3-cyclohexanedione",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "metalaxil",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("57837-19-1"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a8ce-0050c2490048",
            ef31_name: "metalaxil",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "metalaxyl-m",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("70630-17-0"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-932a-0050c2490048",
            ef31_name: "mefenoxam",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "metaldehyde (tetramer)",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("108-62-3"),
        target: ExtendedTarget {
            ef31_uuid: "deeb7d56-80f6-475a-8d80-925ab0704687",
            ef31_name: "2,4,6,8-tetramethyl-1,3,5,7-tetraoxacyclooctane",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "metam-sodium dihydrate",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("137-42-8"),
        target: ExtendedTarget {
            ef31_uuid: "a561f3ba-df5c-4160-9776-431d6c39bced",
            ef31_name: "metam-sodium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "metamitron",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("41394-05-2"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-95fd-0050c2490048",
            ef31_name: "metamitron",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "metazachlor",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("67129-08-2"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-a009-0050c2490048",
            ef31_name: "metazachlor",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "metconazole",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("125116-23-6"),
        target: ExtendedTarget {
            ef31_uuid: "4ec68631-75ce-4d0d-a501-15e7d53e4132",
            ef31_name: "metconazole",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "methamidophos",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("10265-92-6"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-a20a-0050c2490048",
            ef31_name: "methamidophos",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "methane, bromo-, halon 1001",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("74-83-9"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a8ef-0050c2490048",
            ef31_name: "Halon-1001",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "methane, bromochlorodifluoro-, halon 1211",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("353-59-3"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a8f8-0050c2490048",
            ef31_name: "Halon-1211",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "methane, bromochlorodifluoro-, halon 1211",
        compartment: Compartment::AirNonUrban,
        canonical_cas: Some("353-59-3"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a8fb-0050c2490048",
            ef31_name: "Halon-1211",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "methane, bromotrifluoro-, halon 1301",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("75-63-8"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a909-0050c2490048",
            ef31_name: "Halon-1301",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "methane, bromotrifluoro-, halon 1301",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("75-63-8"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a90b-0050c2490048",
            ef31_name: "Halon-1301",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "methane, bromotrifluoro-, halon 1301",
        compartment: Compartment::AirNonUrban,
        canonical_cas: Some("75-63-8"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a90c-0050c2490048",
            ef31_name: "Halon-1301",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "methane, chlorodifluoro-, hcfc-22",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("75-45-6"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a90d-0050c2490048",
            ef31_name: "HCFC-22",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "methane, chlorodifluoro-, hcfc-22",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("75-45-6"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a90f-0050c2490048",
            ef31_name: "HCFC-22",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "methane, chlorodifluoro-, hcfc-22",
        compartment: Compartment::AirNonUrban,
        canonical_cas: Some("75-45-6"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a910-0050c2490048",
            ef31_name: "HCFC-22",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "methane, chlorotrifluoro-, cfc-13",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("75-72-9"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9612-0050c2490048",
            ef31_name: "CFC-13",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "methane, dichloro-, hcc-30",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("75-09-2"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9618-0050c2490048",
            ef31_name: "dichloromethane",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "methane, dichloro-, hcc-30",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("75-09-2"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-961a-0050c2490048",
            ef31_name: "dichloromethane",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "methane, dichloro-, hcc-30",
        compartment: Compartment::AirNonUrban,
        canonical_cas: Some("75-09-2"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-961b-0050c2490048",
            ef31_name: "dichloromethane",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "methane, dichloro-, hcc-30",
        compartment: Compartment::AirLongTerm,
        canonical_cas: Some("75-09-2"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9619-0050c2490048",
            ef31_name: "dichloromethane",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "methane, dichloro-, hcc-30",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("75-09-2"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-961c-0050c2490048",
            ef31_name: "dichloromethane",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "methane, dichloro-, hcc-30",
        compartment: Compartment::WaterUnspecified,
        canonical_cas: Some("75-09-2"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-9efb-0050c2490048",
            ef31_name: "dichloromethane",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "methane, dichlorodifluoro-, cfc-12",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("75-71-8"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-9efe-0050c2490048",
            ef31_name: "CFC-12",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "methane, dichlorodifluoro-, cfc-12",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("75-71-8"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9656-0050c2490048",
            ef31_name: "CFC-12",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "methane, dichlorodifluoro-, cfc-12",
        compartment: Compartment::AirNonUrban,
        canonical_cas: Some("75-71-8"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9657-0050c2490048",
            ef31_name: "CFC-12",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "methane, dichlorofluoro-, hcfc-21",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("75-43-4"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-965c-0050c2490048",
            ef31_name: "HCFC-21",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "methane, dichlorofluoro-, hcfc-21",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("75-43-4"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a919-0050c2490048",
            ef31_name: "HCFC-21",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "methane, difluoro-, hfc-32",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("75-10-5"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9ca4-0050c2490048",
            ef31_name: "HFC-32",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "methane, difluoro-, hfc-32",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("75-10-5"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9ca6-0050c2490048",
            ef31_name: "HFC-32",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "methane, monochloro-, r-40",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("74-87-3"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9677-0050c2490048",
            ef31_name: "chloromethane",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "methane, monochloro-, r-40",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("74-87-3"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9679-0050c2490048",
            ef31_name: "chloromethane",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "methane, monochloro-, r-40",
        compartment: Compartment::AirNonUrban,
        canonical_cas: Some("74-87-3"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-967a-0050c2490048",
            ef31_name: "chloromethane",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "methane, monochloro-, r-40",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("74-87-3"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-967b-0050c2490048",
            ef31_name: "chloromethane",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "methane, monochloro-, r-40",
        compartment: Compartment::WaterUnspecified,
        canonical_cas: Some("74-87-3"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-967d-0050c2490048",
            ef31_name: "chloromethane",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "methane, tetrachloro-, cfc-10",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("56-23-5"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a929-0050c2490048",
            ef31_name: "CFC-10",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "methane, tetrachloro-, cfc-10",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("56-23-5"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a92b-0050c2490048",
            ef31_name: "CFC-10",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "methane, tetrachloro-, cfc-10",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("56-23-5"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a92d-0050c2490048",
            ef31_name: "CFC-10",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "methane, tetrachloro-, cfc-10",
        compartment: Compartment::WaterUnspecified,
        canonical_cas: Some("56-23-5"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a92f-0050c2490048",
            ef31_name: "CFC-10",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "methane, tetrachloro-, cfc-10",
        compartment: Compartment::WaterLongTerm,
        canonical_cas: Some("56-23-5"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a92e-0050c2490048",
            ef31_name: "CFC-10",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "methane, tetrafluoro-, cfc-14",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("75-73-0"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9680-0050c2490048",
            ef31_name: "FC-14",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "methane, tetrafluoro-, cfc-14",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("75-73-0"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9682-0050c2490048",
            ef31_name: "FC-14",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "methane, trichlorofluoro-, cfc-11",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("75-69-4"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-9e51-0050c2490048",
            ef31_name: "CFC-11",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "methane, trichlorofluoro-, cfc-11",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("75-69-4"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-9e53-0050c2490048",
            ef31_name: "CFC-11",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "methane, trifluoro-, hfc-23",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("75-46-7"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-9e55-0050c2490048",
            ef31_name: "HFC-23",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "methane, trifluoro-, hfc-23",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("75-46-7"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-9e57-0050c2490048",
            ef31_name: "HFC-23",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "methane, trifluoro-, hfc-23",
        compartment: Compartment::AirNonUrban,
        canonical_cas: Some("75-46-7"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-9e58-0050c2490048",
            ef31_name: "HFC-23",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "methane, trifluoro-, hfc-23",
        compartment: Compartment::AirLongTerm,
        canonical_cas: Some("75-46-7"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-9e56-0050c2490048",
            ef31_name: "HFC-23",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "methanesulfonic acid",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("75-75-2"),
        target: ExtendedTarget {
            ef31_uuid: "3d792c3e-d67c-4539-83a5-0f7b6b238b1c",
            ef31_name: "Methanesulfonic acid",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "methanol",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("67-56-1"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a935-0050c2490048",
            ef31_name: "methanol",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "methanol",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("67-56-1"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a937-0050c2490048",
            ef31_name: "methanol",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "methanol",
        compartment: Compartment::AirNonUrban,
        canonical_cas: Some("67-56-1"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a938-0050c2490048",
            ef31_name: "methanol",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "methanol",
        compartment: Compartment::AirStratosphere,
        canonical_cas: Some("67-56-1"),
        target: ExtendedTarget {
            ef31_uuid: "d86c88f5-6555-11dd-ad8b-0800200c9a66",
            ef31_name: "methanol",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "methanol",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("67-56-1"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a939-0050c2490048",
            ef31_name: "methanol",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "methanol",
        compartment: Compartment::WaterSea,
        canonical_cas: Some("67-56-1"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a93d-0050c2490048",
            ef31_name: "methanol",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "methanol",
        compartment: Compartment::WaterUnspecified,
        canonical_cas: Some("67-56-1"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a93b-0050c2490048",
            ef31_name: "methanol",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "methomyl",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("16752-77-5"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a940-0050c2490048",
            ef31_name: "methomyl",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "methomyl",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("16752-77-5"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a944-0050c2490048",
            ef31_name: "methomyl",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "methomyl",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("16752-77-5"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a93e-0050c2490048",
            ef31_name: "methomyl",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "methyl acetate",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("79-20-9"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9690-0050c2490048",
            ef31_name: "methyl acetate",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "methyl acetate",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("79-20-9"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9692-0050c2490048",
            ef31_name: "methyl acetate",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "methyl acetate",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("79-20-9"),
        target: ExtendedTarget {
            ef31_uuid: "e2fb04d0-6555-11dd-ad8b-0800200c9a66",
            ef31_name: "methyl acetate",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "methyl acrylate",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("96-33-3"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a8d7-0050c2490048",
            ef31_name: "methyl acrylate",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "methyl acrylate",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("96-33-3"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a8d9-0050c2490048",
            ef31_name: "methyl acrylate",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "methyl acrylate",
        compartment: Compartment::AirLongTerm,
        canonical_cas: Some("96-33-3"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a8d8-0050c2490048",
            ef31_name: "methyl acrylate",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "methyl acrylate",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("96-33-3"),
        target: ExtendedTarget {
            ef31_uuid: "e2fb79ef-6555-11dd-ad8b-0800200c9a66",
            ef31_name: "methyl acrylate",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "methyl borate",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("121-43-7"),
        target: ExtendedTarget {
            ef31_uuid: "24dc1383-a758-4909-92fc-44ad22fb64d8",
            ef31_name: "methyl borate",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "methyl borate",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("121-43-7"),
        target: ExtendedTarget {
            ef31_uuid: "dc1c11e2-4bc8-45aa-8819-a3d20b22f807",
            ef31_name: "Methyl borate",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "methyl ethyl ketone",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("78-93-3"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-afc7-0050c2490048",
            ef31_name: "methyl ethyl ketone",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "methyl ethyl ketone",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("78-93-3"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-afc9-0050c2490048",
            ef31_name: "methyl ethyl ketone",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "methyl ethyl ketone",
        compartment: Compartment::AirNonUrban,
        canonical_cas: Some("78-93-3"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-afca-0050c2490048",
            ef31_name: "methyl ethyl ketone",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "methyl formate",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("107-31-3"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-afcf-0050c2490048",
            ef31_name: "methyl formate",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "methyl formate",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("107-31-3"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a98a-0050c2490048",
            ef31_name: "methyl formate",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "methyl formate",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("107-31-3"),
        target: ExtendedTarget {
            ef31_uuid: "f214600d-6555-11dd-ad8b-0800200c9a66",
            ef31_name: "methyl formate",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "methyl lactate",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("547-64-8"),
        target: ExtendedTarget {
            ef31_uuid: "7068ccbf-9303-4a94-b63c-e8da4fb18afb",
            ef31_name: "methyl lactate",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "methyl mercaptan",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("74-93-1"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-9e59-0050c2490048",
            ef31_name: "methyl mercaptan",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "methyl methacrylate",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("80-62-6"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a9a5-0050c2490048",
            ef31_name: "methyl methacrylate",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "methylamine",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("74-89-5"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a954-0050c2490048",
            ef31_name: "methylamine",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "methylamine",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("74-89-5"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a956-0050c2490048",
            ef31_name: "methylamine",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "methylamine",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("74-89-5"),
        target: ExtendedTarget {
            ef31_uuid: "d86cd6e1-6555-11dd-ad8b-0800200c9a66",
            ef31_name: "methylamine",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "methylamine",
        compartment: Compartment::WaterUnspecified,
        canonical_cas: Some("74-89-5"),
        target: ExtendedTarget {
            ef31_uuid: "d86cd6e6-6555-11dd-ad8b-0800200c9a66",
            ef31_name: "methylamine",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "metiram",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("9006-42-2"),
        target: ExtendedTarget {
            ef31_uuid: "d9870081-955d-4395-90b3-105da0195477",
            ef31_name: "metiram",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "metolachlor",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("51218-45-2"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-afea-0050c2490048",
            ef31_name: "metolachlor",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "metosulam",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("139528-85-1"),
        target: ExtendedTarget {
            ef31_uuid: "ebee5f8e-9bcc-4cfd-9ea5-b555946efea6",
            ef31_name: "Metosulam",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "metribuzin",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("21087-64-9"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-afd4-0050c2490048",
            ef31_name: "metribuzin",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "metsulfuron-methyl",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("74223-64-6"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-afdf-0050c2490048",
            ef31_name: "metsulfuron-methyl",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "molinate",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("2212-67-1"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a892-0050c2490048",
            ef31_name: "molinate",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "molybdenum",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("7439-98-7"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a75d-0050c2490048",
            ef31_name: "molybdenum",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "molybdenum",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("7439-98-7"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a75f-0050c2490048",
            ef31_name: "molybdenum",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "molybdenum",
        compartment: Compartment::AirNonUrban,
        canonical_cas: Some("7439-98-7"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a760-0050c2490048",
            ef31_name: "molybdenum",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "molybdenum",
        compartment: Compartment::AirLongTerm,
        canonical_cas: Some("7439-98-7"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a75e-0050c2490048",
            ef31_name: "molybdenum",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "molybdenum",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("7439-98-7"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a761-0050c2490048",
            ef31_name: "molybdenum",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "molybdenum",
        compartment: Compartment::WaterSea,
        canonical_cas: Some("7439-98-7"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-ac33-0050c2490048",
            ef31_name: "molybdenum",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "molybdenum",
        compartment: Compartment::WaterUnspecified,
        canonical_cas: Some("7439-98-7"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-ac31-0050c2490048",
            ef31_name: "molybdenum",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "molybdenum",
        compartment: Compartment::WaterLongTerm,
        canonical_cas: Some("7439-98-7"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a762-0050c2490048",
            ef31_name: "molybdenum",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "molybdenum",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("7439-98-7"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a75b-0050c2490048",
            ef31_name: "molybdenum",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "molybdenum",
        compartment: Compartment::SoilNonAgricultural,
        canonical_cas: Some("7439-98-7"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-ac32-0050c2490048",
            ef31_name: "molybdenum",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "molybdenum",
        compartment: Compartment::SoilUnspecified,
        canonical_cas: Some("7439-98-7"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a75c-0050c2490048",
            ef31_name: "molybdenum",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "molybdenum",
        compartment: Compartment::ResourceGround,
        canonical_cas: Some("7439-98-7"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a2be-0050c2490048",
            ef31_name: "molybdenum",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "molybdenum, 0.010% in sulfide, mo 8.2e-3% and cu 1.83% in crude ore",
        compartment: Compartment::ResourceGround,
        canonical_cas: Some("7439-98-7"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a2be-0050c2490048",
            ef31_name: "molybdenum",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "molybdenum, 0.014% in sulfide, mo 8.2e-3% and cu 0.81% in crude ore",
        compartment: Compartment::ResourceGround,
        canonical_cas: Some("7439-98-7"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a2be-0050c2490048",
            ef31_name: "molybdenum",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "molybdenum, 0.016% in sulfide, mo 8.2e-3% and cu 0.27% in crude ore",
        compartment: Compartment::ResourceGround,
        canonical_cas: Some("7439-98-7"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a2be-0050c2490048",
            ef31_name: "molybdenum",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "molybdenum, 0.022% in sulfide, mo 8.2e-3% and cu 0.22% in crude ore",
        compartment: Compartment::ResourceGround,
        canonical_cas: Some("7439-98-7"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a2be-0050c2490048",
            ef31_name: "molybdenum",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "molybdenum, 0.022% in sulfide, mo 8.2e-3% and cu 0.36% in crude ore",
        compartment: Compartment::ResourceGround,
        canonical_cas: Some("7439-98-7"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a2be-0050c2490048",
            ef31_name: "molybdenum",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "molybdenum, 0.025% in sulfide, mo 8.2e-3% and cu 0.39% in crude ore",
        compartment: Compartment::ResourceGround,
        canonical_cas: Some("7439-98-7"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a2be-0050c2490048",
            ef31_name: "molybdenum",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "monocrotophos",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("6923-22-4"),
        target: ExtendedTarget {
            ef31_uuid: "ca40df09-f9a7-410f-b878-3e549667d1c9",
            ef31_name: "monocrotophos",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "monoethanolamine",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("141-43-5"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a9d1-0050c2490048",
            ef31_name: "monoethanolamine",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "monoethanolamine",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("141-43-5"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a9d3-0050c2490048",
            ef31_name: "monoethanolamine",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "monosodium acid methanearsonate",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("2163-80-6"),
        target: ExtendedTarget {
            ef31_uuid: "2f044334-11c9-47a2-a440-678c2da52113",
            ef31_name: "sodium methylarsonate",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "myclobutanil",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("88671-89-0"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a216-0050c2490048",
            ef31_name: "systhane",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "n-(2,3-dichloro-4-hydroxyphenyl)-1-methylcyclohexane-1-carboxamide",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("126833-17-8"),
        target: ExtendedTarget {
            ef31_uuid: "2bbc8a79-08c6-4252-8b42-d0ea63d39018",
            ef31_name: "n-(2,3-dichloro-4-hydroxyphenyl)-1-methylcyclohexanecarboxamide",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "n-octane",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("111-65-9"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9734-0050c2490048",
            ef31_name: "octane",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "naled",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("300-76-5"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-a278-0050c2490048",
            ef31_name: "naled",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "naphthalene",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("91-20-3"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a682-0050c2490048",
            ef31_name: "naphthalene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "naphthalene",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("91-20-3"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a684-0050c2490048",
            ef31_name: "naphthalene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "naphthalene",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("91-20-3"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a686-0050c2490048",
            ef31_name: "naphthalene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "naphthalene",
        compartment: Compartment::WaterSea,
        canonical_cas: Some("91-20-3"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a9e5-0050c2490048",
            ef31_name: "naphthalene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "napropamide",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("15299-99-7"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a9e6-0050c2490048",
            ef31_name: "napropamide",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "nickel",
        compartment: Compartment::AirStratosphere,
        canonical_cas: Some("7440-02-0"),
        target: ExtendedTarget {
            ef31_uuid: "2905510b-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "nickel",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "nickel",
        compartment: Compartment::AirLongTerm,
        canonical_cas: Some("7440-02-0"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-96c9-0050c2490048",
            ef31_name: "nickel",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "nickel",
        compartment: Compartment::WaterSea,
        canonical_cas: Some("7440-02-0"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-96d0-0050c2490048",
            ef31_name: "nickel",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "nickel",
        compartment: Compartment::WaterUnspecified,
        canonical_cas: Some("7440-02-0"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-96ce-0050c2490048",
            ef31_name: "nickel",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "nickel",
        compartment: Compartment::WaterLongTerm,
        canonical_cas: Some("7440-02-0"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-96cd-0050c2490048",
            ef31_name: "nickel",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "nickel",
        compartment: Compartment::SoilNonAgricultural,
        canonical_cas: Some("7440-02-0"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-96cf-0050c2490048",
            ef31_name: "nickel",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "nickel",
        compartment: Compartment::SoilUnspecified,
        canonical_cas: Some("7440-02-0"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-96c7-0050c2490048",
            ef31_name: "nickel",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "nicosulfuron",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("111991-09-4"),
        target: ExtendedTarget {
            ef31_uuid: "0a51e24a-6201-47bb-b8f2-eb52bca60c83",
            ef31_name: "nicosulfuron",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "nitrate",
        compartment: Compartment::AirLongTerm,
        canonical_cas: Some("14797-55-8"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-96d8-0050c2490048",
            ef31_name: "nitrate",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "nitric acid",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("7697-37-2"),
        target: ExtendedTarget {
            ef31_uuid: "fe89e0fa-8754-4699-bd86-9e0a727e952b",
            ef31_name: "nitric acid",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "nitric acid",
        compartment: Compartment::WaterUnspecified,
        canonical_cas: Some("7697-37-2"),
        target: ExtendedTarget {
            ef31_uuid: "b0f52c57-88d8-4f30-b121-50a8aa1d3cc9",
            ef31_name: "nitric acid",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "nitrite",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("14797-65-0"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-96e0-0050c2490048",
            ef31_name: "nitrite",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "nitrite",
        compartment: Compartment::WaterSea,
        canonical_cas: Some("14797-65-0"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-96e3-0050c2490048",
            ef31_name: "nitrite",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "nitrite",
        compartment: Compartment::WaterUnspecified,
        canonical_cas: Some("14797-65-0"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-96e2-0050c2490048",
            ef31_name: "nitrite",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "nitrite",
        compartment: Compartment::WaterLongTerm,
        canonical_cas: Some("14797-65-0"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-96e1-0050c2490048",
            ef31_name: "nitrite",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "nitrobenzene",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("98-95-3"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-aa10-0050c2490048",
            ef31_name: "nitrobenzene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "nitrobenzene",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("98-95-3"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-aa12-0050c2490048",
            ef31_name: "nitrobenzene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "nitrobenzene",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("98-95-3"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-aa14-0050c2490048",
            ef31_name: "nitrobenzene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "nitrobenzene",
        compartment: Compartment::WaterUnspecified,
        canonical_cas: Some("98-95-3"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-aa16-0050c2490048",
            ef31_name: "nitrobenzene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "nitrogen fluoride",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("7783-54-2"),
        target: ExtendedTarget {
            ef31_uuid: "23bfd19e-9751-4b06-81f4-93b069a3fd56",
            ef31_name: "nitrogen trifluoride",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "nitrogen fluoride",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("7783-54-2"),
        target: ExtendedTarget {
            ef31_uuid: "db7982d3-297b-453d-a310-99f2f1ee5cf1",
            ef31_name: "nitrogen trifluoride",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "norflurazon",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("27314-13-2"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9569-0050c2490048",
            ef31_name: "norflurazon",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "o-xylene",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("95-47-6"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-974c-0050c2490048",
            ef31_name: "o-xylene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "o-xylene",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("95-47-6"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-974e-0050c2490048",
            ef31_name: "o-xylene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "o-xylene",
        compartment: Compartment::AirNonUrban,
        canonical_cas: Some("95-47-6"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-974f-0050c2490048",
            ef31_name: "o-xylene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "o-xylene",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("95-47-6"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9751-0050c2490048",
            ef31_name: "o-xylene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "o-xylene",
        compartment: Compartment::WaterUnspecified,
        canonical_cas: Some("95-47-6"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9753-0050c2490048",
            ef31_name: "o-xylene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "occupation, agriculture",
        compartment: Compartment::LandOccupation,
        canonical_cas: None,
        target: ExtendedTarget {
            ef31_uuid: "e1d56d4e-afe3-4b92-bd51-0a21f75e50a8",
            ef31_name: "agriculture",
            target_unit: "m2*a",
        },
    },
    ExtendedNameEntry {
        name_key: "occupation, agriculture, mosaic",
        compartment: Compartment::LandOccupation,
        canonical_cas: None,
        target: ExtendedTarget {
            ef31_uuid: "1d443c61-ff6f-419a-99a8-9ff3055f4922",
            ef31_name: "agriculture, mosaic",
            target_unit: "m2*a",
        },
    },
    ExtendedNameEntry {
        name_key: "occupation, construction site",
        compartment: Compartment::LandOccupation,
        canonical_cas: None,
        target: ExtendedTarget {
            ef31_uuid: "2de36d9f-313b-4fb1-8060-676eecbfec29",
            ef31_name: "construction site",
            target_unit: "m2*a",
        },
    },
    ExtendedNameEntry {
        name_key: "occupation, dump site",
        compartment: Compartment::LandOccupation,
        canonical_cas: None,
        target: ExtendedTarget {
            ef31_uuid: "616ab5c3-116f-4fbb-bc6b-196318afe5be",
            ef31_name: "dump site",
            target_unit: "m2*a",
        },
    },
    ExtendedNameEntry {
        name_key: "occupation, forest, intensive",
        compartment: Compartment::LandOccupation,
        canonical_cas: None,
        target: ExtendedTarget {
            ef31_uuid: "eb01bbdf-8977-4dd2-9c20-9d59d6f8a71f",
            ef31_name: "forest, intensive",
            target_unit: "m2*a",
        },
    },
    ExtendedNameEntry {
        name_key: "occupation, industrial area",
        compartment: Compartment::LandOccupation,
        canonical_cas: None,
        target: ExtendedTarget {
            ef31_uuid: "eb84226d-129f-49d8-8d69-cc484b7a6cbf",
            ef31_name: "industrial area",
            target_unit: "m2*a",
        },
    },
    ExtendedNameEntry {
        name_key: "occupation, mineral extraction site",
        compartment: Compartment::LandOccupation,
        canonical_cas: None,
        target: ExtendedTarget {
            ef31_uuid: "b0744c5e-9859-470f-99dc-b117be5a32c5",
            ef31_name: "mineral extraction site",
            target_unit: "m2*a",
        },
    },
    ExtendedNameEntry {
        name_key: "occupation, traffic area, rail network",
        compartment: Compartment::LandOccupation,
        canonical_cas: None,
        target: ExtendedTarget {
            ef31_uuid: "e1f89e32-e86c-452d-91bc-57d93ded3d0d",
            ef31_name: "traffic area, rail network",
            target_unit: "m2*a",
        },
    },
    ExtendedNameEntry {
        name_key: "occupation, traffic area, rail/road embankment",
        compartment: Compartment::LandOccupation,
        canonical_cas: None,
        target: ExtendedTarget {
            ef31_uuid: "1dea9abe-eef4-4e7e-9439-fa041242ceb5",
            ef31_name: "traffic area, rail/road embankment",
            target_unit: "m2*a",
        },
    },
    ExtendedNameEntry {
        name_key: "occupation, traffic area, road network",
        compartment: Compartment::LandOccupation,
        canonical_cas: None,
        target: ExtendedTarget {
            ef31_uuid: "92f1554f-121d-4f07-a1bb-b07cd2f7c2f5",
            ef31_name: "traffic area, road network",
            target_unit: "m2*a",
        },
    },
    ExtendedNameEntry {
        name_key: "occupation, unspecified, used",
        compartment: Compartment::LandOccupation,
        canonical_cas: None,
        target: ExtendedTarget {
            ef31_uuid: "3b93ab27-c0b5-4376-be16-7946c7dd6d87",
            ef31_name: "unspecified, used",
            target_unit: "m2*a",
        },
    },
    ExtendedNameEntry {
        name_key: "occupation, urban, continuously built",
        compartment: Compartment::LandOccupation,
        canonical_cas: None,
        target: ExtendedTarget {
            ef31_uuid: "6d34cf70-c64e-4a5b-8738-fd6e3237888f",
            ef31_name: "urban, continuously built",
            target_unit: "m2*a",
        },
    },
    ExtendedNameEntry {
        name_key: "occupation, urban, discontinuously built",
        compartment: Compartment::LandOccupation,
        canonical_cas: None,
        target: ExtendedTarget {
            ef31_uuid: "0860f823-69da-48ae-b3ea-4ede3b661b7d",
            ef31_name: "urban, discontinuously built",
            target_unit: "m2*a",
        },
    },
    ExtendedNameEntry {
        name_key: "oils, unspecified",
        compartment: Compartment::WaterFresh,
        canonical_cas: None,
        target: ExtendedTarget {
            ef31_uuid: "76dffe8f-8e29-4301-bb1c-e1a9b2bbb7bc",
            ef31_name: "Oils, unspecified",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "oils, unspecified",
        compartment: Compartment::WaterSea,
        canonical_cas: None,
        target: ExtendedTarget {
            ef31_uuid: "01fb7ed6-2137-4226-ad46-438965f1bb78",
            ef31_name: "Oils, unspecified",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "oils, unspecified",
        compartment: Compartment::WaterUnspecified,
        canonical_cas: None,
        target: ExtendedTarget {
            ef31_uuid: "f0eb7560-7e0c-4205-ac9b-7a572dde4a42",
            ef31_name: "Oils, unspecified",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "oils, unspecified",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: None,
        target: ExtendedTarget {
            ef31_uuid: "6d73b7ac-f6f3-4eb7-9607-992bbfb18d44",
            ef31_name: "Oils, unspecified",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "oils, unspecified",
        compartment: Compartment::SoilNonAgricultural,
        canonical_cas: None,
        target: ExtendedTarget {
            ef31_uuid: "f3a46e24-de9e-4796-be40-eb4221021334",
            ef31_name: "Oils, unspecified",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "oils, unspecified",
        compartment: Compartment::SoilUnspecified,
        canonical_cas: None,
        target: ExtendedTarget {
            ef31_uuid: "d69e658d-4380-4652-ba6d-4de8bde32fdb",
            ef31_name: "Oils, unspecified",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "orbencarb",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("34622-58-7"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9737-0050c2490048",
            ef31_name: "orbencarb",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "oxamyl",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("23135-22-0"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-973a-0050c2490048",
            ef31_name: "oxamyl",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "oxydemeton methyl",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("301-12-2"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-92ac-0050c2490048",
            ef31_name: "demeton-s-methyl sulfoxide",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "oxyfluorfen",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("42874-03-3"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-9ef3-0050c2490048",
            ef31_name: "oxyfluorofen",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "p-cyanophenol",
        compartment: Compartment::SoilNonAgricultural,
        canonical_cas: Some("767-00-0"),
        target: ExtendedTarget {
            ef31_uuid: "36d9a388-bbf2-487f-8194-6daaa8d0d2be",
            ef31_name: "4-hydroxybenzonitrile",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "palladium, pd 2.0e-4%, pt 4.8e-4%, rh 2.4e-5%, ni 3.7e-2%, cu 5.2e-2% in ore",
        compartment: Compartment::ResourceGround,
        canonical_cas: Some("7440-05-3"),
        target: ExtendedTarget {
            ef31_uuid: "e2fb2bc2-6555-11dd-ad8b-0800200c9a66",
            ef31_name: "palladium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "palladium, pd 7.3e-4%, pt 2.5e-4%, rh 2.0e-5%, ni 2.3e+0%, cu 3.2e+0% in ore",
        compartment: Compartment::ResourceGround,
        canonical_cas: Some("7440-05-3"),
        target: ExtendedTarget {
            ef31_uuid: "e2fb2bc2-6555-11dd-ad8b-0800200c9a66",
            ef31_name: "palladium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "paraffins",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("8002-74-2"),
        target: ExtendedTarget {
            ef31_uuid: "96cf4087-68f9-431f-9ef0-3185cc1449e1",
            ef31_name: "Paraffins",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "paraquat",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("4685-14-7"),
        target: ExtendedTarget {
            ef31_uuid: "e1baa14e-3363-4e99-91cb-a93aa8d295a7",
            ef31_name: "1,1'-dimethyl-4,4'-bipyridinium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "parathion",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("56-38-2"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-909d-0050c2490048",
            ef31_name: "parathion",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "penconazole",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("66246-88-6"),
        target: ExtendedTarget {
            ef31_uuid: "6614a56b-f554-45e1-bed2-16fac9da24e0",
            ef31_name: "1-[2-(2,4-dichlorophenyl)pentyl]-1H-1,2,4-triazole",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "pendimethalin",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("40487-42-1"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-ae39-0050c2490048",
            ef31_name: "pendimethalin",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "pentane",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("109-66-0"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-a02e-0050c2490048",
            ef31_name: "pentane",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "pentane",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("109-66-0"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-a030-0050c2490048",
            ef31_name: "pentane",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "pentane",
        compartment: Compartment::AirNonUrban,
        canonical_cas: Some("109-66-0"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-a031-0050c2490048",
            ef31_name: "pentane",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "pentane, 2-methyl-",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("107-83-5"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-a01f-0050c2490048",
            ef31_name: "2-methylpentane",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "pentane, perfluoro-",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("678-26-2"),
        target: ExtendedTarget {
            ef31_uuid: "a19c0cee-e251-11e6-bf01-fe55135034f3",
            ef31_name: "PFC-41-12",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "permethrin",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("52645-53-1"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-9fe7-0050c2490048",
            ef31_name: "permethrin",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "petrol",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("86290-81-5"),
        target: ExtendedTarget {
            ef31_uuid: "cb8212a3-62e9-446a-b8b1-62f4a59b5897",
            ef31_name: "gasoline",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "phenanthrene",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("85-01-8"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-9fdc-0050c2490048",
            ef31_name: "phenanthrene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "phenmedipham",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("13684-63-4"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-aa38-0050c2490048",
            ef31_name: "phenmedipham",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "phenol",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("108-95-2"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-aa41-0050c2490048",
            ef31_name: "phenol",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "phenol",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("108-95-2"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9759-0050c2490048",
            ef31_name: "phenol",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "phenol",
        compartment: Compartment::AirNonUrban,
        canonical_cas: Some("108-95-2"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-975a-0050c2490048",
            ef31_name: "phenol",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "phenol",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("108-95-2"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-975b-0050c2490048",
            ef31_name: "phenol",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "phenol",
        compartment: Compartment::WaterSea,
        canonical_cas: Some("108-95-2"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-975f-0050c2490048",
            ef31_name: "phenol",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "phenol",
        compartment: Compartment::WaterUnspecified,
        canonical_cas: Some("108-95-2"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-975d-0050c2490048",
            ef31_name: "phenol",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "phenol, 2,4-dichloro-",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("120-83-2"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-976f-0050c2490048",
            ef31_name: "2,4-dichlorophenol",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "phenol, 2-chloro-",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("95-57-8"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9778-0050c2490048",
            ef31_name: "2-chlorophenol",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "phenol, 2-chloro-",
        compartment: Compartment::WaterUnspecified,
        canonical_cas: Some("95-57-8"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-90e3-0050c2490048",
            ef31_name: "2-chlorophenol",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "phenol, 4-chloro-",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("106-48-9"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a014-0050c2490048",
            ef31_name: "4-chlorophenol",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "phenol, pentachloro-",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("87-86-5"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9127-0050c2490048",
            ef31_name: "pentachlorophenol",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "phenol, pentachloro-",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("87-86-5"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9129-0050c2490048",
            ef31_name: "pentachlorophenol",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "phenol, pentachloro-",
        compartment: Compartment::AirNonUrban,
        canonical_cas: Some("87-86-5"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-a099-0050c2490048",
            ef31_name: "pentachlorophenol",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "phenol, pentachloro-",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("87-86-5"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-aa59-0050c2490048",
            ef31_name: "pentachlorophenol",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "phorate",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("298-02-2"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9825-0050c2490048",
            ef31_name: "phorate",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "phosmet",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("732-11-6"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-984a-0050c2490048",
            ef31_name: "phosmet",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "phosphate",
        compartment: Compartment::SoilNonAgricultural,
        canonical_cas: Some("14265-44-2"),
        target: ExtendedTarget {
            ef31_uuid: "32ccd36d-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "phosphate",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "phosphine",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("7803-51-2"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-978b-0050c2490048",
            ef31_name: "phosphine",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "phosphine",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("7803-51-2"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-978d-0050c2490048",
            ef31_name: "phosphine",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "phosphoric acid",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("7664-38-2"),
        target: ExtendedTarget {
            ef31_uuid: "09b39ba3-2ed7-451f-aa90-527d87fe1b67",
            ef31_name: "phosphoric acid",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "phosphorus",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("7723-14-0"),
        target: ExtendedTarget {
            ef31_uuid: "c322c9e3-e37c-416a-9bf1-216a18506386",
            ef31_name: "Phosphorus",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "phosphorus",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("7723-14-0"),
        target: ExtendedTarget {
            ef31_uuid: "e95d5dcf-1b81-4e2c-b4c9-76bb77acd56b",
            ef31_name: "Phosphorus",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "phosphorus",
        compartment: Compartment::AirNonUrban,
        canonical_cas: Some("7723-14-0"),
        target: ExtendedTarget {
            ef31_uuid: "3cdb5ab0-ab62-44d8-9d3a-52e6e228a581",
            ef31_name: "Phosphorus",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "phosphorus",
        compartment: Compartment::AirLongTerm,
        canonical_cas: Some("7723-14-0"),
        target: ExtendedTarget {
            ef31_uuid: "e35c0ce1-25df-4436-b462-e8c68197719d",
            ef31_name: "Phosphorus",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "phosphorus",
        compartment: Compartment::SoilNonAgricultural,
        canonical_cas: Some("7723-14-0"),
        target: ExtendedTarget {
            ef31_uuid: "63bdc31c-8ddf-4b10-bbe1-e27b57b9858b",
            ef31_name: "Phosphorus",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "phosphorus trichloride",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("7719-12-2"),
        target: ExtendedTarget {
            ef31_uuid: "9719ddd9-861d-43e6-8ff3-b38ff03541f9",
            ef31_name: "Phosphorus trichloride",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "picloram",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("1918-02-1"),
        target: ExtendedTarget {
            ef31_uuid: "d30218b2-2308-4f2a-a014-73437a69c537",
            ef31_name: "4-amino-3,5,6-trichloropyridine-2-carboxylic acid",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "picoxystrobin",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("117428-22-5"),
        target: ExtendedTarget {
            ef31_uuid: "f94bd30c-b337-49e3-871e-4d3a9d01cf51",
            ef31_name: "Picoxystrobin",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "piperonyl butoxide",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("51-03-6"),
        target: ExtendedTarget {
            ef31_uuid: "c04dff59-9caf-47de-89bb-c5217dba1f11",
            ef31_name: "2-(2-butoxyethoxy)ethyl 6-propylpiperonyl ether",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "pirimicarb",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("23103-98-2"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-aa8b-0050c2490048",
            ef31_name: "pirimicarb",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "platinum, pt 2.5e-4%, pd 7.3e-4%, rh 2.0e-5%, ni 2.3e+0%, cu 3.2e+0% in ore",
        compartment: Compartment::ResourceGround,
        canonical_cas: Some("7440-06-4"),
        target: ExtendedTarget {
            ef31_uuid: "041fab30-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "platinum",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "platinum, pt 4.8e-4%, pd 2.0e-4%, rh 2.4e-5%, ni 3.7e-2%, cu 5.2e-2% in ore",
        compartment: Compartment::ResourceGround,
        canonical_cas: Some("7440-06-4"),
        target: ExtendedTarget {
            ef31_uuid: "041fab30-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "platinum",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "plutonium-238",
        compartment: Compartment::AirNonUrban,
        canonical_cas: Some("13981-16-3"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-99d3-0050c2490048",
            ef31_name: "plutonium-238",
            target_unit: "kBq",
        },
    },
    ExtendedNameEntry {
        name_key: "plutonium-alpha",
        compartment: Compartment::AirNonUrban,
        canonical_cas: Some("7440-07-5"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-aa93-0050c2490048",
            ef31_name: "plutonium",
            target_unit: "kBq",
        },
    },
    ExtendedNameEntry {
        name_key: "polonium-210",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("13981-52-7"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-aa99-0050c2490048",
            ef31_name: "polonium-210",
            target_unit: "kBq",
        },
    },
    ExtendedNameEntry {
        name_key: "polonium-210",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("13981-52-7"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-97bd-0050c2490048",
            ef31_name: "polonium-210",
            target_unit: "kBq",
        },
    },
    ExtendedNameEntry {
        name_key: "polonium-210",
        compartment: Compartment::AirNonUrban,
        canonical_cas: Some("13981-52-7"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-97be-0050c2490048",
            ef31_name: "polonium-210",
            target_unit: "kBq",
        },
    },
    ExtendedNameEntry {
        name_key: "polychlorinated biphenyls",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("1336-36-3"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-97e4-0050c2490048",
            ef31_name: "polychlorinated biphenyls",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "polychlorinated biphenyls",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("1336-36-3"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-97e6-0050c2490048",
            ef31_name: "polychlorinated biphenyls",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "polychlorinated biphenyls",
        compartment: Compartment::AirNonUrban,
        canonical_cas: Some("1336-36-3"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-97e7-0050c2490048",
            ef31_name: "polychlorinated biphenyls",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "polychlorinated biphenyls",
        compartment: Compartment::WaterUnspecified,
        canonical_cas: Some("1336-36-3"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-97ea-0050c2490048",
            ef31_name: "polychlorinated biphenyls",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "potassium",
        compartment: Compartment::ResourceGround,
        canonical_cas: Some("7440-09-7"),
        target: ExtendedTarget {
            ef31_uuid: "041ff933-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "potassium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "prochloraz",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("67747-09-5"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-97d1-0050c2490048",
            ef31_name: "prochloraz",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "procymidone",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("32809-16-8"),
        target: ExtendedTarget {
            ef31_uuid: "87353ad1-06e8-47a1-91d1-c9df8f0ecfd6",
            ef31_name: "3-(3,5-dichlorophenyl)-1,5-dimethyl-3-azabicyclo[3.1.0]hexane-2,4-dione",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "profenofos",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("41198-08-7"),
        target: ExtendedTarget {
            ef31_uuid: "8e813e5a-151b-481d-95b1-07874b005438",
            ef31_name: "O-(4-bromo-2-chlorophenyl) O-ethyl S-propyl phosphorothioate",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "prohexadione-calcium",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("127277-53-6"),
        target: ExtendedTarget {
            ef31_uuid: "ba727a53-2c10-4993-b4a6-18b6257fe74e",
            ef31_name: "Prohexadione-calcium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "prometryn",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("7287-19-6"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a0bb-0050c2490048",
            ef31_name: "prometryn",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "pronamide",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("23950-58-5"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-981d-0050c2490048",
            ef31_name: "pronamide",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "propamocarb hcl",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("25606-41-1"),
        target: ExtendedTarget {
            ef31_uuid: "25eded36-bad4-429e-af33-0bc5ecf66bd1",
            ef31_name: "propyl [3-(dimethylamino)propyl]carbamate monohydrochloride",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "propanal",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("123-38-6"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-9f05-0050c2490048",
            ef31_name: "propanal",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "propanal",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("123-38-6"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-aae2-0050c2490048",
            ef31_name: "propanal",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "propanal",
        compartment: Compartment::AirNonUrban,
        canonical_cas: Some("123-38-6"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-aae3-0050c2490048",
            ef31_name: "propanal",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "propanal",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("123-38-6"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-aae4-0050c2490048",
            ef31_name: "propanal",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "propane",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("74-98-6"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-aae9-0050c2490048",
            ef31_name: "propane",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "propane",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("74-98-6"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-aaeb-0050c2490048",
            ef31_name: "propane",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "propane",
        compartment: Compartment::AirNonUrban,
        canonical_cas: Some("74-98-6"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9124-0050c2490048",
            ef31_name: "propane",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "propane, 1,2-dichloro-",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("78-87-5"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-ab1f-0050c2490048",
            ef31_name: "1,2-dichloropropane",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "propanil",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("709-98-8"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9d16-0050c2490048",
            ef31_name: "propanil",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "propaquizafop",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("111479-05-1"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-ab3a-0050c2490048",
            ef31_name: "propaquizafop",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "propargite",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("2312-35-8"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-99b6-0050c2490048",
            ef31_name: "propargite",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "propene",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("115-07-1"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-ab3d-0050c2490048",
            ef31_name: "propene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "propene",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("115-07-1"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-ab3f-0050c2490048",
            ef31_name: "propene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "propene",
        compartment: Compartment::AirNonUrban,
        canonical_cas: Some("115-07-1"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-ab40-0050c2490048",
            ef31_name: "propene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "propene",
        compartment: Compartment::AirStratosphere,
        canonical_cas: Some("115-07-1"),
        target: ExtendedTarget {
            ef31_uuid: "f2154a53-6555-11dd-ad8b-0800200c9a66",
            ef31_name: "propene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "propene",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("115-07-1"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-ab41-0050c2490048",
            ef31_name: "propene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "propiconazole",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("60207-90-1"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-ab48-0050c2490048",
            ef31_name: "propiconazole",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "propionic acid",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("79-09-4"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-ab4f-0050c2490048",
            ef31_name: "propionic acid",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "propionic acid",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("79-09-4"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-ab51-0050c2490048",
            ef31_name: "propionic acid",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "propionic acid",
        compartment: Compartment::AirNonUrban,
        canonical_cas: Some("79-09-4"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-987d-0050c2490048",
            ef31_name: "propionic acid",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "propionic acid",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("79-09-4"),
        target: ExtendedTarget {
            ef31_uuid: "e2fb04c7-6555-11dd-ad8b-0800200c9a66",
            ef31_name: "propionic acid",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "propoxycarbazone-sodium (prop)",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("181274-15-7"),
        target: ExtendedTarget {
            ef31_uuid: "aa50f9ca-306a-42fc-ab6a-edf719c4a289",
            ef31_name: "Propoxycarbazone-sodium (prop)",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "propylamine",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("107-10-8"),
        target: ExtendedTarget {
            ef31_uuid: "c75c7ec4-8e33-442e-aaa7-117c0cfbc6e5",
            ef31_name: "propylamine",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "propylamine",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("107-10-8"),
        target: ExtendedTarget {
            ef31_uuid: "a5582986-7f28-49ea-a279-5e443c09f713",
            ef31_name: "propylamine",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "propylene oxide",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("75-56-9"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-989f-0050c2490048",
            ef31_name: "propylene oxide",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "propylene oxide",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("75-56-9"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-98a1-0050c2490048",
            ef31_name: "propylene oxide",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "propylene oxide",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("75-56-9"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-98a3-0050c2490048",
            ef31_name: "propylene oxide",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "propylene oxide",
        compartment: Compartment::WaterUnspecified,
        canonical_cas: Some("75-56-9"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-ab6b-0050c2490048",
            ef31_name: "propylene oxide",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "prosulfuron",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("94125-34-5"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9a17-0050c2490048",
            ef31_name: "prosulfuron",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "prothioconazol",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("178928-70-6"),
        target: ExtendedTarget {
            ef31_uuid: "a75721cb-85d6-48ef-a6dd-b89bf5ef7358",
            ef31_name: "Prothioconazol",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "pymetrozine",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("123312-89-0"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9a24-0050c2490048",
            ef31_name: "pymetrozine",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "pyraclostrobin (prop)",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("175013-18-0"),
        target: ExtendedTarget {
            ef31_uuid: "d5bd7d7d-552f-42c3-a531-bc51e2e67ccd",
            ef31_name: "Pyraclostrobin (prop)",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "pyriproxyfen",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("95737-68-1"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a1ae-0050c2490048",
            ef31_name: "pyriproxyfen",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "pyrithiobac sodium salt",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("123343-16-8"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9a62-0050c2490048",
            ef31_name: "pyrithiobac-sodium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "quinclorac",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("84087-01-4"),
        target: ExtendedTarget {
            ef31_uuid: "1a291e1b-5570-4124-bc49-09266548ba10",
            ef31_name: "quinclorac",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "quizalofop ethyl ester",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("76578-14-8"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9a87-0050c2490048",
            ef31_name: "quizalofop-ethyl",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "radium-226",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("13982-63-3"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-aba6-0050c2490048",
            ef31_name: "radium-226",
            target_unit: "kBq",
        },
    },
    ExtendedNameEntry {
        name_key: "radium-226",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("13982-63-3"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-98bd-0050c2490048",
            ef31_name: "radium-226",
            target_unit: "kBq",
        },
    },
    ExtendedNameEntry {
        name_key: "radium-226",
        compartment: Compartment::AirNonUrban,
        canonical_cas: Some("13982-63-3"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-98be-0050c2490048",
            ef31_name: "radium-226",
            target_unit: "kBq",
        },
    },
    ExtendedNameEntry {
        name_key: "radium-226",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("13982-63-3"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-98bf-0050c2490048",
            ef31_name: "radium-226",
            target_unit: "kBq",
        },
    },
    ExtendedNameEntry {
        name_key: "radium-226",
        compartment: Compartment::WaterSea,
        canonical_cas: Some("13982-63-3"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-98c2-0050c2490048",
            ef31_name: "radium-226",
            target_unit: "kBq",
        },
    },
    ExtendedNameEntry {
        name_key: "radium-226",
        compartment: Compartment::WaterUnspecified,
        canonical_cas: Some("13982-63-3"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-98c1-0050c2490048",
            ef31_name: "radium-226",
            target_unit: "kBq",
        },
    },
    ExtendedNameEntry {
        name_key: "rhenium",
        compartment: Compartment::ResourceGround,
        canonical_cas: Some("7440-15-5"),
        target: ExtendedTarget {
            ef31_uuid: "1729c87c-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "rhenium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "rimsulfuron",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("122931-48-0"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-abbd-0050c2490048",
            ef31_name: "rimsulfuron",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "ruthenium-106",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("13967-48-1"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-abdb-0050c2490048",
            ef31_name: "ruthenium-106",
            target_unit: "kBq",
        },
    },
    ExtendedNameEntry {
        name_key: "ruthenium-106",
        compartment: Compartment::WaterSea,
        canonical_cas: Some("13967-48-1"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-abde-0050c2490048",
            ef31_name: "ruthenium-106",
            target_unit: "kBq",
        },
    },
    ExtendedNameEntry {
        name_key: "selenium",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("7782-49-2"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-abf3-0050c2490048",
            ef31_name: "selenium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "selenium",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("7782-49-2"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-98d3-0050c2490048",
            ef31_name: "selenium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "selenium",
        compartment: Compartment::AirNonUrban,
        canonical_cas: Some("7782-49-2"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-98d4-0050c2490048",
            ef31_name: "selenium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "selenium",
        compartment: Compartment::AirStratosphere,
        canonical_cas: Some("7782-49-2"),
        target: ExtendedTarget {
            ef31_uuid: "2905ed4f-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "selenium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "selenium",
        compartment: Compartment::AirLongTerm,
        canonical_cas: Some("7782-49-2"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-abf4-0050c2490048",
            ef31_name: "selenium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "selenium",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("7782-49-2"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-98d5-0050c2490048",
            ef31_name: "selenium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "selenium",
        compartment: Compartment::WaterSea,
        canonical_cas: Some("7782-49-2"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-98d9-0050c2490048",
            ef31_name: "selenium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "selenium",
        compartment: Compartment::WaterUnspecified,
        canonical_cas: Some("7782-49-2"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-98d7-0050c2490048",
            ef31_name: "selenium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "selenium",
        compartment: Compartment::WaterLongTerm,
        canonical_cas: Some("7782-49-2"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-98d6-0050c2490048",
            ef31_name: "selenium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "selenium",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("7782-49-2"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-abf1-0050c2490048",
            ef31_name: "selenium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "selenium",
        compartment: Compartment::SoilNonAgricultural,
        canonical_cas: Some("7782-49-2"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-98d8-0050c2490048",
            ef31_name: "selenium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "selenium",
        compartment: Compartment::SoilUnspecified,
        canonical_cas: Some("7782-49-2"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-abf2-0050c2490048",
            ef31_name: "selenium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "sethoxydim",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("74051-80-2"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a4e9-0050c2490048",
            ef31_name: "sethoxydim",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "silicon",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("7440-21-3"),
        target: ExtendedTarget {
            ef31_uuid: "af9bb66c-6341-4df4-8fbb-9820b6988016",
            ef31_name: "Silicon",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "silicon",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("7440-21-3"),
        target: ExtendedTarget {
            ef31_uuid: "380a7a76-9788-4246-b256-6940922549b6",
            ef31_name: "Silicon",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "silicon",
        compartment: Compartment::AirNonUrban,
        canonical_cas: Some("7440-21-3"),
        target: ExtendedTarget {
            ef31_uuid: "dd57e0e5-dc8d-4489-a752-4a756d5bb880",
            ef31_name: "Silicon",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "silicon",
        compartment: Compartment::AirLongTerm,
        canonical_cas: Some("7440-21-3"),
        target: ExtendedTarget {
            ef31_uuid: "28369627-b2d2-4e79-a86c-0a0b3b06dfb0",
            ef31_name: "Silicon",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "silicon",
        compartment: Compartment::WaterSea,
        canonical_cas: Some("7440-21-3"),
        target: ExtendedTarget {
            ef31_uuid: "8b2a2059-9415-47c3-af53-4b62968240f5",
            ef31_name: "Silicon",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "silicon",
        compartment: Compartment::WaterUnspecified,
        canonical_cas: Some("7440-21-3"),
        target: ExtendedTarget {
            ef31_uuid: "960cfc2d-d4b3-4f9b-8e81-b01fd84ad85a",
            ef31_name: "Silicon",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "silicon",
        compartment: Compartment::WaterLongTerm,
        canonical_cas: Some("7440-21-3"),
        target: ExtendedTarget {
            ef31_uuid: "33c7b302-b29b-4a19-b8dc-0a8999f15419",
            ef31_name: "Silicon",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "silicon",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("7440-21-3"),
        target: ExtendedTarget {
            ef31_uuid: "079ae29a-6951-4332-b6fa-ecb7bcab4b9c",
            ef31_name: "Silicon",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "silicon",
        compartment: Compartment::SoilNonAgricultural,
        canonical_cas: Some("7440-21-3"),
        target: ExtendedTarget {
            ef31_uuid: "a6ac16db-de27-4dae-86f2-26ceeaeb582d",
            ef31_name: "Silicon",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "silicon",
        compartment: Compartment::SoilUnspecified,
        canonical_cas: Some("7440-21-3"),
        target: ExtendedTarget {
            ef31_uuid: "af3d89b4-b895-4b9b-a3b6-47093c49c368",
            ef31_name: "Silicon",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "silicon",
        compartment: Compartment::ResourceGround,
        canonical_cas: Some("7440-21-3"),
        target: ExtendedTarget {
            ef31_uuid: "172a8bf6-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "silicon",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "silthiofam",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("175217-20-6"),
        target: ExtendedTarget {
            ef31_uuid: "088101f4-16a0-41cf-a64c-a9fafd7e582c",
            ef31_name: "Silthiofam",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "silver",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("7440-22-4"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-abf6-0050c2490048",
            ef31_name: "silver",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "silver",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("7440-22-4"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-abf8-0050c2490048",
            ef31_name: "silver",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "silver",
        compartment: Compartment::AirNonUrban,
        canonical_cas: Some("7440-22-4"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-abf9-0050c2490048",
            ef31_name: "silver",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "silver",
        compartment: Compartment::AirLongTerm,
        canonical_cas: Some("7440-22-4"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-abf7-0050c2490048",
            ef31_name: "silver",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "silver",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("7440-22-4"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-abfa-0050c2490048",
            ef31_name: "silver",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "silver",
        compartment: Compartment::WaterSea,
        canonical_cas: Some("7440-22-4"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-abfe-0050c2490048",
            ef31_name: "silver",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "silver",
        compartment: Compartment::WaterUnspecified,
        canonical_cas: Some("7440-22-4"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-abfc-0050c2490048",
            ef31_name: "silver",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "silver",
        compartment: Compartment::WaterLongTerm,
        canonical_cas: Some("7440-22-4"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-abfb-0050c2490048",
            ef31_name: "silver",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "silver",
        compartment: Compartment::SoilUnspecified,
        canonical_cas: Some("7440-22-4"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-abf5-0050c2490048",
            ef31_name: "silver",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "silver",
        compartment: Compartment::ResourceGround,
        canonical_cas: Some("7440-22-4"),
        target: ExtendedTarget {
            ef31_uuid: "172ab2d8-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "silver",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "silver, 0.007% in sulfide, ag 0.004%, pb, zn, cd, in",
        compartment: Compartment::ResourceGround,
        canonical_cas: Some("7440-22-4"),
        target: ExtendedTarget {
            ef31_uuid: "172ab2d8-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "silver",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "silver, 3.2ppm in sulfide, ag 1.2ppm, cu and te, in crude ore",
        compartment: Compartment::ResourceGround,
        canonical_cas: Some("7440-22-4"),
        target: ExtendedTarget {
            ef31_uuid: "172ab2d8-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "silver",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "silver, ag 2.1e-4%, au 2.1e-4%, in ore",
        compartment: Compartment::ResourceGround,
        canonical_cas: Some("7440-22-4"),
        target: ExtendedTarget {
            ef31_uuid: "172ab2d8-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "silver",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "silver, ag 4.2e-3%, au 1.1e-4%, in ore",
        compartment: Compartment::ResourceGround,
        canonical_cas: Some("7440-22-4"),
        target: ExtendedTarget {
            ef31_uuid: "172ab2d8-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "silver",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "silver, ag 4.6e-5%, au 1.3e-4%, in ore",
        compartment: Compartment::ResourceGround,
        canonical_cas: Some("7440-22-4"),
        target: ExtendedTarget {
            ef31_uuid: "172ab2d8-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "silver",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "silver, ag 9.7e-4%, au 9.7e-4%, zn 0.63%, cu 0.38%, pb 0.014%, in ore",
        compartment: Compartment::ResourceGround,
        canonical_cas: Some("7440-22-4"),
        target: ExtendedTarget {
            ef31_uuid: "172ab2d8-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "silver",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "silver-110",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("14391-76-5"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-98de-0050c2490048",
            ef31_name: "silver-110",
            target_unit: "kBq",
        },
    },
    ExtendedNameEntry {
        name_key: "simazine",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("122-34-9"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-98e2-0050c2490048",
            ef31_name: "simazine",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "sodium chlorate",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("7775-09-9"),
        target: ExtendedTarget {
            ef31_uuid: "460a32ad-85d2-4717-847e-6a8a5d213d5d",
            ef31_name: "Sodium chlorate",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "sodium chloride",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("7647-14-5"),
        target: ExtendedTarget {
            ef31_uuid: "6ac6aa34-734e-4128-b6a0-ed90dfa233f7",
            ef31_name: "sodium chloride",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "sodium chloride",
        compartment: Compartment::WaterUnspecified,
        canonical_cas: Some("7647-14-5"),
        target: ExtendedTarget {
            ef31_uuid: "4c2fea71-c33e-4819-b549-8f577cfb0481",
            ef31_name: "sodium chloride",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "sodium formate",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("141-53-7"),
        target: ExtendedTarget {
            ef31_uuid: "34707459-0ff3-4713-8334-9f63b4cbf68c",
            ef31_name: "sodium formate",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "sodium formate",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("141-53-7"),
        target: ExtendedTarget {
            ef31_uuid: "9b3eb5cd-1799-420f-a3e5-3a81bd2fb579",
            ef31_name: "sodium formate",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "sodium hydroxide",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("1310-73-2"),
        target: ExtendedTarget {
            ef31_uuid: "72848d23-c462-4f5b-ae59-34e6fa16103e",
            ef31_name: "sodium hydroxide",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "sodium hydroxide",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("1310-73-2"),
        target: ExtendedTarget {
            ef31_uuid: "4e3055e7-440f-43ee-899b-9cc87fe5f58c",
            ef31_name: "Sodium hydroxide",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "spiroxamine",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("118134-30-8"),
        target: ExtendedTarget {
            ef31_uuid: "379d2362-2896-4d93-a459-c879b3bbdab5",
            ef31_name: "Spiroxamine",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "strontium",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("7440-24-6"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-ac0a-0050c2490048",
            ef31_name: "strontium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "strontium",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("7440-24-6"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-ac0c-0050c2490048",
            ef31_name: "strontium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "strontium",
        compartment: Compartment::AirNonUrban,
        canonical_cas: Some("7440-24-6"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-ac0d-0050c2490048",
            ef31_name: "strontium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "strontium",
        compartment: Compartment::AirLongTerm,
        canonical_cas: Some("7440-24-6"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-ac0b-0050c2490048",
            ef31_name: "strontium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "strontium",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("7440-24-6"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-ac0e-0050c2490048",
            ef31_name: "strontium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "strontium",
        compartment: Compartment::WaterSea,
        canonical_cas: Some("7440-24-6"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9267-0050c2490048",
            ef31_name: "strontium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "strontium",
        compartment: Compartment::WaterUnspecified,
        canonical_cas: Some("7440-24-6"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9265-0050c2490048",
            ef31_name: "strontium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "strontium",
        compartment: Compartment::WaterLongTerm,
        canonical_cas: Some("7440-24-6"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9264-0050c2490048",
            ef31_name: "strontium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "strontium",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("7440-24-6"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-ac08-0050c2490048",
            ef31_name: "strontium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "strontium",
        compartment: Compartment::SoilNonAgricultural,
        canonical_cas: Some("7440-24-6"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9266-0050c2490048",
            ef31_name: "strontium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "strontium",
        compartment: Compartment::SoilUnspecified,
        canonical_cas: Some("7440-24-6"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-ac09-0050c2490048",
            ef31_name: "strontium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "strontium-90",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("10098-97-2"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-926c-0050c2490048",
            ef31_name: "strontium-90",
            target_unit: "kBq",
        },
    },
    ExtendedNameEntry {
        name_key: "strontium-90",
        compartment: Compartment::WaterSea,
        canonical_cas: Some("10098-97-2"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-9f07-0050c2490048",
            ef31_name: "strontium-90",
            target_unit: "kBq",
        },
    },
    ExtendedNameEntry {
        name_key: "styrene",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("100-42-5"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9910-0050c2490048",
            ef31_name: "styrene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "styrene",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("100-42-5"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9912-0050c2490048",
            ef31_name: "styrene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "styrene",
        compartment: Compartment::AirNonUrban,
        canonical_cas: Some("100-42-5"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9913-0050c2490048",
            ef31_name: "styrene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "styrene",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("100-42-5"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9915-0050c2490048",
            ef31_name: "styrene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "sulfentrazone",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("122836-35-5"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9b89-0050c2490048",
            ef31_name: "sulfentrazone",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "sulfosulfuron",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("141776-32-1"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9baa-0050c2490048",
            ef31_name: "sulfosulfuron",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "sulfur",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("7704-34-9"),
        target: ExtendedTarget {
            ef31_uuid: "2905c658-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "sulfur",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "sulfur",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("7704-34-9"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9926-0050c2490048",
            ef31_name: "sulfur",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "sulfur",
        compartment: Compartment::WaterSea,
        canonical_cas: Some("7704-34-9"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-9e69-0050c2490048",
            ef31_name: "sulfur",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "sulfur",
        compartment: Compartment::WaterUnspecified,
        canonical_cas: Some("7704-34-9"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-9e67-0050c2490048",
            ef31_name: "sulfur",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "sulfur",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("7704-34-9"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9924-0050c2490048",
            ef31_name: "sulfur",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "sulfur",
        compartment: Compartment::SoilNonAgricultural,
        canonical_cas: Some("7704-34-9"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-9e68-0050c2490048",
            ef31_name: "sulfur",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "sulfur",
        compartment: Compartment::SoilUnspecified,
        canonical_cas: Some("7704-34-9"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9925-0050c2490048",
            ef31_name: "sulfur",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "sulfur",
        compartment: Compartment::ResourceGround,
        canonical_cas: Some("7704-34-9"),
        target: ExtendedTarget {
            ef31_uuid: "1f30fd77-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "sulfur",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "sulfur trioxide",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("7446-11-9"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-96ec-0050c2490048",
            ef31_name: "sulfur trioxide",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "sulfur trioxide",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("7446-11-9"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-ac53-0050c2490048",
            ef31_name: "sulfur trioxide",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "sulfur trioxide",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("7446-11-9"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-ac55-0050c2490048",
            ef31_name: "sulfur trioxide",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "sulfuric acid",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("7664-93-9"),
        target: ExtendedTarget {
            ef31_uuid: "1f75e701-83a5-40fd-bc72-e65c3c3458a8",
            ef31_name: "sulphuric acid",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "sulfuric acid",
        compartment: Compartment::AirNonUrban,
        canonical_cas: Some("7664-93-9"),
        target: ExtendedTarget {
            ef31_uuid: "d73b7194-595b-4ff5-9080-21f5a979059b",
            ef31_name: "sulphuric acid",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "sulfuric acid",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("7664-93-9"),
        target: ExtendedTarget {
            ef31_uuid: "5648a1a0-ac6b-42f2-a2ef-d10aec10ed19",
            ef31_name: "sulphuric acid",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "t-butyl methyl ether",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("1634-04-4"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9934-0050c2490048",
            ef31_name: "tert-butyl methyl ether",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "t-butyl methyl ether",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("1634-04-4"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9936-0050c2490048",
            ef31_name: "tert-butyl methyl ether",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "t-butyl methyl ether",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("1634-04-4"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9938-0050c2490048",
            ef31_name: "tert-butyl methyl ether",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "t-butyl methyl ether",
        compartment: Compartment::WaterSea,
        canonical_cas: Some("1634-04-4"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-993b-0050c2490048",
            ef31_name: "tert-butyl methyl ether",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "t-butyl methyl ether",
        compartment: Compartment::WaterUnspecified,
        canonical_cas: Some("1634-04-4"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-993a-0050c2490048",
            ef31_name: "tert-butyl methyl ether",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "t-butylamine",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("75-64-9"),
        target: ExtendedTarget {
            ef31_uuid: "4a035aac-c6e9-43b6-96a6-9f45c93ce28a",
            ef31_name: "tert-butylamine",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "t-butylamine",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("75-64-9"),
        target: ExtendedTarget {
            ef31_uuid: "cff12f64-4450-4c71-a35c-1fb1ba3e2d87",
            ef31_name: "tert-butylamine",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "tantalum",
        compartment: Compartment::ResourceGround,
        canonical_cas: Some("7440-25-7"),
        target: ExtendedTarget {
            ef31_uuid: "1f314b75-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "tantalum",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "tebufenozide",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("112410-23-8"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a228-0050c2490048",
            ef31_name: "tebufenozide",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "tebupirimphos",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("96182-53-5"),
        target: ExtendedTarget {
            ef31_uuid: "685f0af6-4a95-4d7a-8a95-1e378e451c56",
            ef31_name: "tebupirimfos",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "teflubenzuron",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("83121-18-0"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9948-0050c2490048",
            ef31_name: "teflubenzuron",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "tefluthrin",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("79538-32-2"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9105-0050c2490048",
            ef31_name: "tefluthrin",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "tellurium",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("13494-80-9"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-ac69-0050c2490048",
            ef31_name: "tellurium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "tellurium",
        compartment: Compartment::ResourceGround,
        canonical_cas: Some("13494-80-9"),
        target: ExtendedTarget {
            ef31_uuid: "1f31999a-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "tellurium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "terbufos",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("13071-79-9"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a255-0050c2490048",
            ef31_name: "terbufos",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "terbufos",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("13071-79-9"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a259-0050c2490048",
            ef31_name: "terbufos",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "terbufos",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("13071-79-9"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a429-0050c2490048",
            ef31_name: "terbufos",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "tetramethyl ammonium hydroxide",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("75-59-2"),
        target: ExtendedTarget {
            ef31_uuid: "5a30a797-1a37-4fc3-9fd3-304949516f80",
            ef31_name: "Tetramethyl ammonium hydroxide",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "thallium",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("7440-28-0"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9963-0050c2490048",
            ef31_name: "thallium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "thallium",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("7440-28-0"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9965-0050c2490048",
            ef31_name: "thallium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "thallium",
        compartment: Compartment::AirNonUrban,
        canonical_cas: Some("7440-28-0"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9966-0050c2490048",
            ef31_name: "thallium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "thallium",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("7440-28-0"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9967-0050c2490048",
            ef31_name: "thallium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "thallium",
        compartment: Compartment::WaterUnspecified,
        canonical_cas: Some("7440-28-0"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9969-0050c2490048",
            ef31_name: "thallium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "thallium",
        compartment: Compartment::WaterLongTerm,
        canonical_cas: Some("7440-28-0"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9968-0050c2490048",
            ef31_name: "thallium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "thiamethoxam",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("153719-23-4"),
        target: ExtendedTarget {
            ef31_uuid: "7f67f3c2-f63d-44b3-ae69-c4ba4cd38079",
            ef31_name: "Thiamethoxam",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "thidiazuron",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("51707-55-2"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-aed3-0050c2490048",
            ef31_name: "thidiazuron",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "thifensulfuron-methyl",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("79277-27-3"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-996d-0050c2490048",
            ef31_name: "thifensulfuron-methyl",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "thiobencarb",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("28249-77-6"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-95a4-0050c2490048",
            ef31_name: "thiobencarb",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "thiram",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("137-26-8"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-ac79-0050c2490048",
            ef31_name: "thiram",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "thorium-230",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("14269-63-7"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9976-0050c2490048",
            ef31_name: "thorium-230",
            target_unit: "kBq",
        },
    },
    ExtendedNameEntry {
        name_key: "thorium-230",
        compartment: Compartment::AirNonUrban,
        canonical_cas: Some("14269-63-7"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9979-0050c2490048",
            ef31_name: "thorium-230",
            target_unit: "kBq",
        },
    },
    ExtendedNameEntry {
        name_key: "tin",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("7440-31-5"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-99bb-0050c2490048",
            ef31_name: "tin",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "tin",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("7440-31-5"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-998d-0050c2490048",
            ef31_name: "tin",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "tin",
        compartment: Compartment::AirNonUrban,
        canonical_cas: Some("7440-31-5"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-998e-0050c2490048",
            ef31_name: "tin",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "tin",
        compartment: Compartment::AirLongTerm,
        canonical_cas: Some("7440-31-5"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-998c-0050c2490048",
            ef31_name: "tin",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "tin",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("7440-31-5"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-998f-0050c2490048",
            ef31_name: "tin",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "tin",
        compartment: Compartment::WaterSea,
        canonical_cas: Some("7440-31-5"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9993-0050c2490048",
            ef31_name: "tin",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "tin",
        compartment: Compartment::WaterUnspecified,
        canonical_cas: Some("7440-31-5"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9991-0050c2490048",
            ef31_name: "tin",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "tin",
        compartment: Compartment::WaterLongTerm,
        canonical_cas: Some("7440-31-5"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9990-0050c2490048",
            ef31_name: "tin",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "tin",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("7440-31-5"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-99b9-0050c2490048",
            ef31_name: "tin",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "tin",
        compartment: Compartment::SoilUnspecified,
        canonical_cas: Some("7440-31-5"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-99ba-0050c2490048",
            ef31_name: "tin",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "tin",
        compartment: Compartment::ResourceGround,
        canonical_cas: Some("7440-31-5"),
        target: ExtendedTarget {
            ef31_uuid: "29068976-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "tin",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "tin (ii)",
        compartment: Compartment::WaterUnspecified,
        canonical_cas: Some("22541-90-8"),
        target: ExtendedTarget {
            ef31_uuid: "021dfb46-b3b6-4700-b6c2-d430c7cd86ef",
            ef31_name: "tin (ii)",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "tin oxide",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("1332-29-2"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9578-0050c2490048",
            ef31_name: "tin oxide",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "tin, resource correction",
        compartment: Compartment::ResourceGround,
        canonical_cas: Some("7440-31-5"),
        target: ExtendedTarget {
            ef31_uuid: "29068976-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "tin",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "titanium",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("7440-32-6"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9996-0050c2490048",
            ef31_name: "titanium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "titanium",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("7440-32-6"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9998-0050c2490048",
            ef31_name: "titanium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "titanium",
        compartment: Compartment::AirNonUrban,
        canonical_cas: Some("7440-32-6"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9999-0050c2490048",
            ef31_name: "titanium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "titanium",
        compartment: Compartment::AirLongTerm,
        canonical_cas: Some("7440-32-6"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9997-0050c2490048",
            ef31_name: "titanium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "titanium",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("7440-32-6"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-999a-0050c2490048",
            ef31_name: "titanium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "titanium",
        compartment: Compartment::WaterSea,
        canonical_cas: Some("7440-32-6"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-999e-0050c2490048",
            ef31_name: "titanium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "titanium",
        compartment: Compartment::WaterUnspecified,
        canonical_cas: Some("7440-32-6"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-999c-0050c2490048",
            ef31_name: "titanium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "titanium",
        compartment: Compartment::WaterLongTerm,
        canonical_cas: Some("7440-32-6"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-999b-0050c2490048",
            ef31_name: "titanium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "titanium",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("7440-32-6"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9994-0050c2490048",
            ef31_name: "titanium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "titanium",
        compartment: Compartment::SoilUnspecified,
        canonical_cas: Some("7440-32-6"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9995-0050c2490048",
            ef31_name: "titanium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "titanium",
        compartment: Compartment::ResourceGround,
        canonical_cas: Some("7440-32-6"),
        target: ExtendedTarget {
            ef31_uuid: "2906898f-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "titanium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "toluene",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("108-88-3"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9bb5-0050c2490048",
            ef31_name: "toluene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "toluene",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("108-88-3"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9bb7-0050c2490048",
            ef31_name: "toluene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "toluene",
        compartment: Compartment::AirNonUrban,
        canonical_cas: Some("108-88-3"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9bb8-0050c2490048",
            ef31_name: "toluene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "toluene",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("108-88-3"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9988-0050c2490048",
            ef31_name: "toluene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "toluene",
        compartment: Compartment::WaterSea,
        canonical_cas: Some("108-88-3"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-99a6-0050c2490048",
            ef31_name: "toluene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "toluene",
        compartment: Compartment::WaterUnspecified,
        canonical_cas: Some("108-88-3"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-998a-0050c2490048",
            ef31_name: "toluene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "toluene, 2-chloro-",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("95-49-8"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-ac8f-0050c2490048",
            ef31_name: "o-chlorotoluene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "toluene, 2-chloro-",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("95-49-8"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-ac91-0050c2490048",
            ef31_name: "o-chlorotoluene",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "tralkoxydim",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("87820-88-0"),
        target: ExtendedTarget {
            ef31_uuid: "d55334c1-b547-4fe6-8302-7f9ce6f33044",
            ef31_name: "Tralkoxydim",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "tralomethrin",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("66841-25-6"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9bbe-0050c2490048",
            ef31_name: "tralomethrin",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "transformation, from agriculture",
        compartment: Compartment::LandTransformation,
        canonical_cas: None,
        target: ExtendedTarget {
            ef31_uuid: "c0143eba-3daf-44ad-8d34-6e1d34128ace",
            ef31_name: "from agriculture",
            target_unit: "m2",
        },
    },
    ExtendedNameEntry {
        name_key: "transformation, from agriculture, mosaic",
        compartment: Compartment::LandTransformation,
        canonical_cas: None,
        target: ExtendedTarget {
            ef31_uuid: "aeea42cc-4215-465f-981f-ae2ab387fbb9",
            ef31_name: "from agriculture, mosaic",
            target_unit: "m2",
        },
    },
    ExtendedNameEntry {
        name_key: "transformation, from forest, extensive",
        compartment: Compartment::LandTransformation,
        canonical_cas: None,
        target: ExtendedTarget {
            ef31_uuid: "d30e2c86-78a3-4693-99c9-e69b95548e99",
            ef31_name: "from forest, extensive",
            target_unit: "m2",
        },
    },
    ExtendedNameEntry {
        name_key: "transformation, from forest, natural",
        compartment: Compartment::LandTransformation,
        canonical_cas: None,
        target: ExtendedTarget {
            ef31_uuid: "ac0aba5c-66ce-42c9-9f46-1e47ab7bc4b9",
            ef31_name: "from forest, natural",
            target_unit: "m2",
        },
    },
    ExtendedNameEntry {
        name_key: "transformation, from industrial area",
        compartment: Compartment::LandTransformation,
        canonical_cas: None,
        target: ExtendedTarget {
            ef31_uuid: "2abdec35-e00d-4760-842c-e63403507b1d",
            ef31_name: "from industrial area",
            target_unit: "m2",
        },
    },
    ExtendedNameEntry {
        name_key: "transformation, from mineral extraction site",
        compartment: Compartment::LandTransformation,
        canonical_cas: None,
        target: ExtendedTarget {
            ef31_uuid: "b129498b-6ff1-4025-95f4-a7f821b341c1",
            ef31_name: "from mineral extraction site",
            target_unit: "m2",
        },
    },
    ExtendedNameEntry {
        name_key: "transformation, from traffic area, rail/road embankment",
        compartment: Compartment::LandTransformation,
        canonical_cas: None,
        target: ExtendedTarget {
            ef31_uuid: "1102e599-8b30-4c4e-bc98-6c34ac2c1748",
            ef31_name: "from traffic area, rail/road embankment",
            target_unit: "m2",
        },
    },
    ExtendedNameEntry {
        name_key: "transformation, from traffic area, road network",
        compartment: Compartment::LandTransformation,
        canonical_cas: None,
        target: ExtendedTarget {
            ef31_uuid: "1058891f-9dbe-419c-ae48-9d03289eeb39",
            ef31_name: "from traffic area, road network",
            target_unit: "m2",
        },
    },
    ExtendedNameEntry {
        name_key: "transformation, from unspecified",
        compartment: Compartment::LandTransformation,
        canonical_cas: None,
        target: ExtendedTarget {
            ef31_uuid: "52a7fc6d-de3b-4348-9ef2-11b119da6c98",
            ef31_name: "from unspecified",
            target_unit: "m2",
        },
    },
    ExtendedNameEntry {
        name_key: "transformation, from urban, continuously built",
        compartment: Compartment::LandTransformation,
        canonical_cas: None,
        target: ExtendedTarget {
            ef31_uuid: "157addff-967a-49a8-b3ee-8393e0ffce5a",
            ef31_name: "from urban, continuously built",
            target_unit: "m2",
        },
    },
    ExtendedNameEntry {
        name_key: "transformation, from urban, discontinuously built",
        compartment: Compartment::LandTransformation,
        canonical_cas: None,
        target: ExtendedTarget {
            ef31_uuid: "e13b293a-b22b-46aa-a689-b2e22d31f358",
            ef31_name: "from urban, discontinuously built",
            target_unit: "m2",
        },
    },
    ExtendedNameEntry {
        name_key: "triadimenol",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("55219-65-3"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a82b-0050c2490048",
            ef31_name: "triadimenol",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "triallate",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("2303-17-5"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-93aa-0050c2490048",
            ef31_name: "triallate",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "triasulfuron",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("82097-50-5"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9211-0050c2490048",
            ef31_name: "triasulfuron",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "tribenuron-methyl",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("101200-48-0"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-93c8-0050c2490048",
            ef31_name: "tribenuron-methyl",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "tribufos",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("78-48-8"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a066-0050c2490048",
            ef31_name: "tributylphosphorotrithioate",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "tributylstannane",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("688-73-3"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a3b6-0050c2490048",
            ef31_name: "tributyltin",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "tributylstannane",
        compartment: Compartment::WaterUnspecified,
        canonical_cas: Some("688-73-3"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a3b8-0050c2490048",
            ef31_name: "tributyltin",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "tributyltin oxide",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("56-35-9"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-a6ed-0050c2490048",
            ef31_name: "tributyltin oxide",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "trichlorfon",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("52-68-6"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-92ff-0050c2490048",
            ef31_name: "trichlorofon",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "trichloroethane",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("25323-89-1"),
        target: ExtendedTarget {
            ef31_uuid: "946840f9-710b-4be7-9446-0e3aabe80372",
            ef31_name: "trichloroethane",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "triclopyr",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("55335-06-3"),
        target: ExtendedTarget {
            ef31_uuid: "9e51fc0f-7fc8-44b6-ac64-c11e7f7de4de",
            ef31_name: "[(3,5,6-trichloropyridin-2-yl)oxy]acetic acid",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "triethylene glycol",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("112-27-6"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9b1c-0050c2490048",
            ef31_name: "triethylene glycol",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "triethylene glycol",
        compartment: Compartment::WaterSea,
        canonical_cas: Some("112-27-6"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9b1f-0050c2490048",
            ef31_name: "triethylene glycol",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "trifluralin",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("1582-09-8"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9782-0050c2490048",
            ef31_name: "trifluralin",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "trifluralin",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("1582-09-8"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9b34-0050c2490048",
            ef31_name: "trifluralin",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "trifluralin",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("1582-09-8"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9b20-0050c2490048",
            ef31_name: "trifluralin",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "trimethylamine",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("75-50-3"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9b45-0050c2490048",
            ef31_name: "trimethylamine",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "trimethylamine",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("75-50-3"),
        target: ExtendedTarget {
            ef31_uuid: "e2fa8f80-6555-11dd-ad8b-0800200c9a66",
            ef31_name: "trimethylamine",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "trinexapac-ethyl",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("95266-40-3"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9b47-0050c2490048",
            ef31_name: "trinexapac-ethyl",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "tungsten",
        compartment: Compartment::AirNonUrban,
        canonical_cas: Some("7440-33-7"),
        target: ExtendedTarget {
            ef31_uuid: "29057833-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "tungsten",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "tungsten",
        compartment: Compartment::AirLongTerm,
        canonical_cas: Some("7440-33-7"),
        target: ExtendedTarget {
            ef31_uuid: "29057830-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "tungsten",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "tungsten",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("7440-33-7"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-969d-0050c2490048",
            ef31_name: "tungsten",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "tungsten",
        compartment: Compartment::WaterLongTerm,
        canonical_cas: Some("7440-33-7"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-969e-0050c2490048",
            ef31_name: "tungsten",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "uranium-234",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("13966-29-5"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-8daf-0050c2490048",
            ef31_name: "uranium-234",
            target_unit: "kBq",
        },
    },
    ExtendedNameEntry {
        name_key: "uranium-234",
        compartment: Compartment::AirNonUrban,
        canonical_cas: Some("13966-29-5"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-8db2-0050c2490048",
            ef31_name: "uranium-234",
            target_unit: "kBq",
        },
    },
    ExtendedNameEntry {
        name_key: "uranium-234",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("13966-29-5"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-ae3f-0050c2490048",
            ef31_name: "uranium-234",
            target_unit: "kBq",
        },
    },
    ExtendedNameEntry {
        name_key: "uranium-234",
        compartment: Compartment::WaterSea,
        canonical_cas: Some("13966-29-5"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-ae42-0050c2490048",
            ef31_name: "uranium-234",
            target_unit: "kBq",
        },
    },
    ExtendedNameEntry {
        name_key: "uranium-234",
        compartment: Compartment::WaterUnspecified,
        canonical_cas: Some("13966-29-5"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-ae41-0050c2490048",
            ef31_name: "uranium-234",
            target_unit: "kBq",
        },
    },
    ExtendedNameEntry {
        name_key: "uranium-235",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("15117-96-1"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9c3c-0050c2490048",
            ef31_name: "uranium-235",
            target_unit: "kBq",
        },
    },
    ExtendedNameEntry {
        name_key: "uranium-235",
        compartment: Compartment::AirNonUrban,
        canonical_cas: Some("15117-96-1"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9c3f-0050c2490048",
            ef31_name: "uranium-235",
            target_unit: "kBq",
        },
    },
    ExtendedNameEntry {
        name_key: "uranium-235",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("15117-96-1"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9c40-0050c2490048",
            ef31_name: "uranium-235",
            target_unit: "kBq",
        },
    },
    ExtendedNameEntry {
        name_key: "uranium-235",
        compartment: Compartment::WaterUnspecified,
        canonical_cas: Some("15117-96-1"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9c42-0050c2490048",
            ef31_name: "uranium-235",
            target_unit: "kBq",
        },
    },
    ExtendedNameEntry {
        name_key: "uranium-238",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("7440-61-1"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9c44-0050c2490048",
            ef31_name: "uranium-238",
            target_unit: "kBq",
        },
    },
    ExtendedNameEntry {
        name_key: "uranium-238",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("7440-61-1"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-af96-0050c2490048",
            ef31_name: "uranium-238",
            target_unit: "kBq",
        },
    },
    ExtendedNameEntry {
        name_key: "uranium-238",
        compartment: Compartment::AirNonUrban,
        canonical_cas: Some("7440-61-1"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-8db3-0050c2490048",
            ef31_name: "uranium-238",
            target_unit: "kBq",
        },
    },
    ExtendedNameEntry {
        name_key: "uranium-238",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("7440-61-1"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-8db4-0050c2490048",
            ef31_name: "uranium-238",
            target_unit: "kBq",
        },
    },
    ExtendedNameEntry {
        name_key: "uranium-238",
        compartment: Compartment::WaterSea,
        canonical_cas: Some("7440-61-1"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-8db7-0050c2490048",
            ef31_name: "uranium-238",
            target_unit: "kBq",
        },
    },
    ExtendedNameEntry {
        name_key: "uranium-238",
        compartment: Compartment::WaterUnspecified,
        canonical_cas: Some("7440-61-1"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-8db6-0050c2490048",
            ef31_name: "uranium-238",
            target_unit: "kBq",
        },
    },
    ExtendedNameEntry {
        name_key: "urea",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("57-13-6"),
        target: ExtendedTarget {
            ef31_uuid: "9abf6aa9-c299-47ae-b9d7-539d65107fd8",
            ef31_name: "urea",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "vanadium",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("7440-62-2"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-8dba-0050c2490048",
            ef31_name: "vanadium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "vanadium",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("7440-62-2"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-8dbc-0050c2490048",
            ef31_name: "vanadium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "vanadium",
        compartment: Compartment::AirNonUrban,
        canonical_cas: Some("7440-62-2"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-8dbd-0050c2490048",
            ef31_name: "vanadium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "vanadium",
        compartment: Compartment::AirLongTerm,
        canonical_cas: Some("7440-62-2"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-8dbb-0050c2490048",
            ef31_name: "vanadium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "vanadium",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("7440-62-2"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-8dbe-0050c2490048",
            ef31_name: "vanadium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "vanadium",
        compartment: Compartment::WaterSea,
        canonical_cas: Some("7440-62-2"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-8dc2-0050c2490048",
            ef31_name: "vanadium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "vanadium",
        compartment: Compartment::WaterUnspecified,
        canonical_cas: Some("7440-62-2"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-8dc0-0050c2490048",
            ef31_name: "vanadium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "vanadium",
        compartment: Compartment::WaterLongTerm,
        canonical_cas: Some("7440-62-2"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-8dbf-0050c2490048",
            ef31_name: "vanadium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "vanadium",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("7440-62-2"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-8db8-0050c2490048",
            ef31_name: "vanadium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "vanadium",
        compartment: Compartment::SoilNonAgricultural,
        canonical_cas: Some("7440-62-2"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-8dc1-0050c2490048",
            ef31_name: "vanadium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "vanadium",
        compartment: Compartment::SoilUnspecified,
        canonical_cas: Some("7440-62-2"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-8db9-0050c2490048",
            ef31_name: "vanadium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "vanadium",
        compartment: Compartment::ResourceGround,
        canonical_cas: Some("7440-62-2"),
        target: ExtendedTarget {
            ef31_uuid: "3e4d5086-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "vanadium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "vinclozolin",
        compartment: Compartment::SoilAgricultural,
        canonical_cas: Some("50471-44-8"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9083-0050c2490048",
            ef31_name: "vinclozolin",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "vinyl acetate",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("108-05-4"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-8dc4-0050c2490048",
            ef31_name: "vinyl acetate",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "vinyl acetate",
        compartment: Compartment::WaterUnspecified,
        canonical_cas: Some("108-05-4"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-9092-0050c2490048",
            ef31_name: "vinyl acetate",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "xenon-133",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("14932-42-4"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-94dd-0050c2490048",
            ef31_name: "xenon-133",
            target_unit: "kBq",
        },
    },
    ExtendedNameEntry {
        name_key: "xenon-133",
        compartment: Compartment::AirNonUrban,
        canonical_cas: Some("14932-42-4"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-94e0-0050c2490048",
            ef31_name: "xenon-133",
            target_unit: "kBq",
        },
    },
    ExtendedNameEntry {
        name_key: "xylene",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("1330-20-7"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-ad91-0050c2490048",
            ef31_name: "xylene (all isomers)",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "xylene",
        compartment: Compartment::AirUrban,
        canonical_cas: Some("1330-20-7"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-ad93-0050c2490048",
            ef31_name: "xylene (all isomers)",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "xylene",
        compartment: Compartment::AirNonUrban,
        canonical_cas: Some("1330-20-7"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-ad94-0050c2490048",
            ef31_name: "xylene (all isomers)",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "xylene",
        compartment: Compartment::WaterFresh,
        canonical_cas: Some("1330-20-7"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-ad96-0050c2490048",
            ef31_name: "xylene (all isomers)",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "xylene",
        compartment: Compartment::WaterSea,
        canonical_cas: Some("1330-20-7"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-ad9a-0050c2490048",
            ef31_name: "xylene (all isomers)",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "xylene",
        compartment: Compartment::WaterUnspecified,
        canonical_cas: Some("1330-20-7"),
        target: ExtendedTarget {
            ef31_uuid: "fe0acd60-3ddc-11dd-ad98-0050c2490048",
            ef31_name: "xylene (all isomers)",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "zinc",
        compartment: Compartment::AirStratosphere,
        canonical_cas: Some("7440-66-6"),
        target: ExtendedTarget {
            ef31_uuid: "2905c623-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "zinc",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "zinc",
        compartment: Compartment::AirLongTerm,
        canonical_cas: Some("7440-66-6"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-94e4-0050c2490048",
            ef31_name: "zinc",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "zinc",
        compartment: Compartment::WaterSea,
        canonical_cas: Some("7440-66-6"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-94eb-0050c2490048",
            ef31_name: "zinc",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "zinc",
        compartment: Compartment::WaterUnspecified,
        canonical_cas: Some("7440-66-6"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-94e9-0050c2490048",
            ef31_name: "zinc",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "zinc",
        compartment: Compartment::WaterLongTerm,
        canonical_cas: Some("7440-66-6"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-94e8-0050c2490048",
            ef31_name: "zinc",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "zinc",
        compartment: Compartment::SoilNonAgricultural,
        canonical_cas: Some("7440-66-6"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-94ea-0050c2490048",
            ef31_name: "zinc",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "zinc oxide",
        compartment: Compartment::AirUnspecified,
        canonical_cas: Some("1314-13-2"),
        target: ExtendedTarget {
            ef31_uuid: "4d9a8790-3ddd-11dd-9448-0050c2490048",
            ef31_name: "zinc oxide",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "zirconium",
        compartment: Compartment::AirNonUrban,
        canonical_cas: Some("7440-67-7"),
        target: ExtendedTarget {
            ef31_uuid: "08a91e70-3ddc-11dd-94f7-0050c2490048",
            ef31_name: "zirconium",
            target_unit: "kg",
        },
    },
    ExtendedNameEntry {
        name_key: "zirconium",
        compartment: Compartment::ResourceGround,
        canonical_cas: Some("7440-67-7"),
        target: ExtendedTarget {
            ef31_uuid: "64b1f56c-6556-11dd-ad8b-0800200c9a66",
            ef31_name: "zirconium",
            target_unit: "kg",
        },
    },
];

//! Verified extended `EcoSpold` v1 / BAFU -> EF 3.1 elementary flow crosswalk loader.
//!
//! Every UUID, compartment, direction, and target unit is stored in the compact
//! versioned TSV `crates/tidas-import/data/bafu-ecospold1-ef31-extended.v2.tsv`
//! and parsed once on first lookup into `&'static str` slices backed directly by
//! the embedded file bytes. Tables remain strictly sorted for binary search.

use std::sync::OnceLock;

use super::Compartment;

const EXTENDED_CROSSWALK_TSV: &str = include_str!("../../data/bafu-ecospold1-ef31-extended.v2.tsv");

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

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum ExtendedNameRecognition {
    Unknown,
    RecognizedWithoutCas,
    RecognizedWithCas(&'static str),
    RecognizedWithAnyCas(&'static [&'static str]),
    RecognizedAmbiguousCas,
}

struct ExtendedTables {
    blocked_cas_fallback_names: Vec<&'static str>,
    multi_cas_conflict_names: Vec<(&'static str, Vec<&'static str>)>,
    recognized_extended_cas: Vec<&'static str>,
    conflict_only_name_cas: Vec<(&'static str, Option<&'static str>)>,
    extended_by_cas: Vec<ExtendedCasEntry>,
    extended_by_name: Vec<ExtendedNameEntry>,
}

static TABLES: OnceLock<ExtendedTables> = OnceLock::new();

fn tables() -> &'static ExtendedTables {
    TABLES.get_or_init(parse_tables)
}

fn parse_tables() -> ExtendedTables {
    let mut targets: Vec<ExtendedTarget> = Vec::with_capacity(1_300);
    let mut blocked_cas_fallback_names = Vec::new();
    let mut multi_cas_conflict_names = Vec::new();
    let mut recognized_extended_cas = Vec::with_capacity(850);
    let mut conflict_only_name_cas = Vec::with_capacity(1_600);
    let mut extended_by_cas = Vec::with_capacity(1_250);
    let mut extended_by_name = Vec::with_capacity(1_300);

    for line in EXTENDED_CROSSWALK_TSV.lines() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut fields = line.split('\t');
        match fields.next().expect("crosswalk TSV tag") {
            "T" => {
                let ef31_uuid = fields.next().expect("target uuid");
                let ef31_name = fields.next().expect("target name");
                let target_unit = fields.next().expect("target unit");
                targets.push(ExtendedTarget {
                    ef31_uuid,
                    ef31_name,
                    target_unit,
                });
            }
            "B" => blocked_cas_fallback_names.push(fields.next().expect("blocked name")),
            "M" => {
                let name = fields.next().expect("multi-cas name");
                let cas_list = fields
                    .next()
                    .expect("multi-cas list")
                    .split(',')
                    .collect::<Vec<_>>();
                multi_cas_conflict_names.push((name, cas_list));
            }
            "R" => recognized_extended_cas.push(fields.next().expect("recognized cas")),
            "F" => {
                let name = fields.next().expect("conflict-only name");
                let cas = fields.next().expect("conflict-only cas");
                conflict_only_name_cas.push((name, (!cas.is_empty()).then_some(cas)));
            }
            "C" => {
                let cas = fields.next().expect("by-cas key");
                let compartment =
                    Compartment::from_code(fields.next().expect("by-cas compartment"))
                        .expect("valid compartment code");
                let target_idx: usize = fields
                    .next()
                    .expect("by-cas target index")
                    .parse()
                    .expect("valid target index");
                extended_by_cas.push(ExtendedCasEntry {
                    cas,
                    compartment,
                    target: targets[target_idx],
                });
            }
            "N" => {
                let name_key = fields.next().expect("by-name key");
                let compartment =
                    Compartment::from_code(fields.next().expect("by-name compartment"))
                        .expect("valid compartment code");
                let cas = fields.next().expect("by-name cas");
                let target_idx: usize = fields
                    .next()
                    .expect("by-name target index")
                    .parse()
                    .expect("valid target index");
                extended_by_name.push(ExtendedNameEntry {
                    name_key,
                    compartment,
                    canonical_cas: (!cas.is_empty()).then_some(cas),
                    target: targets[target_idx],
                });
            }
            other => panic!("unexpected crosswalk TSV tag: {other}"),
        }
    }

    ExtendedTables {
        blocked_cas_fallback_names,
        multi_cas_conflict_names,
        recognized_extended_cas,
        conflict_only_name_cas,
        extended_by_cas,
        extended_by_name,
    }
}

pub(super) fn lookup_by_cas(cas: &str, compartment: Compartment) -> Option<ExtendedTarget> {
    let by_cas = &tables().extended_by_cas;
    by_cas
        .binary_search_by(|entry| {
            entry
                .cas
                .cmp(cas)
                .then_with(|| entry.compartment.cmp(&compartment))
        })
        .ok()
        .map(|idx| by_cas[idx].target)
}

pub(super) fn lookup_by_name(
    normalized_name: &str,
    compartment: Compartment,
) -> Option<&'static ExtendedNameEntry> {
    let by_name = &tables().extended_by_name;
    by_name
        .binary_search_by(|entry| {
            entry
                .name_key
                .cmp(normalized_name)
                .then_with(|| entry.compartment.cmp(&compartment))
        })
        .ok()
        .map(|idx| &by_name[idx])
}

fn recognize_exact_in_by_name(name: &str) -> ExtendedNameRecognition {
    let by_name = &tables().extended_by_name;
    let idx = by_name.partition_point(|entry| entry.name_key < name);
    let mut found = false;
    let mut cas: Option<&'static str> = None;
    for entry in &by_name[idx..] {
        if entry.name_key != name {
            break;
        }
        found = true;
        if let Some(entry_cas) = entry.canonical_cas {
            match cas {
                None => cas = Some(entry_cas),
                Some(existing) if existing == entry_cas => {}
                Some(_) => return ExtendedNameRecognition::RecognizedAmbiguousCas,
            }
        }
    }
    if !found {
        ExtendedNameRecognition::Unknown
    } else if let Some(c) = cas {
        ExtendedNameRecognition::RecognizedWithCas(c)
    } else {
        ExtendedNameRecognition::RecognizedWithoutCas
    }
}

fn recognize_exact_in_conflict_names(name: &str) -> ExtendedNameRecognition {
    let tables = tables();
    if let Ok(idx) = tables
        .multi_cas_conflict_names
        .binary_search_by_key(&name, |(k, _)| *k)
    {
        return ExtendedNameRecognition::RecognizedWithAnyCas(
            &tables.multi_cas_conflict_names[idx].1,
        );
    }
    match tables
        .conflict_only_name_cas
        .binary_search_by_key(&name, |&(k, _)| k)
    {
        Ok(idx) => match tables.conflict_only_name_cas[idx].1 {
            Some(c) => ExtendedNameRecognition::RecognizedWithCas(c),
            None => ExtendedNameRecognition::RecognizedWithoutCas,
        },
        Err(_) => ExtendedNameRecognition::Unknown,
    }
}

/// Recognizes a normalized chemical name across all compartments in `EXTENDED_BY_NAME` and
/// verified canonical/speciation conflict aliases (`CONFLICT_ONLY_NAME_CAS`), distinguishing
/// unknown names from recognized names with or without a unique canonical CAS.
pub(super) fn recognize_extended_name(normalized_name: &str) -> ExtendedNameRecognition {
    let direct = recognize_exact_in_by_name(normalized_name);
    if direct != ExtendedNameRecognition::Unknown {
        return direct;
    }
    let conflict_direct = recognize_exact_in_conflict_names(normalized_name);
    if conflict_direct != ExtendedNameRecognition::Unknown {
        return conflict_direct;
    }
    if normalized_name.contains('(') || normalized_name.contains(')') {
        let stripped: String = normalized_name
            .replace(['(', ')'], " ")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        let stripped_by_name = recognize_exact_in_by_name(&stripped);
        if stripped_by_name != ExtendedNameRecognition::Unknown {
            return stripped_by_name;
        }
        return recognize_exact_in_conflict_names(&stripped);
    }
    ExtendedNameRecognition::Unknown
}

pub(super) fn is_recognized_extended_cas(cas: &str) -> bool {
    tables().recognized_extended_cas.binary_search(&cas).is_ok()
}

pub(super) fn is_blocked_cas_fallback_name(normalized_name: &str) -> bool {
    let blocked = &tables().blocked_cas_fallback_names;
    if blocked.binary_search(&normalized_name).is_ok() {
        return true;
    }
    if normalized_name.contains('(') || normalized_name.contains(')') {
        let stripped: String = normalized_name
            .replace(['(', ')'], " ")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        return blocked.binary_search(&stripped.as_str()).is_ok();
    }
    false
}

#[cfg(test)]
pub(super) fn blocked_cas_fallback_names() -> &'static [&'static str] {
    &tables().blocked_cas_fallback_names
}

#[cfg(test)]
pub(super) fn multi_cas_conflict_names() -> &'static [(&'static str, Vec<&'static str>)] {
    &tables().multi_cas_conflict_names
}

#[cfg(test)]
pub(super) fn recognized_extended_cas() -> &'static [&'static str] {
    &tables().recognized_extended_cas
}

#[cfg(test)]
pub(super) fn conflict_only_name_cas() -> &'static [(&'static str, Option<&'static str>)] {
    &tables().conflict_only_name_cas
}

#[cfg(test)]
pub(super) fn extended_by_cas() -> &'static [ExtendedCasEntry] {
    &tables().extended_by_cas
}

#[cfg(test)]
pub(super) fn extended_by_name() -> &'static [ExtendedNameEntry] {
    &tables().extended_by_name
}

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Map, Value};

use super::units::{UnitDimension, exchange_unit_dimension, unit_dimension};
use crate::adapters::{AdapterContext, AdapterError};
use crate::model::CanonicalEntity;
use crate::store::CanonicalStore;

#[derive(Clone, Debug)]
pub(super) struct DatasetProvider {
    pub(super) process_id: String,
    pub(super) name: String,
    pub(super) output_flow_ids: BTreeSet<String>,
    pub(super) output_flow_name_dimensions: BTreeMap<String, BTreeSet<UnitDimension>>,
}

pub(super) fn register_dataset_provider(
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

pub(super) fn link_ecospold1_providers(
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

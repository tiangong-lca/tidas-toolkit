use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Map, Value, json};
use tidas_runtime::{MemoryReservation, RuntimeError};
use uuid::Uuid;

use crate::adapters::{AdapterContext, AdapterError};
use crate::model::CanonicalEntity;
use crate::report::{ImportIssue, IssueSeverity, IssueSink};
use crate::store::CanonicalStore;
use crate::util::stable_id;

const MAX_PROVIDER_GRAPH_PROCESSES: usize = 2_000;
const MAX_PROVIDER_GRAPH_CONNECTIONS: usize = 10_000;

enum ProviderConnections {
    Collected(Vec<Value>),
    Skipped(&'static str),
}

fn collect_provider_connections(
    context: &AdapterContext<'_>,
    store: &CanonicalStore,
    process_ids: &BTreeSet<String>,
    reservation: &mut MemoryReservation,
) -> Result<ProviderConnections, AdapterError> {
    let mut connections = Vec::new();
    for consumer_id in store.iter_type_ids("processes")? {
        context.cancellation.check()?;
        let consumer_id = consumer_id?;
        for exchange in store.iter_process_exchanges(&consumer_id)? {
            context.cancellation.check()?;
            let exchange = exchange?;
            let Some(provider_id) = exchange.get("providerRefId").and_then(Value::as_str) else {
                continue;
            };
            if !exchange
                .get("isInput")
                .and_then(Value::as_bool)
                .unwrap_or(false)
                || !process_ids.contains(provider_id)
            {
                continue;
            }
            let Some(flow_id) = exchange.get("flowRefId").and_then(Value::as_str) else {
                continue;
            };
            if Uuid::parse_str(flow_id).is_err() {
                continue;
            }
            if connections.len() >= MAX_PROVIDER_GRAPH_CONNECTIONS {
                return Ok(ProviderConnections::Skipped("connection_limit_exceeded"));
            }
            if let Err(RuntimeError::BudgetExceeded { .. }) = reservation.reserve_additional(512) {
                return Ok(ProviderConnections::Skipped("memory_budget_exceeded"));
            }
            connections.push(json!({
                "providerProcessId": provider_id,
                "consumerProcessId": consumer_id,
                "flowRefId": flow_id,
                "flowName": exchange.get("flowName").cloned().unwrap_or(Value::Null),
                "consumerExchangeInternalId": exchange.get("internalId").cloned().unwrap_or(Value::Null),
                "amount": exchange.get("amount").cloned().unwrap_or(Value::String("0".to_owned())),
                "location": exchange.get("location").cloned().unwrap_or(Value::Null),
            }));
        }
    }
    Ok(ProviderConnections::Collected(connections))
}

fn emit_provider_graph_skipped(
    issues: &mut dyn IssueSink,
    reason: &str,
    process_count: usize,
) -> Result<(), AdapterError> {
    issues.push(&ImportIssue {
        severity: IssueSeverity::Warning,
        code: "openlca_provider_graph_skipped".to_owned(),
        message: "Skipped candidate provider-graph lifecycle model synthesis to stay within bounded-memory and graph-size limits.".to_owned(),
        source_object: None,
        context: BTreeMap::from([
            ("reason".to_owned(), Value::String(reason.to_owned())),
            ("process_count".to_owned(), json!(process_count)),
            ("max_processes".to_owned(), json!(MAX_PROVIDER_GRAPH_PROCESSES)),
            ("max_connections".to_owned(), json!(MAX_PROVIDER_GRAPH_CONNECTIONS)),
        ]),
    })?;
    Ok(())
}

pub(super) fn provider_graph_lifecycle_model(
    context: &AdapterContext<'_>,
    store: &CanonicalStore,
    issues: &mut dyn IssueSink,
) -> Result<Option<CanonicalEntity>, AdapterError> {
    let process_count = usize::try_from(store.counts().get("processes").copied().unwrap_or(0))
        .unwrap_or(usize::MAX);
    if process_count < 2 {
        return Ok(None);
    }
    if process_count > MAX_PROVIDER_GRAPH_PROCESSES {
        emit_provider_graph_skipped(issues, "process_limit_exceeded", process_count)?;
        return Ok(None);
    }
    let mut reservation = context.memory_budget.reserve(0)?;
    let mut process_ids = BTreeSet::new();
    for process_id in store.iter_type_ids("processes")? {
        context.cancellation.check()?;
        let process_id = process_id?;
        if let Err(RuntimeError::BudgetExceeded { .. }) = reservation.reserve_additional(
            u64::try_from(process_id.len().saturating_add(64)).unwrap_or(u64::MAX),
        ) {
            emit_provider_graph_skipped(issues, "memory_budget_exceeded", process_count)?;
            return Ok(None);
        }
        process_ids.insert(process_id);
    }
    let connections =
        match collect_provider_connections(context, store, &process_ids, &mut reservation)? {
            ProviderConnections::Collected(connections) if !connections.is_empty() => connections,
            ProviderConnections::Collected(_) => return Ok(None),
            ProviderConnections::Skipped(reason) => {
                emit_provider_graph_skipped(issues, reason, process_ids.len())?;
                return Ok(None);
            }
        };
    let provider_connection_count = connections.len();
    let mut first_process_id = None;
    let mut lci_result_process_id = None;
    let mut process_refs = Vec::new();
    let mut model_seed = String::new();
    for process in store.iter_type("processes")? {
        context.cancellation.check()?;
        let process = process?;
        if first_process_id.is_none() {
            first_process_id = Some(process.internal_id.clone());
        }
        let source_process_type = process.raw.get("sourceProcessType");
        if lci_result_process_id.is_none()
            && source_process_type.and_then(Value::as_str) == Some("LCI_RESULT")
        {
            lci_result_process_id = Some(process.internal_id.clone());
        }
        if !model_seed.is_empty() {
            model_seed.push('/');
        }
        model_seed.push_str(&process.internal_id);
        if let Err(RuntimeError::BudgetExceeded { .. }) = reservation.reserve_additional(256) {
            emit_provider_graph_skipped(issues, "memory_budget_exceeded", process_ids.len())?;
            return Ok(None);
        }
        process_refs.push(json!({
            "id": process.internal_id,
            "name": process.name.as_deref().unwrap_or("Process"),
            "processType": source_process_type.cloned().unwrap_or(Value::Null),
        }));
    }
    let Some(reference_process_id) = lci_result_process_id.or(first_process_id) else {
        return Ok(None);
    };
    Ok(Some(CanonicalEntity {
        entity_type: "lifecyclemodels".to_owned(),
        internal_id: stable_id(&format!("openlca-jsonld/lifecyclemodel/{model_seed}")),
        external_id: None,
        name: Some("openLCA JSON-LD provider graph".to_owned()),
        category_path: Vec::new(),
        raw: Map::from_iter([
            (
                "description".to_owned(),
                Value::String(
                    "Candidate lifecycle model derived from openLCA JSON-LD exchange defaultProvider hints."
                        .to_owned(),
                ),
            ),
            (
                "referenceProcessId".to_owned(),
                Value::String(reference_process_id),
            ),
            ("processRefs".to_owned(), Value::Array(process_refs)),
            ("connections".to_owned(), Value::Array(connections)),
            (
                "sourceTrace".to_owned(),
                json!({
                    "format": "openlca-jsonld",
                    "sourceObject": "provider-graph",
                    "derivedEntity": "default-provider-candidate-lifecyclemodel",
                    "providerConnectionCount": provider_connection_count,
                }),
            ),
        ]),
    }))
}

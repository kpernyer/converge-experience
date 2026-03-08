// Copyright 2024-2025 Aprio One AB, Sweden
// Author: Kenneth Pernyer, kenneth@aprio.one
// SPDX-License-Identifier: LicenseRef-Proprietary
// All rights reserved. This source code is proprietary and confidential.
// Unauthorized copying, modification, or distribution is strictly prohibited.

//! # Experience Store Implementations
//!
//! This crate provides concrete implementations of the `ExperienceStore` trait.
//! The first implementation is in-memory for tests and local development.

#[cfg(feature = "surrealdb")]
mod surrealdb_store;

#[cfg(feature = "surrealdb")]
pub use surrealdb_store::{SurrealDbConfig, SurrealDbExperienceStore};

use std::collections::HashMap;
use std::sync::RwLock;
use std::sync::atomic::{AtomicU64, Ordering};

use converge_core::{
    ArtifactKind, EventQuery, ExperienceEvent, ExperienceEventEnvelope, ExperienceStore,
    ExperienceStoreError, ExperienceStoreResult, LifecycleEvent, TimeRange, TraceLink,
};

/// In-memory experience store (dev/test).
#[derive(Debug, Default)]
pub struct InMemoryExperienceStore {
    events: RwLock<Vec<ExperienceEventEnvelope>>,
    trace_links: RwLock<HashMap<String, TraceLink>>,
    next_event_id: AtomicU64,
}

impl InMemoryExperienceStore {
    /// Create a new empty in-memory store.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    fn next_id(&self) -> String {
        let id = self.next_event_id.fetch_add(1, Ordering::Relaxed);
        format!("evt-{}", id)
    }

    fn record_trace_link(&self, event: &ExperienceEvent) {
        if let ExperienceEvent::TraceLinkRecorded {
            trace_link_id,
            trace_link,
        } = event
        {
            let mut map = self.trace_links.write().expect("trace link lock poisoned");
            map.insert(trace_link_id.clone(), trace_link.clone());
        }
    }
}

impl ExperienceStore for InMemoryExperienceStore {
    fn append_event(&self, event: ExperienceEventEnvelope) -> ExperienceStoreResult<()> {
        self.record_trace_link(&event.event);
        let mut events = self
            .events
            .write()
            .map_err(|_| ExperienceStoreError::StorageError {
                message: "events lock poisoned".to_string(),
            })?;
        events.push(event);
        Ok(())
    }

    fn query_events(
        &self,
        query: &EventQuery,
    ) -> ExperienceStoreResult<Vec<ExperienceEventEnvelope>> {
        let events = self
            .events
            .read()
            .map_err(|_| ExperienceStoreError::StorageError {
                message: "events lock poisoned".to_string(),
            })?;

        let filtered = events
            .iter()
            .filter(|event| event_matches_query(event, query))
            .cloned()
            .collect::<Vec<_>>();

        if let Some(limit) = query.limit {
            Ok(filtered.into_iter().take(limit).collect())
        } else {
            Ok(filtered)
        }
    }

    fn write_artifact_state_transition(
        &self,
        artifact_id: &str,
        artifact_kind: ArtifactKind,
        event: LifecycleEvent,
    ) -> ExperienceStoreResult<()> {
        let payload = ExperienceEvent::ArtifactStateTransitioned {
            artifact_id: artifact_id.to_string(),
            artifact_kind,
            event,
        };
        let envelope = ExperienceEventEnvelope::new(self.next_id(), payload);
        self.append_event(envelope)
    }

    fn get_trace_link(&self, trace_link_id: &str) -> ExperienceStoreResult<Option<TraceLink>> {
        let map = self
            .trace_links
            .read()
            .map_err(|_| ExperienceStoreError::StorageError {
                message: "trace link lock poisoned".to_string(),
            })?;
        Ok(map.get(trace_link_id).cloned())
    }
}

fn event_matches_query(event: &ExperienceEventEnvelope, query: &EventQuery) -> bool {
    if let Some(ref tenant_id) = query.tenant_id {
        if event.tenant_id.as_deref() != Some(tenant_id.as_str()) {
            return false;
        }
    }

    if let Some(ref correlation_id) = query.correlation_id {
        if event.correlation_id.as_deref() != Some(correlation_id.as_str()) {
            return false;
        }
    }

    if !query.kinds.is_empty() && !query.kinds.contains(&event.event.kind()) {
        return false;
    }

    if let Some(ref chain_id) = query.chain_id {
        if event_chain_id(&event.event) != Some(chain_id.as_str()) {
            return false;
        }
    }

    if let Some(ref range) = query.time_range {
        if !matches_time_range(event.occurred_at.as_str(), range) {
            return false;
        }
    }

    true
}

fn event_chain_id(event: &ExperienceEvent) -> Option<&str> {
    match event {
        ExperienceEvent::ProposalCreated { chain_id, .. } => Some(chain_id.as_str()),
        ExperienceEvent::ProposalValidated { chain_id, .. } => Some(chain_id.as_str()),
        ExperienceEvent::OutcomeRecorded { chain_id, .. } => Some(chain_id.as_str()),
        ExperienceEvent::BudgetExceeded { chain_id, .. } => Some(chain_id.as_str()),
        _ => None,
    }
}

fn matches_time_range(timestamp: &str, range: &TimeRange) -> bool {
    let start_ok = range
        .start
        .as_deref()
        .is_none_or(|start| timestamp >= start);
    let end_ok = range.end.as_deref().is_none_or(|end| timestamp <= end);
    start_ok && end_ok
}

#[cfg(test)]
mod tests {
    use converge_core::{DecisionStep, ExperienceEventEnvelope, ExperienceEventKind};

    use super::*;

    #[test]
    fn query_filters_by_tenant_and_kind() {
        let store = InMemoryExperienceStore::new();
        let event = ExperienceEvent::OutcomeRecorded {
            chain_id: "chain-1".to_string(),
            step: DecisionStep::Planning,
            passed: true,
            stop_reason: None,
            latency_ms: None,
            tokens: None,
            cost_microdollars: None,
            backend: None,
        };
        let envelope = ExperienceEventEnvelope::new("evt-1", event).with_tenant("tenant-a");
        store.append_event(envelope).expect("append event");

        let query = EventQuery {
            tenant_id: Some("tenant-a".to_string()),
            kinds: vec![ExperienceEventKind::OutcomeRecorded],
            ..Default::default()
        };
        let results = store.query_events(&query).expect("query events");
        assert_eq!(results.len(), 1);

        let query_other = EventQuery {
            tenant_id: Some("tenant-b".to_string()),
            kinds: vec![ExperienceEventKind::OutcomeRecorded],
            ..Default::default()
        };
        let results = store.query_events(&query_other).expect("query events");
        assert!(results.is_empty());
    }

    #[test]
    fn trace_link_is_recorded_and_retrievable() {
        let store = InMemoryExperienceStore::new();
        let trace_link = TraceLink::Remote(converge_core::RemoteTraceLink {
            provider_name: "anthropic".to_string(),
            provider_model_id: "claude".to_string(),
            request_fingerprint: "req".to_string(),
            response_fingerprint: "resp".to_string(),
            temperature: 0.0,
            top_p: 1.0,
            max_tokens: 512,
            provider_metadata: HashMap::new(),
            retried: false,
            retry_reasons: vec![],
            replayability: converge_core::Replayability::BestEffort,
        });
        let event = ExperienceEvent::TraceLinkRecorded {
            trace_link_id: "trace-1".to_string(),
            trace_link: trace_link.clone(),
        };
        let envelope = ExperienceEventEnvelope::new("evt-2", event);
        store.append_event(envelope).expect("append event");

        let fetched = store
            .get_trace_link("trace-1")
            .expect("get trace")
            .expect("trace exists");
        assert_eq!(fetched.replayability(), trace_link.replayability());
    }
}

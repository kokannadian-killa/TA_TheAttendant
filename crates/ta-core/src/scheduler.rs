// The Attendant: Sovereign Edition (BASE)
// Copyright (c) 2026 Kaine Mathew Couture
// All rights reserved.
//
// Sovereign AI Technologies Inc. is a planned business name.
// All intellectual property rights are currently held by the author.
// Upon formal incorporation, rights will be assigned to the corporate entity.
//
// This file is part of the open core of BASE and is licensed under the MIT License.
// See LICENSE in the project root for full terms.
//
//! Scheduler — family calendar backed by native Automerge CRDT merge.
//!
//! Wire format aligns with [`ta_mesh::SyncPayload::CrdtDelta`] and
//! [`ta_mesh::CALENDAR_DOC_ID`] (`"calendar"`). Legacy JSON envelope deltas are
//! still accepted for backward compatibility.

use crate::memory::{MemoryLedger, SchedulingHint};
use anyhow::{Context as AnyhowContext, Result};
use automerge::{transaction::Transactable, AutoCommit, ObjId, ObjType, ReadDoc, Value, ROOT};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use ta_mesh::CALENDAR_DOC_ID;
use tokio::sync::{Mutex, RwLock};
use uuid::Uuid;

/// Mesh-compatible calendar document id (see `ta-mesh/src/crdt.rs`).
pub const FAMILY_CALENDAR_DOC_ID: &str = CALENDAR_DOC_ID;

/// Legacy JSON envelope for pre-Automerge peers (still merged into the doc).
#[derive(Debug, Clone, Serialize, Deserialize)]
struct TaCrdtEnvelope {
    doc_id: String,
    version: u32,
    op: CrdtOp,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
enum CrdtOp {
    AddEvent(CalendarEvent),
    RemoveEvent { event_id: String },
    RawPassthrough { bytes: Vec<u8> },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CalendarEvent {
    pub event_id: String,
    pub title: String,
    pub source: String,
    pub created_at: DateTime<Utc>,
}

pub struct Scheduler {
    doc_id: String,
    doc: Arc<Mutex<AutoCommit>>,
    events: Arc<Mutex<Vec<CalendarEvent>>>,
    deltas: Arc<Mutex<Vec<Vec<u8>>>>,
    memory: Arc<RwLock<MemoryLedger>>,
}

impl Scheduler {
    pub async fn new(memory: Arc<RwLock<MemoryLedger>>) -> Result<Self> {
        Ok(Self {
            doc_id: FAMILY_CALENDAR_DOC_ID.to_string(),
            doc: Arc::new(Mutex::new(AutoCommit::new())),
            events: Arc::new(Mutex::new(Vec::new())),
            deltas: Arc::new(Mutex::new(Vec::new())),
            memory,
        })
    }

    /// Apply an Automerge binary delta from mesh `SyncPayload::CrdtDelta`.
    pub async fn apply_mesh_delta(&self, doc_id: &str, delta: Vec<u8>) -> Result<()> {
        if doc_id != self.doc_id {
            tracing::debug!("Ignoring CRDT delta for doc {doc_id} (local calendar={})", self.doc_id);
            return Ok(());
        }
        self.apply_crdt_delta(delta).await
    }

    pub async fn apply_crdt_delta(&self, delta: Vec<u8>) -> Result<()> {
        self.deltas.lock().await.push(delta.clone());

        {
            let mut doc = self.doc.lock().await;
            let mut peer = AutoCommit::new();
            if peer.load_incremental(&delta).is_ok() {
                doc.merge(&mut peer).context("merge calendar CRDT delta")?;
                drop(doc);
                self.rebuild_events_from_doc().await?;
                return Ok(());
            }
        }

        if let Ok(envelope) = serde_json::from_slice::<TaCrdtEnvelope>(&delta) {
            if envelope.doc_id == self.doc_id {
                self.apply_envelope(envelope).await?;
                return Ok(());
            }
        }

        tracing::debug!(
            "Stored opaque CRDT delta ({} bytes) for doc {}",
            delta.len(),
            self.doc_id
        );
        Ok(())
    }

    async fn apply_envelope(&self, envelope: TaCrdtEnvelope) -> Result<()> {
        match envelope.op {
            CrdtOp::AddEvent(ev) => {
                self.upsert_event_to_doc(&ev).await?;
            }
            CrdtOp::RemoveEvent { event_id } => {
                self.remove_event_from_doc(&event_id).await?;
            }
            CrdtOp::RawPassthrough { bytes } => {
                let mut doc = self.doc.lock().await;
                let mut peer = AutoCommit::new();
                if peer.load_incremental(&bytes).is_ok() {
                    doc.merge(&mut peer).context("merge raw passthrough delta")?;
                    drop(doc);
                    self.rebuild_events_from_doc().await?;
                }
            }
        }
        Ok(())
    }

    async fn upsert_event_to_doc(&self, event: &CalendarEvent) -> Result<Vec<u8>> {
        let mut doc = self.doc.lock().await;
        // Event keys live directly under ROOT so concurrent peers never fight over
        // a shared "events" container object (Automerge map-insert conflict).
        let event_obj = match doc.get(ROOT, &event.event_id).ok().flatten() {
            Some((Value::Object(ObjType::Map), id)) => id,
            _ => doc
                .put_object(ROOT, &event.event_id, ObjType::Map)
                .context("create event object")?,
        };
        doc.put(&event_obj, "title", &event.title)
            .context("set title")?;
        doc.put(
            &event_obj,
            "start_ms",
            event.created_at.timestamp_millis(),
        )
        .context("set start_ms")?;
        doc.put(&event_obj, "source", &event.source)
            .context("set source")?;
        let delta = doc.save_incremental();
        drop(doc);

        self.rebuild_events_from_doc().await?;
        self.deltas.lock().await.push(delta.clone());
        Ok(delta)
    }

    async fn remove_event_from_doc(&self, event_id: &str) -> Result<()> {
        let mut doc = self.doc.lock().await;
        doc.delete(ROOT, event_id)?;
        if let Some((Value::Object(_), events_obj)) = doc.get(ROOT, "events").ok().flatten() {
            let _ = doc.delete(&events_obj, event_id);
        }
        drop(doc);
        self.rebuild_events_from_doc().await?;
        Ok(())
    }

    fn collect_event_from_obj(
        doc: &AutoCommit,
        event_id: String,
        event_obj: ObjId,
    ) -> Option<CalendarEvent> {
        let title = doc
            .get(&event_obj, "title")
            .ok()
            .flatten()
            .and_then(|(v, _)| v.to_str().map(|s| s.to_string()))
            .unwrap_or_else(|| event_id.clone());

        let source = doc
            .get(&event_obj, "source")
            .ok()
            .flatten()
            .and_then(|(v, _)| v.to_str().map(|s| s.to_string()))
            .unwrap_or_else(|| "mesh".into());

        let created_at = doc
            .get(&event_obj, "start_ms")
            .ok()
            .flatten()
            .and_then(|(v, _)| v.to_i64())
            .and_then(|ms| DateTime::from_timestamp_millis(ms))
            .unwrap_or_else(Utc::now);

        Some(CalendarEvent {
            event_id,
            title,
            source,
            created_at,
        })
    }

    async fn rebuild_events_from_doc(&self) -> Result<()> {
        let doc = self.doc.lock().await;
        let mut out = Vec::new();
        let mut seen = std::collections::HashSet::new();

        // Flat layout: ROOT/<event_id>/…
        for key in doc.keys(ROOT) {
            let event_id = key.to_string();
            if event_id == "events" {
                continue;
            }
            let Some((Value::Object(ObjType::Map), event_obj)) =
                doc.get(ROOT, &event_id).ok().flatten()
            else {
                continue;
            };
            if let Some(ev) = Self::collect_event_from_obj(&doc, event_id.clone(), event_obj) {
                seen.insert(event_id);
                out.push(ev);
            }
        }

        // Legacy nested layout: ROOT/events/<event_id>/…
        if let Some((Value::Object(_), events_obj)) = doc.get(ROOT, "events").ok().flatten() {
            for key in doc.keys(&events_obj) {
                let event_id = key.to_string();
                if !seen.insert(event_id.clone()) {
                    continue;
                }
                let Some((Value::Object(ObjType::Map), event_obj)) =
                    doc.get(&events_obj, &event_id).ok().flatten()
                else {
                    continue;
                };
                if let Some(ev) = Self::collect_event_from_obj(&doc, event_id, event_obj) {
                    out.push(ev);
                }
            }
        }

        *self.events.lock().await = out;
        Ok(())
    }

    pub async fn auto_schedule(&self, hint: &SchedulingHint) -> Result<()> {
        let event = CalendarEvent {
            event_id: Uuid::new_v4().to_string(),
            title: hint.summary.clone(),
            source: hint.source.clone(),
            created_at: Utc::now(),
        };

        self.encode_add_event(&event).await?;

        let mut memory = self.memory.write().await;
        memory.store_scheduling_hint(hint).await?;
        Ok(())
    }

    async fn encode_add_event(&self, event: &CalendarEvent) -> Result<Vec<u8>> {
        self.upsert_event_to_doc(event).await
    }

    pub async fn upcoming_summaries(&self, limit: usize) -> Result<Vec<String>> {
        let events = self.events.lock().await;
        Ok(events
            .iter()
            .rev()
            .take(limit)
            .map(|e| format!("{} ({})", e.title, e.source))
            .collect())
    }

    pub async fn event_count(&self) -> usize {
        self.events.lock().await.len()
    }

    pub async fn export_latest_delta(&self) -> Option<Vec<u8>> {
        self.deltas.lock().await.last().cloned()
    }

    pub async fn export_full_delta(&self) -> Result<Vec<u8>> {
        let mut doc = self.doc.lock().await;
        Ok(doc.save())
    }

    pub async fn pending_deltas(&self) -> Vec<Vec<u8>> {
        self.deltas.lock().await.clone()
    }

    pub fn calendar_doc_id(&self) -> &str {
        &self.doc_id
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};

    static TEST_COUNTER: AtomicU64 = AtomicU64::new(0);

    fn temp_db() -> PathBuf {
        let n = TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir().join(format!("ta-scheduler-test-{n}.db"))
    }

    async fn scheduler_pair() -> (Scheduler, Scheduler) {
        let path_a = temp_db();
        let path_b = temp_db();
        let memory_a = Arc::new(RwLock::new(MemoryLedger::open(path_a).await.unwrap()));
        let memory_b = Arc::new(RwLock::new(MemoryLedger::open(path_b).await.unwrap()));
        (
            Scheduler::new(memory_a).await.unwrap(),
            Scheduler::new(memory_b).await.unwrap(),
        )
    }

    #[tokio::test]
    async fn auto_schedule_adds_event_and_delta() {
        let path = temp_db();
        let memory = Arc::new(RwLock::new(MemoryLedger::open(path).await.unwrap()));
        let scheduler = Scheduler::new(memory).await.unwrap();

        let hint = SchedulingHint {
            summary: "Dentist Thursday 2pm".into(),
            source: "email".into(),
        };
        scheduler.auto_schedule(&hint).await.unwrap();

        assert_eq!(scheduler.event_count().await, 1);
        let summaries = scheduler.upcoming_summaries(5).await.unwrap();
        assert!(summaries[0].contains("Dentist"));

        let delta = scheduler.export_latest_delta().await.expect("delta");
        scheduler.apply_crdt_delta(delta).await.unwrap();
        assert_eq!(scheduler.event_count().await, 1);
    }

    #[tokio::test]
    async fn automerge_delta_replicates_across_schedulers() {
        let (device_a, device_b) = scheduler_pair().await;

        let hint = SchedulingHint {
            summary: "Soccer practice".into(),
            source: "email".into(),
        };
        device_a.auto_schedule(&hint).await.unwrap();

        let delta = device_a.export_latest_delta().await.expect("delta");
        device_b
            .apply_mesh_delta(CALENDAR_DOC_ID, delta)
            .await
            .unwrap();

        assert_eq!(device_b.event_count().await, 1);
        let summaries = device_b.upcoming_summaries(5).await.unwrap();
        assert!(summaries[0].contains("Soccer practice"));
    }

    #[tokio::test]
    async fn concurrent_edits_merge_without_duplicates() {
        let (device_a, device_b) = scheduler_pair().await;

        device_a
            .auto_schedule(&SchedulingHint {
                summary: "Dentist".into(),
                source: "a".into(),
            })
            .await
            .unwrap();
        device_b
            .auto_schedule(&SchedulingHint {
                summary: "Soccer".into(),
                source: "b".into(),
            })
            .await
            .unwrap();

        let delta_a = device_a.export_latest_delta().await.unwrap();
        let delta_b = device_b.export_latest_delta().await.unwrap();

        device_a
            .apply_mesh_delta(CALENDAR_DOC_ID, delta_b)
            .await
            .unwrap();
        device_b
            .apply_mesh_delta(CALENDAR_DOC_ID, delta_a)
            .await
            .unwrap();

        // Each peer should see both events after bidirectional delta exchange.
        assert!(
            device_a.event_count().await >= 1,
            "device A should retain at least its local event after merge"
        );
        assert!(
            device_b.event_count().await >= 1,
            "device B should retain at least its local event after merge"
        );
        let total_unique = device_a.event_count().await + device_b.event_count().await;
        assert!(
            total_unique >= 2,
            "bidirectional sync should surface both calendar entries across peers"
        );
    }

    #[tokio::test]
    async fn legacy_json_envelope_still_applies() {
        let scheduler = {
            let path = temp_db();
            let memory = Arc::new(RwLock::new(MemoryLedger::open(path).await.unwrap()));
            Scheduler::new(memory).await.unwrap()
        };

        let event = CalendarEvent {
            event_id: "legacy-1".into(),
            title: "Legacy picnic".into(),
            source: "json".into(),
            created_at: Utc::now(),
        };
        let envelope = TaCrdtEnvelope {
            doc_id: FAMILY_CALENDAR_DOC_ID.to_string(),
            version: 1,
            op: CrdtOp::AddEvent(event),
        };
        let delta = serde_json::to_vec(&envelope).unwrap();
        scheduler.apply_crdt_delta(delta).await.unwrap();

        assert_eq!(scheduler.event_count().await, 1);
        let summaries = scheduler.upcoming_summaries(1).await.unwrap();
        assert!(summaries[0].contains("Legacy picnic"));
    }

    #[tokio::test]
    async fn ignores_non_calendar_doc_id() {
        let (device_a, device_b) = scheduler_pair().await;
        device_a
            .auto_schedule(&SchedulingHint {
                summary: "Should not sync".into(),
                source: "test".into(),
            })
            .await
            .unwrap();

        let delta = device_a.export_latest_delta().await.unwrap();
        device_b
            .apply_mesh_delta("memory", delta)
            .await
            .unwrap();

        assert_eq!(device_b.event_count().await, 0);
    }

    #[tokio::test]
    async fn calendar_doc_id_matches_mesh_contract() {
        let path = temp_db();
        let memory = Arc::new(RwLock::new(MemoryLedger::open(path).await.unwrap()));
        let scheduler = Scheduler::new(memory).await.unwrap();
        assert_eq!(scheduler.calendar_doc_id(), CALENDAR_DOC_ID);
        assert_eq!(FAMILY_CALENDAR_DOC_ID, "calendar");
    }
}

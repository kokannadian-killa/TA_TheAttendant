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
//! Automerge CRDT store for calendar and memory document sync.

use anyhow::{anyhow, Context, Result};
use automerge::{transaction::Transactable, AutoCommit, ObjType, ReadDoc, Value, ROOT};
use parking_lot::Mutex;
use std::collections::HashMap;

pub const CALENDAR_DOC_ID: &str = "calendar";
pub const MEMORY_DOC_ID: &str = "memory";

/// In-memory Automerge document store keyed by `doc_id`.
pub struct CrdtStore {
    docs: Mutex<HashMap<String, AutoCommit>>,
}

impl Default for CrdtStore {
    fn default() -> Self {
        Self::new()
    }
}

impl CrdtStore {
    pub fn new() -> Self {
        Self {
            docs: Mutex::new(HashMap::new()),
        }
    }

    fn doc(&self, doc_id: &str) -> AutoCommit {
        let mut docs = self.docs.lock();
        docs.entry(doc_id.to_string())
            .or_insert_with(AutoCommit::new)
            .clone()
    }

    fn save(&self, doc_id: &str, doc: AutoCommit) {
        self.docs.lock().insert(doc_id.to_string(), doc);
    }

    /// Apply an Automerge binary delta to the named document.
    pub fn apply_delta(&self, doc_id: &str, delta: &[u8]) -> Result<()> {
        let mut doc = self.doc(doc_id);
        doc.load_incremental(delta)
            .map_err(|e| anyhow!("failed to apply CRDT delta for {doc_id}: {e}"))?;
        self.save(doc_id, doc);
        Ok(())
    }

    /// Export incremental changes since the last sync generation for `doc_id`.
    pub fn export_delta(&self, doc_id: &str) -> Result<Vec<u8>> {
        let mut doc = self.doc(doc_id);
        Ok(doc.save_incremental())
    }

    /// Calendar: upsert an event keyed by `event_id`.
    pub fn upsert_calendar_event(
        &self,
        event_id: &str,
        title: &str,
        start_ms: i64,
    ) -> Result<Vec<u8>> {
        let mut doc = self.doc(CALENDAR_DOC_ID);
        let events = doc
            .put_object(ROOT, "events", ObjType::Map)
            .context("create events map")?;
        let event = doc
            .put_object(events, event_id, ObjType::Map)
            .context("create event object")?;
        doc.put(&event, "title", title).context("set title")?;
        doc.put(&event, "start_ms", start_ms)
            .context("set start_ms")?;
        self.save(CALENDAR_DOC_ID, doc.clone());
        Ok(doc.save_incremental())
    }

    /// Memory: append a recall entry keyed by `entry_id`.
    pub fn upsert_memory_entry(&self, entry_id: &str, text: &str) -> Result<Vec<u8>> {
        let mut doc = self.doc(MEMORY_DOC_ID);
        let entries = doc
            .put_object(ROOT, "entries", ObjType::Map)
            .context("create entries map")?;
        let entry = doc
            .put_object(entries, entry_id, ObjType::Map)
            .context("create entry object")?;
        doc.put(&entry, "text", text).context("set text")?;
        self.save(MEMORY_DOC_ID, doc.clone());
        Ok(doc.save_incremental())
    }

    pub fn calendar_event_title(&self, event_id: &str) -> Result<Option<String>> {
        let doc = self.doc(CALENDAR_DOC_ID);
        let events = doc.get(ROOT, "events").ok().flatten();
        let Some((Value::Object(_), events_obj)) = events else {
            return Ok(None);
        };
        let event = doc.get(&events_obj, event_id).ok().flatten();
        let Some((Value::Object(_), event_obj)) = event else {
            return Ok(None);
        };
        let title = doc.get(&event_obj, "title").ok().flatten();
        Ok(title.and_then(|(v, _)| v.to_str().map(|s| s.to_string())))
    }

    pub fn memory_entry_text(&self, entry_id: &str) -> Result<Option<String>> {
        let doc = self.doc(MEMORY_DOC_ID);
        let entries = doc.get(ROOT, "entries").ok().flatten();
        let Some((Value::Object(_), entries_obj)) = entries else {
            return Ok(None);
        };
        let entry = doc.get(&entries_obj, entry_id).ok().flatten();
        let Some((Value::Object(_), entry_obj)) = entry else {
            return Ok(None);
        };
        let text = doc.get(&entry_obj, "text").ok().flatten();
        Ok(text.and_then(|(v, _)| v.to_str().map(|s| s.to_string())))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calendar_delta_replicates_across_peers() {
        let estate = CrdtStore::new();
        let phone = CrdtStore::new();

        let delta = estate
            .upsert_calendar_event("evt-1", "Soccer practice", 1_700_000_000_000)
            .unwrap();

        phone.apply_delta(CALENDAR_DOC_ID, &delta).unwrap();
        assert_eq!(
            phone.calendar_event_title("evt-1").unwrap(),
            Some("Soccer practice".into())
        );
    }

    #[test]
    fn memory_delta_replicates_across_peers() {
        let estate = CrdtStore::new();
        let desktop = CrdtStore::new();

        let delta = estate
            .upsert_memory_entry("mem-1", "Likes dinosaurs")
            .unwrap();

        desktop.apply_delta(MEMORY_DOC_ID, &delta).unwrap();
        assert_eq!(
            desktop.memory_entry_text("mem-1").unwrap(),
            Some("Likes dinosaurs".into())
        );
    }
}

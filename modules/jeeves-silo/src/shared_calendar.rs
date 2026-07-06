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
//! Shared Calendar — offline scheduling with CRDT conflict resolution.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use anyhow::{Context, Result};
use automerge::{transaction::Transactable, AutoCommit, ObjType, ReadDoc, Value, ROOT};
use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};

use crate::db::SiloDb;

const CALENDAR_DOC_ID: &str = "silo-calendar";

pub struct CalendarEngine {
    data_dir: PathBuf,
    events: HashMap<String, CalendarEvent>,
    db: Arc<SiloDb>,
    crdt: AutoCommit,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CalendarEvent {
    pub event_id: String,
    pub title: String,
    pub description: String,
    pub start_time: DateTime<Utc>,
    pub end_time: DateTime<Utc>,
    pub organizer: String,
    pub attendees: Vec<String>,
    pub location: Option<String>,
    pub event_type: EventType,
    pub silo_room_id: Option<String>,
    pub doc_id: Option<String>,
    pub is_confidential: bool,
    pub recurrence: Option<RecurrenceRule>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EventType {
    Meeting,
    FocusBlock,
    Deadline,
    Reminder,
    GuestRoomSession,
    SiloMaintenance,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecurrenceRule {
    pub frequency: Frequency,
    pub interval: u32,
    pub until: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Frequency {
    Daily,
    Weekly,
    Monthly,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CalendarConflict {
    pub existing_event_id: String,
    pub resolution: ConflictResolution,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ConflictResolution {
    KeepExisting,
    PreferIncoming,
    SplitAttendees,
}

impl CalendarEngine {
    pub async fn new(data_dir: PathBuf, db: Arc<SiloDb>) -> Result<Self> {
        std::fs::create_dir_all(&data_dir)?;
        let (events, crdt) = load_calendar(&db)?;
        Ok(Self {
            data_dir,
            events,
            db,
            crdt,
        })
    }

    pub async fn create_event(&mut self, event: CalendarEvent) -> Result<Vec<CalendarConflict>> {
        let conflicts = self.resolve_conflicts(&event);
        self.events.insert(event.event_id.clone(), event.clone());
        self.sync_event_to_crdt(&event)?;
        self.persist().await?;
        Ok(conflicts)
    }

    pub fn find_conflicts(&self, event: &CalendarEvent) -> Vec<&CalendarEvent> {
        self.events
            .values()
            .filter(|e| e.event_id != event.event_id)
            .filter(|e| event.start_time < e.end_time && event.end_time > e.start_time)
            .filter(|e| {
                e.attendees
                    .iter()
                    .any(|a| event.attendees.contains(a))
            })
            .collect()
    }

    fn resolve_conflicts(&mut self, incoming: &CalendarEvent) -> Vec<CalendarConflict> {
        let overlapping: Vec<CalendarEvent> = self
            .find_conflicts(incoming)
            .into_iter()
            .cloned()
            .collect();

        let mut resolutions = Vec::new();
        for existing in overlapping {
            let resolution = if existing.organizer == incoming.organizer {
                ConflictResolution::PreferIncoming
            } else if existing.end_time <= incoming.start_time || existing.start_time >= incoming.end_time
            {
                ConflictResolution::KeepExisting
            } else {
                ConflictResolution::SplitAttendees
            };

            if resolution == ConflictResolution::PreferIncoming {
                self.events.remove(&existing.event_id);
            } else if resolution == ConflictResolution::SplitAttendees {
                if let Some(stored) = self.events.get_mut(&existing.event_id) {
                    stored.attendees.retain(|a| !incoming.attendees.contains(a));
                }
            }

            resolutions.push(CalendarConflict {
                existing_event_id: existing.event_id.clone(),
                resolution,
            });
        }

        if !resolutions.is_empty() {
            tracing::warn!(
                "Calendar conflict detected for event '{}': {} overlap(s) resolved offline",
                incoming.title,
                resolutions.len()
            );
        }
        resolutions
    }

    pub fn get_user_schedule(&self, user_id: &str, day: NaiveDate) -> Vec<&CalendarEvent> {
        self.events
            .values()
            .filter(|e| e.attendees.contains(&user_id.to_string()) || e.organizer == user_id)
            .filter(|e| e.start_time.date_naive() == day)
            .collect()
    }

    pub async fn merge_crdt_delta(&mut self, delta: &[u8]) -> Result<()> {
        self.crdt
            .load_incremental(delta)
            .map_err(|e| anyhow::anyhow!("merge calendar CRDT delta: {e}"))?;
        self.events = decode_events_from_crdt(&self.crdt)?;
        self.persist().await?;
        Ok(())
    }

    pub fn export_crdt_delta(&mut self) -> Result<Vec<u8>> {
        Ok(self.crdt.save_incremental())
    }

    pub async fn delete_event(&mut self, event_id: &str) -> Result<()> {
        self.events.remove(event_id);
        self.rebuild_crdt_from_events()?;
        self.persist().await?;
        Ok(())
    }

    fn sync_event_to_crdt(&mut self, event: &CalendarEvent) -> Result<()> {
        let events_map = self
            .crdt
            .put_object(ROOT, CALENDAR_DOC_ID, ObjType::Map)
            .context("open calendar map")?;
        let event_obj = self
            .crdt
            .put_object(&events_map, &event.event_id, ObjType::Map)
            .context("open event object")?;
        self.crdt
            .put(&event_obj, "title", &event.title)
            .context("set title")?;
        self.crdt
            .put(
                &event_obj,
                "start_ms",
                event.start_time.timestamp_millis(),
            )
            .context("set start")?;
        self.crdt
            .put(&event_obj, "end_ms", event.end_time.timestamp_millis())
            .context("set end")?;
        self.crdt
            .put(&event_obj, "organizer", &event.organizer)
            .context("set organizer")?;
        self.crdt
            .put(
                &event_obj,
                "attendees",
                serde_json::to_string(&event.attendees)?,
            )
            .context("set attendees")?;
        Ok(())
    }

    fn rebuild_crdt_from_events(&mut self) -> Result<()> {
        self.crdt = AutoCommit::new();
        let events: Vec<CalendarEvent> = self.events.values().cloned().collect();
        for event in events {
            self.sync_event_to_crdt(&event)?;
        }
        Ok(())
    }

    async fn persist(&self) -> Result<()> {
        for event in self.events.values() {
            let metadata = serde_json::json!({
                "location": event.location,
                "event_type": event.event_type,
                "silo_room_id": event.silo_room_id,
                "doc_id": event.doc_id,
                "is_confidential": event.is_confidential,
                "recurrence": event.recurrence,
            });
            self.db.with_conn(|conn| {
                conn.execute(
                    "INSERT OR REPLACE INTO calendar_events
                     (event_id, title, description, start_time, end_time, organizer,
                      attendees_json, metadata_json, crdt_version, updated_at)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                    rusqlite::params![
                        event.event_id,
                        event.title,
                        event.description,
                        event.start_time.to_rfc3339(),
                        event.end_time.to_rfc3339(),
                        event.organizer,
                        serde_json::to_string(&event.attendees)?,
                        metadata.to_string(),
                        1_i64,
                        Utc::now().to_rfc3339(),
                    ],
                )?;
                Ok(())
            })?;
        }

        let path = self.data_dir.join("calendar.json");
        let json = serde_json::to_string_pretty(&self.events)?;
        tokio::fs::write(path, json).await?;
        Ok(())
    }
}

fn load_calendar(db: &SiloDb) -> Result<(HashMap<String, CalendarEvent>, AutoCommit)> {
    let events = db.with_conn(|conn| {
        let mut stmt = conn.prepare(
            "SELECT event_id, title, description, start_time, end_time, organizer,
                    attendees_json, metadata_json
             FROM calendar_events",
        )?;
        let rows = stmt.query_map([], |row| {
            let metadata_json: String = row.get(7)?;
            let metadata: serde_json::Value =
                serde_json::from_str(&metadata_json).unwrap_or_else(|_| serde_json::json!({}));
            Ok(CalendarEvent {
                event_id: row.get(0)?,
                title: row.get(1)?,
                description: row.get(2)?,
                start_time: row.get::<_, String>(3)?.parse().unwrap_or_else(|_| Utc::now()),
                end_time: row.get::<_, String>(4)?.parse().unwrap_or_else(|_| Utc::now()),
                organizer: row.get(5)?,
                attendees: serde_json::from_str(&row.get::<_, String>(6)?).unwrap_or_default(),
                location: metadata
                    .get("location")
                    .and_then(|v| v.as_str())
                    .map(str::to_string),
                event_type: metadata
                    .get("event_type")
                    .and_then(|v| serde_json::from_value(v.clone()).ok())
                    .unwrap_or(EventType::Meeting),
                silo_room_id: metadata
                    .get("silo_room_id")
                    .and_then(|v| v.as_str())
                    .map(str::to_string),
                doc_id: metadata
                    .get("doc_id")
                    .and_then(|v| v.as_str())
                    .map(str::to_string),
                is_confidential: metadata
                    .get("is_confidential")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false),
                recurrence: metadata
                    .get("recurrence")
                    .and_then(|v| serde_json::from_value(v.clone()).ok()),
            })
        })?;

        let mut events = HashMap::new();
        for row in rows {
            let event = row?;
            events.insert(event.event_id.clone(), event);
        }
        Ok(events)
    })?;

    let mut crdt = AutoCommit::new();
    if !events.is_empty() {
        let events_map = crdt
            .put_object(ROOT, CALENDAR_DOC_ID, ObjType::Map)
            .context("bootstrap calendar map")?;
        for event in events.values() {
            let event_obj = crdt
                .put_object(&events_map, &event.event_id, ObjType::Map)
                .context("bootstrap event object")?;
            crdt.put(&event_obj, "title", &event.title)?;
            crdt.put(
                &event_obj,
                "start_ms",
                event.start_time.timestamp_millis(),
            )?;
            crdt.put(&event_obj, "end_ms", event.end_time.timestamp_millis())?;
            crdt.put(&event_obj, "organizer", &event.organizer)?;
            crdt.put(
                &event_obj,
                "attendees",
                serde_json::to_string(&event.attendees)?,
            )?;
        }
    }

    Ok((events, crdt))
}

fn decode_events_from_crdt(crdt: &AutoCommit) -> Result<HashMap<String, CalendarEvent>> {
    let mut events = HashMap::new();
    let Some((Value::Object(_), map)) = crdt.get(ROOT, CALENDAR_DOC_ID).ok().flatten() else {
        return Ok(events);
    };

    for key in crdt.keys(&map) {
        let event_id = key.to_string();
        let Some((Value::Object(_), event_obj)) = crdt.get(&map, &event_id).ok().flatten() else {
            continue;
        };
        let title = crdt
            .get(&event_obj, "title")
            .ok()
            .flatten()
            .and_then(|(v, _)| v.to_str().map(str::to_string))
            .unwrap_or_default();
        let start_ms = crdt
            .get(&event_obj, "start_ms")
            .ok()
            .flatten()
            .and_then(|(v, _)| scalar_to_i64(&v))
            .unwrap_or(0);
        let end_ms = crdt
            .get(&event_obj, "end_ms")
            .ok()
            .flatten()
            .and_then(|(v, _)| scalar_to_i64(&v))
            .unwrap_or(0);
        let organizer = crdt
            .get(&event_obj, "organizer")
            .ok()
            .flatten()
            .and_then(|(v, _)| v.to_str().map(str::to_string))
            .unwrap_or_default();
        let attendees: Vec<String> = crdt
            .get(&event_obj, "attendees")
            .ok()
            .flatten()
            .and_then(|(v, _)| v.to_str().map(|s| s.to_string()))
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();

        events.insert(
            event_id.clone(),
            CalendarEvent {
                event_id,
                title,
                description: String::new(),
                start_time: DateTime::from_timestamp_millis(start_ms).unwrap_or_else(Utc::now),
                end_time: DateTime::from_timestamp_millis(end_ms).unwrap_or_else(Utc::now),
                organizer,
                attendees,
                location: None,
                event_type: EventType::Meeting,
                silo_room_id: None,
                doc_id: None,
                is_confidential: false,
                recurrence: None,
            },
        );
    }
    Ok(events)
}

fn scalar_to_i64(value: &Value) -> Option<i64> {
    match value {
        Value::Scalar(scalar) => scalar.to_i64(),
        _ => None,
    }
}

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
//! Memory Ledger — SQLite + FTS5 recall, preferences, scheduling hints.

use crate::{CallEvent, Context};
use anyhow::{Context as AnyhowContext, Result};
use rusqlite::{params, Connection};
use std::path::PathBuf;
use tokio::task;

#[derive(Debug, Clone)]
pub struct MemoryEntry {
    pub text: String,
    pub kind: String,
}

#[derive(Debug, Clone)]
pub struct SchedulingHint {
    pub summary: String,
    pub source: String,
}

pub struct MemoryLedger {
    db_path: PathBuf,
}

impl MemoryLedger {
    pub async fn open(db_path: PathBuf) -> Result<Self> {
        if let Some(parent) = db_path.parent() {
            tokio::fs::create_dir_all(parent).await?;
        }

        let path = db_path.clone();
        task::spawn_blocking(move || init_schema(&path))
            .await
            .context("memory db init task")??;

        Ok(Self { db_path })
    }

    async fn with_db<F, T>(&self, f: F) -> Result<T>
    where
        F: FnOnce(&Connection) -> Result<T> + Send + 'static,
        T: Send + 'static,
    {
        let path = self.db_path.clone();
        task::spawn_blocking(move || {
            let conn = open_connection(&path)?;
            f(&conn)
        })
        .await
        .context("memory db task")?
    }

    pub async fn recall_for_query(&self, query: &str, limit: usize) -> Result<Vec<String>> {
        let q = query.trim().to_string();
        if q.is_empty() {
            return Ok(Vec::new());
        }

        self.with_db(move |conn| {
            let fts_query = fts_query(&q);
            let mut stmt = conn.prepare(
                "SELECT m.text FROM memory_fts f
                 JOIN memories m ON m.id = f.rowid
                 WHERE memory_fts MATCH ?1
                 ORDER BY rank
                 LIMIT ?2",
            )?;

            let rows = stmt.query_map(params![fts_query, limit as i64], |row| row.get(0))?;
            let mut out = Vec::new();
            for row in rows {
                out.push(row?);
            }

            if out.is_empty() {
                let like = format!("%{}%", q.to_lowercase());
                let mut stmt = conn.prepare(
                    "SELECT text FROM memories WHERE lower(text) LIKE ?1 ORDER BY id DESC LIMIT ?2",
                )?;
                let rows = stmt.query_map(params![like, limit as i64], |row| row.get(0))?;
                for row in rows {
                    out.push(row?);
                }
            }

            Ok(out)
        })
        .await
    }

    pub async fn get_preferences(&self) -> Result<Vec<String>> {
        self.with_db(|conn| {
            let mut stmt = conn.prepare("SELECT value FROM preferences ORDER BY id")?;
            let rows = stmt.query_map([], |row| row.get(0))?;
            let mut out = Vec::new();
            for row in rows {
                out.push(row?);
            }
            Ok(out)
        })
        .await
    }

    pub async fn store_interaction(
        &mut self,
        user: &str,
        assistant: &str,
        ctx: &Context,
    ) -> Result<()> {
        let text = format!(
            "User: {user}\nAssistant: {assistant}\n[device={:?}, location={:?}]",
            ctx.device_type, ctx.location
        );
        self.insert_memory("conversation", &text).await
    }

    async fn insert_memory(&mut self, kind: &str, text: &str) -> Result<()> {
        let kind = kind.to_string();
        let text = text.to_string();
        let fts_text = text.clone();
        self.with_db(move |conn| {
            conn.execute(
                "INSERT INTO memories(kind, text) VALUES (?1, ?2)",
                params![kind, text],
            )?;
            let rowid = conn.last_insert_rowid();
            conn.execute(
                "INSERT INTO memory_fts(rowid, text) VALUES (?1, ?2)",
                params![rowid, fts_text],
            )?;
            Ok(())
        })
        .await
    }

    pub async fn store_scheduling_hint(&mut self, hint: &SchedulingHint) -> Result<()> {
        let summary = hint.summary.clone();
        let source = hint.source.clone();
        self.with_db(move |conn| {
            conn.execute(
                "INSERT INTO scheduling_hints(summary, source) VALUES (?1, ?2)",
                params![summary, source],
            )?;
            Ok(())
        })
        .await?;

        let text = format!("Scheduling hint ({}) {}", hint.source, hint.summary);
        self.insert_memory("scheduling", &text).await
    }

    pub async fn store_call_transcription(
        &mut self,
        call: &CallEvent,
        transcription: &str,
    ) -> Result<()> {
        let text = format!(
            "Call from {}: {}",
            call.contact_name.as_deref().unwrap_or(&call.number),
            transcription
        );
        self.insert_memory("call", &text).await
    }

    pub async fn recent_scheduling_hints(&self, limit: usize) -> Result<Vec<SchedulingHint>> {
        self.with_db(move |conn| {
            let mut stmt = conn.prepare(
                "SELECT summary, source FROM scheduling_hints ORDER BY id DESC LIMIT ?1",
            )?;
            let rows = stmt.query_map(params![limit as i64], |row| {
                Ok(SchedulingHint {
                    summary: row.get(0)?,
                    source: row.get(1)?,
                })
            })?;
            let mut out = Vec::new();
            for row in rows {
                out.push(row?);
            }
            Ok(out)
        })
        .await
    }

    /// Firing Protocol: user-requested forget.
    pub async fn forget(&mut self, query: &str) -> Result<u32> {
        let fts_q = fts_query(query);
        let query_owned = query.to_string();
        self.with_db(move |conn| {
            let mut ids: Vec<i64> = Vec::new();

            if let Ok(mut stmt) =
                conn.prepare("SELECT rowid FROM memory_fts WHERE memory_fts MATCH ?1")
            {
                if let Ok(matches) = stmt.query_map(params![fts_q], |row| row.get(0)) {
                    for id in matches.flatten() {
                        ids.push(id);
                    }
                }
            }

            if ids.is_empty() {
                let like = format!("%{}%", query_owned.to_lowercase());
                let mut stmt = conn.prepare("SELECT id FROM memories WHERE lower(text) LIKE ?1")?;
                let like_rows = stmt.query_map(params![like], |row| row.get(0))?;
                for id in like_rows {
                    ids.push(id?);
                }
            }

            for id in &ids {
                conn.execute("DELETE FROM memories WHERE id = ?1", params![id])?;
                conn.execute("DELETE FROM memory_fts WHERE rowid = ?1", params![id])?;
            }

            Ok(ids.len() as u32)
        })
        .await
    }
}

fn fts_query(raw: &str) -> String {
    raw.split_whitespace()
        .map(|w| format!("\"{}\"", w.replace('"', "")))
        .collect::<Vec<_>>()
        .join(" OR ")
}

fn open_connection(db_path: &PathBuf) -> Result<Connection> {
    let conn = Connection::open(db_path).context("open memory database")?;
    let key_material = format!("ta-memory:{}", db_path.display());
    let key = ta_crypto::derive_key_from_password(key_material.as_bytes(), b"ta-memory-salt")?;
    let key_hex: String = key.iter().map(|b| format!("{b:02x}")).collect();
    conn.execute_batch(&format!("PRAGMA key = \"x'{key_hex}'\";"))?;
    Ok(conn)
}

fn init_schema(db_path: &PathBuf) -> Result<()> {
    let conn = open_connection(db_path)?;
    conn.execute_batch(
        "
        CREATE TABLE IF NOT EXISTS memories (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            kind TEXT NOT NULL,
            text TEXT NOT NULL,
            created_at TEXT NOT NULL DEFAULT (datetime('now'))
        );

        CREATE VIRTUAL TABLE IF NOT EXISTS memory_fts USING fts5(
            text,
            tokenize='porter'
        );

        CREATE TABLE IF NOT EXISTS preferences (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            value TEXT NOT NULL UNIQUE
        );

        CREATE TABLE IF NOT EXISTS scheduling_hints (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            summary TEXT NOT NULL,
            source TEXT NOT NULL,
            created_at TEXT NOT NULL DEFAULT (datetime('now'))
        );

        INSERT OR IGNORE INTO preferences(value) VALUES ('prefers brief responses');
        ",
    )?;

    let fts_count: i64 = conn.query_row("SELECT COUNT(*) FROM memory_fts", [], |row| row.get(0))?;
    if fts_count == 0 {
        conn.execute_batch("INSERT INTO memory_fts(rowid, text) SELECT id, text FROM memories;")?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::DeviceType;
    use chrono::NaiveTime;

    fn temp_db() -> PathBuf {
        let base = std::env::var("TMPDIR")
            .map(PathBuf::from)
            .unwrap_or_else(|_| std::env::temp_dir());
        let dir = base.join(format!("ta-memory-test-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).ok();
        dir.join("ledger.db")
    }

    fn test_context() -> Context {
        Context {
            device_type: DeviceType::Desktop,
            location: None,
            time_of_day: NaiveTime::from_hms_opt(9, 0, 0).unwrap(),
            is_parent_nearby: true,
        }
    }

    #[tokio::test]
    async fn store_and_recall_interaction() {
        let path = temp_db();
        let ledger = MemoryLedger::open(path.clone()).await.unwrap();
        {
            let mut ledger = ledger;
            ledger
                .store_interaction("pickup at 3pm", "Got it!", &test_context())
                .await
                .unwrap();

            let hits = ledger.recall_for_query("pickup", 5).await.unwrap();
            assert!(!hits.is_empty());
            assert!(hits[0].contains("pickup"));

            let forgotten = ledger.forget("pickup").await.unwrap();
            assert!(forgotten >= 1);
            let hits = ledger.recall_for_query("pickup", 5).await.unwrap();
            assert!(hits.is_empty());
        }
        let _ = std::fs::remove_dir_all(path.parent().unwrap_or(&path));
    }

    #[tokio::test]
    async fn scheduling_hints_persist() {
        let path = temp_db();
        let ledger = MemoryLedger::open(path.clone()).await.unwrap();
        {
            let mut ledger = ledger;
            ledger
                .store_scheduling_hint(&SchedulingHint {
                    summary: "Soccer practice Tuesday".into(),
                    source: "email".into(),
                })
                .await
                .unwrap();

            let hints = ledger.recent_scheduling_hints(5).await.unwrap();
            assert_eq!(hints.len(), 1);
            assert!(hints[0].summary.contains("Soccer"));
        }
        let _ = std::fs::remove_dir_all(path.parent().unwrap_or(&path));
    }
}

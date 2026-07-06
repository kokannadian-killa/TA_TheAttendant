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
//! SQLCipher-backed local store for Jeeves Silo subsystems.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::{Context, Result};
use parking_lot::Mutex;
use rusqlite::{Connection, OpenFlags};
use ta_crypto::derive_hardware_db_key;

const KEYRING_ACCOUNT_PREFIX: &str = "jeeves-silo-db";
const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS mesh_nodes (
    node_id TEXT PRIMARY KEY,
    device_name TEXT NOT NULL,
    ip_address TEXT NOT NULL,
    status TEXT NOT NULL,
    last_seen TEXT NOT NULL,
    storage_capacity_gb INTEGER NOT NULL DEFAULT 0,
    storage_used_gb INTEGER NOT NULL DEFAULT 0,
    role TEXT NOT NULL DEFAULT 'Full'
);

CREATE TABLE IF NOT EXISTS documents (
    id TEXT PRIMARY KEY,
    title TEXT NOT NULL,
    author TEXT NOT NULL,
    created_at TEXT NOT NULL,
    modified_at TEXT NOT NULL,
    crdt_state BLOB NOT NULL,
    markdown_snapshot TEXT NOT NULL,
    word_count INTEGER NOT NULL,
    metadata_json TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS chat_channels (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    channel_type TEXT NOT NULL,
    participants_json TEXT NOT NULL,
    created_at TEXT NOT NULL,
    expires_at TEXT,
    encryption_key_hash TEXT NOT NULL,
    metadata_json TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS chat_messages (
    id TEXT PRIMARY KEY,
    channel_id TEXT NOT NULL,
    sender TEXT NOT NULL,
    timestamp TEXT NOT NULL,
    encrypted_content TEXT NOT NULL,
    content_hash TEXT NOT NULL,
    read_by_json TEXT NOT NULL,
    self_destruct_after_read INTEGER NOT NULL,
    expires_at TEXT,
    FOREIGN KEY(channel_id) REFERENCES chat_channels(id)
);

CREATE TABLE IF NOT EXISTS files (
    file_id TEXT PRIMARY KEY,
    file_name TEXT NOT NULL,
    size_bytes INTEGER NOT NULL,
    mime_type TEXT NOT NULL,
    uploaded_by TEXT NOT NULL,
    uploaded_at TEXT NOT NULL,
    encryption_key_hash TEXT NOT NULL,
    integrity_hash TEXT NOT NULL,
    metadata_json TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS file_chunks (
    file_id TEXT NOT NULL,
    chunk_index INTEGER NOT NULL,
    node_id TEXT NOT NULL,
    chunk_hash TEXT NOT NULL,
    chunk_path TEXT NOT NULL,
    PRIMARY KEY(file_id, chunk_index, node_id),
    FOREIGN KEY(file_id) REFERENCES files(file_id)
);

CREATE TABLE IF NOT EXISTS guest_rooms (
    id TEXT PRIMARY KEY,
    host TEXT NOT NULL,
    purpose TEXT NOT NULL,
    created_at TEXT NOT NULL,
    expires_at TEXT NOT NULL,
    access_code_hash TEXT NOT NULL,
    metadata_json TEXT NOT NULL,
    is_active INTEGER NOT NULL,
    content_auto_destroyed INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS audit_entries (
    sequence INTEGER PRIMARY KEY,
    timestamp TEXT NOT NULL,
    actor TEXT NOT NULL,
    event_json TEXT NOT NULL,
    previous_hash TEXT NOT NULL,
    entry_hash TEXT NOT NULL,
    signature BLOB NOT NULL
);

CREATE TABLE IF NOT EXISTS calendar_events (
    event_id TEXT PRIMARY KEY,
    title TEXT NOT NULL,
    description TEXT NOT NULL,
    start_time TEXT NOT NULL,
    end_time TEXT NOT NULL,
    organizer TEXT NOT NULL,
    attendees_json TEXT NOT NULL,
    metadata_json TEXT NOT NULL,
    crdt_version INTEGER NOT NULL DEFAULT 1,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS silo_meta (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL
);
"#;

/// Thread-safe SQLCipher connection for the silo workspace.
#[derive(Clone)]
pub struct SiloDb {
    conn: Arc<Mutex<Connection>>,
    path: PathBuf,
}

impl SiloDb {
    pub fn open(data_dir: &Path, silo_id: &str) -> Result<Self> {
        std::fs::create_dir_all(data_dir).context("create silo data directory")?;
        let db_path = data_dir.join("silo.db");
        let key = db_key(&db_path, silo_id)?;

        let conn = Connection::open_with_flags(
            &db_path,
            OpenFlags::SQLITE_OPEN_READ_WRITE
                | OpenFlags::SQLITE_OPEN_CREATE
                | OpenFlags::SQLITE_OPEN_FULL_MUTEX,
        )
        .context("open silo database")?;
        conn.pragma_update(None, "key", key)
            .context("set SQLCipher key")?;
        conn.execute_batch(SCHEMA)
            .context("initialize silo schema")?;

        Ok(Self {
            conn: Arc::new(Mutex::new(conn)),
            path: db_path,
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn with_conn<F, T>(&self, f: F) -> Result<T>
    where
        F: FnOnce(&Connection) -> Result<T>,
    {
        let conn = self.conn.lock();
        f(&conn)
    }
}

fn db_key(db_path: &Path, silo_id: &str) -> Result<String> {
    let fallback_salt = db_path.with_extension("salt");
    let account = format!("{KEYRING_ACCOUNT_PREFIX}-{silo_id}");
    let fingerprint = format!("jeeves-silo:{silo_id}");
    derive_hardware_db_key(&fingerprint, &account, Some(&fallback_salt))
}

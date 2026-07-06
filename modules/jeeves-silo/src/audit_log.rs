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
//! Audit Log — Ed25519-signed tamper-evident hash chain.

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::Arc;

use anyhow::{Context, Result};
use ed25519_dalek::SigningKey;
use rand::rngs::OsRng;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use ta_crypto::{sign_ed25519, verify_ed25519};

use crate::db::SiloDb;

pub struct AuditLogger {
    data_dir: PathBuf,
    entries: VecDeque<AuditEntry>,
    last_hash: String,
    db: Arc<SiloDb>,
    signing_key: [u8; 32],
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditEntry {
    pub sequence: u64,
    pub timestamp: chrono::DateTime<chrono::Utc>,
    pub event: AuditEvent,
    pub actor: String,
    pub entry_hash: String,
    pub previous_hash: String,
    pub signature: Vec<u8>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum AuditEvent {
    SiloActivated {
        silo_id: String,
        timestamp: chrono::DateTime<chrono::Utc>,
        node_count: usize,
    },
    SiloDeactivated { reason: String },
    DocumentCreated {
        doc_id: String,
        author: String,
        timestamp: chrono::DateTime<chrono::Utc>,
    },
    DocumentAccessed {
        doc_id: String,
        user: String,
        action: String,
    },
    DocumentModified {
        doc_id: String,
        user: String,
        version: u64,
    },
    DocumentDeleted { doc_id: String, user: String },
    MessageSent {
        message_id: String,
        channel: String,
        sender: String,
        timestamp: chrono::DateTime<chrono::Utc>,
        content_hash: String,
    },
    MessageRead {
        message_id: String,
        reader: String,
    },
    VideoCallStarted {
        room_id: String,
        participants: Vec<String>,
        timestamp: chrono::DateTime<chrono::Utc>,
    },
    VideoCallEnded {
        room_id: String,
        duration_seconds: i64,
    },
    FileUploaded {
        file_id: String,
        uploader: String,
        size_bytes: u64,
    },
    FileDownloaded {
        file_id: String,
        downloader: String,
    },
    FileDeleted {
        file_id: String,
        deleter: String,
    },
    GuestRoomCreated {
        room_id: String,
        host: String,
        purpose: String,
        expires_at: chrono::DateTime<chrono::Utc>,
    },
    GuestRoomAccessed {
        room_id: String,
        guest: String,
    },
    GuestRoomDestroyed { room_id: String },
    UserLogin {
        user: String,
        device: String,
        mfa_used: bool,
    },
    UserLogout { user: String },
    PermissionChanged {
        target: String,
        changed_by: String,
        new_permissions: String,
    },
    EmergencyLockdown {
        reason: String,
        timestamp: chrono::DateTime<chrono::Utc>,
    },
    ExportGenerated {
        export_type: String,
        generated_by: String,
        recipient: String,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditReport {
    pub generated_at: chrono::DateTime<chrono::Utc>,
    pub report_hash: String,
    pub entry_count: usize,
    pub events: Vec<AuditEntry>,
    pub summary: AuditSummary,
    pub chain_valid: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditSummary {
    pub total_events: usize,
    pub unique_users: usize,
    pub documents_accessed: usize,
    pub messages_exchanged: usize,
    pub files_transferred: usize,
    pub security_incidents: usize,
    pub period_start: chrono::DateTime<chrono::Utc>,
    pub period_end: chrono::DateTime<chrono::Utc>,
}

impl AuditLogger {
    pub async fn new(data_dir: PathBuf, db: Arc<SiloDb>) -> Result<Self> {
        std::fs::create_dir_all(&data_dir)?;
        let signing_key = load_or_create_signing_key(&data_dir)?;
        let (entries, last_hash) = load_entries(&db)?;
        Ok(Self {
            data_dir,
            entries,
            last_hash,
            db,
            signing_key,
        })
    }

    pub fn verifying_key(&self) -> [u8; 32] {
        SigningKey::from_bytes(&self.signing_key)
            .verifying_key()
            .to_bytes()
    }

    pub async fn log_event(&mut self, event: AuditEvent) -> Result<()> {
        let actor = match &event {
            AuditEvent::DocumentCreated { author, .. } => author.clone(),
            AuditEvent::MessageSent { sender, .. } => sender.clone(),
            AuditEvent::UserLogin { user, .. } => user.clone(),
            _ => "system".to_string(),
        };

        let sequence = self.entries.len() as u64;
        let timestamp = chrono::Utc::now();
        let event_json = serde_json::to_string(&event)?;
        let hash_input = format!("{sequence}{timestamp}{event_json}{}", self.last_hash);
        let entry_hash = format!("{:x}", Sha256::digest(hash_input.as_bytes()));
        let signature = sign_ed25519(entry_hash.as_bytes(), &self.signing_key)
            .context("sign audit entry")?
            .to_vec();

        let entry = AuditEntry {
            sequence,
            timestamp,
            event,
            actor,
            previous_hash: self.last_hash.clone(),
            entry_hash: entry_hash.clone(),
            signature,
        };

        self.last_hash = entry_hash;
        self.entries.push_back(entry.clone());
        self.persist_entry(&entry)?;

        Ok(())
    }

    pub async fn generate_report(&self) -> Result<AuditReport> {
        let unique_users = self
            .entries
            .iter()
            .map(|e| e.actor.clone())
            .collect::<std::collections::HashSet<_>>()
            .len();

        let summary = AuditSummary {
            total_events: self.entries.len(),
            unique_users,
            documents_accessed: self
                .entries
                .iter()
                .filter(|e| matches!(e.event, AuditEvent::DocumentAccessed { .. }))
                .count(),
            messages_exchanged: self
                .entries
                .iter()
                .filter(|e| matches!(e.event, AuditEvent::MessageSent { .. }))
                .count(),
            files_transferred: self
                .entries
                .iter()
                .filter(|e| matches!(e.event, AuditEvent::FileUploaded { .. }))
                .count(),
            security_incidents: self
                .entries
                .iter()
                .filter(|e| matches!(e.event, AuditEvent::EmergencyLockdown { .. }))
                .count(),
            period_start: self
                .entries
                .front()
                .map(|e| e.timestamp)
                .unwrap_or_else(chrono::Utc::now),
            period_end: self
                .entries
                .back()
                .map(|e| e.timestamp)
                .unwrap_or_else(chrono::Utc::now),
        };

        Ok(AuditReport {
            generated_at: chrono::Utc::now(),
            report_hash: self.last_hash.clone(),
            entry_count: self.entries.len(),
            events: self.entries.iter().cloned().collect(),
            summary,
            chain_valid: self.verify_chain()?,
        })
    }

    pub fn verify_chain(&self) -> Result<bool> {
        let verifying_key = self.verifying_key();
        let mut previous_hash = "0".to_string();

        for entry in &self.entries {
            let event_json = serde_json::to_string(&entry.event)?;
            let hash_input = format!(
                "{}{}{}{}",
                entry.sequence, entry.timestamp, event_json, previous_hash
            );
            let expected_hash = format!("{:x}", Sha256::digest(hash_input.as_bytes()));

            if expected_hash != entry.entry_hash || entry.previous_hash != previous_hash {
                return Ok(false);
            }

            let valid = verify_ed25519(
                entry.entry_hash.as_bytes(),
                &entry.signature,
                &verifying_key,
            )?;
            if !valid {
                return Ok(false);
            }
            previous_hash = entry.entry_hash.clone();
        }
        Ok(true)
    }

    fn persist_entry(&self, entry: &AuditEntry) -> Result<()> {
        self.db.with_conn(|conn| {
            conn.execute(
                "INSERT OR REPLACE INTO audit_entries
                 (sequence, timestamp, actor, event_json, previous_hash, entry_hash, signature)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                rusqlite::params![
                    entry.sequence as i64,
                    entry.timestamp.to_rfc3339(),
                    entry.actor,
                    serde_json::to_string(&entry.event)?,
                    entry.previous_hash,
                    entry.entry_hash,
                    entry.signature,
                ],
            )?;
            Ok(())
        })
    }
}

fn load_or_create_signing_key(data_dir: &PathBuf) -> Result<[u8; 32]> {
    let key_path = data_dir.join("audit_signing.key");
    if key_path.exists() {
        let bytes = std::fs::read(&key_path).context("read audit signing key")?;
        if bytes.len() == 32 {
            let mut key = [0u8; 32];
            key.copy_from_slice(&bytes);
            return Ok(key);
        }
    }

    let signing_key = SigningKey::generate(&mut OsRng);
    let bytes = signing_key.to_bytes();
    std::fs::write(&key_path, bytes).context("write audit signing key")?;
    Ok(bytes)
}

fn load_entries(db: &SiloDb) -> Result<(VecDeque<AuditEntry>, String)> {
    db.with_conn(|conn| {
        let mut stmt = conn.prepare(
            "SELECT sequence, timestamp, actor, event_json, previous_hash, entry_hash, signature
             FROM audit_entries ORDER BY sequence ASC",
        )?;
        let rows = stmt.query_map([], |row| {
            let event_json: String = row.get(3)?;
            Ok(AuditEntry {
                sequence: row.get::<_, i64>(0)? as u64,
                timestamp: row.get::<_, String>(1)?.parse().unwrap_or_else(|_| chrono::Utc::now()),
                actor: row.get(2)?,
                event: serde_json::from_str(&event_json).unwrap_or(AuditEvent::SiloDeactivated {
                    reason: "corrupt entry".to_string(),
                }),
                previous_hash: row.get(4)?,
                entry_hash: row.get(5)?,
                signature: row.get(6)?,
            })
        })?;

        let mut entries = VecDeque::new();
        for row in rows {
            entries.push_back(row?);
        }
        let last_hash = entries
            .back()
            .map(|e| e.entry_hash.clone())
            .unwrap_or_else(|| "0".to_string());
        Ok((entries, last_hash))
    })
}

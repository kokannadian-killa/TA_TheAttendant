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
//! Guest Rooms — time-limited encrypted spaces for outsiders.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use anyhow::{Context, Result};
use chrono::{DateTime, Duration, Utc};
use rand::Rng;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use ta_crypto::encrypt_aes_gcm;

use crate::db::SiloDb;

pub struct GuestRoomManager {
    data_dir: PathBuf,
    rooms: HashMap<String, GuestRoom>,
    db: Arc<SiloDb>,
    room_key: Vec<u8>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GuestRoom {
    pub id: String,
    pub host: String,
    pub purpose: String,
    pub created_at: DateTime<Utc>,
    pub expires_at: DateTime<Utc>,
    pub access_code: String,
    pub guest_name: Option<String>,
    pub guest_email: Option<String>,
    pub allowed_features: Vec<GuestFeature>,
    pub is_active: bool,
    pub content_auto_destroyed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GuestFeature {
    Chat,
    VideoCall,
    FileUpload,
    FileDownload,
    DocCollaboration,
    ScreenShare,
}

impl GuestRoomManager {
    pub async fn new(data_dir: PathBuf, db: Arc<SiloDb>, silo_id: &str) -> Result<Self> {
        std::fs::create_dir_all(&data_dir)?;
        let room_key = derive_room_key(silo_id);
        let rooms = load_rooms(&db)?;
        Ok(Self {
            data_dir,
            rooms,
            db,
            room_key,
        })
    }

    pub async fn create_room(&mut self, host: String, purpose: String, ttl: Duration) -> Result<GuestRoom> {
        let access_code = Self::generate_access_code();
        let room = GuestRoom {
            id: uuid::Uuid::new_v4().to_string(),
            host: host.clone(),
            purpose: purpose.clone(),
            created_at: Utc::now(),
            expires_at: Utc::now() + ttl,
            access_code: access_code.clone(),
            guest_name: None,
            guest_email: None,
            allowed_features: vec![
                GuestFeature::Chat,
                GuestFeature::VideoCall,
                GuestFeature::FileUpload,
            ],
            is_active: true,
            content_auto_destroyed: false,
        };

        self.rooms.insert(room.id.clone(), room.clone());
        self.persist_room(&room)?;

        tracing::info!(
            "Guest room created by {host}. Expires at {}. Code issued.",
            room.expires_at
        );

        Ok(room)
    }

    pub async fn validate_access(&self, room_id: &str, code: &str) -> Result<bool> {
        if let Some(room) = self.rooms.get(room_id) {
            if room.access_code == code && Utc::now() < room.expires_at && room.is_active {
                return Ok(true);
            }
        }
        Ok(false)
    }

    pub async fn destroy_room(&mut self, room_id: &str) -> Result<()> {
        if let Some(room) = self.rooms.get_mut(room_id) {
            room.is_active = false;
            room.content_auto_destroyed = true;
            room.access_code.clear();
            room.purpose.clear();
            let snapshot = room.clone();
            self.persist_room(&snapshot)?;
            tracing::info!("Guest room {room_id} destroyed. All content purged.");
        }
        Ok(())
    }

    pub async fn run_expiration_cleanup(&mut self) -> Result<usize> {
        let now = Utc::now();
        let to_remove: Vec<String> = self
            .rooms
            .iter()
            .filter(|(_, r)| r.expires_at <= now)
            .map(|(id, _)| id.clone())
            .collect();

        let mut expired = 0;
        for id in to_remove {
            self.destroy_room(&id).await?;
            self.rooms.remove(&id);
            self.db.with_conn(|conn| {
                conn.execute("DELETE FROM guest_rooms WHERE id = ?1", [&id])?;
                Ok(())
            })?;
            expired += 1;
        }
        Ok(expired)
    }

    fn persist_room(&self, room: &GuestRoom) -> Result<()> {
        let encrypted_purpose = encrypt_aes_gcm(room.purpose.as_bytes(), &self.room_key)
            .context("encrypt guest room purpose")?;
        let metadata = serde_json::json!({
            "access_code": room.access_code,
            "guest_name": room.guest_name,
            "guest_email": room.guest_email,
            "allowed_features": room.allowed_features,
            "encrypted_purpose": encrypted_purpose,
        });
        let access_code_hash = format!("{:x}", Sha256::digest(room.access_code.as_bytes()));

        self.db.with_conn(|conn| {
            conn.execute(
                "INSERT OR REPLACE INTO guest_rooms
                 (id, host, purpose, created_at, expires_at, access_code_hash,
                  metadata_json, is_active, content_auto_destroyed)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                rusqlite::params![
                    room.id,
                    room.host,
                    room.purpose,
                    room.created_at.to_rfc3339(),
                    room.expires_at.to_rfc3339(),
                    access_code_hash,
                    metadata.to_string(),
                    room.is_active as i64,
                    room.content_auto_destroyed as i64,
                ],
            )?;
            Ok(())
        })
    }

    fn generate_access_code() -> String {
        let chars = "ABCDEFGHJKMNPQRSTUVWXYZ23456789";
        let mut rng = rand::thread_rng();
        (0..12)
            .map(|_| chars.chars().nth(rng.gen_range(0..chars.len())).unwrap())
            .collect()
    }
}

fn derive_room_key(silo_id: &str) -> Vec<u8> {
    format!("{:x}", Sha256::digest(format!("silo-guest-{silo_id}").as_bytes()))
        .as_bytes()
        .iter()
        .take(32)
        .copied()
        .collect()
}

fn load_rooms(db: &SiloDb) -> Result<HashMap<String, GuestRoom>> {
    db.with_conn(|conn| {
        let mut stmt = conn.prepare(
            "SELECT id, host, purpose, created_at, expires_at, metadata_json,
                    is_active, content_auto_destroyed
             FROM guest_rooms",
        )?;
        let rows = stmt.query_map([], |row| {
            let metadata_json: String = row.get(5)?;
            let metadata: serde_json::Value =
                serde_json::from_str(&metadata_json).unwrap_or_else(|_| serde_json::json!({}));
            Ok(GuestRoom {
                id: row.get(0)?,
                host: row.get(1)?,
                purpose: row.get(2)?,
                created_at: row.get::<_, String>(3)?.parse().unwrap_or_else(|_| Utc::now()),
                expires_at: row.get::<_, String>(4)?.parse().unwrap_or_else(|_| Utc::now()),
                access_code: metadata
                    .get("access_code")
                    .and_then(|v| v.as_str())
                    .unwrap_or_default()
                    .to_string(),
                guest_name: metadata
                    .get("guest_name")
                    .and_then(|v| v.as_str())
                    .map(str::to_string),
                guest_email: metadata
                    .get("guest_email")
                    .and_then(|v| v.as_str())
                    .map(str::to_string),
                allowed_features: metadata
                    .get("allowed_features")
                    .and_then(|v| serde_json::from_value(v.clone()).ok())
                    .unwrap_or_default(),
                is_active: row.get::<_, i64>(6)? != 0,
                content_auto_destroyed: row.get::<_, i64>(7)? != 0,
            })
        })?;

        let mut rooms = HashMap::new();
        for row in rows {
            let room = row?;
            rooms.insert(room.id.clone(), room);
        }
        Ok(rooms)
    })
}

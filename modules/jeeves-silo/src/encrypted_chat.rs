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
//! Encrypted Chat — local SQLCipher message store with self-destruct timers.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use anyhow::{Context, Result};
use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use rand::RngCore;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use ta_crypto::{decrypt_aes_gcm, encrypt_aes_gcm};

use crate::db::SiloDb;

pub struct ChatEngine {
    data_dir: PathBuf,
    channels: HashMap<String, Channel>,
    messages: HashMap<String, Vec<Message>>,
    db: Arc<SiloDb>,
    master_key: Vec<u8>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Channel {
    pub id: String,
    pub name: String,
    pub channel_type: ChannelType,
    pub participants: Vec<String>,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub expires_at: Option<chrono::DateTime<chrono::Utc>>,
    pub encryption_key_hash: String,
    pub screenshot_detection: bool,
    pub watermark_text: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChannelType {
    Persistent,
    Ephemeral,
    BurnAfterRead,
    Announcement,
    GuestRoom,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Message {
    pub id: String,
    pub channel_id: String,
    pub sender: String,
    pub timestamp: chrono::DateTime<chrono::Utc>,
    pub encrypted_content: String,
    pub content_hash: String,
    pub read_by: Vec<String>,
    pub self_destruct_after_read: bool,
    pub expires_at: Option<chrono::DateTime<chrono::Utc>>,
}

impl ChatEngine {
    pub async fn new(data_dir: PathBuf, db: Arc<SiloDb>, silo_id: &str) -> Result<Self> {
        std::fs::create_dir_all(&data_dir)?;
        let master_key = derive_chat_master_key(silo_id);
        let (channels, messages) = load_chat_state(&db)?;
        Ok(Self {
            data_dir,
            channels,
            messages,
            db,
            master_key,
        })
    }

    pub async fn create_channel(
        &mut self,
        name: String,
        channel_type: ChannelType,
        participants: Vec<String>,
    ) -> Result<Channel> {
        let key = random_key();
        let channel = Channel {
            id: uuid::Uuid::new_v4().to_string(),
            name,
            channel_type,
            participants,
            created_at: chrono::Utc::now(),
            expires_at: match channel_type {
                ChannelType::Ephemeral => Some(chrono::Utc::now() + chrono::Duration::hours(24)),
                _ => None,
            },
            encryption_key_hash: format!("{:x}", Sha256::digest(&key)),
            screenshot_detection: true,
            watermark_text: Some("CONFIDENTIAL - DO NOT SHARE".to_string()),
        };

        self.channels.insert(channel.id.clone(), channel.clone());
        self.messages.insert(channel.id.clone(), Vec::new());
        self.persist_channel(&channel)?;
        Ok(channel)
    }

    pub async fn send(&mut self, channel_id: String, from: String, content: String) -> Result<Message> {
        let channel = self
            .channels
            .get(&channel_id)
            .ok_or_else(|| anyhow::anyhow!("Channel not found"))?;

        let encrypted = encrypt_aes_gcm(content.as_bytes(), &self.master_key)
            .context("encrypt chat message")?;
        let encrypted_content = BASE64.encode(encrypted);
        let content_hash = format!("{:x}", Sha256::digest(content.as_bytes()));

        let self_destruct = channel.channel_type == ChannelType::BurnAfterRead;
        let expires_at = channel.expires_at;

        let msg = Message {
            id: uuid::Uuid::new_v4().to_string(),
            channel_id: channel_id.clone(),
            sender: from,
            timestamp: chrono::Utc::now(),
            encrypted_content,
            content_hash,
            read_by: vec![],
            self_destruct_after_read: self_destruct,
            expires_at,
        };

        self.messages
            .entry(channel_id.clone())
            .or_default()
            .push(msg.clone());
        self.persist_message(&msg)?;
        Ok(msg)
    }

    pub fn decrypt_content(&self, message: &Message) -> Result<String> {
        let encrypted = BASE64
            .decode(&message.encrypted_content)
            .context("decode message ciphertext")?;
        let plaintext = decrypt_aes_gcm(&encrypted, &self.master_key)
            .context("decrypt chat message")?;
        Ok(String::from_utf8(plaintext).context("message utf-8")?)
    }

    pub async fn mark_read(&mut self, message_id: &str, user: String) -> Result<()> {
        let mut to_persist = Vec::new();
        for msgs in self.messages.values_mut() {
            for msg in msgs.iter_mut() {
                if msg.id == message_id {
                    if !msg.read_by.contains(&user) {
                        msg.read_by.push(user.clone());
                    }

                    if msg.self_destruct_after_read {
                        msg.encrypted_content.clear();
                    }
                    to_persist.push(msg.clone());
                }
            }
        }
        for msg in to_persist {
            self.persist_message(&msg)?;
        }
        Ok(())
    }

    pub async fn get_channel_history(&self, channel_id: &str) -> Result<Vec<Message>> {
        Ok(self.messages.get(channel_id).cloned().unwrap_or_default())
    }

    pub async fn run_cleanup(&mut self) -> Result<usize> {
        let now = chrono::Utc::now();
        let mut removed = 0;

        let expired: Vec<String> = self
            .channels
            .iter()
            .filter(|(_, c)| c.expires_at.map(|e| e <= now).unwrap_or(false))
            .map(|(id, _)| id.clone())
            .collect();

        for id in expired {
            self.channels.remove(&id);
            self.messages.remove(&id);
            self.db.with_conn(|conn| {
                conn.execute("DELETE FROM chat_messages WHERE channel_id = ?1", [&id])?;
                conn.execute("DELETE FROM chat_channels WHERE id = ?1", [&id])?;
                Ok(())
            })?;
            removed += 1;
        }

        for msgs in self.messages.values_mut() {
            let before = msgs.len();
            msgs.retain(|m| m.expires_at.map(|e| e > now).unwrap_or(true));
            removed += before.saturating_sub(msgs.len());
        }

        for msgs in self.messages.values() {
            for msg in msgs {
                self.persist_message(msg)?;
            }
        }

        self.db.with_conn(|conn| {
            conn.execute(
                "DELETE FROM chat_messages WHERE expires_at IS NOT NULL AND expires_at <= ?1",
                [now.to_rfc3339()],
            )?;
            Ok(())
        })?;

        Ok(removed)
    }

    fn persist_channel(&self, channel: &Channel) -> Result<()> {
        let metadata = serde_json::json!({
            "screenshot_detection": channel.screenshot_detection,
            "watermark_text": channel.watermark_text,
        });
        self.db.with_conn(|conn| {
            conn.execute(
                "INSERT OR REPLACE INTO chat_channels
                 (id, name, channel_type, participants_json, created_at, expires_at,
                  encryption_key_hash, metadata_json)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                rusqlite::params![
                    channel.id,
                    channel.name,
                    format!("{:?}", channel.channel_type),
                    serde_json::to_string(&channel.participants)?,
                    channel.created_at.to_rfc3339(),
                    channel.expires_at.map(|t| t.to_rfc3339()),
                    channel.encryption_key_hash,
                    metadata.to_string(),
                ],
            )?;
            Ok(())
        })
    }

    fn persist_message(&self, msg: &Message) -> Result<()> {
        self.db.with_conn(|conn| {
            conn.execute(
                "INSERT OR REPLACE INTO chat_messages
                 (id, channel_id, sender, timestamp, encrypted_content, content_hash,
                  read_by_json, self_destruct_after_read, expires_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                rusqlite::params![
                    msg.id,
                    msg.channel_id,
                    msg.sender,
                    msg.timestamp.to_rfc3339(),
                    msg.encrypted_content,
                    msg.content_hash,
                    serde_json::to_string(&msg.read_by)?,
                    msg.self_destruct_after_read as i64,
                    msg.expires_at.map(|t| t.to_rfc3339()),
                ],
            )?;
            Ok(())
        })
    }
}

fn derive_chat_master_key(silo_id: &str) -> Vec<u8> {
    format!("{:x}", Sha256::digest(format!("silo-chat-{silo_id}").as_bytes()))
        .as_bytes()
        .iter()
        .take(32)
        .copied()
        .collect()
}

fn random_key() -> Vec<u8> {
    let mut key = vec![0u8; 32];
    rand::thread_rng().fill_bytes(&mut key);
    key
}

fn load_chat_state(db: &SiloDb) -> Result<(HashMap<String, Channel>, HashMap<String, Vec<Message>>)> {
    let channels = db.with_conn(|conn| {
        let mut stmt = conn.prepare(
            "SELECT id, name, channel_type, participants_json, created_at, expires_at,
                    encryption_key_hash, metadata_json
             FROM chat_channels",
        )?;
        let rows = stmt.query_map([], |row| {
            let metadata_json: String = row.get(7)?;
            let metadata: serde_json::Value =
                serde_json::from_str(&metadata_json).unwrap_or_else(|_| serde_json::json!({}));
            Ok(Channel {
                id: row.get(0)?,
                name: row.get(1)?,
                channel_type: parse_channel_type(&row.get::<_, String>(2)?),
                participants: serde_json::from_str(&row.get::<_, String>(3)?).unwrap_or_default(),
                created_at: row.get::<_, String>(4)?.parse().unwrap_or_else(|_| chrono::Utc::now()),
                expires_at: row
                    .get::<_, Option<String>>(5)?
                    .and_then(|s| s.parse().ok()),
                encryption_key_hash: row.get(6)?,
                screenshot_detection: metadata
                    .get("screenshot_detection")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(true),
                watermark_text: metadata
                    .get("watermark_text")
                    .and_then(|v| v.as_str())
                    .map(str::to_string),
            })
        })?;

        let mut channels = HashMap::new();
        for row in rows {
            let channel = row?;
            channels.insert(channel.id.clone(), channel);
        }
        Ok(channels)
    })?;

    let messages = db.with_conn(|conn| {
        let mut stmt = conn.prepare(
            "SELECT id, channel_id, sender, timestamp, encrypted_content, content_hash,
                    read_by_json, self_destruct_after_read, expires_at
             FROM chat_messages ORDER BY timestamp ASC",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(Message {
                id: row.get(0)?,
                channel_id: row.get(1)?,
                sender: row.get(2)?,
                timestamp: row.get::<_, String>(3)?.parse().unwrap_or_else(|_| chrono::Utc::now()),
                encrypted_content: row.get(4)?,
                content_hash: row.get(5)?,
                read_by: serde_json::from_str(&row.get::<_, String>(6)?).unwrap_or_default(),
                self_destruct_after_read: row.get::<_, i64>(7)? != 0,
                expires_at: row
                    .get::<_, Option<String>>(8)?
                    .and_then(|s| s.parse().ok()),
            })
        })?;

        let mut messages: HashMap<String, Vec<Message>> = HashMap::new();
        for row in rows {
            let msg = row?;
            messages.entry(msg.channel_id.clone()).or_default().push(msg);
        }
        Ok(messages)
    })?;

    Ok((channels, messages))
}

fn parse_channel_type(raw: &str) -> ChannelType {
    match raw {
        "Ephemeral" => ChannelType::Ephemeral,
        "BurnAfterRead" => ChannelType::BurnAfterRead,
        "Announcement" => ChannelType::Announcement,
        "GuestRoom" => ChannelType::GuestRoom,
        _ => ChannelType::Persistent,
    }
}

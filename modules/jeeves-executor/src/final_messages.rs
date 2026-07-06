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
//! Final Messages — Letters from beyond
//!
//! Queue messages to be delivered after Jeeves activation.

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::{HashSet, VecDeque};
use std::path::PathBuf;

pub struct MessageQueue {
    data_dir: PathBuf,
    queue: VecDeque<FinalMessage>,
    delivered: Vec<FinalMessage>,
    confirmed_heirs: HashSet<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FinalMessage {
    pub id: String,
    pub message_type: MessageType,
    pub recipients: Vec<String>,
    pub subject: Option<String>,
    pub body: String,
    pub attachments: Vec<PathBuf>,
    pub delivery_method: DeliveryMethod,
    pub scheduled_delay: Option<chrono::Duration>,
    pub conditions: Vec<DeliveryCondition>,
    pub status: MessageStatus,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum MessageType {
    TextLetter,
    VideoRecording,
    AudioMessage,
    EncryptedFilePackage,
    SocialMediaPost,
    EmailSeries,
    Poem,
    RecipeBook,
    LifeStory,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum DeliveryMethod {
    Email,
    TAMesh,
    PhysicalMail,
    SocialMediaAPI,
    Blockchain,
    TimeCapsule,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum DeliveryCondition {
    AfterDate(chrono::DateTime<chrono::Utc>),
    AfterHeirConfirmation { heir_id: String },
    AfterLegalVerification,
    AfterSpecificEvent { event: String },
    OnRecipientsBirthday { heir_id: String },
    OnAnniversary { date: chrono::DateTime<chrono::Utc> },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MessageStatus {
    Pending,
    Scheduled,
    Delivered,
    Read,
    Failed,
}

#[derive(Serialize, Deserialize)]
struct MessageStore {
    queue: Vec<FinalMessage>,
    delivered: Vec<FinalMessage>,
    confirmed_heirs: Vec<String>,
}

impl MessageQueue {
    pub async fn new(data_dir: PathBuf) -> Result<Self> {
        std::fs::create_dir_all(&data_dir)?;
        let store_path = data_dir.join("messages.json");

        let (queue, delivered, confirmed_heirs) = if store_path.exists() {
            let raw = std::fs::read_to_string(&store_path).context("read message store")?;
            let store: MessageStore = serde_json::from_str(&raw).context("parse message store")?;
            (
                store.queue.into_iter().collect(),
                store.delivered,
                store.confirmed_heirs.into_iter().collect(),
            )
        } else {
            (VecDeque::new(), Vec::new(), HashSet::new())
        };

        Ok(Self {
            data_dir,
            queue,
            delivered,
            confirmed_heirs,
        })
    }

    fn persist(&self) -> Result<()> {
        let store = MessageStore {
            queue: self.queue.iter().cloned().collect(),
            delivered: self.delivered.clone(),
            confirmed_heirs: self.confirmed_heirs.iter().cloned().collect(),
        };
        let path = self.data_dir.join("messages.json");
        let json = serde_json::to_string_pretty(&store).context("serialize messages")?;
        std::fs::write(path, json).context("write message store")?;
        Ok(())
    }

    pub async fn queue(&mut self, message: FinalMessage) -> Result<()> {
        self.queue.push_back(message);
        self.persist()
    }

    pub fn has_pending(&self) -> bool {
        self.queue
            .iter()
            .any(|m| matches!(m.status, MessageStatus::Pending | MessageStatus::Scheduled))
    }

    pub fn confirm_heir(&mut self, heir_id: &str) -> Result<()> {
        self.confirmed_heirs.insert(heir_id.to_string());
        self.persist()
    }

    pub async fn process_next(&mut self) -> Result<Option<FinalMessage>> {
        if let Some(mut msg) = self.queue.pop_front() {
            let can_deliver = self.check_conditions(&msg).await?;

            if can_deliver {
                msg.status = MessageStatus::Delivered;
                self.delivered.push(msg.clone());
                self.persist()?;
                Ok(Some(msg))
            } else {
                msg.status = MessageStatus::Scheduled;
                self.queue.push_back(msg);
                self.persist()?;
                Ok(None)
            }
        } else {
            Ok(None)
        }
    }

    async fn check_conditions(&self, message: &FinalMessage) -> Result<bool> {
        for condition in &message.conditions {
            match condition {
                DeliveryCondition::AfterDate(date) => {
                    if chrono::Utc::now() < *date {
                        return Ok(false);
                    }
                }
                DeliveryCondition::AfterHeirConfirmation { heir_id } => {
                    if !self.confirmed_heirs.contains(heir_id) {
                        return Ok(false);
                    }
                }
                DeliveryCondition::AfterLegalVerification => {
                    return Ok(false);
                }
                DeliveryCondition::AfterSpecificEvent { .. }
                | DeliveryCondition::OnRecipientsBirthday { .. }
                | DeliveryCondition::OnAnniversary { .. } => {
                    return Ok(false);
                }
            }
        }
        Ok(true)
    }
}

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
//! Cover Agent — teen auto-response drafts when busy.

use crate::{memory::MemoryLedger, RawTextMessage};
use anyhow::Result;
use chrono::{DateTime, Utc};
use std::sync::Arc;
use tokio::sync::RwLock as AsyncRwLock;
use uuid::Uuid;

const BUSY_KEYWORDS: &[&str] = &["where are you", "you coming", "running late", "??", "hello?", "you there"];

/// Queued draft awaiting teen approval before send (stub — logs on approve).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingCoverReply {
    pub id: Uuid,
    pub to: String,
    pub thread_id: String,
    pub draft: String,
    pub queued_at: DateTime<Utc>,
}

pub struct CoverAgent {
    memory: Arc<AsyncRwLock<MemoryLedger>>,
    auto_reply_enabled: bool,
    pending: Arc<AsyncRwLock<Vec<PendingCoverReply>>>,
}

impl CoverAgent {
    pub fn new(memory: Arc<AsyncRwLock<MemoryLedger>>) -> Self {
        Self {
            memory,
            auto_reply_enabled: true,
            pending: Arc::new(AsyncRwLock::new(Vec::new())),
        }
    }

    pub fn set_auto_reply_enabled(&mut self, enabled: bool) {
        self.auto_reply_enabled = enabled;
    }

    pub async fn should_respond(&self, msg: &RawTextMessage) -> Result<bool> {
        if !self.auto_reply_enabled {
            return Ok(false);
        }
        if msg.is_group {
            return Ok(false);
        }
        if msg.body.trim().is_empty() {
            return Ok(false);
        }
        // Never auto-reply to Kid Zone private threads.
        let thread = msg.thread_id.to_lowercase();
        if thread.contains("kidzone:") || thread.contains("private:") {
            return Ok(false);
        }

        let body = msg.body.to_lowercase();
        Ok(BUSY_KEYWORDS.iter().any(|k| body.contains(k)) || body.len() < 80)
    }

    pub async fn draft_response(&self, msg: &RawTextMessage) -> Result<String> {
        let memory = self.memory.read().await;
        let tone_hints = memory.recall_for_query("cover agent tone", 2).await?;
        drop(memory);

        let tone = tone_hints
            .first()
            .map(String::as_str)
            .unwrap_or("casual and brief");

        let preview: String = msg.body.chars().take(40).collect();
        Ok(format!(
            "Hey — tied up right now ({tone}). I'll hit you back soon. (re: {preview})"
        ))
    }

    /// Queue a draft for teen approval if auto-reply criteria match.
    pub async fn queue_if_needed(&self, msg: &RawTextMessage) -> Result<Option<Uuid>> {
        if !self.should_respond(msg).await? {
            return Ok(None);
        }
        let draft = self.draft_response(msg).await?;
        let id = Uuid::new_v4();
        self.pending.write().await.push(PendingCoverReply {
            id,
            to: msg.from.clone(),
            thread_id: msg.thread_id.clone(),
            draft,
            queued_at: Utc::now(),
        });
        Ok(Some(id))
    }

    /// Queue drafts for every message in a batch that matches auto-reply criteria.
    pub async fn queue_batch(&self, messages: &[RawTextMessage]) -> Result<Vec<Uuid>> {
        let mut queued = Vec::new();
        for msg in messages {
            if let Some(id) = self.queue_if_needed(msg).await? {
                queued.push(id);
            }
        }
        Ok(queued)
    }

    pub async fn list_pending(&self) -> Vec<PendingCoverReply> {
        self.pending.read().await.clone()
    }

    /// Remove a queued reply without sending.
    pub async fn dismiss(&self, id: Uuid) -> Result<()> {
        let existed = self.pending.read().await.iter().any(|p| p.id == id);
        if !existed {
            return Err(anyhow::anyhow!("pending cover reply not found: {id}"));
        }
        self.pending.write().await.retain(|p| p.id != id);
        Ok(())
    }

    /// Approve and send a queued reply (stub — logs send, removes from queue).
    pub async fn approve_and_send(&self, id: Uuid) -> Result<()> {
        let reply = self
            .pending
            .read()
            .await
            .iter()
            .find(|p| p.id == id)
            .cloned()
            .ok_or_else(|| anyhow::anyhow!("pending cover reply not found: {id}"))?;

        tracing::info!(
            cover_reply_id = %id,
            to = %reply.to,
            thread = %reply.thread_id,
            "Cover agent approved send (stub)"
        );

        self.pending.write().await.retain(|p| p.id != id);
        Ok(())
    }

    /// Queue a draft unconditionally (testing / manual override).
    pub async fn queue_draft(&self, msg: &RawTextMessage, draft: String) -> Uuid {
        let id = Uuid::new_v4();
        self.pending.write().await.push(PendingCoverReply {
            id,
            to: msg.from.clone(),
            thread_id: msg.thread_id.clone(),
            draft,
            queued_at: Utc::now(),
        });
        id
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};

    static TEST_COUNTER: AtomicU64 = AtomicU64::new(0);

    fn temp_db() -> PathBuf {
        let n = TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir().join(format!("ta-cover-test-{n}.db"))
    }

    fn sample_msg(body: &str) -> RawTextMessage {
        RawTextMessage {
            from: "+15550123".into(),
            body: body.into(),
            received_at: Utc::now(),
            thread_id: "dm-friend".into(),
            is_group: false,
        }
    }

    #[tokio::test]
    async fn responds_to_ping_messages() {
        let memory = Arc::new(AsyncRwLock::new(
            MemoryLedger::open(temp_db()).await.unwrap(),
        ));
        let agent = CoverAgent::new(memory);
        assert!(agent.should_respond(&sample_msg("you there?")).await.unwrap());
    }

    #[tokio::test]
    async fn skips_group_messages() {
        let memory = Arc::new(AsyncRwLock::new(
            MemoryLedger::open(temp_db()).await.unwrap(),
        ));
        let agent = CoverAgent::new(memory);
        let mut msg = sample_msg("hello?");
        msg.is_group = true;
        assert!(!agent.should_respond(&msg).await.unwrap());
    }

    #[tokio::test]
    async fn draft_is_non_empty() {
        let memory = Arc::new(AsyncRwLock::new(
            MemoryLedger::open(temp_db()).await.unwrap(),
        ));
        let agent = CoverAgent::new(memory);
        let draft = agent.draft_response(&sample_msg("where are you")).await.unwrap();
        assert!(draft.contains("tied up"));
    }

    #[tokio::test]
    async fn queue_if_needed_adds_pending() {
        let memory = Arc::new(AsyncRwLock::new(
            MemoryLedger::open(temp_db()).await.unwrap(),
        ));
        let agent = CoverAgent::new(memory);
        let id = agent
            .queue_if_needed(&sample_msg("where are you?"))
            .await
            .unwrap()
            .expect("should queue");
        let pending = agent.list_pending().await;
        assert_eq!(pending.len(), 1);
        assert_eq!(pending[0].id, id);
    }

    #[tokio::test]
    async fn queue_batch_collects_multiple() {
        let memory = Arc::new(AsyncRwLock::new(
            MemoryLedger::open(temp_db()).await.unwrap(),
        ));
        let agent = CoverAgent::new(memory);
        let ids = agent
            .queue_batch(&[
                sample_msg("where are you?"),
                sample_msg("long message that should not trigger because it exceeds the eighty character threshold for auto cover replies"),
            ])
            .await
            .unwrap();
        assert_eq!(ids.len(), 1);
    }

    #[tokio::test]
    async fn approve_and_send_removes_pending() {
        let memory = Arc::new(AsyncRwLock::new(
            MemoryLedger::open(temp_db()).await.unwrap(),
        ));
        let agent = CoverAgent::new(memory);
        let id = agent.queue_draft(&sample_msg("hello?"), "brb".into()).await;
        agent.approve_and_send(id).await.unwrap();
        assert!(agent.list_pending().await.is_empty());
    }

    #[tokio::test]
    async fn approve_and_send_unknown_id_errors() {
        let memory = Arc::new(AsyncRwLock::new(
            MemoryLedger::open(temp_db()).await.unwrap(),
        ));
        let agent = CoverAgent::new(memory);
        assert!(agent.approve_and_send(Uuid::new_v4()).await.is_err());
    }
}

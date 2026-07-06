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
//! Text batch — process SMS batches through [`TextMonitor`].
//!
//! ## Android / iOS SMS constraints
//!
//! - **Android**: Capacitor SMS plugin or native `READ_SMS` / `RECEIVE_SMS` permissions.
//!   Background delivery requires a foreground service on recent API levels; message bodies
//!   must stay on-device (no cloud relay). Group MMS thread IDs vary by OEM.
//! - **iOS**: Third-party apps cannot read the system Messages database. T.A. only sees SMS
//!   forwarded via Shortcuts, Share Sheet, or a paired Base Station relay — never raw inbox access.
//! - **Kid Zone**: Private threads (`kidzone:`, `private:`, etc.) are metadata-only for parents;
//!   scheduling hints are not extracted from walled-off bodies.
//! - **Both**: Batch ingestion should debounce rapid bursts (carrier duplicates) before calling
//!   [`process_text_batch`] or [`apply_text_batch`].

use crate::cover_agent::CoverAgent;
use crate::memory::{MemoryLedger, SchedulingHint};
use crate::scheduler::Scheduler;
use crate::text_monitor::TextMonitor;
use crate::RawTextMessage;
use anyhow::Result;
use std::sync::Arc;
use tokio::sync::RwLock;
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct TextBatchResult {
    pub hints: Vec<SchedulingHint>,
    pub activity: Vec<String>,
}

/// Outcome of applying a text batch to memory, scheduler, and optional Cover Agent queue.
#[derive(Debug, Clone)]
pub struct TextBatchApplyResult {
    pub hints: Vec<SchedulingHint>,
    pub activity: Vec<String>,
    pub cover_queued: Vec<Uuid>,
    pub summary: String,
}

/// Wrap TextMonitor extraction + parent-visible activity metadata for a message batch.
pub fn process_text_batch(messages: &[RawTextMessage]) -> Result<TextBatchResult> {
    let monitor = TextMonitor::new();
    let hints = monitor.extract_scheduling_hints(messages)?;
    let activity = monitor.activity_metadata(messages);
    Ok(TextBatchResult { hints, activity })
}

/// Store hints, auto-schedule calendar events, and queue Cover Agent drafts when applicable.
///
/// Intended call site: `Attendant::process_texts` (Integrator wires in `lib.rs`).
pub async fn apply_text_batch(
    memory: &Arc<RwLock<MemoryLedger>>,
    scheduler: &Scheduler,
    cover: Option<&CoverAgent>,
    messages: &[RawTextMessage],
) -> Result<TextBatchApplyResult> {
    let batch = process_text_batch(messages)?;

    {
        let mut mem = memory.write().await;
        for hint in &batch.hints {
            mem.store_scheduling_hint(hint).await?;
        }
    }

    for hint in &batch.hints {
        scheduler.auto_schedule(hint).await?;
    }

    let cover_queued = if let Some(agent) = cover {
        agent.queue_batch(messages).await?
    } else {
        Vec::new()
    };

    let summary = format!(
        "💬 Scanned {} messages. Found {} scheduling hints.{}",
        messages.len(),
        batch.hints.len(),
        if cover_queued.is_empty() {
            String::new()
        } else {
            format!(" {} cover draft(s) queued for approval.", cover_queued.len())
        }
    );

    Ok(TextBatchApplyResult {
        hints: batch.hints,
        activity: batch.activity,
        cover_queued,
        summary,
    })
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
        std::env::temp_dir().join(format!("ta-text-batch-test-{n}.db"))
    }

    fn sample_msg(body: &str, thread: &str) -> RawTextMessage {
        RawTextMessage {
            from: "+15550100".into(),
            body: body.into(),
            received_at: Utc::now(),
            thread_id: thread.into(),
            is_group: false,
        }
    }

    #[test]
    fn process_text_batch_finds_scheduling_hint() {
        let result = process_text_batch(&[sample_msg(
            "Can you pick up at 3:15?",
            "school",
        )])
        .unwrap();
        assert_eq!(result.hints.len(), 1);
        assert!(result.hints[0].summary.contains("pick up"));
    }

    #[test]
    fn process_text_batch_includes_activity_metadata() {
        let result =
            process_text_batch(&[sample_msg("Hello", "friend-dm")]).unwrap();
        assert_eq!(result.activity.len(), 1);
        assert!(result.activity[0].contains("Message from"));
    }

    #[test]
    fn process_text_batch_respects_kid_zone() {
        let msg = RawTextMessage {
            from: "+15550999".into(),
            body: "pick up at 4 — secret".into(),
            received_at: Utc::now(),
            thread_id: "kidzone:bestie".into(),
            is_group: false,
        };
        let result = process_text_batch(&[msg]).unwrap();
        assert!(result.hints.is_empty());
        assert!(result.activity[0].contains("Private thread"));
    }

    #[tokio::test]
    async fn apply_text_batch_stores_hints_and_schedules() {
        let memory = Arc::new(RwLock::new(
            MemoryLedger::open(temp_db()).await.unwrap(),
        ));
        let scheduler = Scheduler::new(memory.clone()).await.unwrap();
        let messages = vec![sample_msg("Can you pick up at 3:15?", "school")];

        let result = apply_text_batch(&memory, &scheduler, None, &messages)
            .await
            .unwrap();

        assert_eq!(result.hints.len(), 1);
        assert_eq!(scheduler.event_count().await, 1);
        assert!(result.summary.contains("1 scheduling hints"));
    }

    #[tokio::test]
    async fn apply_text_batch_queues_cover_drafts_for_teens() {
        let memory = Arc::new(RwLock::new(
            MemoryLedger::open(temp_db()).await.unwrap(),
        ));
        let scheduler = Scheduler::new(memory.clone()).await.unwrap();
        let cover = CoverAgent::new(memory.clone());
        let messages = vec![sample_msg("where are you?", "dm-friend")];

        let result = apply_text_batch(&memory, &scheduler, Some(&cover), &messages)
            .await
            .unwrap();

        assert_eq!(result.cover_queued.len(), 1);
        assert_eq!(cover.list_pending().await.len(), 1);
        assert!(result.summary.contains("cover draft"));
    }
}

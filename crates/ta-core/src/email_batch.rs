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
//! Email batch — load `~/.ta/email.toml`, fetch unseen IMAP, extract logistics hints.

use crate::email_parser::LogisticsParser;
use crate::memory::{MemoryLedger, SchedulingHint};
use crate::scheduler::Scheduler;
use crate::RawEmail;
use anyhow::Result;
use std::sync::Arc;
use tokio::sync::RwLock;

#[derive(Debug, Clone)]
pub struct EmailBatchResult {
    pub emails: Vec<RawEmail>,
    pub events: Vec<SchedulingHint>,
}

/// Outcome of applying an email batch to memory and scheduler.
#[derive(Debug, Clone)]
pub struct EmailBatchApplyResult {
    pub emails: Vec<RawEmail>,
    pub events: Vec<SchedulingHint>,
    pub summary: String,
}

/// Load default email config, fetch unseen messages, and extract scheduling hints.
pub async fn run_imap_batch() -> Result<EmailBatchResult> {
    let parser = LogisticsParser::from_default_config()?;
    run_imap_batch_with_parser(&parser).await
}

/// Fetch + extract using an existing parser (testable without live IMAP).
pub async fn run_imap_batch_with_parser(parser: &LogisticsParser) -> Result<EmailBatchResult> {
    let emails = parser.fetch_unseen().await?;
    let events = parser.extract_events(&emails)?;
    Ok(EmailBatchResult { emails, events })
}

/// Process mock/staged emails without IMAP (Capacitor background task hook).
pub fn process_email_batch(
    parser: &LogisticsParser,
    emails: &[RawEmail],
) -> Result<EmailBatchResult> {
    let events = parser.extract_events(emails)?;
    Ok(EmailBatchResult {
        emails: emails.to_vec(),
        events,
    })
}

/// Store scheduling hints and auto-add events to the family calendar.
///
/// Intended call site: `Attendant::process_emails` (Integrator wires in `lib.rs`).
pub async fn apply_email_batch(
    memory: &Arc<RwLock<MemoryLedger>>,
    scheduler: &Scheduler,
    parser: &LogisticsParser,
    emails: &[RawEmail],
) -> Result<EmailBatchApplyResult> {
    let batch = process_email_batch(parser, emails)?;

    {
        let mut mem = memory.write().await;
        for event in &batch.events {
            mem.store_scheduling_hint(event).await?;
        }
    }

    for event in &batch.events {
        scheduler.auto_schedule(event).await?;
    }

    let summary = format!(
        "📧 Processed {} emails. Found {} scheduling events. I've updated the family calendar.",
        batch.emails.len(),
        batch.events.len()
    );

    Ok(EmailBatchApplyResult {
        emails: batch.emails,
        events: batch.events,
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
        std::env::temp_dir().join(format!("ta-email-batch-test-{n}.db"))
    }

    fn mock_logistics_email() -> RawEmail {
        RawEmail {
            from: "coach@school.edu".into(),
            subject: "Game at 6pm Friday".into(),
            body_text: "Please arrive by 5:30.".into(),
            received_at: Utc::now(),
            account: "family".into(),
        }
    }

    #[tokio::test]
    async fn run_imap_batch_without_config_is_empty() {
        let parser = LogisticsParser::new();
        let result = run_imap_batch_with_parser(&parser).await.unwrap();
        assert!(result.emails.is_empty());
        assert!(result.events.is_empty());
    }

    #[test]
    fn process_email_batch_extracts_events_from_mocks() {
        let parser = LogisticsParser::new();
        let result = process_email_batch(&parser, &[mock_logistics_email()]).unwrap();
        assert_eq!(result.emails.len(), 1);
        assert_eq!(result.events.len(), 1);
        assert!(result.events[0].summary.contains("Game at 6pm"));
    }

    #[test]
    fn process_email_batch_ignores_non_logistics() {
        let parser = LogisticsParser::new();
        let email = RawEmail {
            from: "news@example.com".into(),
            subject: "Weekly digest".into(),
            body_text: "Top headlines.".into(),
            received_at: Utc::now(),
            account: "family".into(),
        };
        let result = process_email_batch(&parser, &[email]).unwrap();
        assert!(result.events.is_empty());
    }

    #[tokio::test]
    async fn apply_email_batch_stores_and_schedules() {
        let memory = Arc::new(RwLock::new(
            MemoryLedger::open(temp_db()).await.unwrap(),
        ));
        let scheduler = Scheduler::new(memory.clone()).await.unwrap();
        let parser = LogisticsParser::new();

        let result = apply_email_batch(
            &memory,
            &scheduler,
            &parser,
            &[mock_logistics_email()],
        )
        .await
        .unwrap();

        assert_eq!(result.events.len(), 1);
        assert_eq!(scheduler.event_count().await, 1);
        assert!(result.summary.contains("family calendar"));
    }
}

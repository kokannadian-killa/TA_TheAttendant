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
//! CP-07 integration smoke — text/email batch apply + treaty mesh sync.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use ta_core::base_treaty::TreatyLedger;
use ta_core::cover_agent::CoverAgent;
use ta_core::email_batch::{apply_email_batch, process_email_batch};
use ta_core::email_parser::LogisticsParser;
use ta_core::memory::MemoryLedger;
use ta_core::mesh_hooks::{handle_sync_payload_with_treaty, ingest_treaty_mesh_payload};
use ta_core::scheduler::Scheduler;
use ta_core::text_batch::apply_text_batch;
use ta_core::RawEmail;
use ta_core::RawTextMessage;
use ta_mesh::SyncPayload;
use tokio::sync::RwLock;

static TEST_COUNTER: AtomicU64 = AtomicU64::new(0);

fn temp_db() -> PathBuf {
    let n = TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!("ta-cp07-wiring-{n}.db"))
}

#[tokio::test]
async fn cp07_text_batch_wires_cover_queue() {
    let memory = Arc::new(RwLock::new(
        MemoryLedger::open(temp_db()).await.unwrap(),
    ));
    let scheduler = Scheduler::new(memory.clone()).await.unwrap();
    let cover = CoverAgent::new(memory.clone());

    let messages = vec![RawTextMessage {
        from: "+15550123".into(),
        body: "where are you?".into(),
        received_at: chrono::Utc::now(),
        thread_id: "dm".into(),
        is_group: false,
    }];

    let result = apply_text_batch(&memory, &scheduler, Some(&cover), &messages)
        .await
        .unwrap();

    assert_eq!(result.cover_queued.len(), 1);
    assert!(!cover.list_pending().await.is_empty());
}

#[tokio::test]
async fn cp07_email_batch_wires_scheduler() {
    let memory = Arc::new(RwLock::new(
        MemoryLedger::open(temp_db()).await.unwrap(),
    ));
    let scheduler = Scheduler::new(memory.clone()).await.unwrap();
    let parser = LogisticsParser::new();
    let email = RawEmail {
        from: "coach@school.edu".into(),
        subject: "Game at 6pm Friday".into(),
        body_text: "Please arrive by 5:30.".into(),
        received_at: chrono::Utc::now(),
        account: "family".into(),
    };

    let parsed = process_email_batch(&parser, &[email]).unwrap();
    assert_eq!(parsed.events.len(), 1);

    let applied = apply_email_batch(&memory, &scheduler, &parser, &parsed.emails)
        .await
        .unwrap();
    assert_eq!(applied.events.len(), 1);
    assert_eq!(scheduler.event_count().await, 1);
}

#[tokio::test]
async fn cp07_treaty_mesh_sync_merges_across_devices() {
    let memory = Arc::new(RwLock::new(
        MemoryLedger::open(temp_db()).await.unwrap(),
    ));
    let scheduler = Scheduler::new(memory).await.unwrap();
    let crew = ta_core::CrewVisitLedger::new();
    let mut estate_ledger = TreatyLedger::new();
    let mut phone_ledger = TreatyLedger::new();

    let payload = TreatyLedger::mesh_acceptance_payload("parent-desktop", "Sable");
    handle_sync_payload_with_treaty(&scheduler, &crew, Some(&mut estate_ledger), payload.clone())
        .await
        .unwrap();

    assert!(estate_ledger.is_accepted("Sable"));
    assert!(!phone_ledger.is_accepted("Sable"));

    ingest_treaty_mesh_payload(&mut phone_ledger, &payload).unwrap();
    assert!(phone_ledger.is_accepted("Sable"));
    assert_eq!(
        estate_ledger.accepted_names(),
        phone_ledger.accepted_names()
    );

    assert!(matches!(
        payload,
        SyncPayload::AttendantState { .. }
    ));
}

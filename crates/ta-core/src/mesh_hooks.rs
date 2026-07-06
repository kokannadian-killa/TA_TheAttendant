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
//! Mesh sync routing — dispatches `SyncPayload` variants to core subsystems.

use anyhow::Result;
use std::sync::Arc;
use ta_mesh::{HouseholdMesh, SyncMessage, SyncPayload};

use crate::crew_visits::{visit_to_scheduling_hint, CrewVisitLedger};
use crate::base_treaty::{MESH_STATUS_PREFIX, TreatyLedger};
use crate::scheduler::{Scheduler, FAMILY_CALENDAR_DOC_ID};
use crate::Attendant;

/// Route an incoming mesh sync payload to the appropriate core handler.
pub async fn handle_sync_payload(
    scheduler: &Scheduler,
    crew_ledger: &CrewVisitLedger,
    payload: SyncPayload,
) -> Result<()> {
    handle_sync_payload_with_treaty(scheduler, crew_ledger, None, payload).await
}

/// Route mesh payload including optional Base Treaty ledger merge.
pub async fn handle_sync_payload_with_treaty(
    scheduler: &Scheduler,
    crew_ledger: &CrewVisitLedger,
    treaty: Option<&mut TreatyLedger>,
    payload: SyncPayload,
) -> Result<()> {
    match payload {
        SyncPayload::CrdtDelta { doc_id, delta } if doc_id == FAMILY_CALENDAR_DOC_ID => {
            scheduler.apply_crdt_delta(delta).await
        }
        SyncPayload::CrewVisit(visit) => {
            crew_ledger.record_mesh_visit(&visit)?;
            let hint = visit_to_scheduling_hint(&visit);
            scheduler.auto_schedule(&hint).await
        }
        SyncPayload::AttendantState { ref status, .. } if status.starts_with(MESH_STATUS_PREFIX) => {
            if let Some(ledger) = treaty {
                ledger.apply_mesh_payload(&payload)?;
            }
            Ok(())
        }
        _ => Ok(()),
    }
}

/// Apply Base Treaty acceptance from a mesh payload (standalone hook for integrators).
pub fn ingest_treaty_mesh_payload(ledger: &mut TreatyLedger, payload: &SyncPayload) -> Result<bool> {
    ledger.apply_mesh_payload(payload)
}

/// Ingest a wire sync message on the mesh layer, then route the payload into core.
pub async fn ingest_sync_message(
    mesh: &HouseholdMesh,
    scheduler: &Scheduler,
    crew_ledger: &CrewVisitLedger,
    msg: SyncMessage,
) -> Result<()> {
    let payload = msg.payload.clone();
    mesh.ingest_sync_message(msg).await?;
    handle_sync_payload(scheduler, crew_ledger, payload).await
}

/// Poll mesh drains and forward crew visits / parent alerts into core.
pub async fn run_mesh_core_bridge(mesh: Arc<HouseholdMesh>, attendant: Arc<Attendant>) {
    loop {
        tokio::time::sleep(std::time::Duration::from_millis(500)).await;

        for visit in mesh.drain_crew_visits() {
            if let Err(err) = attendant
                .ingest_mesh_payload(SyncPayload::CrewVisit(visit))
                .await
            {
                tracing::warn!("mesh→core crew visit: {err}");
            }
        }

        for alert in mesh.drain_decrypted_alerts() {
            tracing::warn!(
                "Red Button decrypted on parent device: {} ({})",
                alert.from_name,
                alert.from_user
            );
        }
    }
}

/// Spawn the mesh→core bridge task (desktop / estate integrator wiring).
pub fn spawn_mesh_core_bridge(mesh: Arc<HouseholdMesh>, attendant: Arc<Attendant>) {
    tokio::spawn(run_mesh_core_bridge(mesh, attendant));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::memory::MemoryLedger;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::sync::Arc;
    use tokio::sync::RwLock;

    static TEST_COUNTER: AtomicU64 = AtomicU64::new(0);

    fn temp_db() -> PathBuf {
        let n = TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir().join(format!("ta-mesh-hooks-test-{n}.db"))
    }

    async fn test_scheduler() -> Scheduler {
        let path = temp_db();
        let memory = Arc::new(RwLock::new(MemoryLedger::open(path).await.unwrap()));
        Scheduler::new(memory).await.unwrap()
    }

    #[tokio::test]
    async fn routes_crew_visit_to_ledger() {
        let scheduler = test_scheduler().await;
        let ledger = CrewVisitLedger::new();

        handle_sync_payload(
            &scheduler,
            &ledger,
            SyncPayload::CrewVisit(ta_mesh::CrewVisit {
                from_family: "estate-beta".into(),
                from_user: "Griff".into(),
                message: "Borrow a cup of sugar?".into(),
            }),
        )
        .await
        .unwrap();

        assert_eq!(ledger.pending_count().unwrap(), 1);
        let visits = ledger.list_visits().unwrap();
        assert_eq!(visits[0].from_user, "Griff");
        assert_eq!(scheduler.event_count().await, 1);
        let summaries = scheduler.upcoming_summaries(5).await.unwrap();
        assert!(summaries[0].contains("Borrow a cup of sugar"));
    }

    #[tokio::test]
    async fn routes_calendar_crdt_delta_to_scheduler() {
        let scheduler = test_scheduler().await;
        let ledger = CrewVisitLedger::new();

        let hint = crate::memory::SchedulingHint {
            summary: "Mesh sync event".into(),
            source: "mesh".into(),
        };
        scheduler.auto_schedule(&hint).await.unwrap();
        let delta = scheduler.export_latest_delta().await.expect("delta");

        let fresh = test_scheduler().await;
        handle_sync_payload(
            &fresh,
            &ledger,
            SyncPayload::CrdtDelta {
                doc_id: FAMILY_CALENDAR_DOC_ID.to_string(),
                delta,
            },
        )
        .await
        .unwrap();

        assert_eq!(fresh.event_count().await, 1);
    }

    #[tokio::test]
    async fn ignores_unrelated_payloads() {
        let scheduler = test_scheduler().await;
        let ledger = CrewVisitLedger::new();

        handle_sync_payload(
            &scheduler,
            &ledger,
            SyncPayload::Heartbeat {
                device_type: "phone".into(),
                battery_pct: Some(80),
            },
        )
        .await
        .unwrap();

        assert_eq!(ledger.pending_count().unwrap(), 0);
        assert_eq!(scheduler.event_count().await, 0);
    }

    #[tokio::test]
    async fn ignores_crdt_delta_for_other_docs() {
        let scheduler = test_scheduler().await;
        let ledger = CrewVisitLedger::new();

        handle_sync_payload(
            &scheduler,
            &ledger,
            SyncPayload::CrdtDelta {
                doc_id: "silo-doc-xyz".into(),
                delta: vec![1, 2, 3],
            },
        )
        .await
        .unwrap();

        assert_eq!(scheduler.event_count().await, 0);
    }

    #[tokio::test]
    async fn routes_treaty_acceptance_to_ledger() {
        let scheduler = test_scheduler().await;
        let crew = CrewVisitLedger::new();
        let mut treaty = TreatyLedger::new();
        let payload = TreatyLedger::mesh_acceptance_payload("vex-device", "Vex");

        handle_sync_payload_with_treaty(&scheduler, &crew, Some(&mut treaty), payload)
            .await
            .unwrap();

        assert!(treaty.is_accepted("Vex"));
    }

    #[tokio::test]
    async fn treaty_payload_without_ledger_is_noop() {
        let scheduler = test_scheduler().await;
        let crew = CrewVisitLedger::new();
        let payload = TreatyLedger::mesh_acceptance_payload("spark-device", "Spark");

        handle_sync_payload_with_treaty(&scheduler, &crew, None, payload)
            .await
            .unwrap();
    }
}

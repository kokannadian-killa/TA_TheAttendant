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
//! Crew Visit ledger — stores incoming mesh `CrewVisit` payloads locally.
//!
//! ## Wire format (matches [`ta_mesh::CrewVisit`](../../ta-mesh/src/types.rs))
//!
//! ```text
//! SyncPayload::CrewVisit(CrewVisit {
//!   from_family: String,   // e.g. "Nguyen"
//!   from_user: String,     // mesh user id
//!   message: String,       // visit note
//! })
//! ```
//!
//! Serialized inside [`ta_mesh::SyncMessage`] via postcard on mesh gossip.
//! See [`crate::mesh_hooks::handle_sync_payload`] for routing into this ledger
//! and the family calendar scheduler.

use anyhow::Result;
use chrono::{DateTime, Utc};
use std::sync::Mutex;

use crate::memory::SchedulingHint;

/// A crew visit received from another family on the household mesh.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CrewVisit {
    pub from_family: String,
    pub from_user: String,
    pub message: String,
    pub received_at: DateTime<Utc>,
}

/// Map a mesh crew visit into a scheduler/memory hint.
pub fn visit_to_scheduling_hint(visit: &ta_mesh::CrewVisit) -> SchedulingHint {
    SchedulingHint {
        summary: format!(
            "Crew visit from {}: {}",
            visit.from_family, visit.message
        ),
        source: format!("crew_visit:{}", visit.from_user),
    }
}

/// In-memory ledger of incoming crew visits (Integrator wires mesh handler).
pub struct CrewVisitLedger {
    visits: Mutex<Vec<CrewVisit>>,
}

impl CrewVisitLedger {
    pub fn new() -> Self {
        Self {
            visits: Mutex::new(Vec::new()),
        }
    }

    pub fn record_visit(
        &self,
        from_family: String,
        from_user: String,
        message: String,
    ) -> Result<()> {
        self.visits
            .lock()
            .map_err(|e| anyhow::anyhow!("crew visit ledger lock poisoned: {e}"))?
            .push(CrewVisit {
                from_family,
                from_user,
                message,
                received_at: Utc::now(),
            });
        Ok(())
    }

    pub fn record_mesh_visit(&self, visit: &ta_mesh::CrewVisit) -> Result<()> {
        self.record_visit(
            visit.from_family.clone(),
            visit.from_user.clone(),
            visit.message.clone(),
        )
    }

    pub fn list_visits(&self) -> Result<Vec<CrewVisit>> {
        Ok(self
            .visits
            .lock()
            .map_err(|e| anyhow::anyhow!("crew visit ledger lock poisoned: {e}"))?
            .clone())
    }

    pub fn pending_count(&self) -> Result<usize> {
        Ok(self
            .visits
            .lock()
            .map_err(|e| anyhow::anyhow!("crew visit ledger lock poisoned: {e}"))?
            .len())
    }
}

impl Default for CrewVisitLedger {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn visit_to_hint_matches_mesh_fields() {
        let visit = ta_mesh::CrewVisit {
            from_family: "Smith".into(),
            from_user: "kid-1".into(),
            message: "Soccer carpool".into(),
        };
        let hint = visit_to_scheduling_hint(&visit);
        assert!(hint.summary.contains("Smith"));
        assert!(hint.summary.contains("Soccer carpool"));
        assert_eq!(hint.source, "crew_visit:kid-1");
    }

    #[test]
    fn record_and_list_visits() {
        let ledger = CrewVisitLedger::new();
        assert_eq!(ledger.pending_count().unwrap(), 0);

        ledger
            .record_visit(
                "estate-alpha".into(),
                "Sable".into(),
                "Hello from next door!".into(),
            )
            .unwrap();

        let visits = ledger.list_visits().unwrap();
        assert_eq!(visits.len(), 1);
        assert_eq!(visits[0].from_family, "estate-alpha");
        assert_eq!(visits[0].from_user, "Sable");
        assert_eq!(visits[0].message, "Hello from next door!");
        assert_eq!(ledger.pending_count().unwrap(), 1);
    }

    #[test]
    fn multiple_visits_accumulate() {
        let ledger = CrewVisitLedger::new();
        ledger
            .record_visit("a".into(), "u1".into(), "first".into())
            .unwrap();
        ledger
            .record_visit("b".into(), "u2".into(), "second".into())
            .unwrap();

        assert_eq!(ledger.pending_count().unwrap(), 2);
        assert_eq!(ledger.list_visits().unwrap().len(), 2);
    }
}

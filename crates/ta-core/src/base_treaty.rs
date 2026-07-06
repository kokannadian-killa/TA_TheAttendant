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
//! Base Treaty — family onboarding acceptance ledger (local-only, no cloud).

use anyhow::{bail, Result};
use std::collections::HashSet;
use ta_mesh::SyncPayload;

/// Plain-language family agreement shown during first-run / Estate pairing.
pub const BASE_TREATY_TEXT: &str = r#"T.A. Base Treaty

1. T.A. runs locally on your devices. No cloud servers, no telemetry.
2. Parents may see activity metadata for kids; private Kid Zone threads stay walled off.
3. Purchases are one-time licenses bound to your hardware — no subscriptions.
4. You may tell T.A. to forget something ("Firing Protocol"); it will confirm and wipe.
5. Mesh peers sync only within your household unless you explicitly invite another family.

By accepting, you agree to these terms for this household."#;

/// AttendantState status prefix for mesh-wide treaty acceptance sync.
pub const MESH_STATUS_PREFIX: &str = "base_treaty:accept:";

#[derive(Debug, Clone, Default)]
pub struct TreatyLedger {
    accepted_by: HashSet<String>,
}

impl TreatyLedger {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_accepted(&self, name: &str) -> bool {
        self.accepted_by.contains(&normalize_name(name))
    }

    pub fn accept(&mut self, name: &str) -> Result<()> {
        let key = normalize_name(name);
        if key.is_empty() {
            bail!("acceptance requires a non-empty name");
        }
        self.accepted_by.insert(key);
        Ok(())
    }

    pub fn document(&self) -> &'static str {
        BASE_TREATY_TEXT
    }

    pub fn accepted_names(&self) -> Vec<String> {
        let mut names: Vec<String> = self.accepted_by.iter().cloned().collect();
        names.sort();
        names
    }

    /// Build a mesh broadcast payload after local acceptance.
    pub fn mesh_acceptance_payload(user_id: &str, name: &str) -> SyncPayload {
        SyncPayload::AttendantState {
            user_id: user_id.to_string(),
            status: format!("{MESH_STATUS_PREFIX}{}", normalize_name(name)),
        }
    }

    /// Merge a remote mesh acceptance into this ledger. Returns true when newly recorded.
    pub fn apply_mesh_payload(&mut self, payload: &SyncPayload) -> Result<bool> {
        let SyncPayload::AttendantState { status, .. } = payload else {
            return Ok(false);
        };
        let Some(name) = status.strip_prefix(MESH_STATUS_PREFIX) else {
            return Ok(false);
        };
        if name.is_empty() {
            return Ok(false);
        }
        let before = self.accepted_by.len();
        self.accept(name)?;
        Ok(self.accepted_by.len() > before)
    }
}

fn normalize_name(name: &str) -> String {
    name.trim().to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn treaty_document_is_non_empty() {
        assert!(BASE_TREATY_TEXT.contains("Firing Protocol"));
        let ledger = TreatyLedger::new();
        assert_eq!(ledger.document(), BASE_TREATY_TEXT);
    }

    #[test]
    fn accept_records_name() {
        let mut ledger = TreatyLedger::new();
        assert!(!ledger.is_accepted("Sable"));
        ledger.accept("Sable").unwrap();
        assert!(ledger.is_accepted("sable"));
        assert_eq!(ledger.accepted_names(), vec!["sable"]);
    }

    #[test]
    fn accept_rejects_empty_name() {
        let mut ledger = TreatyLedger::new();
        assert!(ledger.accept("   ").is_err());
    }

    #[test]
    fn mesh_acceptance_roundtrip() {
        let mut ledger = TreatyLedger::new();
        let payload = TreatyLedger::mesh_acceptance_payload("user-1", "Griff");
        assert!(ledger.apply_mesh_payload(&payload).unwrap());
        assert!(ledger.is_accepted("griff"));
    }

    #[test]
    fn mesh_apply_is_idempotent() {
        let mut ledger = TreatyLedger::new();
        let payload = TreatyLedger::mesh_acceptance_payload("user-1", "Spark");
        assert!(ledger.apply_mesh_payload(&payload).unwrap());
        assert!(!ledger.apply_mesh_payload(&payload).unwrap());
    }

    #[test]
    fn mesh_apply_ignores_unrelated_payloads() {
        let mut ledger = TreatyLedger::new();
        let payload = SyncPayload::AttendantState {
            user_id: "user-1".into(),
            status: "online".into(),
        };
        assert!(!ledger.apply_mesh_payload(&payload).unwrap());
        assert!(ledger.accepted_names().is_empty());
    }
}

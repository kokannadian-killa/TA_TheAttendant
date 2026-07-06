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
//! Periodic anti-tamper policy and license invalidation responses.
//!
//! # Policy
//!
//! `TamperPolicy` runs the same integrity checks as [`crate::run_integrity_checks`]
//! (debugger attachment, binary hash, emulator, root/jailbreak). Checks are expected
//! on a timer from the desktop shell or estate daemon — this module does not schedule
//! timers itself.
//!
//! When any check fails, the policy returns [`TamperAction::InvalidateAllLicenses`].
//! [`run_and_enforce`] calls [`crate::license_manager::invalidate_all_licenses`] to
//! wipe the encrypted license database. Gate 5 will add user re-auth UX after wipe.
//!
//! Dev builds (`TA_DEV_PURCHASES=1`) inherit bypass behavior from `anti_tamper`
//! (binary hash and emulator checks are skipped).

use std::path::Path;

use anyhow::Result;
use tracing::warn;

use crate::license_manager;

/// Action the host app should take after a periodic tamper check.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TamperAction {
    /// All checks passed; no action required.
    None,
    /// Tampering detected — wipe licenses and force re-authentication.
    InvalidateAllLicenses,
}

/// Periodic anti-tamper runner for license enforcement.
#[derive(Debug, Clone, Default)]
pub struct TamperPolicy;

impl TamperPolicy {
    pub fn new() -> Self {
        Self
    }

    /// Run integrity checks once. Does not mutate license storage directly.
    pub fn run_periodic_check(&self) -> Result<TamperAction> {
        match crate::run_integrity_checks() {
            Ok(()) => Ok(TamperAction::None),
            Err(err) => {
                warn!("Tamper policy triggered: {err}");
                Ok(TamperAction::InvalidateAllLicenses)
            }
        }
    }

    /// Run checks and apply the configured action.
    pub async fn run_and_enforce(&self, db_path: &Path) -> Result<TamperAction> {
        let action = self.run_periodic_check()?;
        if action == TamperAction::InvalidateAllLicenses {
            license_manager::invalidate_all_licenses(db_path).await?;
        }
        Ok(action)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_env;

    #[test]
    fn periodic_check_passes_in_dev_bypass() {
        let _guard = test_env::lock();
        std::env::set_var("TA_DEV_PURCHASES", "1");
        std::env::remove_var("TA_BINARY_HASH");

        let policy = TamperPolicy::new();
        assert_eq!(
            policy.run_periodic_check().unwrap(),
            TamperAction::None
        );

        std::env::remove_var("TA_DEV_PURCHASES");
    }

    #[test]
    fn periodic_check_invalidates_on_binary_hash_mismatch() {
        let _guard = test_env::lock();
        std::env::remove_var("TA_DEV_PURCHASES");
        std::env::set_var(
            "TA_BINARY_HASH",
            "0000000000000000000000000000000000000000000000000000000000000000",
        );

        let policy = TamperPolicy::new();
        assert_eq!(
            policy.run_periodic_check().unwrap(),
            TamperAction::InvalidateAllLicenses
        );

        std::env::remove_var("TA_BINARY_HASH");
    }

    #[tokio::test]
    async fn invalidate_wipes_license_db() {
        let dir = tempfile::tempdir().unwrap();
        let db = dir.path().join("licenses.db");
        license_manager::init_license_db(&db).await.unwrap();
        license_manager::invalidate_all_licenses(&db).await.unwrap();
        let products = license_manager::get_all_licenses(&db).await.unwrap();
        assert!(products.is_empty());
    }

    #[tokio::test]
    async fn enforce_calls_invalidate_on_failure() {
        let _guard = test_env::lock();
        std::env::remove_var("TA_DEV_PURCHASES");
        std::env::set_var(
            "TA_BINARY_HASH",
            "0000000000000000000000000000000000000000000000000000000000000000",
        );

        let dir = tempfile::tempdir().unwrap();
        let db = dir.path().join("licenses.db");
        license_manager::init_license_db(&db).await.unwrap();
        let policy = TamperPolicy::new();
        let action = policy.run_and_enforce(&db).await.unwrap();
        assert_eq!(action, TamperAction::InvalidateAllLicenses);

        std::env::remove_var("TA_BINARY_HASH");
    }
}

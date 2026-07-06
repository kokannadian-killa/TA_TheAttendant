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
//! Heir Manager — Registry of beneficiaries and access control
//!
//! Each heir has:
//! - Identity verification (government ID hash, biometric template)
//! - Access level (what they can see and when)
//! - Notification preferences
//! - Emergency contact chain

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;

use crate::vault::AccountCategory;

pub struct HeirRegistry {
    db_path: PathBuf,
    heirs: HashMap<String, Heir>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Heir {
    pub id: String,
    pub full_name: String,
    pub relationship: String,
    pub email: String,
    pub phone: Option<String>,
    pub address: Option<String>,
    pub id_document_hash: Option<String>,
    pub biometric_template: Option<String>,
    pub verification_status: VerificationStatus,
    pub access_level: AccessLevel,
    pub accessible_categories: Vec<AccountCategory>,
    pub excluded_accounts: Vec<String>,
    pub notify_on_warning: bool,
    pub notify_on_activation: bool,
    pub notification_methods: Vec<NotificationMethod>,
    pub is_primary_contact: bool,
    pub backup_heir_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum VerificationStatus {
    Unverified,
    Pending,
    Verified,
    Rejected,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum AccessLevel {
    Full,
    FinancialOnly,
    DigitalOnly,
    MemorialOnly,
    Executor,
    Limited { accounts: Vec<String> },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum NotificationMethod {
    Email,
    SMS,
    TAMeshNotification,
    PhoneCall,
    PhysicalMail,
}

#[derive(Serialize, Deserialize)]
struct HeirStore {
    heirs: HashMap<String, Heir>,
}

impl HeirRegistry {
    pub async fn new(db_path: PathBuf) -> Result<Self> {
        if let Some(parent) = db_path.parent() {
            std::fs::create_dir_all(parent).context("create heirs directory")?;
        }

        let heirs = if db_path.exists() {
            let raw = std::fs::read_to_string(&db_path).context("read heirs store")?;
            let store: HeirStore = serde_json::from_str(&raw).context("parse heirs store")?;
            store.heirs
        } else {
            HashMap::new()
        };

        Ok(Self { db_path, heirs })
    }

    fn persist(&self) -> Result<()> {
        let store = HeirStore {
            heirs: self.heirs.clone(),
        };
        let json = serde_json::to_string_pretty(&store).context("serialize heirs")?;
        std::fs::write(&self.db_path, json).context("write heirs store")?;
        Ok(())
    }

    pub async fn register(&mut self, heir: Heir) -> Result<()> {
        self.heirs.insert(heir.id.clone(), heir);
        self.persist()
    }

    pub async fn verify_heir(&mut self, heir_id: &str, verification_hash: &str) -> Result<()> {
        if let Some(heir) = self.heirs.get_mut(heir_id) {
            heir.id_document_hash = Some(verification_hash.to_string());
            heir.verification_status = VerificationStatus::Verified;
            self.persist()?;
        }
        Ok(())
    }

    pub fn get(&self, heir_id: &str) -> Option<&Heir> {
        self.heirs.get(heir_id)
    }

    pub fn is_verified(&self, heir_id: &str) -> bool {
        self.heirs
            .get(heir_id)
            .map(|h| matches!(h.verification_status, VerificationStatus::Verified))
            .unwrap_or(false)
    }

    pub fn get_all_heirs(&self) -> Vec<Heir> {
        self.heirs.values().cloned().collect()
    }

    pub fn get_primary_heirs(&self) -> Vec<Heir> {
        self.heirs
            .values()
            .filter(|h| h.is_primary_contact)
            .cloned()
            .collect()
    }

    pub fn get_executor_heirs(&self) -> Vec<Heir> {
        self.heirs
            .values()
            .filter(|h| matches!(h.access_level, AccessLevel::Executor))
            .cloned()
            .collect()
    }

    pub fn get_heirs_for_account(&self, account_id: &str) -> Vec<Heir> {
        self.heirs
            .values()
            .filter(|h| !h.excluded_accounts.contains(&account_id.to_string()))
            .cloned()
            .collect()
    }
}

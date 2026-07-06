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
//! Trigger Conditions — How Jeeves knows it's time
//!
//! Supports multiple activation triggers:
//! - Dead man's switch (time-based)
//! - Manual trigger (designated person initiates)
//! - Legal order (court hash verification)
//! - Medical event (hospital/doctor signed)
//! - Date-based ("activate on January 1, 2050")
//! - Multi-sig (requires N heirs to agree)

use anyhow::Result;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TriggerEngine {
    pub conditions: Vec<TriggerCondition>,
    pub require_consensus: bool,
    pub consensus_threshold: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum TriggerCondition {
    DeadMansSwitch { days_without_checkin: u32 },
    ManualTrigger { trigger_code: String, triggered_by: String },
    LegalOrder { court_hash: String, jurisdiction: String, judge_signature: String },
    MedicalEvent { hospital_id: String, physician_signature: String, diagnosis_hash: String },
    DateReached { target_date: chrono::DateTime<chrono::Utc> },
    HeirConsensus { heir_votes: Vec<HeirVote>, threshold: u32 },
    BiometricFailure { failed_auth_attempts: u32 }, // "Owner hasn't unlocked phone in 60 days"
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HeirVote {
    pub heir_id: String,
    pub vote: Vote,
    pub timestamp: chrono::DateTime<chrono::Utc>,
    pub signature: String, // Ed25519 signature of vote
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Vote {
    Yes,
    No,
    Abstain,
}

impl TriggerEngine {
    pub fn evaluate(&self) -> Result<TriggerStatus> {
        let mut triggered = 0;

        for condition in &self.conditions {
            if self.evaluate_condition(condition)? {
                triggered += 1;
            }
        }

        if self.require_consensus && triggered >= self.consensus_threshold {
            return Ok(TriggerStatus::Triggered { conditions_met: triggered });
        }

        if !self.require_consensus && triggered > 0 {
            return Ok(TriggerStatus::Triggered { conditions_met: triggered });
        }

        Ok(TriggerStatus::NotTriggered)
    }

    fn evaluate_condition(&self, condition: &TriggerCondition) -> Result<bool> {
        match condition {
            TriggerCondition::DateReached { target_date } => {
                Ok(chrono::Utc::now() >= *target_date)
            }
            TriggerCondition::HeirConsensus { heir_votes, threshold } => {
                let yes_votes = heir_votes.iter().filter(|v| v.vote == Vote::Yes).count() as u32;
                Ok(yes_votes >= *threshold)
            }
            _ => Ok(false), // Other conditions evaluated elsewhere
        }
    }
}

#[derive(Debug, Clone)]
pub enum TriggerStatus {
    NotTriggered,
    Triggered { conditions_met: u32 },
    PendingConfirmation,
}

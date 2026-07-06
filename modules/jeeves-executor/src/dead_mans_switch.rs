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
//! Dead Man's Switch — The heartbeat monitor
//!
//! Jeeves watches for the owner's regular check-ins.
//! If check-ins stop, the switch progresses through stages:
//!
//! Stage 1: Normal (checked in within interval)
//! Stage 2: Warning (missed check-in, grace period active)
//! Stage 3: Triggered (grace period expired, Jeeves activates)
//!
//! Check-in methods:
//! - Manual: Open T.A. and say "Jeeves, I'm alive"
//! - Automatic: Phone unlock pattern, PC login, smart home activity
//! - Physical: NFC tap on Base Station, wearable heartbeat
//! - Social: Posting to a specific platform with a specific hashtag

use chrono::{DateTime, Utc, Duration};

pub struct DeadMansSwitch {
    check_in_interval_days: u32,
    grace_period_days: u32,
    last_reset: DateTime<Utc>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SwitchStatus {
    Ok,
    Warning { days_missed: u32 },
    Triggered,
}

impl DeadMansSwitch {
    pub fn new(interval_days: u32, grace_days: u32) -> Self {
        Self {
            check_in_interval_days: interval_days,
            grace_period_days: grace_days,
            last_reset: Utc::now(),
        }
    }

    pub fn check_status(&self, last_check_in: DateTime<Utc>) -> SwitchStatus {
        let now = Utc::now();
        let elapsed = now - last_check_in;
        let days_missed = elapsed.num_days() as u32;

        if days_missed < self.check_in_interval_days {
            return SwitchStatus::Ok;
        }

        if days_missed < self.check_in_interval_days + self.grace_period_days {
            return SwitchStatus::Warning { days_missed };
        }

        SwitchStatus::Triggered
    }

    pub fn is_grace_period_expired(&self, last_check_in: DateTime<Utc>) -> bool {
        let now = Utc::now();
        let elapsed = now - last_check_in;
        let days_missed = elapsed.num_days() as u32;
        days_missed >= self.check_in_interval_days + self.grace_period_days
    }

    pub fn reset(&mut self) {
        self.last_reset = Utc::now();
    }

    pub fn time_until_next_check_in(&self, last_check_in: DateTime<Utc>) -> Duration {
        let next_check_in = last_check_in + Duration::days(self.check_in_interval_days as i64);
        let now = Utc::now();
        if next_check_in > now {
            next_check_in - now
        } else {
            Duration::zero()
        }
    }
}

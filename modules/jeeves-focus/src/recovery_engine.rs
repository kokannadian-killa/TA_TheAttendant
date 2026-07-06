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
//! Recovery Engine — Post-focus, post-meeting, and scheduled break management.

use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScheduledBreak {
    pub at: DateTime<Utc>,
    pub duration: Duration,
    pub reason: String,
    pub fired: bool,
}

pub struct RecoveryEngine {
    recovery_start: Option<DateTime<Utc>>,
    recovery_duration: Duration,
    recovery_type: RecoveryType,
    scheduled_breaks: Vec<ScheduledBreak>,
    last_break_reminder: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RecoveryType {
    PostFocus,
    PostMeeting,
    Exhaustion,
    ContextSwitch,
    Scheduled,
}

impl RecoveryEngine {
    pub fn new() -> Result<Self, anyhow::Error> {
        Ok(Self {
            recovery_start: None,
            recovery_duration: Duration::zero(),
            recovery_type: RecoveryType::PostFocus,
            scheduled_breaks: Vec::new(),
            last_break_reminder: None,
        })
    }

    pub async fn begin_recovery(&mut self, focus_duration: Duration) -> Result<(), anyhow::Error> {
        self.recovery_start = Some(Utc::now());
        self.recovery_type = RecoveryType::PostFocus;

        let minutes = (focus_duration.num_minutes() as f32 * 0.1)
            .clamp(2.0, 10.0) as i64;
        self.recovery_duration = Duration::minutes(minutes);

        Ok(())
    }

    pub async fn begin_meeting_recovery(&mut self) -> Result<(), anyhow::Error> {
        self.recovery_start = Some(Utc::now());
        self.recovery_type = RecoveryType::PostMeeting;
        self.recovery_duration = Duration::minutes(5);
        Ok(())
    }

    pub async fn begin_exhaustion_recovery(&mut self) -> Result<(), anyhow::Error> {
        self.recovery_start = Some(Utc::now());
        self.recovery_type = RecoveryType::Exhaustion;
        self.recovery_duration = Duration::minutes(15);
        Ok(())
    }

    /// Schedule a future break (e.g. Pomodoro interval).
    pub fn schedule_break(&mut self, at: DateTime<Utc>, duration: Duration, reason: impl Into<String>) {
        self.scheduled_breaks.push(ScheduledBreak {
            at,
            duration,
            reason: reason.into(),
            fired: false,
        });
        self.scheduled_breaks
            .sort_by_key(|b| b.at);
    }

    /// Schedule recurring breaks every `interval` starting from now.
    pub fn schedule_recurring_breaks(
        &mut self,
        interval: Duration,
        break_duration: Duration,
        count: u32,
        reason: impl Into<String>,
    ) {
        let reason = reason.into();
        let mut at = Utc::now() + interval;
        for _ in 0..count {
            self.schedule_break(at, break_duration, reason.clone());
            at += interval;
        }
    }

    /// Returns the next due break that has not yet fired.
    pub fn poll_due_break(&mut self) -> Option<ScheduledBreak> {
        let now = Utc::now();
        if let Some(idx) = self
            .scheduled_breaks
            .iter()
            .position(|b| !b.fired && b.at <= now)
        {
            let mut brk = self.scheduled_breaks[idx].clone();
            brk.fired = true;
            self.scheduled_breaks[idx].fired = true;
            self.recovery_start = Some(now);
            self.recovery_type = RecoveryType::Scheduled;
            self.recovery_duration = brk.duration;
            return Some(brk);
        }
        None
    }

    pub fn is_in_recovery(&self) -> bool {
        self.recovery_start.is_some() && !self.is_complete()
    }

    pub fn is_complete(&self) -> bool {
        if let Some(start) = self.recovery_start {
            Utc::now() - start >= self.recovery_duration
        } else {
            true
        }
    }

    pub fn time_remaining(&self) -> Duration {
        if let Some(start) = self.recovery_start {
            let elapsed = Utc::now() - start;
            if elapsed < self.recovery_duration {
                return self.recovery_duration - elapsed;
            }
        }
        Duration::zero()
    }

    pub fn recovery_type(&self) -> RecoveryType {
        self.recovery_type
    }

    pub fn clear_recovery(&mut self) {
        self.recovery_start = None;
        self.recovery_duration = Duration::zero();
    }

    /// Whether a recovery reminder should fire (every 60s while recovering).
    pub fn should_remind(&mut self) -> bool {
        if !self.is_in_recovery() {
            return false;
        }
        let now = Utc::now();
        if self
            .last_break_reminder
            .is_some_and(|t| now - t < Duration::seconds(60))
        {
            return false;
        }
        self.last_break_reminder = Some(now);
        true
    }

    pub fn recovery_message(&self) -> String {
        let remaining = self.time_remaining().num_minutes();
        match self.recovery_type {
            RecoveryType::PostFocus => format!(
                "Your focus session has concluded, sir. Please take {remaining} more minutes before your next task."
            ),
            RecoveryType::PostMeeting => format!(
                "Your meeting has ended, sir. {remaining} minutes remain to clear the mental residue."
            ),
            RecoveryType::Exhaustion => format!(
                "You are fatigued, sir. Rest is mandatory — {remaining} minutes remaining."
            ),
            RecoveryType::ContextSwitch => {
                "Transitioning contexts, sir. One moment please.".to_string()
            }
            RecoveryType::Scheduled => format!(
                "Scheduled break in progress, sir. {remaining} minutes remain."
            ),
        }
    }

    pub fn pending_breaks(&self) -> &[ScheduledBreak] {
        &self.scheduled_breaks
    }
}

impl Default for RecoveryEngine {
    fn default() -> Self {
        Self::new().expect("recovery engine init")
    }
}

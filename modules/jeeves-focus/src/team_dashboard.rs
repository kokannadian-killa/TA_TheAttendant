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
//! Team Dashboard — Accountability for professional teams
//!
//! Managers can see (anonymized):
//! - Who is in deep focus right now
//! - Team flow score trends
//! - Meeting recovery compliance
//! - Distraction patterns (without seeing WHAT people were doing)
//!
//! Individual users see:
//! - Their own stats vs team average
//! - Focus streaks
//! - Leaderboard (opt-in)

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

pub struct TeamDashboard {
    members: HashMap<String, MemberFocusState>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemberFocusState {
    pub member_id: String,
    pub display_name: String,
    pub status: FocusStatusDisplay,
    pub flow_score: f32,
    pub focus_duration_today: u64, // minutes
    pub is_in_meeting_recovery: bool,
    pub last_updated: chrono::DateTime<chrono::Utc>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FocusStatusDisplay {
    InDeepFocus,
    InShallowWork,
    InMeeting,
    InRecovery,
    Offline,
    DoNotDisturb, // Manually set
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TeamAnalytics {
    pub team_id: String,
    pub members_count: usize,
    pub currently_in_focus: usize,
    pub avg_flow_score_today: f32,
    pub total_focus_hours_today: f32,
    pub meeting_recovery_compliance: f32, // % who took recovery after meetings
    pub distraction_incidents_today: u32,
}

impl TeamDashboard {
    pub fn new() -> Self {
        Self {
            members: HashMap::new(),
        }
    }

    pub fn update_member(&mut self, member_id: String, state: MemberFocusState) {
        self.members.insert(member_id, state);
    }

    pub fn get_team_analytics(&self) -> TeamAnalytics {
        let total_flow: f32 = self.members.values().map(|m| m.flow_score).sum();
        let count = self.members.len() as f32;
        let in_focus = self.members.values().filter(|m| matches!(m.status, FocusStatusDisplay::InDeepFocus)).count();

        TeamAnalytics {
            team_id: "default".to_string(),
            members_count: self.members.len(),
            currently_in_focus: in_focus,
            avg_flow_score_today: if count > 0.0 { total_flow / count } else { 0.0 },
            total_focus_hours_today: self.members.values().map(|m| m.focus_duration_today).sum::<u64>() as f32 / 60.0,
            meeting_recovery_compliance: 0.0, // TODO
            distraction_incidents_today: 0, // TODO
        }
    }

    pub fn get_leaderboard(&self) -> Vec<MemberFocusState> {
        let mut members: Vec<_> = self.members.values().cloned().collect();
        members.sort_by(|a, b| b.focus_duration_today.cmp(&a.focus_duration_today));
        members
    }
}

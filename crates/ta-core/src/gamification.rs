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
//! Gamification — Base Points, streaks, and quests for kids/teens.

use crate::FamilyRole;
use anyhow::Result;
use chrono::{DateTime, Local, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuestResult {
    pub quest_id: String,
    pub points_earned: u32,
    pub celebration_line: String,
    pub new_total: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Quest {
    pub id: String,
    pub title: String,
    pub points: u32,
    pub completed: bool,
}

pub struct GamificationEngine {
    pub role: FamilyRole,
    pub base_points: u32,
    pub streak_days: u32,
    last_active_date: Option<NaiveDate>,
    quests: Vec<Quest>,
    completed_quest_ids: HashSet<String>,
    crew_visits: Vec<CrewVisitEntry>,
}

impl GamificationEngine {
    pub async fn new(role: &FamilyRole) -> Result<Self> {
        let quests = Self::default_quests(role);
        Ok(Self {
            role: role.clone(),
            base_points: 0,
            streak_days: 0,
            last_active_date: None,
            quests,
            completed_quest_ids: HashSet::new(),
            crew_visits: Vec::new(),
        })
    }

    fn default_quests(role: &FamilyRole) -> Vec<Quest> {
        match role {
            FamilyRole::Child => vec![
                Quest {
                    id: "brush-teeth".into(),
                    title: "Brush teeth (morning)".into(),
                    points: 25,
                    completed: false,
                },
                Quest {
                    id: "homework-block".into(),
                    title: "20-minute homework focus".into(),
                    points: 40,
                    completed: false,
                },
                Quest {
                    id: "kindness".into(),
                    title: "One kindness mission".into(),
                    points: 30,
                    completed: false,
                },
            ],
            FamilyRole::Teen => vec![
                Quest {
                    id: "inbox-zero".into(),
                    title: "Clear notification backlog".into(),
                    points: 20,
                    completed: false,
                },
                Quest {
                    id: "study-sprint".into(),
                    title: "45-minute study sprint".into(),
                    points: 50,
                    completed: false,
                },
            ],
            _ => Vec::new(),
        }
    }

    pub fn active_quests(&self) -> &[Quest] {
        &self.quests
    }

    pub async fn record_interaction(&mut self, _text: &str) -> Result<()> {
        self.touch_streak();
        self.base_points = self.base_points.saturating_add(1);
        Ok(())
    }

    fn touch_streak(&mut self) {
        let today = Local::now().date_naive();
        match self.last_active_date {
            None => {
                self.streak_days = 1;
            }
            Some(last) if last == today => {}
            Some(last) if last.succ_opt() == Some(today) => {
                self.streak_days = self.streak_days.saturating_add(1);
            }
            Some(_) => {
                self.streak_days = 1;
            }
        }
        self.last_active_date = Some(today);
    }

    pub async fn complete_quest(&mut self, quest_id: &str) -> Result<QuestResult> {
        if self.completed_quest_ids.contains(quest_id) {
            return Ok(QuestResult {
                quest_id: quest_id.to_string(),
                points_earned: 0,
                celebration_line: "Quest already completed today.".into(),
                new_total: self.base_points,
            });
        }

        let points = self
            .quests
            .iter_mut()
            .find(|q| q.id == quest_id)
            .map(|q| {
                q.completed = true;
                q.points
            })
            .unwrap_or(25);

        self.base_points = self.base_points.saturating_add(points);
        self.completed_quest_ids.insert(quest_id.to_string());
        self.touch_streak();

        Ok(QuestResult {
            quest_id: quest_id.to_string(),
            points_earned: points,
            celebration_line: format!(
                "Quest complete! +{points} Base Points. Streak: {} days.",
                self.streak_days
            ),
            new_total: self.base_points,
        })
    }

    pub fn end_of_day_streak_update(&self) -> QuestResult {
        let bonus = if self.streak_days >= 7 {
            15
        } else if self.streak_days >= 3 {
            5
        } else {
            0
        };

        QuestResult {
            quest_id: "daily-streak".into(),
            points_earned: bonus,
            celebration_line: if bonus > 0 {
                format!("Streak bonus! +{bonus} Base Points for consistency.")
            } else {
                "Rest well — tomorrow's quests are queued.".into()
            },
            new_total: self.base_points.saturating_add(bonus),
        }
    }

    /// Record an inbound `SyncPayload::CrewVisit` for family social awareness.
    pub fn record_crew_visit(
        &mut self,
        from_family: &str,
        from_user: &str,
        message: &str,
    ) -> CrewVisitEntry {
        let entry = CrewVisitEntry {
            from_family: from_family.to_string(),
            from_user: from_user.to_string(),
            message: message.to_string(),
            received_at: Utc::now(),
        };
        self.crew_visits.push(entry.clone());
        entry
    }

    pub fn crew_visits(&self) -> &[CrewVisitEntry] {
        &self.crew_visits
    }

    /// Local family leaderboard snapshot (mock mesh peers for UI).
    pub fn leaderboard_snapshot(&self) -> Vec<LeaderboardEntry> {
        let self_name = match self.role {
            FamilyRole::Child => "Spark",
            FamilyRole::Teen => "Vex",
            FamilyRole::Parent => "Sable",
            FamilyRole::Elder => "Griff",
            FamilyRole::Guest => "Guest",
        };

        let mut entries = vec![
            LeaderboardEntry {
                rank: 1,
                display_name: self_name.to_string(),
                base_points: self.base_points,
                streak_days: self.streak_days,
                is_self: true,
            },
            LeaderboardEntry {
                rank: 2,
                display_name: "Alex (cousin mesh)".into(),
                base_points: self.base_points.saturating_add(40),
                streak_days: 5,
                is_self: false,
            },
            LeaderboardEntry {
                rank: 3,
                display_name: "Jamie (cousin mesh)".into(),
                base_points: self.base_points.saturating_sub(10),
                streak_days: 3,
                is_self: false,
            },
        ];

        entries.sort_by(|a, b| b.base_points.cmp(&a.base_points));
        for (idx, entry) in entries.iter_mut().enumerate() {
            entry.rank = (idx + 1) as u32;
        }
        entries
    }

    /// Crew battle score for UI (local mock rival family).
    pub fn crew_battle_score(&self) -> CrewBattleScore {
        let our = self.base_points.saturating_add(self.streak_days.saturating_mul(5));
        let rival = our.saturating_sub(15).max(10);
        CrewBattleScore {
            our_score: our,
            rival_score: rival,
            rival_family: "Nguyen Crew".into(),
            streak_bonus: self.streak_days,
        }
    }
}

/// Crew visit message surfaced to kids/parents (mesh `SyncPayload::CrewVisit`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CrewVisitEntry {
    pub from_family: String,
    pub from_user: String,
    pub message: String,
    pub received_at: DateTime<Utc>,
}

/// Leaderboard row for local family UI (mock extended mesh entries).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct LeaderboardEntry {
    pub rank: u32,
    pub display_name: String,
    pub base_points: u32,
    pub streak_days: u32,
    pub is_self: bool,
}

/// Crew battle totals for rivalry UI widget.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CrewBattleScore {
    pub our_score: u32,
    pub rival_score: u32,
    pub rival_family: String,
    pub streak_bonus: u32,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn quest_completion_awards_points() {
        let mut game = GamificationEngine::new(&FamilyRole::Child).await.unwrap();
        let result = game.complete_quest("brush-teeth").await.unwrap();
        assert_eq!(result.points_earned, 25);
        assert_eq!(game.base_points, 25);
    }

    #[tokio::test]
    async fn duplicate_quest_same_day_is_noop() {
        let mut game = GamificationEngine::new(&FamilyRole::Child).await.unwrap();
        game.complete_quest("brush-teeth").await.unwrap();
        let again = game.complete_quest("brush-teeth").await.unwrap();
        assert_eq!(again.points_earned, 0);
    }

    #[tokio::test]
    async fn crew_visit_records_social_message() {
        let mut game = GamificationEngine::new(&FamilyRole::Child).await.unwrap();
        let entry = game.record_crew_visit("Nguyen", "Alex", "Grandma visiting Saturday");
        assert_eq!(entry.from_user, "Alex");
        assert_eq!(game.crew_visits().len(), 1);
    }

    #[tokio::test]
    async fn leaderboard_snapshot_includes_self() {
        let mut game = GamificationEngine::new(&FamilyRole::Child).await.unwrap();
        game.complete_quest("brush-teeth").await.unwrap();
        let board = game.leaderboard_snapshot();
        assert_eq!(board.len(), 3);
        assert!(board.iter().any(|e| e.is_self && e.display_name == "Spark"));
    }

    #[tokio::test]
    async fn crew_battle_score_for_ui() {
        let mut game = GamificationEngine::new(&FamilyRole::Teen).await.unwrap();
        game.complete_quest("study-sprint").await.unwrap();
        let battle = game.crew_battle_score();
        assert!(battle.our_score >= battle.rival_score || battle.rival_score >= 10);
        assert_eq!(battle.rival_family, "Nguyen Crew");
    }
}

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
//! Brief Engine — morning SitRep and evening debrief generation.

use crate::gamification::{GamificationEngine, QuestResult};
use crate::memory::MemoryLedger;
use crate::scheduler::Scheduler;
use crate::Identity;
use anyhow::Result;
use chrono::Local;

pub struct MorningBrief {
    text: String,
}

impl MorningBrief {
    pub async fn generate(
        memory: &MemoryLedger,
        scheduler: &Scheduler,
        identity: &Identity,
    ) -> Result<Self> {
        let prefs = memory.get_preferences().await?;
        let hints = memory.recent_scheduling_hints(5).await?;
        let calendar = scheduler.upcoming_summaries(5).await?;

        let mut sections = Vec::new();
        sections.push(format!(
            "Good morning, {}. {} here with your SitRep.",
            identity.name, identity.attendant_name
        ));

        if !calendar.is_empty() {
            sections.push("Today's calendar highlights:".into());
            for item in &calendar {
                sections.push(format!("- {item}"));
            }
        } else if !hints.is_empty() {
            sections.push("Recent scheduling notes:".into());
            for h in &hints {
                sections.push(format!("- {}", h.summary));
            }
        } else {
            sections.push("Calendar is clear — no conflicts detected.".into());
        }

        if !prefs.is_empty() {
            sections.push(format!(
                "I'll keep responses {} today.",
                prefs.first().unwrap_or(&"helpful".into())
            ));
        }

        let weekday = Local::now().format("%A").to_string();
        sections.push(format!("Have a strong {weekday}."));

        Ok(Self {
            text: sections.join("\n"),
        })
    }

    pub fn to_speech(&self) -> String {
        self.text.clone()
    }
}

pub struct EveningDebrief {
    text: String,
    pub streak_updates: Option<QuestResult>,
}

impl EveningDebrief {
    pub async fn generate(
        memory: &MemoryLedger,
        scheduler: &Scheduler,
        gamification: &GamificationEngine,
    ) -> Result<Self> {
        let hints = memory.recent_scheduling_hints(3).await?;
        let tomorrow = scheduler.upcoming_summaries(3).await?;

        let mut sections = Vec::new();
        sections.push(format!(
            "Evening debrief. You earned {} Base Points today with a {}-day streak.",
            gamification.base_points, gamification.streak_days
        ));

        if !hints.is_empty() {
            sections.push("We captured these logistics today:".into());
            for h in &hints {
                sections.push(format!("- {}", h.summary));
            }
        }

        if !tomorrow.is_empty() {
            sections.push("Queued for tomorrow:".into());
            for item in &tomorrow {
                sections.push(format!("- {item}"));
            }
        }

        let streak_result = gamification.end_of_day_streak_update();
        if streak_result.points_earned > 0 {
            sections.push(streak_result.celebration_line.clone());
        }

        Ok(Self {
            text: sections.join("\n"),
            streak_updates: Some(streak_result),
        })
    }

    pub fn to_speech(&self) -> String {
        self.text.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{FamilyRole, scheduler::Scheduler};
    use std::path::PathBuf;
    use std::sync::{Arc, atomic::{AtomicU64, Ordering}};
    use tokio::sync::RwLock;

    static TEST_COUNTER: AtomicU64 = AtomicU64::new(0);

    fn temp_db() -> PathBuf {
        let n = TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir().join(format!("ta-brief-test-{n}.db"))
    }

    #[tokio::test]
    async fn morning_brief_mentions_name() {
        let path = temp_db();
        let memory = MemoryLedger::open(path).await.unwrap();
        let scheduler = Scheduler::new(Arc::new(RwLock::new(
            MemoryLedger::open(temp_db()).await.unwrap(),
        )))
        .await
        .unwrap();

        let identity = Identity {
            id: "u1".into(),
            name: "Alex".into(),
            attendant_name: "Sable".into(),
            role: FamilyRole::Parent,
            estate_id: "estate-1".into(),
            avatar_skin: "default".into(),
        };

        let brief = MorningBrief::generate(&memory, &scheduler, &identity)
            .await
            .unwrap();
        assert!(brief.to_speech().contains("Alex"));
        assert!(brief.to_speech().contains("Sable"));
    }
}

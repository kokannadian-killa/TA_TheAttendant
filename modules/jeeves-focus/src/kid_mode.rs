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
//! Kid Mode — Homework enforcement with gamification hooks.

use std::path::PathBuf;

use anyhow::Result;
use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};

use crate::environment_controller::EnvironmentController;

const XP_PER_MINUTE: u32 = 10;
const XP_PER_LEVEL: u32 = 100;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GamificationState {
    pub xp: u32,
    pub level: u32,
    pub badges: Vec<String>,
    pub longest_streak: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KidPersistedStats {
    pub streak: u32,
    pub longest_streak: u32,
    pub total_homework_minutes: u64,
    pub gamification: GamificationState,
}

pub struct KidFocusMode {
    data_dir: PathBuf,
    current_session: Option<KidSession>,
    streak: u32,
    longest_streak: u32,
    total_homework_minutes: u64,
    gamification: GamificationState,
    homework_apps: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KidSession {
    pub child_name: String,
    pub start_time: DateTime<Utc>,
    pub target_duration: Duration,
    pub subject: Option<String>,
    pub reward: String,
    pub completed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KidStats {
    pub child_name: String,
    pub current_streak: u32,
    pub longest_streak: u32,
    pub total_homework_hours: f32,
    pub total_rewards_earned: u32,
    pub subjects: Vec<SubjectProgress>,
    pub gamification: GamificationState,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubjectProgress {
    pub subject: String,
    pub minutes_completed: u64,
    pub level: u32,
}

#[derive(Debug, Clone)]
pub struct KidProgress {
    pub child_name: String,
    pub elapsed: Duration,
    pub target: Duration,
    pub percent_complete: f32,
    pub xp_earned_this_session: u32,
}

#[derive(Debug, Clone)]
pub struct KidReward {
    pub child_name: String,
    pub reward_type: RewardType,
    pub message: String,
    pub streak: u32,
    pub level_up: Option<u32>,
    pub new_badges: Vec<String>,
}

#[derive(Debug, Clone)]
pub enum RewardType {
    ScreenTime(Duration),
    GameUnlock(String),
    LateBedtime(Duration),
    ChooseDinner,
    Custom(String),
}

impl KidFocusMode {
    pub async fn new(data_dir: PathBuf) -> Result<Self> {
        std::fs::create_dir_all(&data_dir)?;
        let mut mode = Self {
            data_dir,
            current_session: None,
            streak: 0,
            longest_streak: 0,
            total_homework_minutes: 0,
            gamification: GamificationState {
                xp: 0,
                level: 1,
                badges: vec![],
                longest_streak: 0,
            },
            homework_apps: vec![
                "docs".into(),
                "word".into(),
                "notion".into(),
                "khan academy".into(),
            ],
        };
        mode.load_stats().await?;
        Ok(mode)
    }

    pub fn homework_allowlist(&self) -> &[String] {
        &self.homework_apps
    }

    pub async fn activate(
        &mut self,
        child_name: String,
        duration: Duration,
        controller: &mut EnvironmentController,
    ) -> Result<()> {
        self.current_session = Some(KidSession {
            child_name: child_name.clone(),
            start_time: Utc::now(),
            target_duration: duration,
            subject: None,
            reward: format!("{} minutes of screen time", duration.num_minutes()),
            completed: false,
        });

        controller
            .block_all_apps_except_homework(&self.homework_apps)
            .await?;

        tracing::info!(
            "Kid mode activated for {}. {} minutes of homework required.",
            child_name,
            duration.num_minutes()
        );
        Ok(())
    }

    /// Tick homework timer; returns progress snapshot.
    pub async fn tick(&self) -> Option<KidProgress> {
        let session = self.current_session.as_ref()?;
        let elapsed = Utc::now() - session.start_time;
        let target_secs = session.target_duration.num_seconds().max(1) as f32;
        let percent = (elapsed.num_seconds() as f32 / target_secs * 100.0).min(100.0);
        let xp = (elapsed.num_minutes() as u32).saturating_mul(XP_PER_MINUTE);

        Some(KidProgress {
            child_name: session.child_name.clone(),
            elapsed,
            target: session.target_duration,
            percent_complete: percent,
            xp_earned_this_session: xp,
        })
    }

    pub fn is_complete(&self) -> bool {
        self.current_session.as_ref().is_some_and(|s| {
            Utc::now() - s.start_time >= s.target_duration
        })
    }

    pub async fn complete(&mut self) -> Result<KidReward> {
        let Some(mut session) = self.current_session.take() else {
            anyhow::bail!("No active kid session");
        };

        session.completed = true;
        self.streak += 1;
        if self.streak > self.longest_streak {
            self.longest_streak = self.streak;
        }
        self.total_homework_minutes += session.target_duration.num_minutes() as u64;

        let xp = session.target_duration.num_minutes() as u32 * XP_PER_MINUTE;
        let level_up = self.award_xp(xp);
        let new_badges = self.check_badges();

        self.gamification.longest_streak = self.longest_streak;
        self.save_stats().await?;

        Ok(KidReward {
            child_name: session.child_name.clone(),
            reward_type: RewardType::ScreenTime(session.target_duration),
            message: format!(
                "Excellent work, {}! You earned {} minutes of screen time. Streak: {} days!",
                session.child_name,
                session.target_duration.num_minutes(),
                self.streak
            ),
            streak: self.streak,
            level_up,
            new_badges,
        })
    }

    pub fn award_xp(&mut self, amount: u32) -> Option<u32> {
        self.gamification.xp += amount;
        let new_level = self.gamification.xp / XP_PER_LEVEL + 1;
        if new_level > self.gamification.level {
            let old = self.gamification.level;
            self.gamification.level = new_level;
            return Some(new_level - old);
        }
        None
    }

    pub fn check_badges(&mut self) -> Vec<String> {
        let mut earned = Vec::new();
        if self.streak >= 3 && !self.gamification.badges.contains(&"3-day streak".to_string()) {
            self.gamification.badges.push("3-day streak".to_string());
            earned.push("3-day streak".to_string());
        }
        if self.streak >= 7 && !self.gamification.badges.contains(&"Week warrior".to_string()) {
            self.gamification.badges.push("Week warrior".to_string());
            earned.push("Week warrior".to_string());
        }
        if self.total_homework_minutes >= 600
            && !self
                .gamification
                .badges
                .contains(&"10 hours studied".to_string())
        {
            self.gamification
                .badges
                .push("10 hours studied".to_string());
            earned.push("10 hours studied".to_string());
        }
        earned
    }

    pub async fn get_stats(&self, child_name: &str) -> Result<KidStats> {
        Ok(KidStats {
            child_name: child_name.to_string(),
            current_streak: self.streak,
            longest_streak: self.longest_streak,
            total_homework_hours: self.total_homework_minutes as f32 / 60.0,
            total_rewards_earned: self.streak,
            subjects: vec![],
            gamification: self.gamification.clone(),
        })
    }

    async fn load_stats(&mut self) -> Result<()> {
        let path = self.data_dir.join("kid_stats.json");
        if !path.exists() {
            return Ok(());
        }
        let json = tokio::fs::read_to_string(path).await?;
        if let Ok(stats) = serde_json::from_str::<KidPersistedStats>(&json) {
            self.streak = stats.streak;
            self.longest_streak = stats.longest_streak;
            self.total_homework_minutes = stats.total_homework_minutes;
            self.gamification = stats.gamification;
        }
        Ok(())
    }

    async fn save_stats(&self) -> Result<()> {
        let path = self.data_dir.join("kid_stats.json");
        let stats = KidPersistedStats {
            streak: self.streak,
            longest_streak: self.longest_streak,
            total_homework_minutes: self.total_homework_minutes,
            gamification: self.gamification.clone(),
        };
        let json = serde_json::to_string_pretty(&stats)?;
        tokio::fs::write(path, json).await?;
        Ok(())
    }
}

impl EnvironmentController {
    pub async fn block_all_apps_except_homework(&mut self, allowed: &[String]) -> Result<()> {
        self.block_all_apps_except(allowed).await
    }
}

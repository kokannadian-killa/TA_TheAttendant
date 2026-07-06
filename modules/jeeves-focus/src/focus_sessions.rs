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
//! Focus Sessions — Time tracking with pause/resume and productivity analytics.

use std::collections::VecDeque;
use std::path::PathBuf;

use anyhow::Result;
use chrono::{DateTime, Duration, NaiveDate, Utc};
use serde::{Deserialize, Serialize};

use crate::{FocusStats, SessionSummary, WorkContext};

pub struct SessionManager {
    data_dir: PathBuf,
    current_session: Option<ActiveSession>,
    history: VecDeque<CompletedSession>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SessionPhase {
    Active,
    Paused,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActiveSession {
    pub start_time: DateTime<Utc>,
    pub context: WorkContext,
    pub flow_samples: Vec<f32>,
    pub apps_used: Vec<String>,
    pub interrupt_count: u32,
    pub phase: SessionPhase,
    pub paused_at: Option<DateTime<Utc>>,
    pub total_paused: Duration,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompletedSession {
    pub start_time: DateTime<Utc>,
    pub end_time: DateTime<Utc>,
    pub duration_seconds: i64,
    pub project_tag: Option<String>,
    pub flow_score_avg: f32,
    pub interrupt_count: u32,
    pub apps_used: Vec<String>,
    pub was_completed: bool,
    pub was_paused: bool,
}

impl SessionManager {
    pub async fn new(data_dir: PathBuf) -> Result<Self> {
        std::fs::create_dir_all(&data_dir)?;
        let mut manager = Self {
            data_dir,
            current_session: None,
            history: VecDeque::with_capacity(1000),
        };
        manager.load_history().await?;
        Ok(manager)
    }

    pub fn is_active(&self) -> bool {
        self.current_session.is_some()
    }

    pub fn is_paused(&self) -> bool {
        self.current_session
            .as_ref()
            .is_some_and(|s| s.phase == SessionPhase::Paused)
    }

    pub fn elapsed(&self) -> Duration {
        self.current_session
            .as_ref()
            .map(|s| s.elapsed())
            .unwrap_or_else(Duration::zero)
    }

    pub async fn start_session(&mut self, context: &WorkContext) -> Result<()> {
        self.current_session = Some(ActiveSession {
            start_time: Utc::now(),
            context: context.clone(),
            flow_samples: Vec::new(),
            apps_used: vec![context.current_app.clone()],
            interrupt_count: 0,
            phase: SessionPhase::Active,
            paused_at: None,
            total_paused: Duration::zero(),
        });

        tracing::info!("Focus session started: {:?}", context.project_tag);
        Ok(())
    }

    pub async fn pause_session(&mut self) -> Result<bool> {
        let Some(session) = self.current_session.as_mut() else {
            return Ok(false);
        };
        if session.phase == SessionPhase::Paused {
            return Ok(false);
        }
        session.phase = SessionPhase::Paused;
        session.paused_at = Some(Utc::now());
        tracing::info!("Focus session paused");
        Ok(true)
    }

    pub async fn resume_session(&mut self) -> Result<bool> {
        let Some(session) = self.current_session.as_mut() else {
            return Ok(false);
        };
        if session.phase != SessionPhase::Paused {
            return Ok(false);
        }
        if let Some(paused_at) = session.paused_at.take() {
            session.total_paused += Utc::now() - paused_at;
        }
        session.phase = SessionPhase::Active;
        tracing::info!("Focus session resumed");
        Ok(true)
    }

    pub async fn record_flow_sample(&mut self, score: f32) -> Result<()> {
        if let Some(session) = self.current_session.as_mut() {
            if session.phase == SessionPhase::Active {
                session.flow_samples.push(score);
            }
        }
        Ok(())
    }

    pub async fn record_app(&mut self, app: &str) -> Result<()> {
        if let Some(session) = self.current_session.as_mut() {
            if !session.apps_used.iter().any(|a| a == app) {
                session.apps_used.push(app.to_string());
            }
        }
        Ok(())
    }

    pub async fn record_interrupt(&mut self) -> Result<()> {
        if let Some(session) = self.current_session.as_mut() {
            session.interrupt_count += 1;
        }
        Ok(())
    }

    pub async fn end_session(&mut self, completed: bool) -> Result<SessionSummary> {
        if let Some(session) = self.current_session.take() {
            let end_time = Utc::now();
            let duration = session.elapsed_at(end_time);

            let flow_avg = if session.flow_samples.is_empty() {
                0.0
            } else {
                session.flow_samples.iter().sum::<f32>() / session.flow_samples.len() as f32
            };

            let completed_record = CompletedSession {
                start_time: session.start_time,
                end_time,
                duration_seconds: duration.num_seconds(),
                project_tag: session.context.project_tag.clone(),
                flow_score_avg: flow_avg,
                interrupt_count: session.interrupt_count,
                apps_used: session.apps_used.clone(),
                was_completed: completed,
                was_paused: session.total_paused > Duration::zero(),
            };

            self.history.push_back(completed_record);
            if self.history.len() > 1000 {
                self.history.pop_front();
            }

            self.save_history().await?;

            return Ok(SessionSummary {
                duration,
                flow_score_avg: flow_avg,
                interrupt_count: session.interrupt_count,
                apps_used: session.apps_used,
                productivity_rating: flow_avg
                    * (1.0 - (session.interrupt_count as f32 * 0.05)).clamp(0.0, 1.0),
            });
        }

        Ok(SessionSummary::default())
    }

    pub async fn get_statistics(&self) -> Result<FocusStats> {
        let week_ago = Utc::now() - Duration::days(7);
        let mut total_seconds = 0i64;
        let mut flow_sum = 0.0;
        let mut flow_count = 0u32;
        let mut interrupt_sum = 0u32;
        let mut daily_focus: std::collections::HashMap<NaiveDate, i64> =
            std::collections::HashMap::new();

        for session in &self.history {
            if session.start_time < week_ago {
                continue;
            }
            total_seconds += session.duration_seconds;
            flow_sum += session.flow_score_avg;
            flow_count += 1;
            interrupt_sum += session.interrupt_count;

            let date = session.start_time.date_naive();
            *daily_focus.entry(date).or_insert(0) += session.duration_seconds;
        }

        let avg_flow = if flow_count > 0 {
            flow_sum / flow_count as f32
        } else {
            0.0
        };
        let total_hours = total_seconds as f32 / 3600.0;

        let best_day = daily_focus
            .iter()
            .max_by_key(|(_, seconds)| *seconds)
            .map(|(date, _)| date.to_string())
            .unwrap_or_else(|| "None".to_string());

        let mut streak = 0u32;
        let mut check_date = Utc::now().date_naive();
        loop {
            if daily_focus.contains_key(&check_date) {
                streak += 1;
                check_date = check_date.pred_opt().unwrap_or(check_date);
            } else if streak == 0 {
                check_date = check_date.pred_opt().unwrap_or(check_date);
                if daily_focus.contains_key(&check_date) {
                    continue;
                }
                break;
            } else {
                break;
            }
        }

        Ok(FocusStats {
            total_focus_hours_this_week: total_hours,
            avg_flow_score: avg_flow,
            avg_interrupts_per_hour: if total_hours > 0.0 {
                interrupt_sum as f32 / total_hours
            } else {
                0.0
            },
            best_focus_day: best_day,
            current_streak_days: streak,
        })
    }

    async fn load_history(&mut self) -> Result<()> {
        let path = self.data_dir.join("sessions.json");
        if !path.exists() {
            return Ok(());
        }
        let json = tokio::fs::read_to_string(path).await?;
        let sessions: Vec<CompletedSession> = serde_json::from_str(&json).unwrap_or_default();
        self.history = sessions.into();
        Ok(())
    }

    async fn save_history(&self) -> Result<()> {
        let path = self.data_dir.join("sessions.json");
        let json = serde_json::to_string_pretty(&self.history.iter().collect::<Vec<_>>())?;
        tokio::fs::write(path, json).await?;
        Ok(())
    }
}

impl ActiveSession {
    fn elapsed(&self) -> Duration {
        self.elapsed_at(Utc::now())
    }

    fn elapsed_at(&self, now: DateTime<Utc>) -> Duration {
        let mut elapsed = now - self.start_time - self.total_paused;
        if self.phase == SessionPhase::Paused {
            if let Some(paused_at) = self.paused_at {
                elapsed -= now - paused_at;
            }
        }
        elapsed.max(Duration::zero())
    }
}

impl Default for SessionSummary {
    fn default() -> Self {
        Self {
            duration: Duration::zero(),
            flow_score_avg: 0.0,
            interrupt_count: 0,
            apps_used: vec![],
            productivity_rating: 0.0,
        }
    }
}

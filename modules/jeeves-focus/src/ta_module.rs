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
use anyhow::Result;
use async_trait::async_trait;
use chrono::Duration;
use serde::Deserialize;
use serde_json::json;
use ta_core::{ModuleAction, TAModule, TAResponse, UserEvent, VoiceTrigger};

use crate::{ActivityInput, FocusAction, JeevesFocus, WorkContext};

#[derive(Debug, Deserialize)]
struct ModuleCommand {
    command: String,
    #[serde(default)]
    project: Option<String>,
    #[serde(default)]
    child_name: Option<String>,
    #[serde(default)]
    duration_minutes: Option<i64>,
    #[serde(default)]
    input: Option<ActivityInput>,
}

#[async_trait]
impl TAModule for JeevesFocus {
    fn id(&self) -> &str {
        "jeeves-focus"
    }

    fn name(&self) -> &str {
        "Jeeves Focus"
    }

    fn is_licensed(&self) -> bool {
        true
    }

    async fn handle_event(&self, event: &UserEvent) -> Result<Option<TAResponse>> {
        match event {
            UserEvent::TextQuery { text, .. } => self.handle_voice_text(text).await,
            UserEvent::ModuleCommand { module_id, payload } if module_id == self.id() => {
                self.handle_module_command(payload).await
            }
            _ => Ok(None),
        }
    }

    async fn daily_tick(&self) -> Result<Vec<ModuleAction>> {
        let mut actions = Vec::new();

        let focus_action = self.tick().await?;
        if let Some(module_action) = focus_action_to_module_action(focus_action) {
            actions.push(module_action);
        }

        let mut recovery = self.recovery.write().await;
        if recovery.is_in_recovery() && recovery.should_remind() {
            let message = recovery.recovery_message();
            drop(recovery);
            actions.push(ModuleAction::new(
                self.id(),
                "recovery_reminder",
                json!({ "message": message }),
            ));
        }

        Ok(actions)
    }

    fn voice_triggers(&self) -> Vec<VoiceTrigger> {
        vec![
            VoiceTrigger::new("Jeeves, focus mode")
                .with_description("Activate focus mode and block distractions"),
            VoiceTrigger::new("Jeeves, end focus")
                .with_description("End the current focus session"),
            VoiceTrigger::new("Jeeves, pause focus")
                .with_description("Pause the current focus session"),
        ]
    }
}

impl JeevesFocus {
    async fn handle_voice_text(&self, text: &str) -> Result<Option<TAResponse>> {
        let lower = text.to_lowercase();

        if matches_focus_activation(&lower) {
            let action = self.activate_focus(None).await?;
            return Ok(Some(action_to_response(action)));
        }

        if matches_focus_deactivation(&lower) {
            let action = self.deactivate(true).await?;
            return Ok(Some(action_to_response(action)));
        }

        if matches_focus_pause(&lower) {
            let action = self.pause_focus().await?;
            return Ok(Some(action_to_response(action)));
        }

        if matches_focus_resume(&lower) {
            let action = self.resume_focus().await?;
            return Ok(Some(action_to_response(action)));
        }

        if matches_kid_mode(&lower) {
            let action = self
                .activate_kid_mode("student".to_string(), Duration::minutes(30))
                .await?;
            return Ok(Some(action_to_response(action)));
        }

        Ok(None)
    }

    async fn handle_module_command(&self, payload: &serde_json::Value) -> Result<Option<TAResponse>> {
        let cmd: ModuleCommand = serde_json::from_value(payload.clone())?;

        let action = match cmd.command.as_str() {
            "activate" => {
                let context = cmd.project.map(WorkContext::new);
                self.activate_focus(context).await?
            }
            "deactivate" | "stop" => self.deactivate(true).await?,
            "pause" => self.pause_focus().await?,
            "resume" => self.resume_focus().await?,
            "ingest_activity" => {
                if let Some(input) = cmd.input {
                    self.ingest_activity(input).await?;
                    FocusAction::Nothing
                } else {
                    return Ok(Some(TAResponse::Brief {
                        text: "Missing input payload for ingest_activity.".to_string(),
                    }));
                }
            }
            "activate_kid_mode" => {
                let name = cmd
                    .child_name
                    .unwrap_or_else(|| "student".to_string());
                let mins = cmd.duration_minutes.unwrap_or(30);
                self.activate_kid_mode(name, Duration::minutes(mins))
                    .await?
            }
            "meeting_ended" => self.meeting_ended().await?,
            "stats" => {
                let stats = self.get_stats().await?;
                return Ok(Some(TAResponse::Brief {
                    text: format!(
                        "This week: {:.1}h focus, avg flow {:.0}%, {}-day streak.",
                        stats.total_focus_hours_this_week,
                        stats.avg_flow_score * 100.0,
                        stats.current_streak_days
                    ),
                }));
            }
            other => {
                return Ok(Some(TAResponse::Brief {
                    text: format!("Unknown jeeves-focus command: {other}"),
                }));
            }
        };

        Ok(Some(action_to_response(action)))
    }
}

fn matches_focus_activation(lower: &str) -> bool {
    lower.contains("focus mode") || lower.contains("start focus")
}

fn matches_focus_deactivation(lower: &str) -> bool {
    lower.contains("end focus") || lower.contains("stop focus")
}

fn matches_focus_pause(lower: &str) -> bool {
    lower.contains("pause focus")
}

fn matches_focus_resume(lower: &str) -> bool {
    lower.contains("resume focus")
}

fn matches_kid_mode(lower: &str) -> bool {
    lower.contains("kid mode") || lower.contains("homework mode")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_focus_voice_phrases() {
        assert!(matches_focus_activation("jeeves, focus mode"));
        assert!(matches_focus_deactivation("end focus now"));
        assert!(matches_focus_pause("pause focus please"));
        assert!(matches_focus_resume("resume focus"));
        assert!(matches_kid_mode("start kid mode"));
        assert!(!matches_focus_activation("open the silo"));
    }
}

fn action_to_response(action: crate::FocusAction) -> TAResponse {
    match action {
        crate::FocusAction::FocusActivated {
            duration,
            project,
        } => TAResponse::Brief {
            text: format!(
                "Focus mode activated, sir. {} minutes on {}.",
                duration.num_minutes(),
                project.unwrap_or_else(|| "your task".to_string())
            ),
        },
        crate::FocusAction::FocusDeactivated { summary } => TAResponse::Brief {
            text: format!(
                "Session complete, sir. {} minutes logged at {:.0}% flow.",
                summary.duration.num_minutes(),
                summary.flow_score_avg * 100.0
            ),
        },
        crate::FocusAction::FocusPaused => TAResponse::Brief {
            text: "Focus session paused, sir.".to_string(),
        },
        crate::FocusAction::FocusResumed => TAResponse::Brief {
            text: "Focus session resumed, sir.".to_string(),
        },
        crate::FocusAction::GentlyRedirect { reason, suggestion } => TAResponse::Brief {
            text: format!("{reason} {suggestion}"),
        },
        crate::FocusAction::ForceBreak { reason, .. } => TAResponse::Brief { text: reason },
        crate::FocusAction::MeetingRecovery { reason, .. } => TAResponse::Brief { text: reason },
        crate::FocusAction::RecoveryComplete => TAResponse::Brief {
            text: "Recovery complete, sir. You may resume work.".to_string(),
        },
        crate::FocusAction::RecoveryReminder { message } => TAResponse::Brief { text: message },
        crate::FocusAction::KidModeActivated { duration, reward } => TAResponse::Brief {
            text: format!(
                "Homework mode on. {} minutes required. Reward: {reward}",
                duration.num_minutes()
            ),
        },
        crate::FocusAction::KidHomeworkComplete { reward } => TAResponse::Brief {
            text: reward.message,
        },
        crate::FocusAction::DistractionBlocked { app_name } => TAResponse::Brief {
            text: format!("Blocked distraction: {app_name}, sir."),
        },
        crate::FocusAction::MaintainFocus => TAResponse::Brief {
            text: "Excellent focus, sir. Maintain this rhythm.".to_string(),
        },
        crate::FocusAction::KidProgress { progress } => TAResponse::Brief {
            text: format!(
                "{} is {:.0}% through homework.",
                progress.child_name, progress.percent_complete
            ),
        },
        crate::FocusAction::FlowStateChanged { new_state } => TAResponse::Brief {
            text: format!("Flow state: {new_state:?}"),
        },
        crate::FocusAction::Nothing => TAResponse::Ack,
    }
}

fn focus_action_to_module_action(action: crate::FocusAction) -> Option<ModuleAction> {
    match action {
        crate::FocusAction::FocusActivated {
            duration,
            project,
        } => Some(ModuleAction::new(
            "jeeves-focus",
            "focus_activated",
            json!({
                "duration_minutes": duration.num_minutes(),
                "project": project,
            }),
        )),
        crate::FocusAction::FocusDeactivated { summary } => Some(ModuleAction::new(
            "jeeves-focus",
            "focus_deactivated",
            json!({
                "duration_minutes": summary.duration.num_minutes(),
                "flow_score_avg": summary.flow_score_avg,
                "interrupt_count": summary.interrupt_count,
            }),
        )),
        crate::FocusAction::GentlyRedirect { reason, suggestion } => Some(ModuleAction::new(
            "jeeves-focus",
            "gently_redirect",
            json!({ "reason": reason, "suggestion": suggestion }),
        )),
        crate::FocusAction::ForceBreak {
            reason,
            break_duration,
        } => Some(ModuleAction::new(
            "jeeves-focus",
            "force_break",
            json!({
                "reason": reason,
                "break_minutes": break_duration.num_minutes(),
            }),
        )),
        crate::FocusAction::RecoveryComplete => Some(ModuleAction::new(
            "jeeves-focus",
            "recovery_complete",
            json!({}),
        )),
        crate::FocusAction::DistractionBlocked { app_name } => Some(ModuleAction::new(
            "jeeves-focus",
            "distraction_blocked",
            json!({ "app_name": app_name }),
        )),
        crate::FocusAction::KidHomeworkComplete { reward } => Some(ModuleAction::new(
            "jeeves-focus",
            "kid_homework_complete",
            json!({
                "child_name": reward.child_name,
                "streak": reward.streak,
                "new_badges": reward.new_badges,
            }),
        )),
        _ => None,
    }
}

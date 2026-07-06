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
use ta_core::{ModuleAction, TAModule, TAResponse, UserEvent, VoiceTrigger};

use crate::{dead_mans_switch::SwitchStatus, JeevesAction, JeevesExecutor};

const CHECK_IN_PHRASE: &str = "jeeves, check in";

fn text_matches_check_in(text: &str) -> bool {
    text.to_lowercase().contains(CHECK_IN_PHRASE)
}

fn action_to_module_actions(executor: &JeevesExecutor, action: JeevesAction) -> Vec<ModuleAction> {
    let module_id = executor.id().to_string();
    match action {
        JeevesAction::Nothing => vec![],
        JeevesAction::SendWarningToHeirs { days_missed } => {
            vec![ModuleAction::new(
                &module_id,
                "send_warning_to_heirs",
                serde_json::json!({ "days_missed": days_missed }),
            )]
        }
        JeevesAction::BeginEstateExecution {
            heir_count,
            tasks_pending,
        } => {
            vec![ModuleAction::new(
                &module_id,
                "begin_estate_execution",
                serde_json::json!({
                    "heir_count": heir_count,
                    "tasks_pending": tasks_pending,
                }),
            )]
        }
        JeevesAction::ExecuteTask { task } => {
            vec![ModuleAction::new(
                &module_id,
                "execute_estate_task",
                serde_json::json!({ "task": format!("{task:?}") }),
            )]
        }
        JeevesAction::EstateExecutionComplete => {
            vec![ModuleAction::new(
                &module_id,
                "estate_execution_complete",
                serde_json::json!({}),
            )]
        }
        JeevesAction::RequireManualConfirmation { reason } => {
            vec![ModuleAction::new(
                &module_id,
                "require_manual_confirmation",
                serde_json::json!({ "reason": reason }),
            )]
        }
    }
}

#[async_trait]
impl TAModule for JeevesExecutor {
    fn id(&self) -> &str {
        "jeeves-executor"
    }

    fn name(&self) -> &str {
        "Jeeves Executor"
    }

    fn is_licensed(&self) -> bool {
        true
    }

    async fn handle_event(&self, event: &UserEvent) -> Result<Option<TAResponse>> {
        match event {
            UserEvent::TextQuery { text, .. } if text_matches_check_in(text) => {
                self.check_in().await?;
                Ok(Some(TAResponse::Brief {
                    text: "Very good. Your check-in has been recorded, and the dead man's switch has been reset. I shall continue my watch.".to_string(),
                }))
            }
            UserEvent::ModuleCommand { module_id, payload }
                if module_id == "jeeves-executor" =>
            {
                let command = payload
                    .get("command")
                    .and_then(|v| v.as_str())
                    .unwrap_or_default();
                match command {
                    "check_in" => {
                        self.check_in().await?;
                        Ok(Some(TAResponse::Brief {
                            text: "Check-in recorded. The dead man's switch is reset.".to_string(),
                        }))
                    }
                    _ => Ok(None),
                }
            }
            _ => Ok(None),
        }
    }

    async fn daily_tick(&self) -> Result<Vec<ModuleAction>> {
        let action = self.daily_check().await?;
        Ok(action_to_module_actions(self, action))
    }

    fn voice_triggers(&self) -> Vec<VoiceTrigger> {
        vec![VoiceTrigger::new("Jeeves, check in").with_description(
            "Record a living check-in and reset the dead man's switch",
        )]
    }
}

impl JeevesExecutor {
    pub fn status_summary(&self) -> SwitchStatus {
        self.switch_status()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_check_in_phrase() {
        assert!(text_matches_check_in("Jeeves, check in"));
        assert!(text_matches_check_in("jeeves, check in please"));
        assert!(!text_matches_check_in("Jeeves, focus mode"));
    }
}

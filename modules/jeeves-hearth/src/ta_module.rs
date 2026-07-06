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
use chrono::Utc;
use ta_avatar::Emotion;
use ta_core::{ModuleAction, TAModule, TAResponse, UserEvent, VoiceTrigger};

use crate::{FamilyMember, HearthConfig, InterviewFrequency, ExportQuality, JeevesHearth, PrivacyLevel};

#[async_trait]
impl TAModule for JeevesHearth {
    fn id(&self) -> &str {
        "jeeves-hearth"
    }

    fn name(&self) -> &str {
        "Jeeves Hearth"
    }

    fn is_licensed(&self) -> bool {
        true
    }

    async fn handle_event(&self, event: &UserEvent) -> Result<Option<TAResponse>> {
        match event {
            UserEvent::TextQuery { text, .. } if matches_interview_trigger(text) => {
                return self.handle_start_interview(None).await;
            }
            UserEvent::ModuleCommand { payload, .. } => {
                if payload.get("action").and_then(|v| v.as_str()) == Some("start_interview") {
                    let topic = payload
                        .get("topic")
                        .and_then(|v| v.as_str())
                        .map(str::to_string);
                    return self.handle_start_interview(topic).await;
                }
            }
            _ => {}
        }
        Ok(None)
    }

    async fn daily_tick(&self) -> Result<Vec<ModuleAction>> {
        let unlocked = self.check_time_capsules().await?;
        if unlocked.is_empty() {
            return Ok(vec![]);
        }

        Ok(unlocked
            .into_iter()
            .map(|capsule| {
                ModuleAction::new(
                    "jeeves-hearth",
                    "time_capsule_unlocked",
                    serde_json::json!({
                        "capsule_id": capsule.capsule_id,
                        "creator_name": capsule.creator_name,
                        "unlock_date": capsule.unlock_date,
                    }),
                )
            })
            .collect())
    }

    fn voice_triggers(&self) -> Vec<VoiceTrigger> {
        vec![VoiceTrigger::new("Jeeves, start family interview").with_description(
            "Begin a guided family interview session with warm, patient questions",
        )]
    }
}

impl JeevesHearth {
    async fn handle_start_interview(&self, topic: Option<String>) -> Result<Option<TAResponse>> {
        let member = default_interview_member(&self.config);
        let session = self.start_interview(member.clone(), topic.clone()).await?;
        let question = self.ask_next_question(&session.session_id).await?;

        let mut timeline = self.timeline.write().await;
        timeline
            .add_interview_event(
                &member.member_id,
                &member.name,
                Utc::now().date_naive(),
                &session.session_id,
            )
            .await?;
        drop(timeline);

        let response_text = format!(
            "Every story matters. Let's save yours, {}.\n\n{}\n\nTake your time — pauses are welcome.",
            member.name, question.text
        );

        Ok(Some(TAResponse::Full {
            text: response_text,
            audio: vec![],
            avatar_state: vec![],
            emotion: Emotion::Happy,
            gamification_update: None,
        }))
    }
}

fn default_interview_member(config: &HearthConfig) -> FamilyMember {
    FamilyMember {
        member_id: config.owner_id.clone(),
        name: config.family_name.clone(),
        relationship: "Self".into(),
        birth_date: None,
        death_date: None,
        bio: String::new(),
        interview_count: 0,
        photo_count: 0,
        recipe_count: 0,
        voice_samples: vec![],
        is_living: true,
        privacy_level: PrivacyLevel::FamilyOnly,
    }
}

fn matches_interview_trigger(text: &str) -> bool {
    text.to_lowercase().contains("start family interview")
}

/// Default hearth configuration for bootstrapping the module.
pub fn default_hearth_config(family_name: impl Into<String>, owner_id: impl Into<String>) -> HearthConfig {
    HearthConfig {
        family_name: family_name.into(),
        owner_id: owner_id.into(),
        interview_frequency: InterviewFrequency::Monthly,
        auto_prompt_enabled: true,
        photo_scan_path: None,
        recipe_scan_path: None,
        export_quality: ExportQuality::Standard,
        voice_clone_enabled: false,
        time_capsule_enabled: true,
        share_with_family: true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_interview_voice_phrase() {
        assert!(matches_interview_trigger("Jeeves, start family interview"));
        assert!(!matches_interview_trigger("Jeeves, focus mode"));
    }
}

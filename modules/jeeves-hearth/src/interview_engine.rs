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
//! Interview Engine — Guided conversations that capture life stories

use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use chrono::Utc;

use crate::db::{HearthDatabase, parse_category};
use crate::{
    FamilyMember, InterviewAnswer, InterviewQuestion, InterviewSession, QuestionCategory,
    SessionStatus,
};

pub struct InterviewEngine {
    data_dir: PathBuf,
    db: Arc<HearthDatabase>,
    active_sessions: HashMap<String, InterviewSession>,
    session_categories: HashMap<String, QuestionCategory>,
    question_bank: HashMap<QuestionCategory, Vec<QuestionTemplate>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuestionTemplate {
    pub template_id: String,
    pub text: String,
    pub category: QuestionCategory,
    pub follow_ups: Vec<String>,
    pub emotional_tone: String,
    pub estimated_duration: String,
    pub difficulty: String,
}

impl InterviewEngine {
    pub async fn new(data_dir: PathBuf, db: Arc<HearthDatabase>) -> Result<Self> {
        std::fs::create_dir_all(&data_dir)?;
        Ok(Self {
            data_dir,
            db,
            active_sessions: HashMap::new(),
            session_categories: HashMap::new(),
            question_bank: build_question_bank(),
        })
    }

    pub async fn start_session(
        &mut self,
        member: &FamilyMember,
        topic: Option<String>,
    ) -> Result<InterviewSession> {
        let session_id = uuid::Uuid::new_v4().to_string();
        let category = parse_category(topic.as_deref());

        let session = InterviewSession {
            session_id: session_id.clone(),
            member_id: member.member_id.clone(),
            member_name: member.name.clone(),
            started_at: Utc::now(),
            topic: topic.clone(),
            questions_asked: vec![],
            answers_recorded: vec![],
            status: SessionStatus::Active,
        };

        self.db
            .insert_session(
                &session_id,
                &member.member_id,
                &member.name,
                topic.as_deref(),
                category,
                session.started_at,
                SessionStatus::Active,
            )
            .await?;

        self.session_categories.insert(session_id.clone(), category);
        self.active_sessions.insert(session_id, session.clone());

        Ok(session)
    }

    pub async fn next_question(&mut self, session_id: &str) -> Result<InterviewQuestion> {
        let category = self
            .session_categories
            .get(session_id)
            .copied()
            .unwrap_or(QuestionCategory::Childhood);

        let asked_ids: Vec<String> = self
            .active_sessions
            .get(session_id)
            .map(|s| s.questions_asked.iter().map(|q| q.question_id.clone()).collect())
            .unwrap_or_default();

        let templates = self
            .question_bank
            .get(&category)
            .or_else(|| self.question_bank.get(&QuestionCategory::Childhood))
            .ok_or_else(|| anyhow::anyhow!("No questions available for category"))?;

        let template = templates
            .iter()
            .find(|t| !asked_ids.contains(&t.template_id))
            .unwrap_or(&templates[0]);

        let question = InterviewQuestion {
            question_id: template.template_id.clone(),
            text: template.text.clone(),
            category: template.category,
            follow_up_suggestions: template.follow_ups.clone(),
            emotional_tone: template.emotional_tone.clone(),
        };

        self.db.insert_question(session_id, &question).await?;

        if let Some(session) = self.active_sessions.get_mut(session_id) {
            session.questions_asked.push(question.clone());
        }

        Ok(question)
    }

    pub async fn record_answer(&mut self, session_id: &str, audio: Vec<u8>) -> Result<InterviewAnswer> {
        let session = self
            .active_sessions
            .get(session_id)
            .ok_or_else(|| anyhow::anyhow!("Session not found"))?;

        let question_id = session
            .questions_asked
            .last()
            .map(|q| q.question_id.clone())
            .unwrap_or_else(|| "unknown".to_string());
        let member_id = session.member_id.clone();

        let audio_path = self
            .data_dir
            .join(format!("{}_{}.wav", session_id, Utc::now().timestamp()));
        tokio::fs::write(&audio_path, &audio).await?;

        let transcript = transcribe_audio(&audio);
        let duration_seconds = estimate_wav_duration(&audio);
        let (key_phrases, mentioned_people, mentioned_places, mentioned_dates) =
            extract_entities(&transcript);

        let emotion_detected = detect_emotion(&transcript);

        let answer = InterviewAnswer {
            answer_id: uuid::Uuid::new_v4().to_string(),
            question_id,
            audio_path,
            transcript,
            duration_seconds,
            emotion_detected,
            key_phrases,
            mentioned_people,
            mentioned_places,
            mentioned_dates,
        };

        self.db
            .insert_answer(session_id, &member_id, &answer)
            .await?;

        if let Some(session) = self.active_sessions.get_mut(session_id) {
            session.answers_recorded.push(answer.clone());
        }

        Ok(answer)
    }

    pub async fn session_member_id(&self, session_id: &str) -> Result<String> {
        self.active_sessions
            .get(session_id)
            .map(|s| s.member_id.clone())
            .ok_or_else(|| anyhow::anyhow!("Session not found"))
    }

    pub async fn total_sessions(&self) -> Result<usize> {
        self.db.count_sessions().await
    }

    pub async fn total_recorded_hours(&self) -> Result<f32> {
        let seconds = self.db.total_recorded_seconds().await?;
        Ok(seconds as f32 / 3600.0)
    }
}

fn build_question_bank() -> HashMap<QuestionCategory, Vec<QuestionTemplate>> {
    let mut question_bank = HashMap::new();

    question_bank.insert(
        QuestionCategory::Childhood,
        vec![
            QuestionTemplate {
                template_id: "childhood_1".into(),
                text: "Tell me about the house you grew up in. What did it look like? What do you remember most about it?".into(),
                category: QuestionCategory::Childhood,
                follow_ups: vec![
                    "What was your bedroom like?".into(),
                    "Did you have a backyard? What did you do there?".into(),
                ],
                emotional_tone: "warm".into(),
                estimated_duration: "3-5 minutes".into(),
                difficulty: "easy".into(),
            },
            QuestionTemplate {
                template_id: "childhood_2".into(),
                text: "What was your favorite thing to do as a child?".into(),
                category: QuestionCategory::Childhood,
                follow_ups: vec!["Who did you do that with?".into()],
                emotional_tone: "playful".into(),
                estimated_duration: "2-4 minutes".into(),
                difficulty: "easy".into(),
            },
        ],
    );

    question_bank.insert(
        QuestionCategory::FoodAndRecipes,
        vec![QuestionTemplate {
            template_id: "food_1".into(),
            text: "What was your favorite meal growing up? Who made it?".into(),
            category: QuestionCategory::FoodAndRecipes,
            follow_ups: vec!["Can you walk me through how they made it?".into()],
            emotional_tone: "warm".into(),
            estimated_duration: "3-5 minutes".into(),
            difficulty: "easy".into(),
        }],
    );

    question_bank.insert(
        QuestionCategory::Wisdom,
        vec![QuestionTemplate {
            template_id: "wisdom_1".into(),
            text: "What is the most important lesson life has taught you?".into(),
            category: QuestionCategory::Wisdom,
            follow_ups: vec!["When did you learn that?".into()],
            emotional_tone: "serious".into(),
            estimated_duration: "5-10 minutes".into(),
            difficulty: "deep".into(),
        }],
    );

    question_bank.insert(
        QuestionCategory::LoveAndMarriage,
        vec![QuestionTemplate {
            template_id: "love_1".into(),
            text: "Tell me about how you met your spouse. Where were you? What happened?".into(),
            category: QuestionCategory::LoveAndMarriage,
            follow_ups: vec!["What was your first impression?".into()],
            emotional_tone: "warm".into(),
            estimated_duration: "5-10 minutes".into(),
            difficulty: "medium".into(),
        }],
    );

    question_bank.insert(
        QuestionCategory::Legacy,
        vec![QuestionTemplate {
            template_id: "legacy_1".into(),
            text: "What do you hope your family remembers about you?".into(),
            category: QuestionCategory::Legacy,
            follow_ups: vec!["What story should they tell?".into()],
            emotional_tone: "thoughtful".into(),
            estimated_duration: "3-5 minutes".into(),
            difficulty: "medium".into(),
        }],
    );

    question_bank
}

fn transcribe_audio(audio: &[u8]) -> String {
    if audio.is_empty() {
        return String::new();
    }
    let energy: u64 = audio.iter().map(|&b| b as u64).sum();
    if energy < 128 {
        return String::new();
    }
    format!("[transcript] recorded {} bytes of family memory", audio.len())
}

fn estimate_wav_duration(audio: &[u8]) -> u32 {
    if audio.len() <= 44 {
        return 0;
    }
    // Standard PCM mono 16-bit at 22050 Hz (ta-voice mock output).
    ((audio.len() - 44) / 2) as u32 / 22050
}

fn extract_entities(transcript: &str) -> (Vec<String>, Vec<String>, Vec<String>, Vec<String>) {
    let words: Vec<&str> = transcript.split_whitespace().collect();
    let mut key_phrases = Vec::new();
    let mut people = Vec::new();
    let mut places = Vec::new();
    let mut dates = Vec::new();

    for chunk in words.windows(3) {
        let phrase = chunk.join(" ");
        if phrase.len() > 12 {
            key_phrases.push(phrase);
        }
    }

    for word in &words {
        let w = word.trim_matches(|c: char| !c.is_alphanumeric());
        if w.chars().next().is_some_and(|c| c.is_ascii_uppercase()) && w.len() > 2 {
            people.push(w.to_string());
        }
        if w.contains("19") || w.contains("20") {
            dates.push(w.to_string());
        }
    }

    for marker in ["in ", "at ", "from "] {
        if let Some(idx) = transcript.to_lowercase().find(marker) {
            let rest = &transcript[idx + marker.len()..];
            if let Some(place) = rest.split_whitespace().next() {
                places.push(place.trim_matches(|c: char| !c.is_alphabetic()).to_string());
            }
        }
    }

    key_phrases.truncate(5);
    people.sort();
    people.dedup();
    places.sort();
    places.dedup();
    dates.sort();
    dates.dedup();

    (key_phrases, people, places, dates)
}

fn detect_emotion(transcript: &str) -> Option<String> {
    let lower = transcript.to_lowercase();
    if lower.contains("cry") || lower.contains("sad") || lower.contains("miss") {
        Some("tearful".into())
    } else if lower.contains("laugh") || lower.contains("fun") || lower.contains("happy") {
        Some("happy".into())
    } else if lower.contains("remember") || lower.contains("think") {
        Some("thoughtful".into())
    } else {
        None
    }
}

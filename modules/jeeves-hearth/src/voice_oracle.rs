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
//! Voice Oracle — Retrieve recorded answers by topic

use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use crate::db::HearthDatabase;
use crate::{InterviewAnswer, OracleResponse};

pub struct VoiceOracle {
    data_dir: PathBuf,
    db: Arc<HearthDatabase>,
    knowledge_base: HashMap<String, Vec<KnowledgeEntry>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KnowledgeEntry {
    pub entry_id: String,
    pub question_type: String,
    pub transcript: String,
    pub audio_path: PathBuf,
    pub keywords: Vec<String>,
    pub sentiment: String,
}

impl VoiceOracle {
    pub async fn new(data_dir: PathBuf, db: Arc<HearthDatabase>) -> Result<Self> {
        std::fs::create_dir_all(&data_dir)?;
        let mut oracle = Self {
            data_dir,
            db,
            knowledge_base: HashMap::new(),
        };
        oracle.reload_from_db().await?;
        Ok(oracle)
    }

    async fn reload_from_db(&mut self) -> Result<()> {
        self.knowledge_base.clear();
        // Rebuild cache lazily per member on first ask; index_answer keeps it hot.
        Ok(())
    }

    pub async fn index_answer(&mut self, member_id: &str, answer: &InterviewAnswer) -> Result<()> {
        let keywords = build_keywords(&answer.transcript);
        let question_type = infer_topic(&answer.transcript);

        self.db
            .insert_oracle_entry(
                &answer.answer_id,
                member_id,
                &question_type,
                &answer.transcript,
                &answer.audio_path.to_string_lossy(),
                &serde_json::to_string(&keywords)?,
            )
            .await?;

        let entry = KnowledgeEntry {
            entry_id: answer.answer_id.clone(),
            question_type,
            transcript: answer.transcript.clone(),
            audio_path: answer.audio_path.clone(),
            keywords,
            sentiment: answer.emotion_detected.clone().unwrap_or_else(|| "neutral".into()),
        };

        self.knowledge_base
            .entry(member_id.to_string())
            .or_default()
            .push(entry);

        Ok(())
    }

    pub async fn ask(&mut self, member_id: &str, question: &str) -> Result<OracleResponse> {
        if !self.knowledge_base.contains_key(member_id) {
            let records = self.db.search_oracle_entries(member_id).await?;
            let entries = records
                .into_iter()
                .map(|r| KnowledgeEntry {
                    entry_id: r.entry_id,
                    question_type: r.question_type,
                    transcript: r.transcript,
                    audio_path: r.audio_path,
                    keywords: r.keywords,
                    sentiment: "neutral".into(),
                })
                .collect();
            self.knowledge_base.insert(member_id.to_string(), entries);
        }

        let entries = self
            .knowledge_base
            .get(member_id)
            .cloned()
            .unwrap_or_default();

        if let Some(entry) = find_best_match(&entries, question) {
            let audio = if entry.audio_path.exists() {
                Some(tokio::fs::read(&entry.audio_path).await?)
            } else {
                None
            };
            return Ok(OracleResponse {
                question: question.to_string(),
                answer_text: entry.transcript.clone(),
                answer_audio: audio,
                confidence: 0.9,
                source_interview: Some(entry.entry_id.clone()),
                is_synthesized: false,
            });
        }

        let synthesized = synthesize_answer(member_id, question, &entries);
        Ok(OracleResponse {
            question: question.to_string(),
            answer_text: synthesized,
            answer_audio: None,
            confidence: if entries.is_empty() { 0.2 } else { 0.55 },
            source_interview: None,
            is_synthesized: true,
        })
    }
}

fn find_best_match(entries: &[KnowledgeEntry], question: &str) -> Option<KnowledgeEntry> {
    let question_lower = question.to_lowercase();
    let keywords: Vec<String> = question_lower
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.len() > 2)
        .map(str::to_string)
        .collect();

    let topic = infer_topic(question);

    let mut best: Option<(usize, &KnowledgeEntry)> = None;
    for entry in entries {
        let mut score = 0;
        if entry.question_type == topic {
            score += 3;
        }
        score += entry
            .keywords
            .iter()
            .filter(|k| keywords.iter().any(|q| k.contains(q.as_str()) || q.contains(k.as_str())))
            .count();
        if entry.transcript.to_lowercase().contains(&question_lower) {
            score += 4;
        }
        if score > 0 && best.as_ref().map(|(s, _)| score > *s).unwrap_or(true) {
            best = Some((score, entry));
        }
    }

    best.filter(|(score, _)| *score >= 2).map(|(_, e)| e.clone())
}

fn build_keywords(transcript: &str) -> Vec<String> {
    transcript
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.len() > 3)
        .take(20)
        .map(str::to_string)
        .collect()
}

fn infer_topic(text: &str) -> String {
    let lower = text.to_lowercase();
    if lower.contains("child") || lower.contains("grow up") || lower.contains("school") {
        "childhood".into()
    } else if lower.contains("recipe") || lower.contains("food") || lower.contains("cook") {
        "food".into()
    } else if lower.contains("marry") || lower.contains("spouse") || lower.contains("love") {
        "love".into()
    } else if lower.contains("lesson") || lower.contains("advice") || lower.contains("wisdom") {
        "wisdom".into()
    } else if lower.contains("work") || lower.contains("job") || lower.contains("career") {
        "career".into()
    } else if lower.contains("remember") || lower.contains("legacy") {
        "legacy".into()
    } else {
        "memory".into()
    }
}

fn synthesize_answer(member_id: &str, question: &str, entries: &[KnowledgeEntry]) -> String {
    if entries.is_empty() {
        return format!(
            "I don't have recorded answers from {member_id} about that yet. \
             Try a family interview first — every story matters."
        );
    }

    let snippets: Vec<_> = entries.iter().take(3).map(|e| e.transcript.as_str()).collect();
    format!(
        "Based on what {} shared about {}, they might say: {}",
        member_id,
        infer_topic(question),
        snippets.join(" ")
    )
}

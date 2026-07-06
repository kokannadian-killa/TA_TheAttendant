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
//! Life Story Compiler — Auto-generate narrative from interviews

use anyhow::Result;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use crate::db::HearthDatabase;
use crate::{CompiledStory, StoryChapter};

pub struct StoryCompiler {
    data_dir: PathBuf,
    db: Arc<HearthDatabase>,
}

impl StoryCompiler {
    pub async fn new(data_dir: PathBuf, db: Arc<HearthDatabase>) -> Result<Self> {
        std::fs::create_dir_all(&data_dir)?;
        Ok(Self { data_dir, db })
    }

    pub async fn compile(&mut self, member_id: &str) -> Result<CompiledStory> {
        let answers = self.db.answers_for_member(member_id).await?;
        let member_name = self
            .db
            .member_name(member_id)
            .await?
            .unwrap_or_else(|| "Family Member".to_string());

        let chapters = self.organize_chronologically(&answers);
        let notable_quotes = answers
            .iter()
            .filter(|a| a.transcript.len() > 20)
            .take(5)
            .map(|a| format!("\"{}\"", truncate_quote(&a.transcript, 120)))
            .collect();

        let key_events = answers
            .iter()
            .flat_map(|a| a.transcript.split('.').map(str::trim).filter(|s| s.len() > 10))
            .take(8)
            .map(str::to_string)
            .collect();

        let total_word_count = chapters.iter().map(|c| c.content.split_whitespace().count()).sum();

        let story = CompiledStory {
            member_id: member_id.to_string(),
            member_name,
            chapters,
            total_word_count,
            key_events,
            notable_quotes,
        };

        let path = self.data_dir.join(format!("{member_id}.json"));
        tokio::fs::write(path, serde_json::to_string_pretty(&story)?).await?;

        let md_path = self.data_dir.join(format!("{member_id}.md"));
        tokio::fs::write(md_path, render_story_markdown(&story)).await?;

        Ok(story)
    }

    fn organize_chronologically(&self, answers: &[crate::db::StoredAnswer]) -> Vec<StoryChapter> {
        let chapter_order = [
            ("childhood", "Early Years"),
            ("family", "Family Roots"),
            ("food", "Food and Traditions"),
            ("love", "Love and Partnership"),
            ("career", "Building a Life"),
            ("travel", "Journeys"),
            ("wisdom", "Wisdom and Legacy"),
            ("legacy", "What Remains"),
        ];

        let mut grouped: HashMap<String, Vec<&crate::db::StoredAnswer>> = HashMap::new();
        for answer in answers {
            let key = if answer.category.is_empty() {
                "childhood".to_string()
            } else {
                answer.category.clone()
            };
            grouped.entry(key).or_default().push(answer);
        }

        let mut chapters = Vec::new();
        for (category, title) in chapter_order {
            let Some(entries) = grouped.remove(category) else {
                continue;
            };
            if entries.is_empty() {
                continue;
            }

            let mut content = String::new();
            let mut sources = Vec::new();
            let mut audio_clips = Vec::new();

            for entry in entries {
                sources.push(entry.session_id.clone());
                audio_clips.push(entry.audio_path.to_string_lossy().to_string());
                if !entry.question_text.is_empty() {
                    content.push_str(&format!("\n\n**Q: {}**\n", entry.question_text));
                }
                content.push_str(&entry.transcript);
            }

            if content.trim().is_empty() {
                continue;
            }

            let transition = generate_transition(title);
            content = format!("{transition}\n{content}");

            chapters.push(StoryChapter {
                title: title.to_string(),
                period: category_title_to_period(title),
                content: content.trim().to_string(),
                source_interviews: sources,
                photos: vec![],
                audio_clips,
            });
        }

        if chapters.is_empty() {
            chapters.push(StoryChapter {
                title: "Memories Yet to Come".into(),
                period: "Present".into(),
                content: "No interview transcripts recorded yet. Start a family interview to begin this life story.".into(),
                source_interviews: vec![],
                photos: vec![],
                audio_clips: vec![],
            });
        }

        chapters
    }
}

fn generate_transition(chapter_title: &str) -> String {
    match chapter_title {
        "Early Years" => "In the beginning, the story opens with childhood memories.".into(),
        "Wisdom and Legacy" => "Looking back across the years, a clearer picture emerges.".into(),
        _ => format!("This chapter explores {}.", chapter_title.to_lowercase()),
    }
}

fn category_title_to_period(title: &str) -> String {
    match title {
        "Early Years" => "Childhood".into(),
        "Building a Life" => "Adulthood".into(),
        "Wisdom and Legacy" | "What Remains" => "Later Years".into(),
        other => other.to_string(),
    }
}

fn truncate_quote(text: &str, max: usize) -> String {
    if text.len() <= max {
        text.to_string()
    } else {
        format!("{}...", &text[..max.saturating_sub(3)])
    }
}

fn render_story_markdown(story: &CompiledStory) -> String {
    let mut md = format!("# Life Story of {}\n\n", story.member_name);
    for chapter in &story.chapters {
        md.push_str(&format!("## {} ({})\n\n{}\n\n", chapter.title, chapter.period, chapter.content));
    }
    if !story.notable_quotes.is_empty() {
        md.push_str("## Notable Quotes\n\n");
        for quote in &story.notable_quotes {
            md.push_str(&format!("- {quote}\n"));
        }
    }
    md
}

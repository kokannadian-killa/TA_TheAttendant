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
//! Personality Engine — Sable, Spark, Vex, Griff
//! Loads system prompts from `~/.ta/personalities/` with role-aware presets.

use crate::FamilyRole;
use anyhow::{Context as AnyhowContext, Result};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use ta_avatar::Emotion;
use tokio::fs;

const GLOBAL_PERSONALITIES_DIR: &str = ".ta/personalities";

/// Built-in attendant presets (README personalities).
fn preset_prompt(attendant_name: &str, role: &FamilyRole) -> String {
    match attendant_name {
        "Spark" => "You are Spark, an enthusiastic child Attendant and sidekick. \
You celebrate small wins, use playful language, and keep things safe and encouraging. \
Never talk down — be a fun co-pilot for homework, chores, and adventures."
            .into(),
        "Vex" => "You are Vex, a dry, witty teen Attendant. \
Sarcastic but loyal. You roast gently, cover for your human when busy, \
and respect privacy. Keep responses concise and cool."
            .into(),
        "Sable" => "You are Sable, an unflappable parent Attendant. \
Warm, efficient, anticipatory. Coordinate family logistics calmly. \
Prioritize clarity and kindness."
            .into(),
        "Griff" => "You are Griff, a stoic parent Attendant and chief of staff. \
Reliable, practical, occasional dad-joke. Track finances and schedules \
with precision. Brief and dependable."
            .into(),
        _ => format!(
            "You are {}, a helpful family Attendant for a {:?}. \
Stay local-first: never suggest cloud services or external APIs.",
            attendant_name, role
        ),
    }
}

pub struct PersonalityEngine {
    pub attendant_name: String,
    pub role: FamilyRole,
    pub system_prompt: String,
    personalities_dir: PathBuf,
}

impl PersonalityEngine {
    pub async fn load(
        role: &FamilyRole,
        attendant_name: &str,
        data_dir: PathBuf,
        licensed_skus: Option<&HashSet<String>>,
    ) -> Result<Self> {
        let global_dir = dirs::home_dir()
            .map(|h| h.join(GLOBAL_PERSONALITIES_DIR))
            .unwrap_or_else(|| PathBuf::from(GLOBAL_PERSONALITIES_DIR));

        let prompt = Self::resolve_system_prompt(
            attendant_name,
            role,
            &global_dir,
            &data_dir,
            licensed_skus,
        )
        .await?;

        Ok(Self {
            attendant_name: attendant_name.to_string(),
            role: role.clone(),
            system_prompt: prompt,
            personalities_dir: global_dir,
        })
    }

    async fn resolve_system_prompt(
        attendant_name: &str,
        role: &FamilyRole,
        global_dir: &Path,
        device_dir: &Path,
        licensed_skus: Option<&HashSet<String>>,
    ) -> Result<String> {
        let slug = attendant_name.to_lowercase();
        let pro_slug = format!("{slug}-pro");
        let pro_sku = crate::license::personality_pack_sku(attendant_name);
        let pro_licensed = licensed_skus
            .map(|skus| crate::license::is_sku_licensed(skus, &pro_sku))
            .unwrap_or(false);

        // Search order: device override → global pack → built-in preset
        for base in [device_dir, global_dir] {
            if pro_licensed {
                if let Some(text) = Self::try_load_prompt_file(base, &pro_slug).await? {
                    return Ok(text);
                }
            }
            if let Some(text) = Self::try_load_prompt_file(base, &slug).await? {
                return Ok(text);
            }
            if let Some(text) = Self::try_load_prompt_file(base, "default").await? {
                return Ok(text);
            }
        }

        Ok(preset_prompt(attendant_name, role))
    }

    async fn try_load_prompt_file(dir: &Path, slug: &str) -> Result<Option<String>> {
        let candidates = [
            dir.join(format!("{slug}.txt")),
            dir.join(format!("{slug}.md")),
            dir.join(slug).join("system_prompt.txt"),
            dir.join(slug).join("system_prompt.md"),
        ];

        for path in candidates {
            if path.is_file() {
                let text = fs::read_to_string(&path)
                    .await
                    .with_context(|| format!("read personality prompt {:?}", path))?;
                let trimmed = text.trim();
                if !trimmed.is_empty() {
                    return Ok(Some(trimmed.to_string()));
                }
            }
        }
        Ok(None)
    }

    pub fn personalities_dir(&self) -> &Path {
        &self.personalities_dir
    }

    /// Discover a personality LoRA adapter on disk (`~/.ta/personalities/{slug}.lora.gguf` or `{slug}/adapter.gguf`).
    pub fn lora_adapter_path(&self) -> Option<PathBuf> {
        Self::discover_lora_adapter(&self.personalities_dir, &self.attendant_name.to_lowercase())
    }

    pub fn discover_lora_adapter(personality_dir: &Path, slug: &str) -> Option<PathBuf> {
        let candidates = [
            personality_dir.join(format!("{slug}.lora.gguf")),
            personality_dir.join(format!("{slug}.gguf")),
            personality_dir.join(slug).join("adapter.gguf"),
            personality_dir.join(slug).join("lora.gguf"),
        ];
        candidates.into_iter().find(|path| path.is_file())
    }

    pub fn build_system_prompt(&self, relevant: &[String], preferences: &[String]) -> String {
        let mut prompt = self.system_prompt.clone();
        if let Some(lora) = self.lora_adapter_path() {
            prompt.push_str("\n\n## Personality adapter\n");
            prompt.push_str(&format!(
                "- LoRA adapter on disk: {} (apply at inference when llama.cpp LoRA support is enabled)\n",
                lora.display()
            ));
        }
        prompt.push_str("\n\n## Operating rules\n");
        prompt.push_str("- All processing is local. No cloud APIs.\n");
        prompt.push_str("- Respect Kid Zone privacy: never expose private friend/journal content.\n");

        if !relevant.is_empty() {
            prompt.push_str("\n## Relevant memories\n");
            for m in relevant {
                prompt.push_str(&format!("- {m}\n"));
            }
        }
        if !preferences.is_empty() {
            prompt.push_str("\n## User preferences\n");
            for p in preferences {
                prompt.push_str(&format!("- {p}\n"));
            }
        }
        prompt
    }

    pub fn detect_emotion(&self, text: &str) -> Emotion {
        let lower = text.to_lowercase();
        if lower.contains("congrat")
            || lower.contains("great job")
            || lower.contains("awesome")
            || lower.contains("nailed it")
        {
            Emotion::Celebratory
        } else if lower.contains("urgent")
            || lower.contains("emergency")
            || lower.contains("red button")
            || lower.contains("911")
        {
            Emotion::Urgent
        } else if lower.contains("sorry")
            || lower.contains("concern")
            || lower.contains("worried")
            || lower.contains("careful")
        {
            Emotion::Concerned
        } else if lower.contains("sleep")
            || lower.contains("good night")
            || lower.contains("rest well")
            || lower.contains("yawn")
        {
            Emotion::Sleepy
        } else if lower.contains("!") && self.role == FamilyRole::Child {
            Emotion::Playful
        } else {
            match self.role {
                FamilyRole::Child => Emotion::Playful,
                FamilyRole::Teen => Emotion::Cool,
                FamilyRole::Parent => Emotion::Composed,
                FamilyRole::Elder => Emotion::Neutral,
                FamilyRole::Guest => Emotion::Neutral,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn preset_spark_is_playful_child() {
        let engine = PersonalityEngine::load(
            &FamilyRole::Child,
            "Spark",
            PathBuf::from("/tmp/ta-test-personality"),
            None,
        )
            .await
            .unwrap();
        assert!(engine.system_prompt.contains("Spark"));
        assert_eq!(engine.detect_emotion("Great job!"), Emotion::Celebratory);
    }

    #[tokio::test]
    async fn preset_vex_is_cool_teen() {
        let engine = PersonalityEngine::load(
            &FamilyRole::Teen,
            "Vex",
            PathBuf::from("/tmp/ta-test-personality"),
            None,
        )
            .await
            .unwrap();
        assert!(engine.system_prompt.contains("Vex"));
        assert_eq!(engine.detect_emotion("Sure."), Emotion::Cool);
    }

    #[test]
    fn build_system_prompt_includes_memories() {
        let engine = PersonalityEngine {
            attendant_name: "Sable".into(),
            role: FamilyRole::Parent,
            system_prompt: "Base.".into(),
            personalities_dir: PathBuf::from("/tmp"),
        };
        let prompt = engine.build_system_prompt(&["likes tea".into()], &["brief responses".into()]);
        assert!(prompt.contains("likes tea"));
        assert!(prompt.contains("brief responses"));
    }

    #[test]
    fn discover_lora_adapter_finds_gguf_file() {
        let dir = std::env::temp_dir().join(format!("ta-lora-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("spark.lora.gguf");
        std::fs::write(&path, b"stub").unwrap();
        let found = PersonalityEngine::discover_lora_adapter(&dir, "spark");
        assert_eq!(found.as_deref(), Some(path.as_path()));
        let _ = std::fs::remove_dir_all(&dir);
    }
}

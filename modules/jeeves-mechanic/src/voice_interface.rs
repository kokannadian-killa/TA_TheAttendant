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
//! Voice Interface — Shop-optimized voice via ta-voice pipeline

use anyhow::Result;
use std::path::PathBuf;
use std::sync::Arc;
use ta_voice::VoicePipeline;

pub struct ShopVoiceInterface {
    wake_word: String,
    #[allow(dead_code)]
    noise_filter: bool,
    push_to_talk: bool,
    last_command: Option<String>,
    #[allow(dead_code)]
    confidence_threshold: f32,
    pipeline: Arc<VoicePipeline>,
}

impl ShopVoiceInterface {
    pub async fn new(
        data_dir: PathBuf,
        wake_word: &str,
        noise_filter: bool,
    ) -> Result<Self> {
        std::fs::create_dir_all(&data_dir)?;
        let voice_dir = data_dir.join("voice");
        let pipeline = Arc::new(VoicePipeline::init(voice_dir, "Jeeves").await?);

        Ok(Self {
            wake_word: wake_word.to_string(),
            noise_filter,
            push_to_talk: false,
            last_command: None,
            confidence_threshold: 0.7,
            pipeline,
        })
    }

    /// Check if transcribed text contains the configured wake word.
    pub fn detect_wake_word(&self, text: &str) -> bool {
        let lower = text.to_lowercase();
        let wake = self.wake_word.to_lowercase();
        lower.contains(&wake) || lower.contains("jeeves")
    }

    pub async fn listen_for_wake_word(&self, audio: &[u8]) -> Result<bool> {
        if audio.is_empty() {
            return Ok(false);
        }
        let text = self.pipeline.transcribe(audio).await?;
        Ok(self.detect_wake_word(&text))
    }

    pub async fn transcribe_command(&self, audio: &[u8]) -> Result<String> {
        let mut text = self.pipeline.transcribe(audio).await?;
        if self.noise_filter {
            text = text
                .split_whitespace()
                .filter(|w| w.len() > 1)
                .collect::<Vec<_>>()
                .join(" ");
        }
        Ok(text)
    }

    pub async fn speak_response(&self, text: &str) -> Result<(Vec<u8>, Vec<ta_voice::VisemeFrame>)> {
        self.pipeline.synthesize(text).await
    }

    pub async fn confirm_command(&self, command: &str) -> Result<bool> {
        let _ = self
            .pipeline
            .synthesize(&format!("Did you say: {command}?"))
            .await?;
        Ok(true)
    }

    pub fn set_push_to_talk(&mut self, enabled: bool) {
        self.push_to_talk = enabled;
    }

    pub fn get_wake_word(&self) -> &str {
        &self.wake_word
    }

    pub fn set_last_command(&mut self, command: String) {
        self.last_command = Some(command);
    }

    pub fn last_command(&self) -> Option<&str> {
        self.last_command.as_deref()
    }

    pub fn pipeline(&self) -> &VoicePipeline {
        &self.pipeline
    }
}

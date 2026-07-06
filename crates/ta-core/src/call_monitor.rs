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
//! Call Monitor — known contacts, urgency scoring, voicemail transcription hook.

use crate::Urgency;
use anyhow::{Context as AnyhowContext, Result};
use serde::Deserialize;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use ta_voice::VoicePipeline;

#[derive(Debug, Clone, Deserialize)]
struct ContactsFile {
    #[serde(default)]
    contacts: HashMap<String, String>,
}

pub struct CallMonitor {
    known_numbers: HashSet<String>,
    contact_names: HashMap<String, String>,
    voice_data_dir: Option<PathBuf>,
}

impl CallMonitor {
    pub fn new() -> Self {
        let mut monitor = Self {
            known_numbers: HashSet::new(),
            contact_names: HashMap::new(),
            voice_data_dir: None,
        };
        if let Err(err) = monitor.load_contacts_from_default() {
            tracing::debug!("contacts file not loaded: {err}");
            monitor.seed_defaults();
        }
        monitor
    }

    pub fn with_voice_dir(mut self, dir: PathBuf) -> Self {
        self.voice_data_dir = Some(dir);
        self
    }

    fn seed_defaults(&mut self) {
        self.known_numbers.insert(normalize_number("555-0100"));
        self.contact_names
            .insert(normalize_number("555-0100"), "Family".into());
    }

    fn load_contacts_from_default(&mut self) -> Result<()> {
        let path = dirs::home_dir()
            .map(|h| h.join(".ta/contacts.toml"))
            .ok_or_else(|| anyhow::anyhow!("no home directory"))?;
        self.load_contacts(&path)
    }

    pub fn load_contacts(&mut self, path: &Path) -> Result<()> {
        if !path.exists() {
            return Err(anyhow::anyhow!("contacts file missing: {:?}", path));
        }
        let text = std::fs::read_to_string(path)?;
        let file: ContactsFile = toml::from_str(&text).context("parse contacts.toml")?;
        for (number, name) in file.contacts {
            let norm = normalize_number(&number);
            self.known_numbers.insert(norm.clone());
            self.contact_names.insert(norm, name);
        }
        Ok(())
    }

    pub fn contact_name(&self, number: &str) -> Option<&str> {
        self.contact_names
            .get(&normalize_number(number))
            .map(String::as_str)
    }

    pub fn is_known_contact(&self, number: &str) -> Result<bool> {
        Ok(self.known_numbers.contains(&normalize_number(number)))
    }

    /// Transcribe voicemail locally — delegates to VoicePipeline when audio is present.
    pub async fn transcribe_voicemail(&self, path: &Option<PathBuf>) -> Result<String> {
        let Some(p) = path else {
            return Ok("Voicemail received. No audio file attached.".into());
        };

        if !p.exists() {
            return Ok(format!(
                "Voicemail received from unknown path {:?}. Please call back when you can.",
                p
            ));
        }

        let audio = tokio::fs::read(p)
            .await
            .with_context(|| format!("read voicemail audio {:?}", p))?;

        if audio.is_empty() {
            return Ok("Voicemail file was empty.".into());
        }

        // Delegate STT to ta-voice (whisper.cpp in Gate 1 Voice agent).
        if let Some(voice_dir) = &self.voice_data_dir {
            let pipeline = VoicePipeline::init(voice_dir.clone(), "default").await?;
            return pipeline.transcribe(&audio).await;
        }

        Ok(format!(
            "Voicemail recorded ({} bytes). Transcription pending voice pipeline setup.",
            audio.len()
        ))
    }

    pub fn detect_urgency(&self, transcription: &str) -> Result<Urgency> {
        let lower = transcription.to_lowercase();
        if lower.contains("emergency")
            || lower.contains("911")
            || lower.contains("ambulance")
            || lower.contains("hospital")
        {
            Ok(Urgency::Critical)
        } else if lower.contains("urgent")
            || lower.contains("asap")
            || lower.contains("immediately")
            || lower.contains("right away")
        {
            Ok(Urgency::High)
        } else if lower.contains("call me")
            || lower.contains("when you can")
            || lower.contains("need to talk")
        {
            Ok(Urgency::Medium)
        } else {
            Ok(Urgency::Low)
        }
    }
}

impl Default for CallMonitor {
    fn default() -> Self {
        Self::new()
    }
}

fn normalize_number(value: &str) -> String {
    value
        .chars()
        .filter(|c| c.is_ascii_digit())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_contact_detection() {
        let monitor = CallMonitor::new();
        assert!(monitor.is_known_contact("555-0100").unwrap());
        assert!(!monitor.is_known_contact("555-9999").unwrap());
    }

    #[test]
    fn urgency_scoring() {
        let monitor = CallMonitor::new();
        assert_eq!(
            monitor.detect_urgency("This is an emergency").unwrap(),
            Urgency::Critical
        );
        assert_eq!(
            monitor.detect_urgency("Please call me back").unwrap(),
            Urgency::Medium
        );
    }
}

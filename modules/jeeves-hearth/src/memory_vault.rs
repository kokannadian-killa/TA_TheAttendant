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
//! Memory Vault — Encrypted local archive for family memories

use anyhow::{Context as AnyhowContext, Result};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use ta_crypto::{decrypt_aes_gcm, derive_key_from_password, encrypt_aes_gcm};

use crate::db::HearthDatabase;
use crate::{CapsuleContent, HearthConfig, InterviewAnswer, TimeCapsule};

pub struct MemoryVault {
    data_dir: PathBuf,
    db: Arc<HearthDatabase>,
    family_key: Vec<u8>,
    capsules: HashMap<String, TimeCapsule>,
    interview_segments: Vec<InterviewSegment>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InterviewSegment {
    pub segment_id: String,
    pub member_id: String,
    pub interview_id: String,
    pub transcript: String,
    pub audio_path: PathBuf,
    pub encrypted: bool,
    pub created_at: DateTime<Utc>,
}

impl MemoryVault {
    pub async fn new(
        data_dir: PathBuf,
        db: Arc<HearthDatabase>,
        config: &HearthConfig,
    ) -> Result<Self> {
        std::fs::create_dir_all(&data_dir)?;
        let salt_path = data_dir.join("vault.salt");
        let salt = if salt_path.exists() {
            tokio::fs::read(&salt_path).await?
        } else {
            let salt = format!("{}-{}", config.family_name, config.owner_id).into_bytes();
            tokio::fs::write(&salt_path, &salt).await?;
            salt
        };

        let family_key = derive_key_from_password(config.family_name.as_bytes(), &salt)?;

        Ok(Self {
            data_dir,
            db,
            family_key,
            capsules: HashMap::new(),
            interview_segments: Vec::new(),
        })
    }

    pub async fn store_interview_segment(
        &mut self,
        session_id: &str,
        member_id: &str,
        answer: &InterviewAnswer,
    ) -> Result<()> {
        let encrypted_transcript =
            encrypt_aes_gcm(answer.transcript.as_bytes(), &self.family_key)?;

        let segment = InterviewSegment {
            segment_id: answer.answer_id.clone(),
            member_id: member_id.to_string(),
            interview_id: session_id.to_string(),
            transcript: hex::encode(&encrypted_transcript),
            audio_path: answer.audio_path.clone(),
            encrypted: true,
            created_at: Utc::now(),
        };

        let path = self
            .data_dir
            .join(format!("segment_{}.json", segment.segment_id));
        tokio::fs::write(path, serde_json::to_string_pretty(&segment)?).await?;
        self.interview_segments.push(segment);
        Ok(())
    }

    pub async fn create_time_capsule(
        &mut self,
        content: CapsuleContent,
        unlock_date: DateTime<Utc>,
    ) -> Result<TimeCapsule> {
        let capsule = TimeCapsule {
            capsule_id: uuid::Uuid::new_v4().to_string(),
            creator_name: content.recipient.clone(),
            created_at: Utc::now(),
            unlock_date,
            content,
            is_unlocked: false,
            unlock_notification_sent: false,
        };

        self.capsules
            .insert(capsule.capsule_id.clone(), capsule.clone());
        self.db.insert_capsule_meta(&capsule).await?;

        let encrypted = self.encrypt_capsule(&capsule).await?;
        let path = self
            .data_dir
            .join(format!("capsule_{}.enc", capsule.capsule_id));
        tokio::fs::write(path, encrypted).await?;

        Ok(capsule)
    }

    pub async fn check_unlocks(&self) -> Result<Vec<TimeCapsule>> {
        self.db.capsules_ready_to_unlock().await
    }

    pub async fn unlock_capsule(&mut self, capsule_id: &str) -> Result<TimeCapsule> {
        let path = self.data_dir.join(format!("capsule_{capsule_id}.enc"));
        let encrypted = tokio::fs::read(&path).await?;
        let capsule = self.decrypt_capsule(&encrypted).await?;
        self.db.mark_capsule_unlocked(capsule_id).await?;
        if let Some(stored) = self.capsules.get_mut(capsule_id) {
            stored.is_unlocked = true;
        }
        Ok(capsule)
    }

    pub fn decrypt_transcript(&self, hex_ciphertext: &str) -> Result<String> {
        let bytes = hex::decode(hex_ciphertext).context("invalid encrypted transcript hex")?;
        let plain = decrypt_aes_gcm(&bytes, &self.family_key)?;
        Ok(String::from_utf8(plain)?)
    }

    async fn encrypt_capsule(&self, capsule: &TimeCapsule) -> Result<Vec<u8>> {
        let plaintext = serde_json::to_vec(capsule)?;
        encrypt_aes_gcm(&plaintext, &self.family_key)
    }

    async fn decrypt_capsule(&self, encrypted: &[u8]) -> Result<TimeCapsule> {
        let plaintext = decrypt_aes_gcm(encrypted, &self.family_key)?;
        Ok(serde_json::from_slice(&plaintext)?)
    }
}

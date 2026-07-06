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
//! Voice pipeline contract — Voice agent implements.

use anyhow::Result;
use async_trait::async_trait;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Viseme {
    Silence,
    AE_AH,
    AA,
    AO,
    EH_AY,
    ER,
    IY,
    UW,
    O_OY,
    SH_CH_JH,
    TH,
    F_V,
    S_Z,
    P_B_M,
    T_D_N,
    K_G_NG,
    W,
    L,
    R,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VisemeFrame {
    pub timestamp_ms: f32,
    pub viseme: Viseme,
    pub intensity: f32,
    pub duration_ms: f32,
}

#[async_trait]
pub trait VoiceBackend: Send + Sync {
    async fn transcribe(&self, audio: &[u8]) -> Result<String>;
    async fn synthesize(&self, text: &str) -> Result<(Vec<u8>, Vec<VisemeFrame>)>;
    fn map_phonemes_to_visemes(&self, phonemes: &[(String, f32, f32)]) -> Vec<VisemeFrame>;
}

/// Production impl: `crates/ta-voice/src/lib.rs` (`VoicePipeline`).
/// STT: whisper.cpp tiny. TTS: Piper. Lip sync at 30fps.

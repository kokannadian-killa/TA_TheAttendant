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
//! whisper.cpp STT backend (feature `voice-whisper`).

use crate::mock;
use anyhow::{Context, Result};
use std::path::Path;
use tracing::warn;

pub struct WhisperBackend {
    ctx: Option<whisper_rs::WhisperContext>,
}

impl WhisperBackend {
    pub fn is_loaded(&self) -> bool {
        self.ctx.is_some()
    }

    pub fn try_load(model_path: &Path) -> Self {
        let ctx = if model_path.exists() {
            let mut params = whisper_rs::WhisperContextParameters::default();
            params.use_gpu(false);
            match whisper_rs::WhisperContext::new_with_params(
                model_path.to_str().unwrap_or_default(),
                params,
            ) {
                Ok(ctx) => Some(ctx),
                Err(e) => {
                    warn!("whisper model load failed ({}): {e}", model_path.display());
                    None
                }
            }
        } else {
            warn!("whisper model not found at {}", model_path.display());
            None
        };

        Self { ctx }
    }

    pub fn transcribe(&self, audio: &[u8]) -> Result<String> {
        let Some(ctx) = &self.ctx else {
            return mock::mock_transcribe(audio);
        };

        let samples = pcm16_bytes_to_f32(audio);
        if samples.is_empty() {
            return Ok(String::new());
        }

        let mut state = ctx
            .create_state()
            .context("create whisper state")?;

        let mut params = whisper_rs::FullParams::new(whisper_rs::SamplingStrategy::Greedy { best_of: 1 });
        params.set_n_threads(2);
        params.set_translate(false);
        params.set_language(Some("en"));
        params.set_print_special(false);
        params.set_print_progress(false);
        params.set_print_realtime(false);
        params.set_print_timestamps(false);

        state
            .full(params, &samples)
            .context("whisper inference")?;

        let n = state.full_n_segments();
        let mut text = String::new();
        for i in 0..n {
            if let Some(segment) = state.get_segment(i) {
                if let Ok(s) = segment.to_str_lossy() {
                    text.push_str(&s);
                }
            }
        }

        if text.trim().is_empty() {
            mock::mock_transcribe(audio)
        } else {
            Ok(text.trim().to_string())
        }
    }

}

fn pcm16_bytes_to_f32(pcm: &[u8]) -> Vec<f32> {
    pcm.chunks_exact(2)
        .map(|chunk| {
            let sample = i16::from_le_bytes([chunk[0], chunk[1]]) as f32 / i16::MAX as f32;
            sample
        })
        .collect()
}

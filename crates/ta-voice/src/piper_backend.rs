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
//! Piper ONNX TTS backend (feature `voice-whisper`).
//!
//! Uses ONNX Runtime (`ort`) for synthesis. Phonemization calls the system
//! `espeak-ng` binary when available (Piper models use espeak phoneme sets);
//! falls back to mock TTS when ONNX or phonemization is unavailable.

use crate::mock;
use crate::phoneme::text_to_phonemes;
use crate::viseme::{PhonemeToVisemeMap, VisemeFrame};
use anyhow::{Context, Result};
use ndarray::{Array1, Array2};
use ort::session::Session;
use ort::value::Tensor;
use parking_lot::Mutex;
use serde::Deserialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use tracing::warn;

const BOS: char = '^';
const EOS: char = '$';
const PAD: char = '_';

pub struct PiperBackend {
    model_path: PathBuf,
    inner: Mutex<Option<PiperOnnx>>,
}

struct PiperOnnx {
    config: ModelConfig,
    session: Session,
}

#[derive(Debug, Deserialize)]
struct AudioConfig {
    sample_rate: u32,
}

#[derive(Debug, Deserialize)]
struct ESpeakConfig {
    voice: String,
}

#[derive(Debug, Deserialize, Clone)]
struct InferenceConfig {
    noise_scale: f32,
    length_scale: f32,
    noise_w: f32,
}

#[derive(Debug, Deserialize)]
struct ModelConfig {
    audio: AudioConfig,
    espeak: ESpeakConfig,
    inference: InferenceConfig,
    num_speakers: u32,
    phoneme_id_map: HashMap<char, Vec<i64>>,
}

impl PiperBackend {
    pub fn is_loaded(&self) -> bool {
        self.inner.lock().is_some()
    }

    pub fn try_load(model_path: &Path) -> Self {
        let config_path = config_path_for(model_path);
        let inner = if model_path.exists() && config_path.exists() {
            match PiperOnnx::load(model_path, &config_path) {
                Ok(p) => {
                    tracing::info!(
                        model = %model_path.display(),
                        "piper TTS model loaded"
                    );
                    Some(p)
                }
                Err(e) => {
                    warn!(
                        "piper model load failed ({}): {e:#}",
                        model_path.display()
                    );
                    None
                }
            }
        } else {
            if !model_path.exists() {
                warn!("piper model not found at {}", model_path.display());
            } else {
                warn!(
                    "piper config not found at {}",
                    config_path.display()
                );
            }
            None
        };

        Self {
            model_path: model_path.to_path_buf(),
            inner: Mutex::new(inner),
        }
    }

    pub fn synthesize(
        &self,
        text: &str,
        phoneme_map: &PhonemeToVisemeMap,
    ) -> (Vec<u8>, Vec<VisemeFrame>) {
        let mut guard = self.inner.lock();
        let Some(piper) = guard.as_mut() else {
            return mock::mock_synthesize(text, phoneme_map);
        };

        match piper.synthesize(text) {
            Ok((samples, sample_rate)) => {
                let pcm = f32_samples_to_i16(&samples);
                let wav = mock::pcm_to_wav(&pcm, sample_rate);
                let visemes = visemes_for_audio(text, phoneme_map, samples.len(), sample_rate);
                (wav, visemes)
            }
            Err(e) => {
                warn!(
                    "piper synthesis failed ({}): {e:#}",
                    self.model_path.display()
                );
                mock::mock_synthesize(text, phoneme_map)
            }
        }
    }
}

impl PiperOnnx {
    fn load(model_path: &Path, config_path: &Path) -> Result<Self> {
        let file = std::fs::File::open(config_path)
            .with_context(|| format!("open piper config {}", config_path.display()))?;
        let config: ModelConfig = serde_json::from_reader(file).context("parse piper config")?;
        let session = Session::builder()
            .context("create onnx session builder")?
            .commit_from_file(model_path)
            .with_context(|| format!("load piper onnx {}", model_path.display()))?;
        Ok(Self { config, session })
    }

    fn synthesize(&mut self, text: &str) -> Result<(Vec<f32>, u32)> {
        let phonemes = phonemize(text, &self.config.espeak.voice)?;
        let inf = &self.config.inference;
        let samples = infer(
            &mut self.session,
            &self.config,
            &phonemes,
            inf.noise_scale,
            inf.length_scale,
            inf.noise_w,
            0,
        )?;
        Ok((samples, self.config.audio.sample_rate))
    }
}

fn phonemize(text: &str, voice: &str) -> Result<String> {
    let output = Command::new("espeak-ng")
        .args(["-q", "--ipa=1", "-v", voice, text])
        .output()
        .context("spawn espeak-ng for piper phonemization")?;

    if !output.status.success() {
        anyhow::bail!(
            "espeak-ng failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }

    let phonemes = String::from_utf8_lossy(&output.stdout)
        .trim()
        .replace('_', " ");

    if phonemes.is_empty() {
        anyhow::bail!("espeak-ng returned empty phonemes");
    }

    Ok(phonemes)
}

fn phonemes_to_ids(config: &ModelConfig, phonemes: &str) -> Vec<i64> {
    let map = &config.phoneme_id_map;
    let pad_id = *map.get(&PAD).and_then(|v| v.first()).unwrap_or(&0);
    let bos_id = *map.get(&BOS).and_then(|v| v.first()).unwrap_or(&0);
    let eos_id = *map.get(&EOS).and_then(|v| v.first()).unwrap_or(&0);

    let mut ids = Vec::with_capacity((phonemes.len() + 1) * 2);
    ids.push(bos_id);
    for ch in phonemes.chars() {
        if ch == ' ' {
            continue;
        }
        if let Some(id) = map.get(&ch).and_then(|v| v.first()) {
            ids.push(*id);
            ids.push(pad_id);
        }
    }
    ids.push(eos_id);
    ids
}

fn infer(
    session: &mut Session,
    config: &ModelConfig,
    phonemes: &str,
    noise_scale: f32,
    length_scale: f32,
    noise_w: f32,
    speaker_id: i64,
) -> Result<Vec<f32>> {
    let ids = phonemes_to_ids(config, phonemes);
    let input_len = ids.len();
    let input = Array2::<i64>::from_shape_vec((1, input_len), ids).context("phoneme ids shape")?;
    let input_lengths = Array1::<i64>::from_iter([input_len as i64]);
    let scales = Array1::<f32>::from_iter([noise_scale, length_scale, noise_w]);

    let input_t = Tensor::<i64>::from_array((
        [1, input_len],
        input.into_raw_vec_and_offset().0.into_boxed_slice(),
    ))
    .context("input tensor")?;
    let lengths_t = Tensor::<i64>::from_array((
        [1],
        input_lengths.into_raw_vec_and_offset().0.into_boxed_slice(),
    ))
    .context("lengths tensor")?;
    let scales_t = Tensor::<f32>::from_array((
        [3],
        scales.into_raw_vec_and_offset().0.into_boxed_slice(),
    ))
    .context("scales tensor")?;

    let outputs = if config.num_speakers > 1 {
        let sid = Array1::<i64>::from_iter([speaker_id]);
        let sid_t = Tensor::<i64>::from_array((
            [1],
            sid.into_raw_vec_and_offset().0.into_boxed_slice(),
        ))
        .context("speaker tensor")?;
        session.run(ort::inputs![input_t, lengths_t, scales_t, sid_t])
    } else {
        session.run(ort::inputs![input_t, lengths_t, scales_t])
    }
    .context("piper onnx inference")?;

    let (_, audio) = outputs[0]
        .try_extract_tensor::<f32>()
        .context("extract piper audio tensor")?;

    Ok(audio.to_vec())
}

fn config_path_for(model_path: &Path) -> PathBuf {
    let file_name = model_path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    model_path.with_file_name(format!("{file_name}.json"))
}

fn f32_samples_to_i16(samples: &[f32]) -> Vec<i16> {
    samples
        .iter()
        .map(|&s| (s.clamp(-1.0, 1.0) * i16::MAX as f32) as i16)
        .collect()
}

fn visemes_for_audio(
    text: &str,
    phoneme_map: &PhonemeToVisemeMap,
    num_samples: usize,
    sample_rate: u32,
) -> Vec<VisemeFrame> {
    let phonemes = text_to_phonemes(text);
    if phonemes.is_empty() || sample_rate == 0 {
        return phoneme_map.map_phonemes(&phonemes);
    }

    let estimated_ms = phonemes
        .iter()
        .map(|(_, start, dur)| start + dur)
        .fold(0.0_f32, f32::max);
    let actual_ms = (num_samples as f32 / sample_rate as f32) * 1000.0;
    let scale = if estimated_ms > 0.0 {
        actual_ms / estimated_ms
    } else {
        1.0
    };

    let scaled: Vec<(String, f32, f32)> = phonemes
        .into_iter()
        .map(|(p, start, dur)| (p, start * scale, dur * scale))
        .collect();

    phoneme_map.map_phonemes(&scaled)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_path_appends_json_suffix() {
        let model = Path::new("/tmp/piper-sable.onnx");
        assert_eq!(
            config_path_for(model),
            PathBuf::from("/tmp/piper-sable.onnx.json")
        );
    }
}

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
//! Mock STT/TTS when models are absent or `voice-whisper` feature is disabled.

use crate::phoneme::text_to_phonemes;
use crate::viseme::{PhonemeToVisemeMap, VisemeFrame};
use anyhow::Result;

const SAMPLE_RATE: u32 = 22_050;

pub fn mock_transcribe(audio: &[u8]) -> Result<String> {
    if audio.is_empty() {
        return Ok(String::new());
    }

    // Deterministic pseudo-transcript from audio energy fingerprint.
    let energy: u64 = audio.iter().map(|&b| b as u64).sum();
    if energy < 128 {
        return Ok(String::new());
    }

    Ok(format!(
        "[mock] heard {} bytes of audio",
        audio.len()
    ))
}

pub fn mock_synthesize(text: &str, phoneme_map: &PhonemeToVisemeMap) -> (Vec<u8>, Vec<VisemeFrame>) {
    let phonemes = text_to_phonemes(text);
    let visemes = phoneme_map.map_phonemes(&phonemes);
    let duration_ms = phonemes.iter().map(|(_, s, d)| s + d).fold(0.0_f32, f32::max);
    let samples = ((duration_ms / 1000.0) * SAMPLE_RATE as f32).ceil() as usize;
    let pcm = generate_tone_pcm(samples.max(SAMPLE_RATE as usize / 10));
    let wav = pcm_to_wav(&pcm, SAMPLE_RATE);
    (wav, visemes)
}

fn generate_tone_pcm(samples: usize) -> Vec<i16> {
    let freq = 220.0_f32;
    (0..samples)
        .map(|i| {
            let t = i as f32 / SAMPLE_RATE as f32;
            let envelope = (1.0 - (i as f32 / samples as f32)).max(0.2);
            (f32::sin(2.0 * std::f32::consts::PI * freq * t) * envelope * i16::MAX as f32 * 0.25)
                as i16
        })
        .collect()
}

pub(crate) fn pcm_to_wav(pcm: &[i16], sample_rate: u32) -> Vec<u8> {
    let mut wav = Vec::with_capacity(44 + pcm.len() * 2);
    let data_size = (pcm.len() * 2) as u32;
    let file_size = 36 + data_size;

    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&file_size.to_le_bytes());
    wav.extend_from_slice(b"WAVE");
    wav.extend_from_slice(b"fmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes()); // PCM
    wav.extend_from_slice(&1u16.to_le_bytes()); // mono
    wav.extend_from_slice(&sample_rate.to_le_bytes());
    wav.extend_from_slice(&(sample_rate * 2).to_le_bytes());
    wav.extend_from_slice(&2u16.to_le_bytes());
    wav.extend_from_slice(&16u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_size.to_le_bytes());
    for sample in pcm {
        wav.extend_from_slice(&sample.to_le_bytes());
    }
    wav
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mock_synthesize_produces_wav_and_visemes() {
        let map = PhonemeToVisemeMap::default();
        let (audio, visemes) = mock_synthesize("hello", &map);
        assert!(audio.starts_with(b"RIFF"));
        assert!(!visemes.is_empty());
        assert!(visemes.iter().any(|f| f.viseme != crate::viseme::Viseme::Silence));
    }
}

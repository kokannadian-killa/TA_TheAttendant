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
//! Normalize browser mic, WAV, or raw PCM16 for whisper.cpp (16 kHz mono PCM16 LE).

use anyhow::{Context, Result};

const WHISPER_SAMPLE_RATE: u32 = 16_000;

/// Prepare audio bytes for whisper STT.
///
/// Supports: WAV (`RIFF`), raw PCM16 LE (pass `sample_rate`), or opaque bytes treated as PCM16 at `sample_rate`.
pub fn normalize_for_whisper(audio: &[u8], sample_rate: Option<u32>) -> Result<Vec<u8>> {
    if audio.is_empty() {
        return Ok(Vec::new());
    }

    if audio.len() >= 4 && &audio[0..4] == b"RIFF" {
        return decode_wav_to_pcm16_16k(audio);
    }

    let rate = sample_rate.unwrap_or(WHISPER_SAMPLE_RATE);
    if audio.len() % 2 != 0 {
        anyhow::bail!("PCM16 input must have even byte length");
    }
    Ok(resample_pcm16_to_16k(audio, rate))
}

fn decode_wav_to_pcm16_16k(wav: &[u8]) -> Result<Vec<u8>> {
    let cursor = std::io::Cursor::new(wav);
    let mut reader = hound::WavReader::new(cursor).context("parse WAV")?;
    let spec = reader.spec();
    let from_rate = spec.sample_rate;
    let channels = spec.channels.max(1) as usize;

    let mut pcm = Vec::new();
    match spec.sample_format {
        hound::SampleFormat::Int => {
            for sample in reader.samples::<i16>() {
                pcm.extend_from_slice(&sample.context("wav sample")?.to_le_bytes());
            }
        }
        hound::SampleFormat::Float => {
            for sample in reader.samples::<f32>() {
                let s = (sample.context("wav sample")?.clamp(-1.0, 1.0) * i16::MAX as f32) as i16;
                pcm.extend_from_slice(&s.to_le_bytes());
            }
        }
    }

    if channels > 1 {
        pcm = mix_to_mono_pcm16(&pcm, channels);
    }

    Ok(resample_pcm16_to_16k(&pcm, from_rate))
}

fn mix_to_mono_pcm16(interleaved: &[u8], channels: usize) -> Vec<u8> {
    let frame_count = interleaved.len() / (2 * channels);
    let mut mono = Vec::with_capacity(frame_count * 2);
    for frame in 0..frame_count {
        let mut sum: i32 = 0;
        for ch in 0..channels {
            let i = (frame * channels + ch) * 2;
            if i + 1 < interleaved.len() {
                sum += i16::from_le_bytes([interleaved[i], interleaved[i + 1]]) as i32;
            }
        }
        let avg = (sum / channels as i32).clamp(i16::MIN as i32, i16::MAX as i32) as i16;
        mono.extend_from_slice(&avg.to_le_bytes());
    }
    mono
}

fn resample_pcm16_to_16k(pcm: &[u8], from_rate: u32) -> Vec<u8> {
    if from_rate == 0 || from_rate == WHISPER_SAMPLE_RATE {
        return pcm.to_vec();
    }
    if pcm.len() < 2 {
        return pcm.to_vec();
    }

    let in_samples = pcm.len() / 2;
    let out_len = ((in_samples as u64 * WHISPER_SAMPLE_RATE as u64) / from_rate as u64).max(1) as usize;
    let mut out = Vec::with_capacity(out_len * 2);

    for out_idx in 0..out_len {
        let src_pos = (out_idx as f64 * from_rate as f64) / WHISPER_SAMPLE_RATE as f64;
        let idx0 = src_pos.floor() as usize;
        let idx1 = (idx0 + 1).min(in_samples.saturating_sub(1));
        let frac = (src_pos - idx0 as f64) as f32;

        let s0 = sample_at(pcm, idx0);
        let s1 = sample_at(pcm, idx1);
        let blended = s0 + (s1 - s0) * frac;
        let sample = (blended.clamp(-1.0, 1.0) * i16::MAX as f32) as i16;
        out.extend_from_slice(&sample.to_le_bytes());
    }

    out
}

fn sample_at(pcm: &[u8], index: usize) -> f32 {
    let i = index * 2;
    if i + 1 >= pcm.len() {
        return 0.0;
    }
    i16::from_le_bytes([pcm[i], pcm[i + 1]]) as f32 / i16::MAX as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resample_identity_at_16k() {
        let pcm: Vec<u8> = (0..100)
            .flat_map(|i| {
                let s = (i as i16).to_le_bytes();
                [s[0], s[1]]
            })
            .collect();
        let out = resample_pcm16_to_16k(&pcm, 16_000);
        assert_eq!(out.len(), pcm.len());
    }

    #[test]
    fn resample_downsample_48k_to_16k() {
        let samples: Vec<i16> = (0..480).map(|i| (i % 100) as i16).collect();
        let pcm: Vec<u8> = samples.iter().flat_map(|s| s.to_le_bytes()).collect();
        let out = resample_pcm16_to_16k(&pcm, 48_000);
        assert_eq!(out.len() / 2, 160);
    }
}

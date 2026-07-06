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
//! Microphone capture on a background thread (cpal).

use anyhow::{Context, Result};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{SampleFormat, StreamConfig};
use parking_lot::Mutex;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use std::time::Duration;
use tracing::{debug, warn};

/// Captures mono f32 PCM from the default input device on a dedicated thread.
pub struct MicCapture {
    stop: Arc<AtomicBool>,
    buffer: Arc<Mutex<Vec<f32>>>,
    sample_rate: Arc<Mutex<u32>>,
    handle: Option<JoinHandle<()>>,
}

impl MicCapture {
    pub fn new() -> Self {
        Self {
            stop: Arc::new(AtomicBool::new(false)),
            buffer: Arc::new(Mutex::new(Vec::new())),
            sample_rate: Arc::new(Mutex::new(16_000)),
            handle: None,
        }
    }

    pub fn start(&mut self) -> Result<()> {
        if self.handle.is_some() {
            return Ok(());
        }

        self.stop.store(false, Ordering::SeqCst);
        self.buffer.lock().clear();

        let stop = Arc::clone(&self.stop);
        let buffer = Arc::clone(&self.buffer);
        let sample_rate = Arc::clone(&self.sample_rate);

        let handle = thread::Builder::new()
            .name("ta-voice-mic".into())
            .spawn(move || {
                if let Err(e) = run_capture_loop(stop, buffer, sample_rate) {
                    warn!("mic capture thread exited: {e:#}");
                }
            })
            .context("spawn mic capture thread")?;

        self.handle = Some(handle);
        debug!("mic capture started");
        Ok(())
    }

    /// Stop capture and return PCM16 LE bytes + sample rate.
    pub fn stop(&mut self) -> (Vec<u8>, u32) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }

        let samples = self.buffer.lock().drain(..).collect::<Vec<_>>();
        let rate = *self.sample_rate.lock();
        (f32_samples_to_pcm16(&samples), rate)
    }

    pub fn is_running(&self) -> bool {
        self.handle.is_some()
    }
}

impl Default for MicCapture {
    fn default() -> Self {
        Self::new()
    }
}

fn run_capture_loop(
    stop: Arc<AtomicBool>,
    buffer: Arc<Mutex<Vec<f32>>>,
    sample_rate: Arc<Mutex<u32>>,
) -> Result<()> {
    let host = cpal::default_host();
    let device = host
        .default_input_device()
        .context("no default input audio device")?;
    let config = device
        .default_input_config()
        .context("no default input config")?;
    let sample_format = config.sample_format();
    let stream_config: StreamConfig = config.clone().into();
    *sample_rate.lock() = stream_config.sample_rate.0;

    let err_fn = |e| warn!("mic stream error: {e}");

    let stream = match sample_format {
        SampleFormat::F32 => device.build_input_stream(
            &stream_config,
            move |data: &[f32], _| append_samples(&buffer, data),
            err_fn,
            None,
        )?,
        SampleFormat::I16 => device.build_input_stream(
            &stream_config,
            move |data: &[i16], _| {
                let f32_data: Vec<f32> = data.iter().map(|&s| s as f32 / i16::MAX as f32).collect();
                append_samples(&buffer, &f32_data);
            },
            err_fn,
            None,
        )?,
        SampleFormat::U16 => device.build_input_stream(
            &stream_config,
            move |data: &[u16], _| {
                let f32_data: Vec<f32> = data
                    .iter()
                    .map(|&s| (s as f32 / u16::MAX as f32) * 2.0 - 1.0)
                    .collect();
                append_samples(&buffer, &f32_data);
            },
            err_fn,
            None,
        )?,
        other => anyhow::bail!("unsupported sample format: {other:?}"),
    };

    stream.play()?;

    while !stop.load(Ordering::SeqCst) {
        thread::sleep(Duration::from_millis(10));
    }

    drop(stream);
    Ok(())
}

fn append_samples(buffer: &Arc<Mutex<Vec<f32>>>, data: &[f32]) {
    buffer.lock().extend_from_slice(data);
}

fn f32_samples_to_pcm16(samples: &[f32]) -> Vec<u8> {
    let mut out = Vec::with_capacity(samples.len() * 2);
    for &s in samples {
        let clamped = s.clamp(-1.0, 1.0);
        let sample = (clamped * i16::MAX as f32) as i16;
        out.extend_from_slice(&sample.to_le_bytes());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pcm_conversion_roundtrip_size() {
        let pcm = f32_samples_to_pcm16(&[0.0, 0.5, -0.5]);
        assert_eq!(pcm.len(), 6);
    }

    #[test]
    fn mic_capture_lifecycle_without_device() {
        let mut mic = MicCapture::new();
        // start may fail on headless CI — that is acceptable
        let _ = mic.start();
        if mic.is_running() {
            let (_pcm, rate) = mic.stop();
            assert!(rate > 0);
        }
    }
}

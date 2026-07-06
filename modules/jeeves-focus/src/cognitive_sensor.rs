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
//! Cognitive Sensor — Reads the user's mental state from keyboard/mouse/window input.
//!
//! Accepts simulated or API-fed [`ActivityInput`] samples (no OS hooks required).
//! Optional webcam/audio paths remain behind config flags for future platform hooks.

use std::collections::VecDeque;

use anyhow::Result;
use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};

const WINDOW_SECS: i64 = 60;
const MAX_SAMPLES: usize = 500;

/// External input sample — fed by desktop shell, tests, or future OS hooks.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ActivityInput {
    pub key_presses: Option<u32>,
    pub backspaces: Option<u32>,
    pub chars_typed: Option<u32>,
    pub mouse_delta_px: Option<f32>,
    pub mouse_clicks: Option<u32>,
    pub active_app: Option<String>,
    pub active_window_title: Option<String>,
    pub eyes_on_screen: Option<bool>,
    pub gaze_x: Option<f32>,
    pub gaze_y: Option<f32>,
    pub pupil_dilation: Option<f32>,
}

#[derive(Debug, Clone)]
struct KeySample {
    at: DateTime<Utc>,
    presses: u32,
    backspaces: u32,
    chars: u32,
}

#[derive(Debug, Clone)]
struct MouseSample {
    at: DateTime<Utc>,
    delta_px: f32,
    clicks: u32,
}

pub struct CognitiveSensor {
    webcam_enabled: bool,
    audio_enabled: bool,
    key_samples: VecDeque<KeySample>,
    mouse_samples: VecDeque<MouseSample>,
    current_app: String,
    current_window_title: String,
    app_since: DateTime<Utc>,
    eyes_on_screen: bool,
    gaze_x: f32,
    gaze_y: f32,
    pupil_dilation: f32,
    attention_since: DateTime<Utc>,
    last_attention: AttentionDirection,
}

#[derive(Debug, Clone)]
pub struct CognitiveReading {
    pub timestamp: DateTime<Utc>,
    pub gaze_x: f32,
    pub gaze_y: f32,
    pub blink_rate: f32,
    pub pupil_dilation: f32,
    pub eyes_on_screen: bool,
    pub mouse_speed: f32,
    pub mouse_jitter: f32,
    pub click_frequency: f32,
    pub wpm: f32,
    pub backspace_rate: f32,
    pub pause_patterns: Vec<Duration>,
    pub active_app: String,
    pub active_window_title: String,
    pub time_in_app: Duration,
    pub cognitive_load: f32,
    pub stress_level: f32,
    pub attention_direction: AttentionDirection,
    pub time_in_state: Duration,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttentionDirection {
    OnTask,
    OnScreenButDistracted,
    OffScreen,
    ClosedEyes,
}

impl CognitiveSensor {
    pub async fn new(webcam: bool, audio: bool) -> Result<Self> {
        let now = Utc::now();
        Ok(Self {
            webcam_enabled: webcam,
            audio_enabled: audio,
            key_samples: VecDeque::new(),
            mouse_samples: VecDeque::new(),
            current_app: "unknown".to_string(),
            current_window_title: "unknown".to_string(),
            app_since: now,
            eyes_on_screen: true,
            gaze_x: 0.0,
            gaze_y: 0.0,
            pupil_dilation: 0.5,
            attention_since: now,
            last_attention: AttentionDirection::OnTask,
        })
    }

    /// Feed keyboard/mouse/window activity from API or simulated sources.
    pub fn ingest(&mut self, input: ActivityInput) {
        let now = Utc::now();

        if input.key_presses.is_some() || input.backspaces.is_some() || input.chars_typed.is_some() {
            self.key_samples.push_back(KeySample {
                at: now,
                presses: input.key_presses.unwrap_or(0),
                backspaces: input.backspaces.unwrap_or(0),
                chars: input.chars_typed.unwrap_or(0),
            });
        }

        if input.mouse_delta_px.is_some() || input.mouse_clicks.is_some() {
            self.mouse_samples.push_back(MouseSample {
                at: now,
                delta_px: input.mouse_delta_px.unwrap_or(0.0),
                clicks: input.mouse_clicks.unwrap_or(0),
            });
        }

        if let Some(app) = input.active_app {
            if app != self.current_app {
                self.current_app = app;
                self.app_since = now;
            }
        }

        if let Some(title) = input.active_window_title {
            self.current_window_title = title;
        }

        if let Some(on_screen) = input.eyes_on_screen {
            self.eyes_on_screen = on_screen;
        }
        if let Some(x) = input.gaze_x {
            self.gaze_x = x;
        }
        if let Some(y) = input.gaze_y {
            self.gaze_y = y;
        }
        if let Some(dilation) = input.pupil_dilation {
            self.pupil_dilation = dilation;
        }

        self.trim_old_samples(now);
    }

    pub async fn read_state(&mut self) -> Result<CognitiveReading> {
        let now = Utc::now();
        self.trim_old_samples(now);

        let (wpm, backspace_rate, pause_patterns) = self.keyboard_metrics();
        let (mouse_speed, mouse_jitter, click_frequency) = self.mouse_metrics();

        let attention_direction = self.derive_attention(wpm, mouse_speed);
        if attention_direction != self.last_attention {
            self.attention_since = now;
            self.last_attention = attention_direction;
        }

        let mut reading = CognitiveReading {
            timestamp: now,
            gaze_x: self.gaze_x,
            gaze_y: self.gaze_y,
            blink_rate: if self.webcam_enabled { 15.0 } else { 0.0 },
            pupil_dilation: self.pupil_dilation,
            eyes_on_screen: self.eyes_on_screen,
            mouse_speed,
            mouse_jitter,
            click_frequency,
            wpm,
            backspace_rate,
            pause_patterns,
            active_app: self.current_app.clone(),
            active_window_title: self.current_window_title.clone(),
            time_in_app: now - self.app_since,
            cognitive_load: 0.0,
            stress_level: 0.0,
            attention_direction,
            time_in_state: now - self.attention_since,
        };

        reading.cognitive_load = self.calculate_cognitive_load(&reading);
        reading.stress_level = (reading.mouse_jitter * 0.6
            + (reading.backspace_rate / 10.0).min(1.0) * 0.4)
            .min(1.0);

        if self.audio_enabled {
            // Placeholder for future sigh/stress audio analysis.
            reading.stress_level = (reading.stress_level + 0.05).min(1.0);
        }

        Ok(reading)
    }

    fn trim_old_samples(&mut self, now: DateTime<Utc>) {
        let cutoff = now - Duration::seconds(WINDOW_SECS);
        while self
            .key_samples
            .front()
            .is_some_and(|s| s.at < cutoff)
        {
            self.key_samples.pop_front();
        }
        while self
            .mouse_samples
            .front()
            .is_some_and(|s| s.at < cutoff)
        {
            self.mouse_samples.pop_front();
        }
        while self.key_samples.len() > MAX_SAMPLES {
            self.key_samples.pop_front();
        }
        while self.mouse_samples.len() > MAX_SAMPLES {
            self.mouse_samples.pop_front();
        }
    }

    fn keyboard_metrics(&self) -> (f32, f32, Vec<Duration>) {
        if self.key_samples.is_empty() {
            return (0.0, 0.0, vec![]);
        }

        let total_chars: u32 = self.key_samples.iter().map(|s| s.chars).sum();
        let total_backspaces: u32 = self.key_samples.iter().map(|s| s.backspaces).sum();
        let total_presses: u32 = self.key_samples.iter().map(|s| s.presses).sum();

        let window_mins = WINDOW_SECS as f32 / 60.0;
        let wpm = if total_chars > 0 {
            (total_chars as f32 / 5.0) / window_mins
        } else {
            (total_presses as f32 / 5.0) / window_mins
        };

        let denom = total_chars.max(1) as f32;
        let backspace_rate = (total_backspaces as f32 / denom) * 100.0;

        let mut pauses = Vec::new();
        let mut prev: Option<DateTime<Utc>> = None;
        for sample in &self.key_samples {
            if let Some(p) = prev {
                let gap = sample.at - p;
                if gap > Duration::seconds(3) {
                    pauses.push(gap);
                }
            }
            prev = Some(sample.at);
        }

        (wpm, backspace_rate, pauses)
    }

    fn mouse_metrics(&self) -> (f32, f32, f32) {
        if self.mouse_samples.is_empty() {
            return (0.0, 0.0, 0.0);
        }

        let total_delta: f32 = self.mouse_samples.iter().map(|s| s.delta_px).sum();
        let total_clicks: u32 = self.mouse_samples.iter().map(|s| s.clicks).sum();
        let window_secs = WINDOW_SECS as f32;

        let mouse_speed = total_delta / window_secs;
        let click_frequency = (total_clicks as f32 / window_secs) * 60.0;

        let n = self.mouse_samples.len() as f32;
        let mean = total_delta / n;
        let variance = self
            .mouse_samples
            .iter()
            .map(|s| {
                let d = s.delta_px - mean;
                d * d
            })
            .sum::<f32>()
            / n;
        let mouse_jitter = (variance.sqrt() / mean.abs().max(1.0)).min(1.0);

        (mouse_speed, mouse_jitter, click_frequency)
    }

    fn derive_attention(&self, wpm: f32, mouse_speed: f32) -> AttentionDirection {
        if !self.eyes_on_screen {
            return AttentionDirection::OffScreen;
        }
        if self.webcam_enabled && self.gaze_y < -0.8 {
            return AttentionDirection::ClosedEyes;
        }
        if wpm < 5.0 && mouse_speed > 200.0 {
            return AttentionDirection::OnScreenButDistracted;
        }
        AttentionDirection::OnTask
    }

    fn calculate_cognitive_load(&self, reading: &CognitiveReading) -> f32 {
        let mut load = 0.0;
        load += reading.mouse_jitter * 0.3;
        load += (reading.backspace_rate / 10.0).min(1.0) * 0.2;
        load += reading.pupil_dilation * 0.3;
        load += (reading.click_frequency / 100.0).min(1.0) * 0.2;
        load.min(1.0)
    }
}

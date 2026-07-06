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
//! Flow Detector — Heuristic flow scoring from keyboard/mouse attention patterns.

use crate::cognitive_sensor::{ActivityInput, AttentionDirection, CognitiveReading};
use chrono::Duration;

pub struct FlowDetector {
    history: Vec<FlowSample>,
    current_state: FlowState,
    state_start_time: chrono::DateTime<chrono::Utc>,
    /// Rolling WPM samples for rhythm consistency.
    wpm_history: Vec<f32>,
}

#[derive(Debug, Clone)]
pub struct FlowSample {
    pub timestamp: chrono::DateTime<chrono::Utc>,
    pub score: f32,
    pub indicators: FlowIndicators,
    pub state: FlowState,
}

#[derive(Debug, Clone, Default)]
pub struct FlowIndicators {
    pub attention_stability: f32,
    pub typing_rhythm: f32,
    pub mouse_purpose: f32,
    pub app_stickiness: f32,
    pub cognitive_load_optimal: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlowState {
    DeepFlow,
    ShallowWork,
    Transition,
    Distracted,
    Exhausted,
    Recovering,
}

impl FlowDetector {
    pub fn new() -> Self {
        Self {
            history: Vec::new(),
            current_state: FlowState::Transition,
            state_start_time: chrono::Utc::now(),
            wpm_history: Vec::new(),
        }
    }

    /// Score flow directly from a raw activity sample (simulated/API path).
    pub fn score_from_input(&mut self, input: &ActivityInput) -> FlowSample {
        let mut reading = CognitiveReading {
            timestamp: chrono::Utc::now(),
            gaze_x: input.gaze_x.unwrap_or(0.0),
            gaze_y: input.gaze_y.unwrap_or(0.0),
            blink_rate: 0.0,
            pupil_dilation: input.pupil_dilation.unwrap_or(0.5),
            eyes_on_screen: input.eyes_on_screen.unwrap_or(true),
            mouse_speed: input.mouse_delta_px.unwrap_or(0.0),
            mouse_jitter: if input.mouse_delta_px.unwrap_or(0.0) > 300.0 {
                0.6
            } else {
                0.15
            },
            click_frequency: (input.mouse_clicks.unwrap_or(0) as f32) * 2.0,
            wpm: (input.key_presses.unwrap_or(0) as f32) * 3.0,
            backspace_rate: if input.chars_typed.unwrap_or(1) > 0 {
                (input.backspaces.unwrap_or(0) as f32 / input.chars_typed.unwrap_or(1) as f32) * 100.0
            } else {
                0.0
            },
            pause_patterns: vec![],
            active_app: input
                .active_app
                .clone()
                .unwrap_or_else(|| "unknown".to_string()),
            active_window_title: input
                .active_window_title
                .clone()
                .unwrap_or_else(|| "unknown".to_string()),
            time_in_app: Duration::minutes(10),
            cognitive_load: 0.5,
            stress_level: 0.2,
            attention_direction: if input.eyes_on_screen.unwrap_or(true) {
                AttentionDirection::OnTask
            } else {
                AttentionDirection::OffScreen
            },
            time_in_state: Duration::minutes(5),
        };
        reading.cognitive_load =
            (reading.mouse_jitter * 0.4 + (reading.backspace_rate / 15.0).min(1.0) * 0.3
                + reading.pupil_dilation * 0.3)
                .min(1.0);
        self.update(&reading)
    }

    pub fn update(&mut self, reading: &CognitiveReading) -> FlowSample {
        self.wpm_history.push(reading.wpm);
        if self.wpm_history.len() > 20 {
            self.wpm_history.remove(0);
        }

        let rhythm_consistency = self.typing_rhythm_score(reading.wpm);

        let indicators = FlowIndicators {
            attention_stability: if reading.eyes_on_screen
                && reading.attention_direction == AttentionDirection::OnTask
            {
                1.0
            } else if reading.eyes_on_screen {
                0.4
            } else {
                0.0
            },
            typing_rhythm: rhythm_consistency,
            mouse_purpose: if reading.mouse_jitter < 0.3 {
                1.0
            } else if reading.mouse_jitter < 0.6 {
                0.5
            } else {
                0.2
            },
            app_stickiness: if reading.time_in_app > Duration::minutes(10) {
                1.0
            } else if reading.time_in_app > Duration::minutes(3) {
                0.7
            } else {
                0.3
            },
            cognitive_load_optimal: if reading.cognitive_load > 0.35 && reading.cognitive_load < 0.8 {
                1.0
            } else if reading.cognitive_load <= 0.35 {
                0.5
            } else {
                0.2
            },
        };

        let score = (indicators.attention_stability * 0.3
            + indicators.typing_rhythm * 0.2
            + indicators.mouse_purpose * 0.15
            + indicators.app_stickiness * 0.2
            + indicators.cognitive_load_optimal * 0.15)
            .min(1.0);

        let new_state = self.determine_state(score, reading);
        if new_state != self.current_state {
            self.current_state = new_state;
            self.state_start_time = chrono::Utc::now();
        }

        let sample = FlowSample {
            timestamp: chrono::Utc::now(),
            score,
            indicators,
            state: self.current_state,
        };

        self.history.push(sample.clone());
        if self.history.len() > 100 {
            self.history.remove(0);
        }

        sample
    }

    fn typing_rhythm_score(&self, current_wpm: f32) -> f32 {
        if self.wpm_history.len() < 3 {
            return if current_wpm > 20.0 && current_wpm < 90.0 {
                0.7
            } else {
                0.4
            };
        }
        let mean = self.wpm_history.iter().sum::<f32>() / self.wpm_history.len() as f32;
        let variance = self
            .wpm_history
            .iter()
            .map(|w| {
                let d = w - mean;
                d * d
            })
            .sum::<f32>()
            / self.wpm_history.len() as f32;
        let cv = (variance.sqrt() / mean.max(1.0)).min(1.0);
        let in_range = if current_wpm > 25.0 && current_wpm < 85.0 {
            1.0
        } else {
            0.4
        };
        (in_range * (1.0 - cv * 0.5)).clamp(0.0, 1.0)
    }

    fn determine_state(&self, score: f32, reading: &CognitiveReading) -> FlowState {
        if reading.cognitive_load > 0.9 {
            return FlowState::Exhausted;
        }
        if score > 0.75 {
            FlowState::DeepFlow
        } else if score > 0.5 {
            FlowState::ShallowWork
        } else if score > 0.3 {
            FlowState::Transition
        } else {
            FlowState::Distracted
        }
    }

    pub fn current_state(&self) -> FlowState {
        self.current_state
    }

    pub fn time_in_current_state(&self) -> Duration {
        chrono::Utc::now() - self.state_start_time
    }

    pub fn average_score(&self) -> f32 {
        if self.history.is_empty() {
            return 0.0;
        }
        self.history.iter().map(|s| s.score).sum::<f32>() / self.history.len() as f32
    }
}

impl Default for FlowDetector {
    fn default() -> Self {
        Self::new()
    }
}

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
//! Avatar render contract — Avatar agent implements; Desktop/Mobile UI consumes.

use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Emotion {
    Neutral,
    Happy,
    Concerned,
    Urgent,
    Celebratory,
    Sleepy,
    Playful,
    Stern,
    Cool,
    Excited,
    Composed,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MouthShape {
    pub openness: f32,
    pub width: f32,
    pub corner_lift: f32,
    pub current_viseme: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EyeState {
    pub openness: f32,
    pub gaze_x: f32,
    pub gaze_y: f32,
    pub blink_timer: f32,
    pub is_blinking: bool,
}

/// JSON packet for UI render loop (30fps target).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AvatarPacket {
    pub attendant_name: String,
    pub emotion: Emotion,
    pub emotion_intensity: f32,
    pub mouth: MouthShape,
    pub eyes: EyeState,
    pub head_tilt: f32,
    pub breathing: f32,
    pub state: String, // idle | listening | thinking | speaking
    pub skin: String,
    pub overlay: Option<String>,
}

impl AvatarPacket {
    pub fn from_render_value(v: Value) -> Option<Self> {
        serde_json::from_value(v).ok()
    }
}

/// Production types: `crates/ta-avatar/src/lib.rs`.

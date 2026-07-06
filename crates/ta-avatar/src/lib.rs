// The Attendant: Sovereign Edition (BASE)
// Copyright (c) 2026 Kaine Mathew Couture
// All rights reserved.
//
// Sovereign AI Technologies Inc. is a planned business name.
// All intellectual property rights are currently held by the author.
// Upon formal incorporation, rights will be assigned to the corporate entity.
//
// PROPRIETARY AND CONFIDENTIAL
// This file is NOT open source. Licensed under LICENSE-PROPRIETARY.md.
// Unauthorized copying, distribution, modification, or use is strictly prohibited.
// For licensing inquiries: [YOUR EMAIL]
//
//
//! T.A. Avatar Engine - 2.5D Living Portrait with Lip Sync
//!
//! Each Attendant has a unique visual identity:
//! - Spark (Child): Round, bouncy, big eyes, little uniform
//! - Vex (Teen): Sharp angles, subtle smirk, leans against walls
//! - Sable (Parent): Composed, professional, adjusts cufflinks
//! - Griff (Parent): Stoic, reliable, dad-joke expression set
//!
//! Features: Real-time lip sync, emotional states, idle breathing/blinking,
//! head tilt, eye tracking, seasonal skins, wardrobe packs.
//!
//! ## Viseme / lip-sync contract (CP-03)
//!
//! Voice (`ta-voice`) produces a timeline of [`VisemeFrame`] values at **30 fps**
//! (~33.33 ms per frame). Each frame has:
//!
//! | Field | Type | Meaning |
//! |-------|------|---------|
//! | `timestamp_ms` | `f32` | Start of this mouth pose (ms from utterance start) |
//! | `viseme` | [`Viseme`] | Mouth shape category (ARPAbet-derived) |
//! | `intensity` | `f32` | 0.0–1.0 blend weight |
//! | `duration_ms` | `f32` | How long to hold the pose (≤ one 30 fps frame) |
//!
//! Feed frames via [`AvatarState::set_speaking_state`], then call [`AvatarState::update`]
//! once per render tick (`dt = 1/30` s). The avatar selects the active frame where
//! `speaking_elapsed_ms ∈ [timestamp_ms, timestamp_ms + duration_ms)` and maps it to
//! [`MouthShape`] via the skin rig ([`AvatarRig::viseme_to_mouth`]).
//!
//! ## Render packet contract
//!
//! [`AvatarState::to_render_packet`] (or [`AvatarRenderer::to_render_packet`]) emits JSON
//! for the Desktop/Mobile UI poll loop. Required top-level keys align with
//! `docs/contracts/avatar.rs` plus rig/atlas extensions:
//!
//! - `attendant_name`, `emotion`, `emotion_intensity`, `mouth`, `eyes`, `head_tilt`,
//!   `breathing`, `state` (`idle` \| `listening` \| `thinking` \| `speaking`),
//!   `skin`, `overlay`, `lip_sync` (when speaking — active viseme frame + elapsed ms)
//! - `atlas.path` — absolute path to `atlas.png` when bootstrapped under `~/.ta/avatars/`
//! - `atlas.width`, `atlas.height` — PNG dimensions (512×512 for bundled defaults)
//! - `rig.bones`, `rig.mesh_vertices`, `rig.deform`, `idle`
//! - `lip_sync` (optional) — `{ elapsed_ms, active_frame }` while `state == "speaking"`
//!
//! See [`README.md`](../README.md) for the full CP-03 checklist.

use serde::{Deserialize, Serialize};
pub use ta_voice::{Viseme, VisemeFrame};

pub mod rig;
pub mod renderer;
pub mod skin_loader;

pub use renderer::{AvatarPacket, AvatarRenderer, LipSyncPacket};
pub use rig::{AvatarRig, Bone, MeshDeformParams};
pub use skin_loader::{SkinLoader, SkinPack, DEFAULT_SKIN_IDS};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AvatarState {
    pub attendant_name: String,
    pub role: AvatarRoleHint,
    pub current_emotion: Emotion,
    pub emotion_intensity: f32,
    pub mouth_shape: MouthShape,
    pub eye_state: EyeState,
    pub head_tilt: f32,
    pub breathing_phase: f32,
    pub is_speaking: bool,
    pub is_listening: bool,
    pub is_thinking: bool,
    pub viseme_queue: Vec<VisemeFrame>,
    /// Elapsed playback time for lip-sync (milliseconds).
    pub speaking_elapsed_ms: f32,
    pub current_skin: String,
    pub overlay: Option<String>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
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

/// Role hint for avatar defaults (avoids circular dep with ta-core).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AvatarRoleHint {
    Child,
    Teen,
    Parent,
    Elder,
    Guest,
}

impl AvatarState {
    pub fn new(role: AvatarRoleHint, attendant_name: &str) -> Self {
        let (emotion, skin) = Self::defaults_for(role, attendant_name);

        Self {
            attendant_name: attendant_name.to_string(),
            role,
            current_emotion: emotion,
            emotion_intensity: 0.7,
            mouth_shape: MouthShape::default(),
            eye_state: EyeState {
                openness: 1.0,
                gaze_x: 0.0,
                gaze_y: 0.0,
                blink_timer: 2.0,
                is_blinking: false,
            },
            head_tilt: 0.0,
            breathing_phase: 0.0,
            is_speaking: false,
            is_listening: false,
            is_thinking: false,
            viseme_queue: vec![],
            speaking_elapsed_ms: 0.0,
            current_skin: skin,
            overlay: None,
        }
    }

    fn defaults_for(role: AvatarRoleHint, attendant_name: &str) -> (Emotion, String) {
        let name = attendant_name.to_lowercase();
        match role {
            AvatarRoleHint::Child => (Emotion::Excited, "spark_default".to_string()),
            AvatarRoleHint::Teen => (Emotion::Cool, "vex_default".to_string()),
            AvatarRoleHint::Parent if name.contains("griff") => {
                (Emotion::Stern, "griff_default".to_string())
            }
            AvatarRoleHint::Parent => (Emotion::Composed, "sable_default".to_string()),
            AvatarRoleHint::Elder => (Emotion::Neutral, "griff_default".to_string()),
            AvatarRoleHint::Guest => (Emotion::Neutral, "default".to_string()),
        }
    }

    pub fn rig(&self) -> AvatarRig {
        AvatarRig::preset_for_skin(&self.current_skin)
    }

    pub fn set_speaking_state(&mut self, visemes: &[VisemeFrame]) {
        self.is_speaking = true;
        self.is_listening = false;
        self.is_thinking = false;
        self.viseme_queue = visemes.to_vec();
        self.speaking_elapsed_ms = 0.0;
        if let Some(frame) = visemes.first() {
            self.apply_viseme(frame);
        }
    }

    pub fn set_listening_state(&mut self) {
        self.is_speaking = false;
        self.is_listening = true;
        self.is_thinking = false;
        self.viseme_queue.clear();
        self.speaking_elapsed_ms = 0.0;
        self.mouth_shape = MouthShape::default();
    }

    pub fn set_thinking_state(&mut self) {
        self.is_speaking = false;
        self.is_listening = false;
        self.is_thinking = true;
        self.viseme_queue.clear();
        self.speaking_elapsed_ms = 0.0;
    }

    pub fn set_emotion(&mut self, emotion: Emotion) {
        self.current_emotion = emotion;
        self.overlay = Self::overlay_for_emotion(emotion, self.role);
    }

    fn overlay_for_emotion(emotion: Emotion, role: AvatarRoleHint) -> Option<String> {
        match emotion {
            Emotion::Celebratory => Some("confetti".into()),
            Emotion::Concerned => Some("sweat_drop".into()),
            Emotion::Urgent => Some("anger_mark".into()),
            Emotion::Playful if role == AvatarRoleHint::Child => Some("blush".into()),
            Emotion::Cool if role == AvatarRoleHint::Teen => Some("smirk_sparkle".into()),
            Emotion::Composed if role == AvatarRoleHint::Parent => Some("calm_glow".into()),
            Emotion::Stern if role == AvatarRoleHint::Parent || role == AvatarRoleHint::Elder => {
                Some("dad_smirk".into())
            }
            Emotion::Excited if role == AvatarRoleHint::Child => Some("star_eyes".into()),
            _ => None,
        }
    }

    pub fn change_skin(&mut self, skin_id: &str) {
        self.current_skin = skin_id.to_string();
    }

    pub fn activity_state(&self) -> String {
        if self.is_speaking {
            "speaking".into()
        } else if self.is_listening {
            "listening".into()
        } else if self.is_thinking {
            "thinking".into()
        } else {
            "idle".into()
        }
    }

    /// Update animation state (target 30fps from Desktop render loop).
    pub fn update(&mut self, dt: f32) {
        let rig = self.rig();
        let idle = rig.idle_offsets(&self.current_skin, self.breathing_phase);

        // Breathing cycle (~2s period)
        self.breathing_phase = (self.breathing_phase + dt * 0.5) % 1.0;

        // Blinking
        if !self.eye_state.is_blinking {
            self.eye_state.blink_timer -= dt;
            if self.eye_state.blink_timer <= 0.0 {
                self.eye_state.is_blinking = true;
                self.eye_state.blink_timer = 0.12;
            }
        } else {
            self.eye_state.blink_timer -= dt;
            if self.eye_state.blink_timer <= 0.0 {
                self.eye_state.is_blinking = false;
                self.eye_state.blink_timer = 2.0 + rand::random::<f32>() * 4.0;
            }
        }

        self.eye_state.openness = if self.eye_state.is_blinking {
            0.08
        } else if self.is_thinking {
            0.85
        } else if self.current_emotion == Emotion::Sleepy {
            0.55
        } else {
            1.0
        };

        // Role idle gaze + head motion
        if !self.is_speaking {
            self.eye_state.gaze_x = idle.gaze_x;
            self.eye_state.gaze_y = idle.gaze_y;
        }

        if self.is_listening {
            self.head_tilt = 3.0 + idle.head_tilt * 0.5;
            self.eye_state.gaze_y = -0.08;
        } else if self.is_thinking {
            self.head_tilt = -2.0 + (self.breathing_phase * std::f32::consts::TAU).sin();
            self.eye_state.gaze_x = 0.18;
            self.eye_state.gaze_y = 0.12;
        } else if !self.is_speaking {
            self.head_tilt = idle.head_tilt
                + (self.breathing_phase * std::f32::consts::TAU).sin() * 1.5;
        }

        // Viseme lip-sync driven by voice pipeline timestamps
        if self.is_speaking {
            self.speaking_elapsed_ms += dt * 1000.0;
            if self.viseme_playback_complete() {
                self.is_speaking = false;
                self.mouth_shape = rig.viseme_to_mouth(Viseme::Silence, 1.0);
            } else if let Some(frame) = self.active_viseme_frame().cloned() {
                self.apply_viseme(&frame);
            } else {
                // Gap between frames — hold closed mouth until next viseme.
                self.mouth_shape = rig.viseme_to_mouth(Viseme::Silence, 1.0);
            }
        }
    }

    /// Active viseme frame at the current playback position, if any.
    pub fn active_viseme_frame(&self) -> Option<&VisemeFrame> {
        self.viseme_queue.iter().find(|f| {
            self.speaking_elapsed_ms >= f.timestamp_ms
                && self.speaking_elapsed_ms < f.timestamp_ms + f.duration_ms
        })
    }

    /// True when elapsed time is past the final queued viseme.
    pub fn viseme_playback_complete(&self) -> bool {
        let Some(last) = self.viseme_queue.last() else {
            return true;
        };
        self.speaking_elapsed_ms >= last.timestamp_ms + last.duration_ms
    }

    fn apply_viseme(&mut self, frame: &VisemeFrame) {
        let rig = self.rig();
        self.mouth_shape = rig.viseme_to_mouth(frame.viseme, frame.intensity);
    }

    /// Serialize to JSON for UI rendering (contract-aligned subset).
    ///
    /// When the current skin exists under `~/.ta/avatars/`, the packet includes a real
    /// `atlas.path` pointing at the on-disk PNG atlas.
    pub fn to_render_packet(&self) -> serde_json::Value {
        let _ = SkinLoader::ensure_defaults_installed();
        let renderer = match SkinLoader::load_default_or_bootstrap(&self.current_skin) {
            Ok(pack) if pack.atlas_path.exists() => AvatarRenderer::default().with_skin(pack),
            _ => AvatarRenderer::default(),
        };
        renderer.to_render_packet(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_visemes() -> Vec<VisemeFrame> {
        vec![
            VisemeFrame {
                timestamp_ms: 0.0,
                viseme: Viseme::Silence,
                intensity: 0.0,
                duration_ms: 50.0,
            },
            VisemeFrame {
                timestamp_ms: 50.0,
                viseme: Viseme::AA,
                intensity: 0.85,
                duration_ms: 120.0,
            },
            VisemeFrame {
                timestamp_ms: 170.0,
                viseme: Viseme::IY,
                intensity: 0.9,
                duration_ms: 100.0,
            },
        ]
    }

    #[test]
    fn role_defaults_for_four_attendants() {
        let spark = AvatarState::new(AvatarRoleHint::Child, "Spark");
        let vex = AvatarState::new(AvatarRoleHint::Teen, "Vex");
        let sable = AvatarState::new(AvatarRoleHint::Parent, "Sable");
        let griff = AvatarState::new(AvatarRoleHint::Parent, "Griff");

        assert_eq!(spark.current_skin, "spark_default");
        assert_eq!(vex.current_skin, "vex_default");
        assert_eq!(sable.current_skin, "sable_default");
        assert_eq!(griff.current_skin, "griff_default");
    }

    #[test]
    fn viseme_lip_sync_at_30fps_cadence() {
        use ta_voice::PhonemeToVisemeMap;

        let map = PhonemeToVisemeMap::default();
        let phonemes = vec![("AE".into(), 0.0, 100.0), ("IY".into(), 100.0, 100.0)];
        let frames = map.map_phonemes(&phonemes);

        let frame_ms = 1000.0 / 30.0;
        for frame in &frames {
            assert!(
                (frame.duration_ms - frame_ms).abs() <= 0.01 || frame.duration_ms < frame_ms,
                "viseme frame duration {} ms (expected ~{frame_ms} ms)",
                frame.duration_ms
            );
        }
        assert!(frames.len() >= 4, "100 ms phonemes should yield multiple 30 fps frames");

        let mut state = AvatarState::new(AvatarRoleHint::Child, "Spark");
        state.set_speaking_state(&frames);

        let dt = 1.0 / 30.0;
        state.update(dt);
        assert!(state.is_speaking);
        assert_eq!(state.mouth_shape.current_viseme.as_deref(), Some("ae"));

        // Advance through the AE segment (~3 frames) then into IY.
        for _ in 0..3 {
            state.update(dt);
        }
        assert_eq!(state.mouth_shape.current_viseme.as_deref(), Some("iy"));
    }

    #[test]
    fn viseme_lip_sync_advances_with_time() {
        let mut state = AvatarState::new(AvatarRoleHint::Child, "Spark");
        state.set_speaking_state(&sample_visemes());

        state.update(0.0);
        assert_eq!(state.mouth_shape.current_viseme.as_deref(), Some("sil"));

        state.update(0.06);
        assert_eq!(state.mouth_shape.current_viseme.as_deref(), Some("ae"));
        assert!(state.mouth_shape.openness > 0.4);

        state.update(0.12);
        assert_eq!(state.mouth_shape.current_viseme.as_deref(), Some("iy"));
    }

    #[test]
    fn emotion_overlays_per_role() {
        let mut spark = AvatarState::new(AvatarRoleHint::Child, "Spark");
        spark.set_emotion(Emotion::Playful);
        assert_eq!(spark.overlay.as_deref(), Some("blush"));

        let mut vex = AvatarState::new(AvatarRoleHint::Teen, "Vex");
        vex.set_emotion(Emotion::Cool);
        assert_eq!(vex.overlay.as_deref(), Some("smirk_sparkle"));

        let mut sable = AvatarState::new(AvatarRoleHint::Parent, "Sable");
        sable.set_emotion(Emotion::Celebratory);
        assert_eq!(sable.overlay.as_deref(), Some("confetti"));
    }

    #[test]
    fn speaking_ends_after_viseme_queue() {
        let mut state = AvatarState::new(AvatarRoleHint::Teen, "Vex");
        state.set_speaking_state(&[VisemeFrame {
            timestamp_ms: 0.0,
            viseme: Viseme::EH_AY,
            intensity: 1.0,
            duration_ms: 40.0,
        }]);

        state.update(0.02);
        assert!(state.is_speaking);

        state.update(0.025);
        assert!(!state.is_speaking);
    }

    #[test]
    fn render_packet_round_trips_contract() {
        let mut state = AvatarState::new(AvatarRoleHint::Parent, "Sable");
        state.set_listening_state();
        state.update(1.0 / 30.0);

        let packet = state.to_render_packet();
        assert_eq!(packet["attendant_name"], "Sable");
        assert_eq!(packet["state"], "listening");
        assert_eq!(packet["skin"], "sable_default");
        assert!(packet["mouth"].is_object());
        assert!(packet["eyes"].is_object());
        assert!(packet["rig"]["deform"].is_object());
        assert!(packet["rig"]["bones"].is_object());
        assert!(packet["idle"].is_object());
        assert_eq!(packet["atlas"]["width"], 512);
        assert_eq!(packet["atlas"]["height"], 512);
        assert!(packet["atlas"]["path"].is_string());

        let parsed: AvatarPacket = serde_json::from_value(packet).expect("AvatarPacket schema");
        assert_eq!(parsed.state, "listening");
        assert_eq!(parsed.skin, "sable_default");
        assert!(parsed.lip_sync.is_none());
    }

    #[test]
    fn speaking_render_packet_includes_lip_sync() {
        let mut state = AvatarState::new(AvatarRoleHint::Child, "Spark");
        state.set_speaking_state(&sample_visemes());
        state.update(1.0 / 30.0);

        let packet = state.to_render_packet();
        assert_eq!(packet["state"], "speaking");
        assert!(packet["lip_sync"]["active_frame"]["viseme"].is_string());
        assert!(packet["mouth"]["openness"].as_f64().unwrap() > 0.0);

        let parsed: AvatarPacket = serde_json::from_value(packet).expect("AvatarPacket schema");
        assert_eq!(parsed.state, "speaking");
        assert!(parsed.lip_sync.is_some());
    }
}

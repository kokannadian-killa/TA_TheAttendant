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
//! Avatar renderer — WebGL-friendly render packets for Desktop/Mobile UI.

use crate::rig::{AvatarRig, IdleOffsets, MeshDeformParams};
use crate::skin_loader::SkinPack;
use crate::{AvatarState, Emotion, EyeState, MouthShape, VisemeFrame};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;

/// Active viseme frame included in render packets while `state == "speaking"`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LipSyncPacket {
    /// Milliseconds since `set_speaking_state` (matches viseme queue timestamps).
    pub elapsed_ms: f32,
    /// Viseme frame active at this render tick.
    pub active_frame: VisemeFrame,
}

/// Contract-aligned packet plus rig/atlas data for the WebGL render loop.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AvatarPacket {
    pub attendant_name: String,
    pub emotion: Emotion,
    pub emotion_intensity: f32,
    pub mouth: MouthShape,
    pub eyes: EyeState,
    pub head_tilt: f32,
    pub breathing: f32,
    pub state: String,
    pub skin: String,
    pub overlay: Option<String>,
    /// Present only while speaking; drives lip-sync overlays in Desktop UI.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lip_sync: Option<LipSyncPacket>,
    pub atlas: AtlasInfo,
    pub rig: RigPacket,
    pub idle: IdleOffsets,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AtlasInfo {
    pub path: String,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RigPacket {
    pub bones: HashMap<String, [f32; 4]>,
    pub mesh_vertices: usize,
    pub deform: MeshDeformParams,
}

pub struct AvatarRenderer {
    pub target_fps: u32,
    skin: Option<SkinPack>,
}

impl Default for AvatarRenderer {
    fn default() -> Self {
        Self {
            target_fps: 30,
            skin: None,
        }
    }
}

impl AvatarRenderer {
    pub fn new(target_fps: u32) -> Self {
        Self {
            target_fps,
            skin: None,
        }
    }

    pub fn with_skin(mut self, skin: SkinPack) -> Self {
        self.skin = Some(skin);
        self
    }

    pub fn set_skin(&mut self, skin: SkinPack) {
        self.skin = Some(skin);
    }

    fn rig_for(&self, state: &AvatarState) -> &AvatarRig {
        self.skin
            .as_ref()
            .map(|s| &s.rig)
            .unwrap_or_else(|| static_rig(state))
    }

    pub fn to_render_packet(&self, state: &AvatarState) -> Value {
        let packet = self.build_packet(state);
        serde_json::to_value(packet).unwrap_or_else(|_| {
            serde_json::json!({
                "attendant_name": state.attendant_name,
                "state": state.activity_state(),
                "skin": state.current_skin,
            })
        })
    }

    pub fn build_packet(&self, state: &AvatarState) -> AvatarPacket {
        let rig = self.rig_for(state);
        let deform = rig.emotion_deform(state.current_emotion, state.emotion_intensity);
        let idle = rig.idle_offsets(&state.current_skin, state.breathing_phase);

        let mut bones: HashMap<String, [f32; 4]> = rig
            .bone_map()
            .into_iter()
            .map(|(name, t)| {
                (
                    name,
                    [t.x, t.y, t.rotation, t.scale],
                )
            })
            .collect();

        if let Some(root) = bones.get_mut("root") {
            root[1] += idle.body_bounce;
        }

        let atlas = self.skin.as_ref().map(|s| AtlasInfo {
            path: s.atlas_path.to_string_lossy().into_owned(),
            width: s.atlas_width,
            height: s.atlas_height,
        }).unwrap_or(AtlasInfo {
            path: String::new(),
            width: 512,
            height: 512,
        });

        let overlay = state
            .overlay
            .clone()
            .or(idle.overlay.clone());

        let lip_sync = if state.is_speaking {
            state.active_viseme_frame().cloned().map(|active_frame| LipSyncPacket {
                elapsed_ms: state.speaking_elapsed_ms,
                active_frame,
            })
        } else {
            None
        };

        AvatarPacket {
            attendant_name: state.attendant_name.clone(),
            emotion: state.current_emotion,
            emotion_intensity: state.emotion_intensity,
            mouth: state.mouth_shape.clone(),
            eyes: state.eye_state.clone(),
            head_tilt: state.head_tilt + idle.head_tilt,
            breathing: state.breathing_phase,
            state: state.activity_state(),
            skin: state.current_skin.clone(),
            overlay,
            lip_sync,
            atlas,
            rig: RigPacket {
                bones,
                mesh_vertices: rig.mesh_vertices,
                deform,
            },
            idle,
        }
    }
}

fn static_rig(state: &AvatarState) -> &'static AvatarRig {
    use std::sync::OnceLock;
    static SPARK: OnceLock<AvatarRig> = OnceLock::new();
    static VEX: OnceLock<AvatarRig> = OnceLock::new();
    static SABLE: OnceLock<AvatarRig> = OnceLock::new();
    static GRIFF: OnceLock<AvatarRig> = OnceLock::new();
    static DEFAULT: OnceLock<AvatarRig> = OnceLock::new();

    let skin = state.current_skin.as_str();
    if skin.contains("spark") {
        SPARK.get_or_init(|| AvatarRig::preset_for_skin("spark"))
    } else if skin.contains("vex") {
        VEX.get_or_init(|| AvatarRig::preset_for_skin("vex"))
    } else if skin.contains("sable") {
        SABLE.get_or_init(|| AvatarRig::preset_for_skin("sable"))
    } else if skin.contains("griff") {
        GRIFF.get_or_init(|| AvatarRig::preset_for_skin("griff"))
    } else {
        DEFAULT.get_or_init(AvatarRig::default)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::AvatarRoleHint;
    use crate::SkinLoader;
    use ta_voice::{Viseme, VisemeFrame};

    #[test]
    fn render_packet_with_skin_includes_atlas_path() {
        let dir = std::env::temp_dir().join(format!("ta_avatar_render_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);

        let pack = SkinLoader::bootstrap_defaults(Some(&dir))
            .unwrap()
            .into_iter()
            .find(|p| p.skin_id == "spark_default")
            .unwrap();

        let mut state = AvatarState::new(AvatarRoleHint::Child, "Spark");
        state.set_speaking_state(&[VisemeFrame {
            timestamp_ms: 0.0,
            viseme: Viseme::IY,
            intensity: 0.9,
            duration_ms: 120.0,
        }]);
        state.update(1.0 / 30.0);

        let renderer = AvatarRenderer::default().with_skin(pack);
        let v = renderer.to_render_packet(&state);

        assert_eq!(v["attendant_name"], "Spark");
        assert_eq!(v["state"], "speaking");
        assert!(v["mouth"]["openness"].as_f64().unwrap() > 0.0);
        assert_eq!(v["mouth"]["current_viseme"], "iy");
        assert!(v["lip_sync"]["active_frame"]["viseme"].is_string());
        assert!(v["lip_sync"]["elapsed_ms"].as_f64().unwrap() >= 0.0);
        assert!(v["rig"]["bones"].is_object());
        assert_eq!(v["atlas"]["width"], 512);
        assert!(v["atlas"]["path"].as_str().unwrap().ends_with("atlas.png"));

        let _ = std::fs::remove_dir_all(&dir);
    }
}

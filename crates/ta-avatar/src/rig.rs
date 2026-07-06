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
//! Avatar rig — bone mapping, mesh deform params, viseme mouth shapes.

use crate::{Emotion, MouthShape};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;
use ta_voice::Viseme;

/// 2D bone transform for WebGL skinning (x, y, rotation_rad, scale).
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct BoneTransform {
    pub x: f32,
    pub y: f32,
    pub rotation: f32,
    pub scale: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Bone {
    pub name: String,
    pub parent: Option<String>,
    /// Legacy 4-float layout: [x, y, rotation, scale].
    pub transform: [f32; 4],
}

impl Bone {
    pub fn to_transform(&self) -> BoneTransform {
        BoneTransform {
            x: self.transform[0],
            y: self.transform[1],
            rotation: self.transform[2],
            scale: self.transform[3].max(0.01),
        }
    }
}

/// Per-vertex deform weights for mouth / brow regions.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct MeshDeformParams {
    pub mouth_corner_left: [f32; 2],
    pub mouth_corner_right: [f32; 2],
    pub jaw_offset: f32,
    pub brow_left_lift: f32,
    pub brow_right_lift: f32,
    pub cheek_puff: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AvatarRig {
    pub bones: Vec<Bone>,
    pub mesh_vertices: usize,
    #[serde(default)]
    pub mouth_region: Option<String>,
    #[serde(default)]
    pub default_deform: MeshDeformParams,
}

impl Default for AvatarRig {
    fn default() -> Self {
        Self::preset_for_skin("default")
    }
}

impl AvatarRig {
    pub fn from_json(path: &Path) -> anyhow::Result<Self> {
        if path.exists() {
            let raw = std::fs::read_to_string(path)?;
            let rig: AvatarRig = serde_json::from_str(&raw)?;
            Ok(rig)
        } else {
            let skin_id = path
                .parent()
                .and_then(|p| p.file_name())
                .and_then(|n| n.to_str())
                .unwrap_or("default");
            Ok(Self::preset_for_skin(skin_id))
        }
    }

    /// Built-in rig presets when no rig.json is present on disk.
    pub fn preset_for_skin(skin_id: &str) -> Self {
        let base = skin_id
            .strip_suffix("_default")
            .or_else(|| skin_id.strip_prefix("skin_"))
            .unwrap_or(skin_id);

        let (bones, deform) = match base {
            "spark" => (Self::child_bones(), Self::bouncy_deform()),
            "vex" => (Self::teen_bones(), Self::lean_deform()),
            "sable" => (Self::parent_bones(), Self::composed_deform()),
            "griff" => (Self::griff_bones(), Self::stoic_deform()),
            _ => (Self::neutral_bones(), MeshDeformParams::default()),
        };

        Self {
            bones,
            mesh_vertices: 48,
            mouth_region: Some("mouth".into()),
            default_deform: deform,
        }
    }

    pub fn bone_map(&self) -> HashMap<String, BoneTransform> {
        self.bones
            .iter()
            .map(|b| (b.name.clone(), b.to_transform()))
            .collect()
    }

    /// Map a viseme + intensity to drawable mouth parameters.
    pub fn viseme_to_mouth(&self, viseme: Viseme, intensity: f32) -> MouthShape {
        let t = intensity.clamp(0.0, 1.0);
        let base = self.default_deform.jaw_offset;

        let (openness, width, corner_lift, label) = match viseme {
            Viseme::Silence => (0.05, 0.45, 0.0, "sil"),
            Viseme::AE_AH | Viseme::AA => (0.75 * t + base, 0.55, 0.05, "ae"),
            Viseme::AO => (0.65 * t + base, 0.5, -0.02, "ao"),
            Viseme::EH_AY => (0.55 * t + base, 0.65, 0.12, "eh"),
            Viseme::ER => (0.45 * t + base, 0.5, 0.0, "er"),
            Viseme::IY => (0.35 * t + base, 0.7, 0.18, "iy"),
            Viseme::UW => (0.4 * t + base, 0.35, 0.1, "uw"),
            Viseme::O_OY => (0.6 * t + base, 0.42, 0.08, "oy"),
            Viseme::SH_CH_JH => (0.25 * t + base, 0.48, 0.05, "sh"),
            Viseme::TH => (0.3 * t + base, 0.52, 0.0, "th"),
            Viseme::F_V => (0.2 * t + base, 0.5, 0.0, "fv"),
            Viseme::S_Z => (0.18 * t + base, 0.55, 0.02, "sz"),
            Viseme::P_B_M => (0.05, 0.4, 0.0, "pbm"),
            Viseme::T_D_N => (0.22 * t + base, 0.5, 0.0, "tdn"),
            Viseme::K_G_NG => (0.35 * t + base, 0.48, 0.0, "kg"),
            Viseme::W => (0.3 * t + base, 0.32, 0.12, "w"),
            Viseme::L => (0.28 * t + base, 0.58, 0.06, "l"),
            Viseme::R => (0.32 * t + base, 0.52, 0.04, "r"),
        };

        MouthShape {
            openness,
            width,
            corner_lift,
            current_viseme: Some(label.to_string()),
        }
    }

    /// Emotional overlay adjusts mesh deform + bone offsets.
    pub fn emotion_deform(&self, emotion: Emotion, intensity: f32) -> MeshDeformParams {
        let mut d = self.default_deform;
        let k = intensity.clamp(0.0, 1.0);

        match emotion {
            Emotion::Happy | Emotion::Celebratory | Emotion::Excited => {
                d.mouth_corner_left[1] += 0.08 * k;
                d.mouth_corner_right[1] += 0.08 * k;
                d.brow_left_lift = 0.06 * k;
                d.brow_right_lift = 0.06 * k;
            }
            Emotion::Concerned => {
                d.brow_left_lift = 0.1 * k;
                d.brow_right_lift = 0.1 * k;
                d.jaw_offset = -0.02 * k;
            }
            Emotion::Urgent | Emotion::Stern => {
                d.brow_left_lift = 0.14 * k;
                d.brow_right_lift = 0.14 * k;
                d.jaw_offset = 0.03 * k;
            }
            Emotion::Sleepy => {
                d.brow_left_lift = -0.08 * k;
                d.brow_right_lift = -0.08 * k;
                d.jaw_offset = 0.04 * k;
            }
            Emotion::Playful | Emotion::Cool => {
                d.mouth_corner_left[0] -= 0.04 * k;
                d.mouth_corner_right[0] += 0.04 * k;
            }
            Emotion::Composed => {
                d.jaw_offset = -0.01 * k;
            }
            Emotion::Neutral => {}
        }

        d
    }

    /// Role-specific idle micro-motion applied on top of breathing phase.
    pub fn idle_offsets(&self, role_skin: &str, phase: f32) -> IdleOffsets {
        let base = role_skin
            .strip_suffix("_default")
            .unwrap_or(role_skin);

        let tau = std::f32::consts::TAU * phase;
        match base {
            "spark" => IdleOffsets {
                body_bounce: (tau * 2.0).sin() * 4.0,
                head_tilt: (tau).sin() * 3.0,
                gaze_x: (tau * 0.7).sin() * 0.15,
                gaze_y: (tau * 1.1).cos().abs() * 0.1,
                overlay: None,
            },
            "vex" => IdleOffsets {
                body_bounce: 0.0,
                head_tilt: -4.0 + (tau * 0.5).sin() * 2.0,
                gaze_x: 0.12 + (tau * 0.3).sin() * 0.05,
                gaze_y: -0.05,
                overlay: Some("lean".into()),
            },
            "sable" => IdleOffsets {
                body_bounce: (tau).sin() * 1.0,
                head_tilt: (tau * 0.4).sin() * 1.5,
                gaze_x: 0.0,
                gaze_y: 0.0,
                overlay: Some("cuff_adjust".into()),
            },
            "griff" => IdleOffsets {
                body_bounce: (tau * 0.6).sin() * 0.8,
                head_tilt: (tau * 0.35).sin() * 1.0,
                gaze_x: (tau * 0.25).sin() * 0.04,
                gaze_y: 0.02,
                overlay: Some("dad_smirk".into()),
            },
            _ => IdleOffsets::default(),
        }
    }

    fn neutral_bones() -> Vec<Bone> {
        vec![
            bone("root", None, [0.0, 0.0, 0.0, 1.0]),
            bone("head", Some("root"), [0.0, -40.0, 0.0, 1.0]),
            bone("mouth", Some("head"), [0.0, 18.0, 0.0, 1.0]),
        ]
    }

    fn child_bones() -> Vec<Bone> {
        vec![
            bone("root", None, [0.0, 8.0, 0.0, 1.05]),
            bone("head", Some("root"), [0.0, -36.0, 0.0, 1.12]),
            bone("mouth", Some("head"), [0.0, 20.0, 0.0, 1.0]),
            bone("eye_l", Some("head"), [-14.0, -8.0, 0.0, 1.15]),
            bone("eye_r", Some("head"), [14.0, -8.0, 0.0, 1.15]),
        ]
    }

    fn teen_bones() -> Vec<Bone> {
        vec![
            bone("root", None, [0.0, 0.0, -0.08, 1.0]),
            bone("head", Some("root"), [4.0, -38.0, -0.05, 1.0]),
            bone("mouth", Some("head"), [2.0, 16.0, 0.03, 1.0]),
        ]
    }

    fn parent_bones() -> Vec<Bone> {
        vec![
            bone("root", None, [0.0, 0.0, 0.0, 1.0]),
            bone("head", Some("root"), [0.0, -42.0, 0.0, 1.0]),
            bone("mouth", Some("head"), [0.0, 15.0, 0.0, 1.0]),
            bone("hand_l", Some("root"), [-28.0, 10.0, 0.15, 1.0]),
        ]
    }

    fn griff_bones() -> Vec<Bone> {
        vec![
            bone("root", None, [0.0, 0.0, 0.0, 1.0]),
            bone("head", Some("root"), [0.0, -40.0, 0.0, 1.0]),
            bone("mouth", Some("head"), [0.0, 17.0, 0.02, 1.0]),
            bone("brow", Some("head"), [0.0, -6.0, 0.0, 1.0]),
        ]
    }

    fn bouncy_deform() -> MeshDeformParams {
        MeshDeformParams {
            jaw_offset: 0.02,
            ..Default::default()
        }
    }

    fn lean_deform() -> MeshDeformParams {
        MeshDeformParams {
            mouth_corner_left: [-0.03, 0.02],
            mouth_corner_right: [0.05, 0.04],
            ..Default::default()
        }
    }

    fn composed_deform() -> MeshDeformParams {
        MeshDeformParams {
            jaw_offset: -0.01,
            brow_left_lift: 0.02,
            brow_right_lift: 0.02,
            ..Default::default()
        }
    }

    fn stoic_deform() -> MeshDeformParams {
        MeshDeformParams {
            jaw_offset: 0.0,
            brow_left_lift: 0.04,
            brow_right_lift: 0.04,
            ..Default::default()
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct IdleOffsets {
    pub body_bounce: f32,
    pub head_tilt: f32,
    pub gaze_x: f32,
    pub gaze_y: f32,
    pub overlay: Option<String>,
}

fn bone(name: &str, parent: Option<&str>, transform: [f32; 4]) -> Bone {
    Bone {
        name: name.to_string(),
        parent: parent.map(str::to_string),
        transform,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn viseme_openness_scales_with_intensity() {
        let rig = AvatarRig::preset_for_skin("spark_default");
        let closed = rig.viseme_to_mouth(Viseme::Silence, 1.0);
        let open = rig.viseme_to_mouth(Viseme::AA, 1.0);
        assert!(open.openness > closed.openness);
    }

    #[test]
    fn emotion_deform_differs_by_emotion() {
        let rig = AvatarRig::default();
        let happy = rig.emotion_deform(Emotion::Happy, 1.0);
        let sleepy = rig.emotion_deform(Emotion::Sleepy, 1.0);
        assert!(happy.brow_left_lift > sleepy.brow_left_lift);
    }
}

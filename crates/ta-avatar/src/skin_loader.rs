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
//! Skin loader — PNG atlas + rig JSON from ~/.ta/avatars/.

use crate::rig::AvatarRig;
use anyhow::{Context, Result};
use image::GenericImageView;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// Built-in default skin IDs shipped with the crate.
pub const DEFAULT_SKIN_IDS: &[&str] = &[
    "spark_default",
    "vex_default",
    "sable_default",
    "griff_default",
];

#[derive(Debug, Clone)]
pub struct SkinPack {
    pub skin_id: String,
    pub atlas_path: PathBuf,
    pub atlas_width: u32,
    pub atlas_height: u32,
    pub rig: AvatarRig,
}

pub struct SkinLoader;

impl SkinLoader {
    /// Shipped placeholder assets bundled with the crate (`crates/ta-avatar/assets/`).
    pub fn bundled_assets_dir() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets")
    }

    /// Default avatar storage: `~/.ta/avatars/<skin_id>/`.
    pub fn default_avatars_dir() -> PathBuf {
        if let Ok(home) = std::env::var("HOME") {
            PathBuf::from(home).join(".ta/avatars")
        } else if let Ok(home) = std::env::var("USERPROFILE") {
            PathBuf::from(home).join(".ta/avatars")
        } else {
            PathBuf::from(".ta/avatars")
        }
    }

    pub fn load(skin_id: &str, avatars_dir: &Path) -> Result<SkinPack> {
        let skin_dir = avatars_dir.join(skin_id);
        let atlas_path = skin_dir.join("atlas.png");
        let rig_path = skin_dir.join("rig.json");

        let rig = AvatarRig::from_json(&rig_path)
            .with_context(|| format!("load rig for skin {skin_id}"))?;

        let (atlas_width, atlas_height) = if atlas_path.exists() {
            let img = image::open(&atlas_path)
                .with_context(|| format!("open atlas {}", atlas_path.display()))?;
            let (w, h) = img.dimensions();
            (w, h)
        } else {
            (512, 512)
        };

        Ok(SkinPack {
            skin_id: skin_id.to_string(),
            atlas_path,
            atlas_width,
            atlas_height,
            rig,
        })
    }

    pub fn load_default(skin_id: &str) -> Result<SkinPack> {
        Self::load(skin_id, &Self::default_avatars_dir())
    }

    /// List skin directories that contain at least a rig.json or atlas.png.
    pub fn list_skins(avatars_dir: &Path) -> Result<Vec<String>> {
        if !avatars_dir.exists() {
            return Ok(vec![]);
        }

        let mut skins = Vec::new();
        for entry in std::fs::read_dir(avatars_dir)? {
            let entry = entry?;
            if !entry.file_type()?.is_dir() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().into_owned();
            let has_atlas = entry.path().join("atlas.png").exists();
            let has_rig = entry.path().join("rig.json").exists();
            if has_atlas || has_rig {
                skins.push(name);
            }
        }
        skins.sort();
        Ok(skins)
    }

    /// Write a minimal dev skin pack (used by tests and local bootstrap).
    pub fn write_dev_skin(avatars_dir: &Path, skin_id: &str, rig: &AvatarRig) -> Result<SkinPack> {
        let skin_dir = avatars_dir.join(skin_id);
        std::fs::create_dir_all(&skin_dir)?;

        let rig_path = skin_dir.join("rig.json");
        std::fs::write(&rig_path, serde_json::to_string_pretty(rig)?)?;

        let atlas_path = skin_dir.join("atlas.png");
        if !atlas_path.exists() {
            let img = image::RgbaImage::from_pixel(512, 512, image::Rgba([200, 170, 140, 255]));
            img.save(&atlas_path)?;
        }

        Self::load(skin_id, avatars_dir)
    }

    /// Copy bundled default skins into `avatars_dir` when atlas or rig is missing.
    pub fn bootstrap_defaults(avatars_dir: Option<&Path>) -> Result<Vec<SkinPack>> {
        let avatars_dir = avatars_dir
            .map(Path::to_path_buf)
            .unwrap_or_else(Self::default_avatars_dir);
        std::fs::create_dir_all(&avatars_dir)?;

        let bundled = Self::bundled_assets_dir();
        let mut installed = Vec::new();

        for skin_id in DEFAULT_SKIN_IDS {
            let dest_dir = avatars_dir.join(skin_id);
            let dest_atlas = dest_dir.join("atlas.png");
            let dest_rig = dest_dir.join("rig.json");
            let src_dir = bundled.join(skin_id);
            let src_atlas = src_dir.join("atlas.png");
            let src_rig = src_dir.join("rig.json");

            if !dest_atlas.exists() || !dest_rig.exists() {
                std::fs::create_dir_all(&dest_dir)?;
                if src_atlas.exists() {
                    std::fs::copy(&src_atlas, &dest_atlas)
                        .with_context(|| format!("copy atlas for {skin_id}"))?;
                } else {
                    Self::write_placeholder_atlas(&dest_atlas, skin_id)?;
                }
                if src_rig.exists() {
                    std::fs::copy(&src_rig, &dest_rig)
                        .with_context(|| format!("copy rig for {skin_id}"))?;
                } else {
                    let rig = AvatarRig::preset_for_skin(skin_id);
                    std::fs::write(&dest_rig, serde_json::to_string_pretty(&rig)?)?;
                }
            }

            installed.push(Self::load(skin_id, &avatars_dir)?);
        }

        Ok(installed)
    }

    /// Idempotent first-run install to `~/.ta/avatars/` (runs at most once per process).
    pub fn ensure_defaults_installed() -> Result<()> {
        static ONCE: OnceLock<Result<()>> = OnceLock::new();
        match ONCE.get_or_init(|| Self::bootstrap_defaults(None).map(|_| ())) {
            Ok(()) => Ok(()),
            Err(e) => Err(anyhow::anyhow!("{e}")),
        }
    }

    /// Load a skin from the default avatars dir, bootstrapping bundled defaults if needed.
    pub fn load_default_or_bootstrap(skin_id: &str) -> Result<SkinPack> {
        let avatars_dir = Self::default_avatars_dir();
        let atlas_path = avatars_dir.join(skin_id).join("atlas.png");
        if !atlas_path.exists() {
            Self::bootstrap_defaults(Some(&avatars_dir))?;
        }
        Self::load(skin_id, &avatars_dir)
    }

    fn write_placeholder_atlas(path: &Path, skin_id: &str) -> Result<()> {
        let color = match skin_id {
            "spark_default" => image::Rgba([255, 200, 80, 255]),
            "vex_default" => image::Rgba([120, 90, 200, 255]),
            "sable_default" => image::Rgba([60, 120, 180, 255]),
            "griff_default" => image::Rgba([90, 140, 90, 255]),
            _ => image::Rgba([200, 170, 140, 255]),
        };
        let img = image::RgbaImage::from_pixel(512, 512, color);
        img.save(path).with_context(|| format!("write atlas {}", path.display()))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rig::AvatarRig;

    #[test]
    fn loads_skin_from_temp_dir() {
        let dir = std::env::temp_dir().join(format!("ta_avatar_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);

        let rig = AvatarRig::preset_for_skin("spark");
        let pack = SkinLoader::write_dev_skin(&dir, "spark_default", &rig).unwrap();

        assert_eq!(pack.skin_id, "spark_default");
        assert!(pack.atlas_path.exists());
        assert_eq!(pack.atlas_width, 512);
        assert!(pack.rig.mesh_vertices > 0);

        let listed = SkinLoader::list_skins(&dir).unwrap();
        assert!(listed.contains(&"spark_default".to_string()));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn falls_back_when_files_missing() {
        let dir = std::env::temp_dir().join(format!("ta_avatar_missing_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let pack = SkinLoader::load("vex_default", &dir).unwrap();
        assert_eq!(pack.atlas_width, 512);
        assert!(!pack.atlas_path.exists());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn bootstrap_installs_all_default_skins() {
        let dir = std::env::temp_dir().join(format!("ta_avatar_bootstrap_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);

        let packs = SkinLoader::bootstrap_defaults(Some(&dir)).unwrap();
        assert_eq!(packs.len(), DEFAULT_SKIN_IDS.len());

        for skin_id in DEFAULT_SKIN_IDS {
            let atlas = dir.join(skin_id).join("atlas.png");
            let rig = dir.join(skin_id).join("rig.json");
            assert!(atlas.exists(), "missing atlas for {skin_id}");
            assert!(rig.exists(), "missing rig for {skin_id}");
        }

        let listed = SkinLoader::list_skins(&dir).unwrap();
        for skin_id in DEFAULT_SKIN_IDS {
            assert!(listed.contains(&skin_id.to_string()));
        }

        // Idempotent re-run does not fail.
        let again = SkinLoader::bootstrap_defaults(Some(&dir)).unwrap();
        assert_eq!(again.len(), DEFAULT_SKIN_IDS.len());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn bundled_assets_exist_in_crate() {
        let bundled = SkinLoader::bundled_assets_dir();
        for skin_id in DEFAULT_SKIN_IDS {
            assert!(
                bundled.join(skin_id).join("atlas.png").exists(),
                "bundled atlas missing for {skin_id}"
            );
            assert!(
                bundled.join(skin_id).join("rig.json").exists(),
                "bundled rig missing for {skin_id}"
            );
        }
    }
}

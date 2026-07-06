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
//! Estate Connector — config helpers for the headless household hub.

use anyhow::{Context as AnyhowContext, Result};
use serde::Deserialize;
use std::path::{Path, PathBuf};

const ESTATE_DIR: &str = ".ta/estate";

#[derive(Debug, Clone, Deserialize)]
pub struct EstateToml {
    pub estate_id: Option<String>,
    pub mesh: Option<MeshSection>,
    pub llm: Option<LlmSection>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct MeshSection {
    pub enable_mdns: Option<bool>,
    pub faraday_test: Option<bool>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct LlmSection {
    pub model_file: Option<String>,
    pub context_length: Option<u32>,
    pub quantization: Option<String>,
}

pub struct EstateConfig {
    pub estate_id: String,
    pub data_dir: PathBuf,
    pub enable_mdns: bool,
    pub faraday_test: bool,
    pub llm_model_file: String,
    pub context_length: u32,
}

impl EstateConfig {
    pub fn load(data_dir: PathBuf) -> Result<Self> {
        let toml_path = data_dir.join("config.toml");
        if toml_path.exists() {
            Self::load_from_file(&toml_path, data_dir)
        } else {
            Ok(Self::defaults(data_dir))
        }
    }

    pub fn load_default() -> Result<Self> {
        let data_dir = dirs::home_dir()
            .map(|h| h.join(ESTATE_DIR))
            .ok_or_else(|| anyhow::anyhow!("no home directory"))?;
        Self::load(data_dir)
    }

    fn load_from_file(path: &Path, data_dir: PathBuf) -> Result<Self> {
        let text = std::fs::read_to_string(path)
            .with_context(|| format!("read estate config {:?}", path))?;
        let parsed: EstateToml = toml::from_str(&text).context("parse estate config.toml")?;

        let llm = parsed.llm.unwrap_or(LlmSection {
            model_file: None,
            context_length: None,
            quantization: None,
        });
        let mesh = parsed.mesh.unwrap_or(MeshSection {
            enable_mdns: None,
            faraday_test: None,
        });

        Ok(Self {
            estate_id: parsed
                .estate_id
                .unwrap_or_else(|| "local-estate".into()),
            data_dir: data_dir.clone(),
            enable_mdns: mesh.enable_mdns.unwrap_or(true),
            faraday_test: mesh.faraday_test.unwrap_or(false),
            llm_model_file: llm
                .model_file
                .unwrap_or_else(|| "models/estate-7b.gguf".into()),
            context_length: llm.context_length.unwrap_or(4096),
        })
    }

    fn defaults(data_dir: PathBuf) -> Self {
        Self {
            estate_id: "local-estate".into(),
            data_dir,
            enable_mdns: true,
            faraday_test: false,
            llm_model_file: "models/estate-7b.gguf".into(),
            context_length: 4096,
        }
    }

    pub fn llm_model_path(&self) -> PathBuf {
        let path = PathBuf::from(&self.llm_model_file);
        if path.is_absolute() {
            path
        } else {
            self.data_dir.join(path)
        }
    }

    pub fn models_dir(&self) -> PathBuf {
        self.data_dir.join("models")
    }

    pub fn personalities_dir(&self) -> PathBuf {
        dirs::home_dir()
            .map(|h| h.join(".ta/personalities"))
            .unwrap_or_else(|| PathBuf::from(".ta/personalities"))
    }

    pub fn ensure_layout(&self) -> Result<()> {
        std::fs::create_dir_all(self.models_dir())?;
        std::fs::create_dir_all(self.data_dir.join("mesh"))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static TEST_COUNTER: AtomicU64 = AtomicU64::new(0);

    fn test_dir(label: &str) -> PathBuf {
        let n = TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
        let base = std::env::var("TMPDIR")
            .map(PathBuf::from)
            .unwrap_or_else(|_| std::env::temp_dir());
        let dir = base.join(format!("{label}-{n}"));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn defaults_when_no_config() {
        let dir = test_dir("ta-estate-defaults");
        let cfg = EstateConfig::load(dir).unwrap();
        assert_eq!(cfg.estate_id, "local-estate");
        assert_eq!(cfg.context_length, 4096);
        assert!(cfg.llm_model_path().ends_with("estate-7b.gguf"));
    }

    #[test]
    fn parses_custom_config() {
        let dir = test_dir("ta-estate-custom");
        std::fs::write(
            dir.join("config.toml"),
            r#"
estate_id = "pi-hub-1"
[mesh]
enable_mdns = false
faraday_test = true
[llm]
model_file = "models/custom.gguf"
context_length = 8192
"#,
        )
        .unwrap();

        let cfg = EstateConfig::load(dir).unwrap();
        assert_eq!(cfg.estate_id, "pi-hub-1");
        assert!(!cfg.enable_mdns);
        assert!(cfg.faraday_test);
        assert_eq!(cfg.context_length, 8192);
        assert!(cfg.llm_model_path().ends_with("custom.gguf"));
    }
}

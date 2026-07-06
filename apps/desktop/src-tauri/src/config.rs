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
//! Desktop device config — LLM routing and family identity from `config.toml`.

use std::path::{Path, PathBuf};
use ta_core::{FamilyRole, Identity};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LlmMode {
    Local,
    Estate,
}

impl LlmMode {
    fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "local" => Some(Self::Local),
            "estate" => Some(Self::Estate),
            _ => None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct DesktopLlmConfig {
    pub mode: LlmMode,
    pub estate_ws_url: String,
}

impl Default for DesktopLlmConfig {
    fn default() -> Self {
        Self {
            mode: LlmMode::Local,
            estate_ws_url: default_estate_ws_url(),
        }
    }
}

pub fn default_estate_ws_url() -> String {
    std::env::var("TA_ESTATE_WS_URL").unwrap_or_else(|_| "ws://127.0.0.1:8473/ws".into())
}

fn ta_home() -> PathBuf {
    dirs::home_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join(".ta")
}

#[derive(Debug, Clone, serde::Deserialize, serde::Serialize, PartialEq)]
pub struct FamilyMemberConfig {
    pub id: String,
    pub name: String,
    pub attendant: String,
    pub role: String,
    #[serde(default = "default_skin")]
    pub avatar_skin: String,
}

fn default_skin() -> String {
    "default".into()
}

#[derive(serde::Deserialize, Default)]
struct FamilySection {
    #[serde(default)]
    members: Vec<FamilyMemberConfig>,
}

#[derive(serde::Deserialize, Default)]
struct DeviceConfigToml {
    member_id: Option<String>,
    llm_mode: Option<String>,
    estate_ws_url: Option<String>,
}

#[derive(serde::Deserialize, Default)]
struct EstateConfigToml {
    llm_mode: Option<String>,
    estate_ws_url: Option<String>,
    desktop: Option<DeviceConfigToml>,
    #[serde(default)]
    family: FamilySection,
}

pub fn parse_family_role(role: &str) -> FamilyRole {
    match role.to_ascii_lowercase().as_str() {
        "child" => FamilyRole::Child,
        "teen" => FamilyRole::Teen,
        "elder" => FamilyRole::Elder,
        "guest" => FamilyRole::Guest,
        _ => FamilyRole::Parent,
    }
}

pub fn default_family_members() -> Vec<FamilyMemberConfig> {
    vec![
        FamilyMemberConfig {
            id: "sable".into(),
            name: "Commander".into(),
            attendant: "Sable".into(),
            role: "parent".into(),
            avatar_skin: "default".into(),
        },
        FamilyMemberConfig {
            id: "spark".into(),
            name: "Sprout".into(),
            attendant: "Spark".into(),
            role: "child".into(),
            avatar_skin: "default".into(),
        },
        FamilyMemberConfig {
            id: "vex".into(),
            name: "Raven".into(),
            attendant: "Vex".into(),
            role: "teen".into(),
            avatar_skin: "default".into(),
        },
        FamilyMemberConfig {
            id: "griff".into(),
            name: "Chief".into(),
            attendant: "Griff".into(),
            role: "parent".into(),
            avatar_skin: "default".into(),
        },
    ]
}

pub fn load_family_members() -> Vec<FamilyMemberConfig> {
    let path = ta_home().join("estate").join("config.toml");
    if !path.exists() {
        return default_family_members();
    }
    let Ok(text) = std::fs::read_to_string(&path) else {
        return default_family_members();
    };
    let Ok(parsed) = toml::from_str::<EstateConfigToml>(&text) else {
        return default_family_members();
    };
    if parsed.family.members.is_empty() {
        default_family_members()
    } else {
        parsed.family.members
    }
}

/// Resolve active household member from `TA_MEMBER_ID`, device `config.toml`, or default roster.
/// Persist active household member to device `config.toml` (creates file if missing).
pub fn write_member_id(device_data_dir: &Path, member_id: &str) -> anyhow::Result<()> {
    let path = device_data_dir.join("config.toml");
    let mut parsed = if path.exists() {
        read_device_config(&path).unwrap_or_default()
    } else {
        DeviceConfigToml::default()
    };
    parsed.member_id = Some(member_id.to_string());
    let mut lines = Vec::new();
    if let Some(mode) = parsed.llm_mode.as_ref() {
        lines.push(format!(r#"llm_mode = "{mode}""#));
    }
    if let Some(url) = parsed.estate_ws_url.as_ref().filter(|u| !u.is_empty()) {
        lines.push(format!(r#"estate_ws_url = "{url}""#));
    }
    lines.push(format!(r#"member_id = "{member_id}""#));
    std::fs::create_dir_all(device_data_dir)?;
    std::fs::write(path, lines.join("\n") + "\n")?;
    Ok(())
}

pub fn resolve_member_id(device_data_dir: &Path) -> String {
    if let Ok(id) = std::env::var("TA_MEMBER_ID") {
        if !id.trim().is_empty() {
            return id.trim().to_string();
        }
    }

    let device_toml = device_data_dir.join("config.toml");
    if device_toml.exists() {
        if let Ok(parsed) = read_device_config(&device_toml) {
            if let Some(id) = parsed.member_id.filter(|id| !id.is_empty()) {
                return id;
            }
        }
    }

    "sable".into()
}

pub fn mesh_role_label(role: &FamilyRole) -> &'static str {
    match role {
        FamilyRole::Child => "child",
        FamilyRole::Teen => "teen",
        FamilyRole::Parent => "parent",
        FamilyRole::Elder => "elder",
        FamilyRole::Guest => "guest",
    }
}

/// Build Attendant identity from estate roster + device member selection.
pub fn load_identity(device_data_dir: &Path, estate_id: &str) -> Identity {
    let member_id = resolve_member_id(device_data_dir);
    let members = load_family_members();
    let member = members
        .iter()
        .find(|m| m.id == member_id)
        .or_else(|| members.first())
        .cloned()
        .unwrap_or_else(|| default_family_members()[0].clone());

    Identity {
        id: member.id.clone(),
        name: member.name.clone(),
        attendant_name: member.attendant.clone(),
        role: parse_family_role(&member.role),
        estate_id: estate_id.to_string(),
        avatar_skin: member.avatar_skin.clone(),
    }
}

/// Load LLM mode from `TA_LLM_MODE`, device `config.toml`, then `~/.ta/estate/config.toml`.
pub fn load_llm_config(device_data_dir: &Path) -> DesktopLlmConfig {
    let mut cfg = DesktopLlmConfig::default();

    if let Ok(env_mode) = std::env::var("TA_LLM_MODE") {
        if let Some(mode) = LlmMode::parse(&env_mode) {
            cfg.mode = mode;
        }
    }

    if let Ok(url) = std::env::var("TA_ESTATE_WS_URL") {
        if !url.is_empty() {
            cfg.estate_ws_url = url;
        }
    }

    let device_toml = device_data_dir.join("config.toml");
    if device_toml.exists() {
        if let Ok(parsed) = read_device_config(&device_toml) {
            apply_device_toml(&mut cfg, &parsed);
        }
    }

    // Estate hub config may set desktop defaults for the household.
    let estate_toml = ta_home().join("estate").join("config.toml");
    if estate_toml.exists() {
        if let Ok(parsed) = read_estate_config(&estate_toml) {
            apply_estate_toml(&mut cfg, &parsed);
        }
    }

    // Env wins over files for mode (re-apply after file merge).
    if let Ok(env_mode) = std::env::var("TA_LLM_MODE") {
        if let Some(mode) = LlmMode::parse(&env_mode) {
            cfg.mode = mode;
        }
    }

    cfg
}

fn read_device_config(path: &Path) -> anyhow::Result<DeviceConfigToml> {
    let text = std::fs::read_to_string(path)?;
    Ok(toml::from_str(&text)?)
}

fn read_estate_config(path: &Path) -> anyhow::Result<EstateConfigToml> {
    let text = std::fs::read_to_string(path)?;
    Ok(toml::from_str(&text)?)
}

fn apply_device_toml(cfg: &mut DesktopLlmConfig, parsed: &DeviceConfigToml) {
    if let Some(mode) = parsed.llm_mode.as_deref().and_then(LlmMode::parse) {
        cfg.mode = mode;
    }
    if let Some(url) = parsed.estate_ws_url.as_ref().filter(|u| !u.is_empty()) {
        cfg.estate_ws_url = url.clone();
    }
}

fn apply_estate_toml(cfg: &mut DesktopLlmConfig, parsed: &EstateConfigToml) {
    if let Some(desktop) = &parsed.desktop {
        apply_device_toml(cfg, desktop);
    }
    if let Some(mode) = parsed.llm_mode.as_deref().and_then(LlmMode::parse) {
        cfg.mode = mode;
    }
    if let Some(url) = parsed.estate_ws_url.as_ref().filter(|u| !u.is_empty()) {
        cfg.estate_ws_url = url.clone();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::sync::Mutex;

    static COUNTER: AtomicU64 = AtomicU64::new(0);
    /// Config tests mutate process env; serialize to avoid parallel flake.
    static ENV_LOCK: Mutex<()> = Mutex::new(());

    fn with_isolated_llm_env<F: FnOnce()>(f: F) {
        let _guard = ENV_LOCK.lock().unwrap();
        let prior_mode = std::env::var("TA_LLM_MODE").ok();
        let prior_url = std::env::var("TA_ESTATE_WS_URL").ok();
        std::env::remove_var("TA_LLM_MODE");
        std::env::remove_var("TA_ESTATE_WS_URL");
        f();
        std::env::remove_var("TA_LLM_MODE");
        std::env::remove_var("TA_ESTATE_WS_URL");
        if let Some(v) = prior_mode {
            std::env::set_var("TA_LLM_MODE", v);
        }
        if let Some(v) = prior_url {
            std::env::set_var("TA_ESTATE_WS_URL", v);
        }
    }

    fn temp_device_dir() -> PathBuf {
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let base = std::env::var("TMPDIR")
            .map(PathBuf::from)
            .unwrap_or_else(|_| std::env::temp_dir());
        let dir = base.join(format!("ta-desktop-cfg-{n}"));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn defaults_to_local() {
        with_isolated_llm_env(|| {
            let dir = temp_device_dir();
            let cfg = load_llm_config(&dir);
            assert_eq!(cfg.mode, LlmMode::Local);
            assert!(cfg.estate_ws_url.contains("8473"));
        });
    }

    #[test]
    fn reads_device_config() {
        with_isolated_llm_env(|| {
            let dir = temp_device_dir();
            std::fs::write(
                dir.join("config.toml"),
                r#"
llm_mode = "estate"
estate_ws_url = "ws://192.168.1.10:8473/ws"
"#,
            )
            .unwrap();
            let cfg = load_llm_config(&dir);
            assert_eq!(cfg.mode, LlmMode::Estate);
            assert_eq!(cfg.estate_ws_url, "ws://192.168.1.10:8473/ws");
        });
    }

    #[test]
    fn resolve_member_id_from_device_config() {
        let dir = temp_device_dir();
        std::fs::write(dir.join("config.toml"), r#"member_id = "vex""#).unwrap();
        assert_eq!(resolve_member_id(&dir), "vex");
    }

    #[test]
    fn write_member_id_preserves_llm_mode() {
        with_isolated_llm_env(|| {
            let dir = temp_device_dir();
            std::fs::write(
                dir.join("config.toml"),
                r#"
llm_mode = "estate"
estate_ws_url = "ws://192.168.1.10:8473/ws"
member_id = "sable"
"#,
            )
            .unwrap();
            write_member_id(&dir, "spark").unwrap();
            let cfg = load_llm_config(&dir);
            assert_eq!(cfg.mode, LlmMode::Estate);
            assert_eq!(resolve_member_id(&dir), "spark");
        });
    }

    #[test]
    fn load_identity_teen_from_member_id() {
        let dir = temp_device_dir();
        std::fs::write(dir.join("config.toml"), r#"member_id = "vex""#).unwrap();
        let identity = load_identity(&dir, "estate-test");
        assert_eq!(identity.id, "vex");
        assert_eq!(identity.attendant_name, "Vex");
        assert_eq!(identity.role, FamilyRole::Teen);
    }

    #[test]
    fn load_identity_child_from_member_id() {
        let dir = temp_device_dir();
        std::fs::write(dir.join("config.toml"), r#"member_id = "spark""#).unwrap();
        let identity = load_identity(&dir, "estate-test");
        assert_eq!(identity.role, FamilyRole::Child);
    }

    #[test]
    fn ta_llm_mode_env_overrides_device_config() {
        with_isolated_llm_env(|| {
            let dir = temp_device_dir();
            std::fs::write(
                dir.join("config.toml"),
                r#"llm_mode = "local""#,
            )
            .unwrap();

            std::env::set_var("TA_LLM_MODE", "estate");

            let cfg = load_llm_config(&dir);
            assert_eq!(cfg.mode, LlmMode::Estate);
        });
    }
}

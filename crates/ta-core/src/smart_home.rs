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
//! Smart Home — bedtime sequence orchestration behind device trait stubs.
//!
//! Licensed integrations (`HueApiClient`, `NestApiClient`) require Smart Home module SKU
//! (store wiring TBD). Use [`execute_licensed`] to gate live API calls.
//!
//! OAuth tokens load from `~/.ta/smart_home.toml` when present (Gate 5 / Wave C6).

use anyhow::{bail, Context as AnyhowContext, Result};
use async_trait::async_trait;
use serde::Deserialize;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use tracing::info;

const SMART_HOME_CONFIG: &str = ".ta/smart_home.toml";

/// Hue bridge + OAuth token from user config (`~/.ta/smart_home.toml`).
#[derive(Debug, Clone, Deserialize, Default)]
pub struct HueOAuthConfig {
    pub bridge_ip: Option<String>,
    pub username: Option<String>,
    pub client_id: Option<String>,
    pub access_token: Option<String>,
}

/// Google Nest SDM OAuth from user config.
#[derive(Debug, Clone, Deserialize, Default)]
pub struct NestOAuthConfig {
    pub project_id: Option<String>,
    pub client_id: Option<String>,
    pub refresh_token: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct SmartHomeUserConfig {
    #[serde(default)]
    pub hue: HueOAuthConfig,
    #[serde(default)]
    pub nest: NestOAuthConfig,
}

impl SmartHomeUserConfig {
    pub fn load_from_home() -> Self {
        Self::load_from_path(
            dirs::home_dir()
                .map(|h| h.join(SMART_HOME_CONFIG))
                .unwrap_or_else(|| PathBuf::from(SMART_HOME_CONFIG)),
        )
    }

    pub fn load_from_path(path: PathBuf) -> Self {
        if !path.is_file() {
            return Self::default();
        }
        match std::fs::read_to_string(&path) {
            Ok(raw) => toml::from_str(&raw).unwrap_or_default(),
            Err(_) => Self::default(),
        }
    }

    pub fn hue_ready(&self) -> bool {
        self.hue
            .bridge_ip
            .as_ref()
            .is_some_and(|ip| !ip.is_empty())
            && self
                .hue
                .username
                .as_ref()
                .is_some_and(|u| !u.is_empty())
    }

    pub fn nest_ready(&self) -> bool {
        self.nest
            .project_id
            .as_ref()
            .is_some_and(|p| !p.is_empty())
            && self
                .nest
                .refresh_token
                .as_ref()
                .is_some_and(|t| !t.is_empty())
    }
}

/// Licensed Philips Hue bridge client (stub — local LAN only when wired).
pub struct HueApiClient {
    bridge_ip: String,
    room: String,
    oauth: HueOAuthConfig,
}

impl HueApiClient {
    pub fn new(bridge_ip: impl Into<String>, room: impl Into<String>) -> Self {
        Self {
            bridge_ip: bridge_ip.into(),
            room: room.into(),
            oauth: HueOAuthConfig::default(),
        }
    }

    pub fn from_user_config(room: impl Into<String>, config: &SmartHomeUserConfig) -> Result<Self> {
        let bridge_ip = config
            .hue
            .bridge_ip
            .clone()
            .filter(|s| !s.is_empty())
            .context("Hue bridge_ip missing in ~/.ta/smart_home.toml")?;
        Ok(Self {
            bridge_ip,
            room: room.into(),
            oauth: config.hue.clone(),
        })
    }

    pub fn oauth_configured(&self) -> bool {
        self.oauth.username.as_ref().is_some_and(|u| !u.is_empty())
    }

    pub fn bridge_ip(&self) -> &str {
        &self.bridge_ip
    }

    pub async fn execute(&self, action: &str) -> Result<()> {
        if !self.oauth_configured() {
            bail!(
                "Hue OAuth not configured — add bridge_ip + username to ~/.ta/smart_home.toml"
            );
        }
        if std::env::var("TA_HUE_LIVE").ok().as_deref() == Some("1") {
            return self.execute_live(action).await;
        }
        info!(
            "HueApiClient stub [{} @ {}]: {} (set TA_HUE_LIVE=1 for LAN PUT)",
            self.room, self.bridge_ip, action
        );
        Ok(())
    }

    /// Send a Hue v1 REST command to the local bridge (LAN only, no cloud).
    async fn execute_live(&self, action: &str) -> Result<()> {
        let body = hue_action_body(action);
        let ip = self.bridge_ip.clone();
        let username = self
            .oauth
            .username
            .clone()
            .filter(|u| !u.is_empty())
            .context("Hue username missing")?;
        let path = format!("/api/{username}/groups/0/action");
        let payload = body.clone();

        tokio::task::spawn_blocking(move || hue_http_put(&ip, &path, &payload))
            .await
            .context("hue live task")??;

        info!("Hue live [{} @ {}]: {}", self.room, self.bridge_ip, action);
        Ok(())
    }
}

fn hue_action_body(action: &str) -> String {
    let lower = action.to_lowercase();
    if lower.starts_with("dim:") {
        let pct = lower.trim_start_matches("dim:").trim_end_matches('%');
        let bri = pct
            .parse::<u32>()
            .map(|p| (p.min(100) * 254 / 100).max(1))
            .unwrap_or(64);
        return format!(r#"{{"bri":{bri}}}"#);
    }
    if lower.contains("warm") || lower.contains("color:warm") {
        return r#"{"ct":370}"#.into();
    }
    if lower == "on" || lower.contains(":on") {
        return r#"{"on":true}"#.into();
    }
    if lower == "off" || lower.contains(":off") {
        return r#"{"on":false}"#.into();
    }
    format!(r#"{{"on":true,"note":"{action}"}}"#)
}

fn hue_http_put(bridge_ip: &str, path: &str, body: &str) -> Result<()> {
    use std::io::Write;
    use std::net::TcpStream;
    use std::time::Duration;

    let mut stream = TcpStream::connect((bridge_ip, 80))
        .with_context(|| format!("connect Hue bridge at {bridge_ip}:80"))?;
    stream.set_read_timeout(Some(Duration::from_secs(5)))?;
    stream.set_write_timeout(Some(Duration::from_secs(5)))?;

    let request = format!(
        "PUT {path} HTTP/1.1\r\nHost: {bridge_ip}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(request.as_bytes())?;
    stream.flush()?;
    Ok(())
}

/// Licensed Google Nest API client (stub — requires OAuth token from user config).
pub struct NestApiClient {
    project_id: String,
    oauth: NestOAuthConfig,
}

impl NestApiClient {
    pub fn new(project_id: impl Into<String>) -> Self {
        Self {
            project_id: project_id.into(),
            oauth: NestOAuthConfig::default(),
        }
    }

    pub fn from_user_config(config: &SmartHomeUserConfig) -> Result<Self> {
        let project_id = config
            .nest
            .project_id
            .clone()
            .filter(|s| !s.is_empty())
            .context("Nest project_id missing in ~/.ta/smart_home.toml")?;
        Ok(Self {
            project_id,
            oauth: config.nest.clone(),
        })
    }

    pub fn oauth_configured(&self) -> bool {
        self.oauth
            .refresh_token
            .as_ref()
            .is_some_and(|t| !t.is_empty())
    }

    pub async fn execute(&self, action: &str) -> Result<()> {
        if !self.oauth_configured() {
            bail!(
                "Nest OAuth not configured — add project_id + refresh_token to ~/.ta/smart_home.toml"
            );
        }
        info!("NestApiClient stub [{}]: {}", self.project_id, action);
        Ok(())
    }
}

/// Gate smart-home actions behind licensed module flag.
pub async fn execute_licensed(
    licensed: bool,
    controller: &SmartHomeController,
    device: &str,
    action: &str,
) -> Result<()> {
    if !licensed {
        bail!("Smart Home module not licensed");
    }
    controller.execute(device, action).await
}

#[async_trait]
pub trait SmartHomeDevice: Send + Sync {
    fn device_id(&self) -> &str;
    fn display_name(&self) -> &str;
    async fn execute(&self, action: &str) -> Result<()>;
}

/// Hue lights stub (licensed Smart Home module).
pub struct HueLightsStub {
    room: String,
}

impl HueLightsStub {
    pub fn new(room: impl Into<String>) -> Self {
        Self { room: room.into() }
    }
}

#[async_trait]
impl SmartHomeDevice for HueLightsStub {
    fn device_id(&self) -> &str {
        "hue.lights"
    }

    fn display_name(&self) -> &str {
        "Philips Hue"
    }

    async fn execute(&self, action: &str) -> Result<()> {
        info!("Hue stub [{}]: {}", self.room, action);
        Ok(())
    }
}

/// Nest thermostat stub.
pub struct NestThermostatStub;

#[async_trait]
impl SmartHomeDevice for NestThermostatStub {
    fn device_id(&self) -> &str {
        "nest.thermostat"
    }

    fn display_name(&self) -> &str {
        "Nest Thermostat"
    }

    async fn execute(&self, action: &str) -> Result<()> {
        info!("Nest stub: {}", action);
        Ok(())
    }
}

pub struct SmartHomeController {
    devices: HashMap<String, Arc<dyn SmartHomeDevice>>,
}

impl SmartHomeController {
    pub fn new() -> Self {
        let mut devices: HashMap<String, Arc<dyn SmartHomeDevice>> = HashMap::new();
        devices.insert(
            "hue.lights".into(),
            Arc::new(HueLightsStub::new("bedroom")),
        );
        devices.insert(
            "nest.thermostat".into(),
            Arc::new(NestThermostatStub),
        );
        Self { devices }
    }

    pub fn register_device(&mut self, device: Arc<dyn SmartHomeDevice>) {
        self.devices.insert(device.device_id().to_string(), device);
    }

    pub async fn execute(&self, device: &str, action: &str) -> Result<()> {
        if let Some(dev) = self.devices.get(device) {
            dev.execute(action).await
        } else {
            info!("Smart home unknown device `{device}` → `{action}` (stub ack)");
            Ok(())
        }
    }

    /// Licensed bedtime sequence: dim lights, lower thermostat, lock doors (stub).
    pub async fn run_bedtime_sequence(&self) -> Result<Vec<String>> {
        let steps = [
            ("hue.lights", "dim:20%"),
            ("hue.lights", "color:warm"),
            ("nest.thermostat", "set:68F"),
            ("locks.front", "lock"),
        ];

        let mut log = Vec::new();
        for (device, action) in steps {
            self.execute(device, action).await?;
            log.push(format!("{device} → {action}"));
        }
        Ok(log)
    }
}

impl Default for SmartHomeController {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn bedtime_sequence_runs() {
        let home = SmartHomeController::new();
        let log = home.run_bedtime_sequence().await.unwrap();
        assert_eq!(log.len(), 4);
        assert!(log[0].contains("hue.lights"));
    }

    #[tokio::test]
    async fn execute_unknown_device_is_ack() {
        let home = SmartHomeController::new();
        home.execute("unknown.device", "on").await.unwrap();
    }

    #[tokio::test]
    async fn execute_licensed_requires_license() {
        let home = SmartHomeController::new();
        assert!(
            execute_licensed(false, &home, "hue.lights", "on")
                .await
                .is_err()
        );
    }

    #[tokio::test]
    async fn execute_licensed_runs_when_licensed() {
        let home = SmartHomeController::new();
        execute_licensed(true, &home, "hue.lights", "dim:10%")
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn hue_api_client_stub_ack() {
        let mut config = SmartHomeUserConfig::default();
        config.hue.bridge_ip = Some("192.168.1.50".into());
        config.hue.username = Some("local-user".into());
        let hue = HueApiClient::from_user_config("bedroom", &config).unwrap();
        hue.execute("on").await.unwrap();
        assert_eq!(hue.bridge_ip(), "192.168.1.50");
    }

    #[tokio::test]
    async fn nest_api_client_stub_ack() {
        let mut config = SmartHomeUserConfig::default();
        config.nest.project_id = Some("nest-project-123".into());
        config.nest.refresh_token = Some("refresh-token".into());
        let nest = NestApiClient::from_user_config(&config).unwrap();
        nest.execute("set:68F").await.unwrap();
    }

    #[test]
    fn smart_home_user_config_defaults_when_missing() {
        let cfg = SmartHomeUserConfig::load_from_path(PathBuf::from("/nonexistent/smart_home.toml"));
        assert!(!cfg.hue_ready());
        assert!(!cfg.nest_ready());
    }

    #[test]
    fn hue_action_body_maps_dim() {
        let body = hue_action_body("dim:50%");
        assert!(body.contains("\"bri\""));
    }

    #[test]
    fn hue_action_body_maps_on() {
        assert_eq!(hue_action_body("on"), r#"{"on":true}"#);
    }
}

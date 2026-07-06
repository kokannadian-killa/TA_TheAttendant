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
use anyhow::Result;
use async_trait::async_trait;
use ta_core::{ModuleAction, TAModule, TAResponse, UserEvent, VoiceTrigger};

use crate::{JeevesSilo, SiloStatus, BASE_STATION_SKU};

#[async_trait]
impl TAModule for JeevesSilo {
    fn id(&self) -> &str {
        "jeeves-silo"
    }

    fn name(&self) -> &str {
        "Jeeves Silo"
    }

    fn is_licensed(&self) -> bool {
        self.base_station_licensed()
    }

    async fn handle_event(&self, event: &UserEvent) -> Result<Option<TAResponse>> {
        if !self.is_licensed() {
            if is_silo_open_request(event) {
                return Ok(Some(TAResponse::Brief {
                    text: format!(
                        "Silo requires the T.A. Base Station hardware license ({BASE_STATION_SKU}), sir. \
                         Register the Base Station before opening the silo."
                    ),
                }));
            }
            return Ok(None);
        }

        match event {
            UserEvent::TextQuery { text, .. } if is_open_silo_command(text) => {
                self.bootstrap().await?;
                let status = self.status().await;
                Ok(Some(TAResponse::Brief {
                    text: silo_activation_message(status),
                }))
            }
            UserEvent::ModuleCommand { module_id, payload }
                if module_id == "jeeves-silo"
                    && payload
                        .get("action")
                        .and_then(|v| v.as_str())
                        == Some("open") =>
            {
                self.bootstrap().await?;
                Ok(Some(TAResponse::Brief {
                    text: silo_activation_message(self.status().await),
                }))
            }
            _ => Ok(None),
        }
    }

    async fn daily_tick(&self) -> Result<Vec<ModuleAction>> {
        if !self.is_active().await {
            return Ok(vec![]);
        }

        self.run_maintenance().await?;

        let mut actions = Vec::new();
        if self.status().await == SiloStatus::Secure {
            actions.push(ModuleAction::new(
                self.id(),
                "silo_heartbeat",
                serde_json::json!({ "status": "secure" }),
            ));
        }
        Ok(actions)
    }

    fn voice_triggers(&self) -> Vec<VoiceTrigger> {
        vec![VoiceTrigger::new("Jeeves, open the silo").with_description(
            "Bootstrap the air-gapped Silo workspace with encrypted local mesh",
        )]
    }
}

fn is_open_silo_command(text: &str) -> bool {
    let lower = text.to_lowercase();
    lower.contains("jeeves, open the silo") || lower.contains("open the silo")
}

fn is_silo_open_request(event: &UserEvent) -> bool {
    match event {
        UserEvent::TextQuery { text, .. } => is_open_silo_command(text),
        UserEvent::ModuleCommand { module_id, payload } => {
            module_id == "jeeves-silo"
                && payload
                    .get("action")
                    .and_then(|v| v.as_str())
                    == Some("open")
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ta_core::TAModule;
    use ta_core::{Context, DeviceType, UserEvent};

    #[test]
    fn detects_open_silo_command() {
        assert!(is_open_silo_command("Jeeves, open the silo"));
        assert!(is_open_silo_command("please open the silo now"));
        assert!(!is_open_silo_command("Jeeves, focus mode"));
    }

    #[tokio::test]
    async fn blocks_silo_without_base_station_license() {
        let silo = JeevesSilo::new(std::env::temp_dir().join("ta-silo-gate-test"));
        assert!(!silo.is_licensed());

        let ctx = Context {
            device_type: DeviceType::Desktop,
            location: None,
            time_of_day: chrono::Local::now().time(),
            is_parent_nearby: true,
        };

        let resp = silo
            .handle_event(&UserEvent::TextQuery {
                text: "Jeeves, open the silo".into(),
                context: ctx,
            })
            .await
            .unwrap()
            .expect("expected gate message");

        match resp {
            TAResponse::Brief { text } => {
                assert!(text.contains(BASE_STATION_SKU));
            }
            other => panic!("unexpected response: {other:?}"),
        }
    }
}

fn silo_activation_message(status: SiloStatus) -> String {
    match status {
        SiloStatus::Secure => {
            "Silo is secure, sir. All connections are local. Encrypted workspace online.".into()
        }
        SiloStatus::GuestSession => {
            "Silo is secure. Guest room session active. Auto-destruct timers armed.".into()
        }
        SiloStatus::Initializing => {
            "Silo initializing. Forming local mesh and encrypting workspace.".into()
        }
        SiloStatus::Compromised => "Silo lockdown engaged. All access denied.".into(),
        SiloStatus::Maintenance => "Silo maintenance mode. Subsystems syncing.".into(),
        SiloStatus::Inactive => "Silo standing by.".into(),
    }
}

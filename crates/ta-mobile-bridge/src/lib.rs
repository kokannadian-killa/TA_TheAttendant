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
//! Capacitor FFI bridge to ta-core for T.A. mobile.

pub mod ffi;

use anyhow::Result;
use std::path::PathBuf;
use std::sync::Arc;
use ta_core::{Attendant, FamilyRole, Identity, MockLlmBackend, TAResponse, UserEvent};
use ta_mesh::{HouseholdMesh, MeshBackend};

pub struct MobileBridge {
    attendant: Arc<Attendant>,
    #[allow(dead_code)]
    mesh: Arc<HouseholdMesh>,
}

impl MobileBridge {
    pub async fn init(data_dir: PathBuf) -> Result<Self> {
        tokio::fs::create_dir_all(&data_dir).await?;
        let identity = Identity {
            id: "mobile-default".into(),
            name: "Explorer".into(),
            attendant_name: "Spark".into(),
            role: FamilyRole::Child,
            estate_id: "mobile-local".into(),
            avatar_skin: "spark_default".into(),
        };
        let llm: Arc<dyn ta_core::LlmBackend> = Arc::new(MockLlmBackend::new("Spark"));
        let mesh =
            HouseholdMesh::init_with_role("mobile-local".into(), "Kid Phone", "child").await?;
        let mesh_backend: Arc<dyn MeshBackend> = mesh.clone();
        let attendant = Arc::new(
            Attendant::new(identity, data_dir)
                .await?
                .with_llm_backend(llm)
                .with_mesh_backend(mesh_backend),
        );
        Ok(Self { attendant, mesh })
    }

    pub async fn text_query(&self, text: &str) -> Result<String> {
        let ctx = ta_core::Context {
            device_type: ta_core::DeviceType::Phone,
            location: None,
            time_of_day: chrono::Local::now().time(),
            is_parent_nearby: false,
        };
        let resp = self
            .attendant
            .handle_event(UserEvent::TextQuery {
                text: text.to_string(),
                context: ctx,
            })
            .await?;
        Ok(response_to_text(resp))
    }

    pub async fn red_button(&self, lat: f64, lng: f64) -> Result<String> {
        let resp = self
            .attendant
            .handle_event(UserEvent::RedButton {
                location: Some(ta_core::GeoLocation {
                    lat,
                    lng,
                    accuracy: 15.0,
                }),
            })
            .await?;
        Ok(response_to_text(resp))
    }
}

fn response_to_text(resp: TAResponse) -> String {
    match resp {
        TAResponse::Full { text, .. } => text,
        TAResponse::Brief { text } => text,
        TAResponse::UrgentAlert { title, body, .. } => format!("{title}: {body}"),
        TAResponse::Ack => "Acknowledged.".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[tokio::test]
    async fn bridge_text_query_returns_attendant_string() {
        let dir = tempdir().unwrap();
        let bridge = MobileBridge::init(dir.path().to_path_buf()).await.unwrap();
        let reply = bridge.text_query("hello").await.unwrap();
        assert!(reply.contains("hello") || reply.contains("heard you say"));
        assert!(!reply.contains("processing locally"));
    }

    #[tokio::test]
    async fn bridge_red_button_invokes_mesh_mock() {
        let dir = tempdir().unwrap();
        let bridge = MobileBridge::init(dir.path().to_path_buf()).await.unwrap();
        let reply = bridge.red_button(40.0, -105.0).await.unwrap();
        assert!(reply.contains("RED BUTTON") || reply.contains("Emergency"));
    }
}

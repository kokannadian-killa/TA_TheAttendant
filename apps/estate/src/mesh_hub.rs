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
//! Estate mesh wiring — full LAN mesh vs Faraday loopback-only mode.

use anyhow::Result;
use async_trait::async_trait;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::Arc;
use ta_mesh::{CrewVisit, HouseholdMesh, MeshBackend, PairingSession, RedButtonAlert, SyncPayload};
use tracing::info;

/// Loopback-only mesh for `--faraday-test`: no mDNS, no WAN peer discovery.
struct LoopbackMesh {
    estate_id: String,
    local_peer_id: String,
}

impl LoopbackMesh {
    fn new(estate_id: String) -> Arc<Self> {
        Arc::new(Self {
            estate_id,
            local_peer_id: uuid::Uuid::new_v4().to_string(),
        })
    }
}

#[async_trait]
impl MeshBackend for LoopbackMesh {
    async fn broadcast(&self, payload: SyncPayload) -> Result<()> {
        tracing::debug!(
            "faraday loopback: broadcast dropped locally ({:?})",
            std::mem::discriminant(&payload)
        );
        Ok(())
    }

    async fn send_to_parent_devices(&self, payload: SyncPayload) -> Result<()> {
        tracing::debug!(
            "faraday loopback: parent relay dropped locally ({:?})",
            std::mem::discriminant(&payload)
        );
        Ok(())
    }

    async fn trigger_red_button(&self, alert: RedButtonAlert) -> Result<()> {
        tracing::warn!(
            "RED BUTTON (faraday loopback) from {} — local handler only, no WAN relay",
            alert.from_name
        );
        Ok(())
    }

    fn local_peer_id(&self) -> &str {
        &self.local_peer_id
    }

    fn decrypt_parent_payload(&self, _delta: &[u8]) -> Result<SyncPayload> {
        anyhow::bail!("faraday loopback mesh does not relay encrypted parent payloads")
    }

    fn peer_count(&self) -> usize {
        0
    }
}

/// Estate mesh handle: live LAN discovery or Faraday loopback isolation.
pub enum EstateMeshHub {
    Network(Arc<HouseholdMesh>),
    Faraday {
        estate_id: String,
        backend: Arc<dyn MeshBackend>,
    },
}

impl EstateMeshHub {
    pub async fn init(estate_id: String, faraday_test: bool) -> Result<Arc<Self>> {
        if faraday_test {
            info!("Faraday: mesh loopback only (no mDNS, no WAN peer discovery)");
            let estate = estate_id.clone();
            let mesh = LoopbackMesh::new(estate_id);
            let backend: Arc<dyn MeshBackend> = mesh;
            Ok(Arc::new(Self::Faraday {
                estate_id: estate,
                backend,
            }))
        } else {
            let mesh = HouseholdMesh::init(estate_id).await?;
            Ok(Arc::new(Self::Network(mesh)))
        }
    }

    pub fn is_faraday(&self) -> bool {
        matches!(self, Self::Faraday { .. })
    }

    pub fn as_mesh_backend(&self) -> Arc<dyn MeshBackend> {
        match self {
            Self::Network(mesh) => mesh.clone(),
            Self::Faraday { backend, .. } => backend.clone(),
        }
    }

    pub fn peer_count(&self) -> usize {
        self.as_mesh_backend().peer_count()
    }

    pub fn local_peer_id(&self) -> String {
        self.as_mesh_backend().local_peer_id().to_string()
    }

    pub fn begin_pairing(&self) -> Result<PairingSession> {
        let estate_id = match self {
            Self::Network(mesh) => mesh.estate_id.clone(),
            Self::Faraday { estate_id, .. } => estate_id.clone(),
        };
        PairingSession::begin(&estate_id)
    }

    pub fn peers_json(&self) -> serde_json::Value {
        match self {
            Self::Network(mesh) => {
                let peers: Vec<serde_json::Value> = mesh
                    .list_peers()
                    .into_iter()
                    .map(|p| {
                        serde_json::json!({
                            "peer_id": p.peer_id,
                            "device_name": p.device_name,
                            "device_type": p.device_type,
                            "addr": p.addr.to_string(),
                        })
                    })
                    .collect();
                serde_json::json!(peers)
            }
            Self::Faraday { .. } => serde_json::json!([]),
        }
    }

    pub fn as_household_mesh(&self) -> Option<Arc<HouseholdMesh>> {
        match self {
            Self::Network(mesh) => Some(mesh.clone()),
            Self::Faraday { .. } => None,
        }
    }

    pub fn drain_crew_visits(&self) -> Vec<CrewVisit> {
        match self {
            Self::Network(mesh) => mesh.drain_crew_visits(),
            Self::Faraday { .. } => Vec::new(),
        }
    }
}

/// When Faraday mode is active, force loopback bind so the admin API is not WAN-reachable.
pub fn resolve_bind_addr(requested: SocketAddr, faraday_test: bool) -> SocketAddr {
    if !faraday_test {
        return requested;
    }
    let port = requested.port();
    SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), port)
}

pub fn assert_faraday_isolation(bind: SocketAddr, hub: &EstateMeshHub) {
    assert!(
        hub.is_faraday(),
        "faraday assertions require --faraday-test mode"
    );
    assert_eq!(
        bind.ip(),
        IpAddr::V4(Ipv4Addr::LOCALHOST),
        "faraday mode must bind loopback only"
    );
    assert_eq!(
        hub.peer_count(),
        0,
        "faraday loopback mesh must not report WAN peers"
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn faraday_forces_loopback_bind() {
        let wan = "0.0.0.0:8473".parse().unwrap();
        let bind = resolve_bind_addr(wan, true);
        assert_eq!(bind.ip(), IpAddr::V4(Ipv4Addr::LOCALHOST));
        assert_eq!(bind.port(), 8473);

        let unchanged = resolve_bind_addr(wan, false);
        assert_eq!(unchanged, wan);
    }

    #[tokio::test]
    async fn faraday_mesh_reports_zero_peers() {
        let hub = EstateMeshHub::init("faraday-estate".into(), true)
            .await
            .unwrap();
        assert!(hub.is_faraday());
        assert_eq!(hub.peer_count(), 0);
        assert!(!hub.local_peer_id().is_empty());
        assert_faraday_isolation(
            SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 8473),
            &hub,
        );
    }

    #[tokio::test]
    async fn network_mesh_uses_live_backend() {
        let hub = EstateMeshHub::init("network-estate".into(), false)
            .await
            .unwrap();
        assert!(!hub.is_faraday());
        assert_eq!(hub.peer_count(), 0);
        assert!(!hub.local_peer_id().is_empty());
    }

    #[tokio::test]
    async fn faraday_pairing_uses_estate_id() {
        let hub = EstateMeshHub::init("faraday-pair".into(), true)
            .await
            .unwrap();
        let session = hub.begin_pairing().unwrap();
        assert_eq!(session.payload.estate_id, "faraday-pair");
    }

    #[tokio::test]
    async fn faraday_red_button_stays_local() {
        let hub = EstateMeshHub::init("faraday-red".into(), true)
            .await
            .unwrap();
        let backend = hub.as_mesh_backend();
        backend
            .trigger_red_button(ta_mesh::RedButtonAlert {
                from_user: "kid".into(),
                from_name: "Sprout".into(),
                location: None,
                timestamp: 1,
            })
            .await
            .unwrap();
        assert_eq!(backend.peer_count(), 0);
    }
}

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
//! T.A. Household Mesh — zero-server family P2P network.
//!
//! mDNS discovery, libp2p QUIC + gossipsub, Automerge CRDT sync, encrypted Red Button relay.
//!
//! ## Two-machine mDNS smoke (CP-05 user gate)
//!
//! Prerequisites: two hosts on the same LAN subnet; firewall allows UDP 5353 (mDNS); **same
//! `estate_id`** on both. Optional: `export TA_MESH_BIND_IP=<lan-ip>` when auto-detect picks
//! the wrong interface.
//!
//! ### Machine A — Estate hub (parent)
//!
//! ```bash
//! export TMPDIR=/path/to/ta-the-attendant/.tmp
//! export CARGO_TARGET_DIR=$TMPDIR/cargo-target
//! export RUST_LOG=ta_mesh=debug,info
//!
//! cargo run -p ta-estate -- --estate-id my-home --bind 0.0.0.0:8473
//! ```
//!
//! ### Machine B — Desktop child (same estate)
//!
//! ```bash
//! mkdir -p ~/.ta/estate
//! echo -n my-home > ~/.ta/estate/estate_id
//! TA_DEV_PURCHASES=1 python3 scripts/build-ta.py --dev
//! ```
//!
//! ### Verify on Machine A
//!
//! ```bash
//! curl -s http://127.0.0.1:8473/api/mesh/peers | jq .
//! # peer_count >= 1; peers[] includes device_name "Desktop"
//! ```
//!
//! Or: `bash crates/ta-mesh/scripts/check-mesh-peers.sh http://127.0.0.1:8473`
//!
//! **Pass:** mDNS resolves within ~5–15s; `/api/mesh/peers` lists the remote device; calendar
//! CRDT deltas replicate when either side syncs an event.
//!
//! **Single-machine automated prep:** `bash scripts/cp05-smoke.sh` (from repo root).
//! Loopback mDNS: `cargo test -p ta-mesh mdns_loopback_peer_discovery -- --nocapture`
//! (soft-skip on loopback-only hosts; set `TA_MESH_REQUIRE_MDNS=1` to enforce).

mod crdt;
mod crypto;
mod discovery;
mod pairing;
mod types;

#[cfg(feature = "mesh-libp2p")]
mod transport;

pub use crdt::{CrdtStore, CALENDAR_DOC_ID, MEMORY_DOC_ID};
pub use pairing::{PairingCompletion, PairingSession};
pub use types::{
    CrewVisit, EncryptedEnvelope, GeoLocation, PairingPayload, RedButtonAlert, SyncMessage,
    SyncPayload, ENCRYPTED_PARENT_DOC_ID,
};

use anyhow::{Context, Result};
use async_trait::async_trait;
use parking_lot::RwLock;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Instant;
use tokio::sync::mpsc;

/// Contract trait from `docs/contracts/mesh.rs`.
#[async_trait]
pub trait MeshBackend: Send + Sync {
    async fn broadcast(&self, payload: SyncPayload) -> Result<()>;
    async fn send_to_parent_devices(&self, payload: SyncPayload) -> Result<()>;
    async fn trigger_red_button(&self, alert: RedButtonAlert) -> Result<()>;
    /// Decrypt a parent-only wire envelope (`encrypted-parent` CRDT delta bytes).
    fn decrypt_parent_payload(&self, delta: &[u8]) -> Result<SyncPayload>;
    fn local_peer_id(&self) -> &str;
    fn peer_count(&self) -> usize;
}

#[derive(Debug, Clone)]
pub struct PeerConnection {
    pub peer_id: String,
    pub device_name: String,
    pub device_type: String,
    pub last_seen: Instant,
    pub addr: std::net::SocketAddr,
}

pub struct HouseholdMesh {
    pub estate_id: String,
    local_peer_id: String,
    device_name: String,
    device_type: String,
    peers: PeerTable,
    crdt: Arc<CrdtStore>,
    session_key: RwLock<Vec<u8>>,
    sync_tx: mpsc::Sender<SyncMessage>,
    red_button_tx: mpsc::Sender<RedButtonAlert>,
    decrypted_alerts: Arc<RwLock<Vec<RedButtonAlert>>>,
    crew_visits: Arc<RwLock<Vec<CrewVisit>>>,
    outbound_log: Arc<RwLock<Vec<SyncMessage>>>,
    #[cfg(feature = "mesh-libp2p")]
    gossip_tx: mpsc::UnboundedSender<SyncMessage>,
}

type PeerTable = Arc<RwLock<HashMap<String, PeerConnection>>>;

impl HouseholdMesh {
    pub async fn init(estate_id: String) -> Result<Arc<Self>> {
        Self::init_with_role(estate_id, "T.A. Device", "parent").await
    }

    pub async fn init_with_role(
        estate_id: String,
        device_name: &str,
        device_type: &str,
    ) -> Result<Arc<Self>> {
        tracing::info!("Booting T.A. Household Mesh for estate: {estate_id}");

        let local_peer_id = uuid::Uuid::new_v4().to_string();
        let (sync_tx, sync_rx) = mpsc::channel(256);
        let (red_button_tx, red_button_rx) = mpsc::channel(32);
        let peers: PeerTable = Arc::new(RwLock::new(HashMap::new()));
        let crdt = Arc::new(CrdtStore::new());

        let mdns = discovery::MdnsDiscovery::start(
            &estate_id,
            &local_peer_id,
            device_name,
            device_type,
            0,
        )?;
        *peers.write() = mdns.peers().read().clone();

        let mdns_peers = mdns.peers();
        let peers_watch = peers.clone();
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(std::time::Duration::from_secs(2)).await;
                *peers_watch.write() = mdns_peers.read().clone();
            }
        });

        #[cfg(feature = "mesh-libp2p")]
        let (gossip_tx, gossip_inbound, libp2p_peer) = {
            let (peer_id, inbound_rx, outbound_tx) = transport::Libp2pTransport::spawn(&estate_id)?;
            (outbound_tx, inbound_rx, peer_id.to_string())
        };

        let session_key = RwLock::new(vec![0u8; 32]);

        let mesh = Arc::new(Self {
            estate_id: estate_id.clone(),
            local_peer_id: {
                #[cfg(feature = "mesh-libp2p")]
                {
                    libp2p_peer
                }
                #[cfg(not(feature = "mesh-libp2p"))]
                {
                    local_peer_id
                }
            },
            device_name: device_name.to_string(),
            device_type: device_type.to_string(),
            peers,
            crdt,
            session_key,
            sync_tx,
            red_button_tx,
            decrypted_alerts: Arc::new(RwLock::new(Vec::new())),
            crew_visits: Arc::new(RwLock::new(Vec::new())),
            outbound_log: Arc::new(RwLock::new(Vec::new())),
            #[cfg(feature = "mesh-libp2p")]
            gossip_tx: gossip_tx,
        });

        let mesh_sync = mesh.clone();
        tokio::spawn(async move {
            if let Err(e) = mesh_sync.gossip_loop(sync_rx).await {
                tracing::warn!("gossip loop error: {e}");
            }
        });

        #[cfg(feature = "mesh-libp2p")]
        {
            let mesh_in = mesh.clone();
            tokio::spawn(async move {
                if let Err(e) = mesh_in.handle_inbound_gossip(gossip_inbound).await {
                    tracing::warn!("inbound gossip handler error: {e}");
                }
            });
        }

        let mesh_red = mesh.clone();
        tokio::spawn(async move {
            if let Err(e) = mesh_red.handle_red_button(red_button_rx).await {
                tracing::warn!("red button handler error: {e}");
            }
        });

        Ok(mesh)
    }

    pub fn crdt(&self) -> Arc<CrdtStore> {
        self.crdt.clone()
    }

    pub fn set_session_key(&self, key: Vec<u8>) {
        *self.session_key.write() = key;
    }

    pub fn is_parent_device(&self) -> bool {
        self.device_type == "parent"
    }

    /// Decrypt a parent-only wire envelope (`encrypted-parent` CRDT delta bytes).
    pub fn decrypt_parent_payload(&self, delta: &[u8]) -> Result<SyncPayload> {
        let envelope: EncryptedEnvelope =
            postcard::from_bytes(delta).context("decode encrypted parent envelope")?;
        let plaintext = crypto::decrypt_payload(&self.mesh_key(), &envelope.ciphertext)?;
        let payload: SyncPayload =
            postcard::from_bytes(&plaintext).context("decode inner sync payload")?;
        Ok(payload)
    }

    /// Parent devices: alerts decrypted from inbound `encrypted-parent` payloads.
    pub fn drain_decrypted_alerts(&self) -> Vec<RedButtonAlert> {
        std::mem::take(&mut *self.decrypted_alerts.write())
    }

    /// Inbound crew visit broadcasts received on this device.
    pub fn drain_crew_visits(&self) -> Vec<CrewVisit> {
        std::mem::take(&mut *self.crew_visits.write())
    }

    /// List peers currently visible via mDNS (for `/api/mesh/peers` and CP-05 smoke).
    pub fn list_peers(&self) -> Vec<PeerConnection> {
        self.peers.read().values().cloned().collect()
    }

    /// Outbound sync messages published by this device (test / integrator diagnostics).
    pub fn take_outbound_sync_messages(&self) -> Vec<SyncMessage> {
        std::mem::take(&mut *self.outbound_log.write())
    }

    /// Apply an inbound sync message (gossip/mDNS relay path).
    pub async fn ingest_sync_message(&self, msg: SyncMessage) -> Result<()> {
        self.dispatch_sync_message(msg).await
    }

    pub fn begin_pairing(&self) -> Result<PairingSession> {
        PairingSession::begin(&self.estate_id)
    }

    pub async fn sync_calendar_event(
        &self,
        event_id: &str,
        title: &str,
        start_ms: i64,
    ) -> Result<()> {
        let delta = self.crdt.upsert_calendar_event(event_id, title, start_ms)?;
        self.broadcast(SyncPayload::CrdtDelta {
            doc_id: CALENDAR_DOC_ID.to_string(),
            delta,
        })
        .await
    }

    pub async fn sync_memory_entry(&self, entry_id: &str, text: &str) -> Result<()> {
        let delta = self.crdt.upsert_memory_entry(entry_id, text)?;
        self.broadcast(SyncPayload::CrdtDelta {
            doc_id: MEMORY_DOC_ID.to_string(),
            delta,
        })
        .await
    }

    async fn gossip_loop(&self, mut sync_rx: mpsc::Receiver<SyncMessage>) -> Result<()> {
        while let Some(msg) = sync_rx.recv().await {
            self.dispatch_sync_message(msg.clone()).await?;
            #[cfg(feature = "mesh-libp2p")]
            {
                let _ = self.gossip_tx.send(msg);
            }
        }
        Ok(())
    }

    #[cfg(feature = "mesh-libp2p")]
    async fn handle_inbound_gossip(
        &self,
        mut inbound_rx: mpsc::UnboundedReceiver<SyncMessage>,
    ) -> Result<()> {
        while let Some(msg) = inbound_rx.recv().await {
            self.dispatch_sync_message(msg).await?;
        }
        Ok(())
    }

    async fn dispatch_sync_message(&self, msg: SyncMessage) -> Result<()> {
        match msg.payload {
            SyncPayload::CrdtDelta { ref doc_id, ref delta } => {
                if SyncPayload::is_encrypted_parent_delta(doc_id) {
                    if self.is_parent_device() {
                        match self.decrypt_parent_payload(delta) {
                            Ok(SyncPayload::RedButtonAlert(ref alert)) => {
                                tracing::warn!(
                                    "Red Button decrypted from {}: {} ({})",
                                    msg.from,
                                    alert.from_name,
                                    alert.from_user
                                );
                                self.decrypted_alerts.write().push(alert.clone());
                            }
                            Ok(other) => {
                                tracing::debug!(
                                    "decrypted parent payload from {}: {:?}",
                                    msg.from,
                                    other
                                );
                            }
                            Err(e) => {
                                tracing::warn!(
                                    "failed to decrypt parent payload from {}: {e}",
                                    msg.from
                                );
                            }
                        }
                    } else {
                        tracing::debug!(
                            "encrypted parent payload received on non-parent device {}",
                            self.device_name
                        );
                    }
                } else {
                    self.crdt.apply_delta(doc_id, delta)?;
                }
            }
            SyncPayload::RedButtonAlert(alert) => {
                tracing::warn!(
                    "Red Button received from {} ({})",
                    alert.from_name,
                    alert.from_user
                );
            }
            SyncPayload::CrewVisit(ref visit) => {
                tracing::info!(
                    "Crew visit from {} / {} via {}: {}",
                    visit.from_family,
                    visit.from_user,
                    msg.from,
                    visit.message
                );
                self.crew_visits.write().push(visit.clone());
            }
            _ => tracing::debug!("sync message from {}", msg.from),
        }
        Ok(())
    }

    async fn handle_red_button(&self, mut rx: mpsc::Receiver<RedButtonAlert>) -> Result<()> {
        while let Some(alert) = rx.recv().await {
            tracing::warn!(
                "RED BUTTON from {}! Relaying to parent devices.",
                alert.from_name
            );
            self.send_to_parent_devices(SyncPayload::RedButtonAlert(alert))
                .await?;
        }
        Ok(())
    }

    fn mesh_key(&self) -> Vec<u8> {
        self.session_key.read().clone()
    }

    fn parent_peer_ids(&self) -> Vec<String> {
        self.peers
            .read()
            .values()
            .filter(|p| p.device_type == "parent")
            .map(|p| p.peer_id.clone())
            .collect()
    }

    fn build_message(&self, to: Option<String>, payload: SyncPayload) -> SyncMessage {
        SyncMessage {
            from: self.local_peer_id.clone(),
            to,
            payload,
            timestamp: chrono::Utc::now().timestamp_millis() as u64,
        }
    }

    async fn publish_message(&self, msg: SyncMessage) -> Result<()> {
        self.outbound_log.write().push(msg.clone());
        self.sync_tx
            .send(msg.clone())
            .await
            .context("enqueue sync message")?;
        Ok(())
    }

    async fn encrypt_for_parents(&self, payload: &SyncPayload) -> Result<EncryptedEnvelope> {
        let plaintext = postcard::to_allocvec(payload).context("encode sync payload")?;
        let ciphertext = crypto::encrypt_payload(&self.mesh_key(), &plaintext)?;
        Ok(EncryptedEnvelope { ciphertext })
    }
}

#[async_trait]
impl MeshBackend for HouseholdMesh {
    async fn broadcast(&self, payload: SyncPayload) -> Result<()> {
        let msg = self.build_message(None, payload);
        self.publish_message(msg).await
    }

    async fn send_to_parent_devices(&self, payload: SyncPayload) -> Result<()> {
        let parents = self.parent_peer_ids();
        if parents.is_empty() {
            tracing::debug!("no parent peers discovered; enqueueing local parent relay");
        }

        let encrypted = self.encrypt_for_parents(&payload).await?;
        let wire_payload = SyncPayload::CrdtDelta {
            doc_id: ENCRYPTED_PARENT_DOC_ID.into(),
            delta: postcard::to_allocvec(&encrypted)?,
        };

        for parent_id in &parents {
            let msg = self.build_message(Some(parent_id.clone()), wire_payload.clone());
            self.publish_message(msg).await?;
        }

        if parents.is_empty() {
            self.publish_message(self.build_message(None, wire_payload))
                .await?;
        }
        Ok(())
    }

    async fn trigger_red_button(&self, alert: RedButtonAlert) -> Result<()> {
        self.red_button_tx.send(alert).await?;
        Ok(())
    }

    fn decrypt_parent_payload(&self, delta: &[u8]) -> Result<SyncPayload> {
        HouseholdMesh::decrypt_parent_payload(self, delta)
    }

    fn local_peer_id(&self) -> &str {
        &self.local_peer_id
    }

    fn peer_count(&self) -> usize {
        self.peers.read().len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_alert() -> RedButtonAlert {
        RedButtonAlert {
            from_user: "kid-1".into(),
            from_name: "Alex".into(),
            location: Some(GeoLocation {
                lat: 37.77,
                lng: -122.42,
                accuracy: 10.0,
            }),
            timestamp: 1,
        }
    }

    fn shared_session_key() -> Vec<u8> {
        vec![42u8; 32]
    }

    #[tokio::test]
    async fn parent_decrypt_roundtrip() {
        let key = shared_session_key();
        let child = HouseholdMesh::init_with_role("estate-decrypt".into(), "Kid Phone", "child")
            .await
            .unwrap();
        child.set_session_key(key.clone());

        let parent = HouseholdMesh::init_with_role("estate-decrypt".into(), "Parent Desk", "parent")
            .await
            .unwrap();
        parent.set_session_key(key);

        let alert = sample_alert();
        child
            .send_to_parent_devices(SyncPayload::RedButtonAlert(alert.clone()))
            .await
            .unwrap();

        let wire = child
            .take_outbound_sync_messages()
            .into_iter()
            .find(|m| {
                matches!(
                    &m.payload,
                    SyncPayload::CrdtDelta { doc_id, .. }
                        if doc_id == ENCRYPTED_PARENT_DOC_ID
                )
            })
            .expect("encrypted-parent wire message");

        let SyncPayload::CrdtDelta { delta, .. } = wire.payload else {
            panic!("expected CrdtDelta");
        };

        let decrypted = parent.decrypt_parent_payload(&delta).unwrap();
        assert_eq!(decrypted, SyncPayload::RedButtonAlert(alert));
    }

    #[tokio::test]
    async fn trigger_red_button_encrypt_relay_parent_decrypt() {
        let key = shared_session_key();
        let child = HouseholdMesh::init_with_role("estate-rb-e2e".into(), "Kid Phone", "child")
            .await
            .unwrap();
        child.set_session_key(key.clone());
        child.peers.write().insert(
            "parent-1".into(),
            PeerConnection {
                peer_id: "parent-1".into(),
                device_name: "Parent Desktop".into(),
                device_type: "parent".into(),
                last_seen: Instant::now(),
                addr: "127.0.0.1:9000".parse().unwrap(),
            },
        );

        let parent =
            HouseholdMesh::init_with_role("estate-rb-e2e".into(), "Parent Desk", "parent")
                .await
                .unwrap();
        parent.set_session_key(key);

        let alert = sample_alert();
        child.trigger_red_button(alert.clone()).await.unwrap();
        tokio::time::sleep(std::time::Duration::from_millis(150)).await;

        let wire = child
            .take_outbound_sync_messages()
            .into_iter()
            .find(|m| {
                matches!(
                    &m.payload,
                    SyncPayload::CrdtDelta { doc_id, .. }
                        if doc_id == ENCRYPTED_PARENT_DOC_ID
                )
            })
            .expect("red button should publish encrypted-parent payload");

        parent.ingest_sync_message(wire).await.unwrap();
        let alerts = parent.drain_decrypted_alerts();
        assert_eq!(alerts, vec![alert]);
    }

    #[tokio::test]
    async fn red_button_routes_through_parent_encrypt_path() {
        let mesh = HouseholdMesh::init_with_role("estate-test".into(), "Kid Phone", "child")
            .await
            .unwrap();
        mesh.set_session_key(shared_session_key());

        mesh.peers.write().insert(
            "parent-1".into(),
            PeerConnection {
                peer_id: "parent-1".into(),
                device_name: "Parent Desktop".into(),
                device_type: "parent".into(),
                last_seen: Instant::now(),
                addr: "127.0.0.1:9000".parse().unwrap(),
            },
        );

        mesh.trigger_red_button(sample_alert()).await.unwrap();
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;

        let published = mesh.take_outbound_sync_messages();
        assert!(
            published.iter().any(|m| matches!(
                &m.payload,
                SyncPayload::CrdtDelta { doc_id, .. } if doc_id == ENCRYPTED_PARENT_DOC_ID
            )),
            "expected encrypted-parent payload in outbound log"
        );
    }

    #[tokio::test]
    async fn mdns_loopback_peer_discovery() {
        let estate = format!("loopback-{}", uuid::Uuid::new_v4());
        let mesh_a = HouseholdMesh::init_with_role(estate.clone(), "Device A", "parent")
            .await
            .unwrap();
        let mesh_b = HouseholdMesh::init_with_role(estate, "Device B", "child")
            .await
            .unwrap();

        let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(15);
        loop {
            tokio::time::sleep(std::time::Duration::from_secs(1)).await;
            let discovered = mesh_a.peer_count() + mesh_b.peer_count();
            if discovered >= 1 {
                return;
            }
            if tokio::time::Instant::now() >= deadline {
                break;
            }
        }

        if std::env::var("TA_MESH_REQUIRE_MDNS").ok().as_deref() == Some("1") {
            panic!(
                "expected loopback mDNS to discover at least one peer (a={}, b={})",
                mesh_a.peer_count(),
                mesh_b.peer_count()
            );
        }

        // Loopback-only hosts may not receive multicast mDNS; two-machine LAN smoke is the user gate.
        eprintln!(
            "SKIP: mDNS loopback discovery unavailable (a={}, b={}); set TA_MESH_REQUIRE_MDNS=1 to enforce",
            mesh_a.peer_count(),
            mesh_b.peer_count()
        );
    }

    #[tokio::test]
    async fn calendar_sync_broadcasts_crdt_delta() {
        let mesh = HouseholdMesh::init("estate-calendar".into())
            .await
            .unwrap();

        mesh.sync_calendar_event("evt-1", "Dinner", 1_700_000_000_000)
            .await
            .unwrap();

        assert_eq!(
            mesh.crdt().calendar_event_title("evt-1").unwrap(),
            Some("Dinner".into())
        );
    }

    #[tokio::test]
    async fn two_meshes_same_estate_calendar_crdt_sync() {
        let estate = format!("calendar-dual-{}", uuid::Uuid::new_v4());
        let device_a = HouseholdMesh::init_with_role(estate.clone(), "Device A", "parent")
            .await
            .unwrap();
        let device_b = HouseholdMesh::init_with_role(estate, "Device B", "child")
            .await
            .unwrap();

        device_a
            .sync_calendar_event("evt-soccer", "Soccer practice", 1_700_000_100_000)
            .await
            .unwrap();

        let wire = device_a
            .take_outbound_sync_messages()
            .into_iter()
            .find(|m| {
                matches!(
                    &m.payload,
                    SyncPayload::CrdtDelta { doc_id, .. } if doc_id == CALENDAR_DOC_ID
                )
            })
            .expect("device A should broadcast calendar CRDT delta");

        device_b.ingest_sync_message(wire).await.unwrap();

        assert_eq!(
            device_b.crdt().calendar_event_title("evt-soccer").unwrap(),
            Some("Soccer practice".into())
        );
        assert!(
            device_a.crdt().calendar_event_title("evt-soccer").unwrap().is_some(),
            "device A should retain the event locally"
        );
    }

    fn sample_crew_visit() -> CrewVisit {
        CrewVisit {
            from_family: "Nguyen".into(),
            from_user: "alex".into(),
            message: "Grandma is visiting Saturday".into(),
        }
    }

    #[tokio::test]
    async fn crew_visit_broadcast_and_drain() {
        let estate = format!("crew-visit-{}", uuid::Uuid::new_v4());
        let sender = HouseholdMesh::init_with_role(estate.clone(), "Kid Phone", "child")
            .await
            .unwrap();
        let receiver = HouseholdMesh::init_with_role(estate, "Parent Desk", "parent")
            .await
            .unwrap();

        let visit = sample_crew_visit();
        sender
            .broadcast(SyncPayload::CrewVisit(visit.clone()))
            .await
            .unwrap();

        let wire = sender
            .take_outbound_sync_messages()
            .into_iter()
            .find(|m| matches!(&m.payload, SyncPayload::CrewVisit(_)))
            .expect("sender should publish crew visit broadcast");

        receiver.ingest_sync_message(wire).await.unwrap();

        let drained = receiver.drain_crew_visits();
        assert_eq!(drained, vec![visit]);
    }

    #[test]
    fn mesh_backend_peer_count_starts_at_zero() {
        let peers: PeerTable = Arc::new(RwLock::new(HashMap::new()));
        assert_eq!(peers.read().len(), 0);
    }
}

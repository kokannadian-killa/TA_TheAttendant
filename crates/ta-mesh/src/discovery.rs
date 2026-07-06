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
//! mDNS-SD peer discovery for household mesh (`_ta-mesh._udp.local`).
//!
//! Registers `{peer_id}.{estate_id}` under `_ta-mesh._udp.local` with TXT records
//! (`estate_id`, `peer_id`, `device_name`, `device_type`). Browsers filter to the
//! local estate and skip self.
//!
//! LAN hosts: set `TA_MESH_BIND_IP` if auto-detect picks the wrong interface.

use crate::PeerConnection;
use anyhow::{Context, Result};
use mdns_sd::{ServiceDaemon, ServiceEvent, ServiceInfo};
use parking_lot::RwLock;
use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::Arc;
use std::time::Instant;

pub const SERVICE_TYPE: &str = "_ta-mesh._udp.local.";
const HOSTNAME: &str = "ta-mesh.local.";

/// Shared peer table updated by mDNS browse/responder tasks.
pub type PeerTable = Arc<RwLock<HashMap<String, PeerConnection>>>;

pub struct MdnsDiscovery {
    #[allow(dead_code)]
    daemon: ServiceDaemon,
    peers: PeerTable,
}

impl MdnsDiscovery {
    pub fn start(
        estate_id: &str,
        peer_id: &str,
        device_name: &str,
        device_type: &str,
        listen_port: u16,
    ) -> Result<Self> {
        let daemon = ServiceDaemon::new().context("start mDNS daemon")?;
        let peers: PeerTable = Arc::new(RwLock::new(HashMap::new()));

        let host_ip = local_ipv4();
        let service_name = format!("{peer_id}.{estate_id}");
        let properties = [
            ("estate_id", estate_id),
            ("peer_id", peer_id),
            ("device_name", device_name),
            ("device_type", device_type),
        ];

        let service_info = ServiceInfo::new(
            SERVICE_TYPE,
            &service_name,
            HOSTNAME,
            host_ip,
            listen_port,
            &properties[..],
        )
        .context("build mDNS service info")?
        .enable_addr_auto();

        daemon
            .register(service_info)
            .context("register mDNS service")?;

        let browse_daemon = daemon.clone();
        let browse_peers = peers.clone();
        let browse_estate = estate_id.to_string();
        let browse_self = peer_id.to_string();

        tokio::spawn(async move {
            if let Err(e) =
                run_browser(browse_daemon, browse_peers, browse_estate, browse_self).await
            {
                tracing::warn!("mDNS browse loop ended: {e}");
            }
        });

        Ok(Self { daemon, peers })
    }

    pub fn peers(&self) -> PeerTable {
        self.peers.clone()
    }

    pub fn peer_count(&self) -> usize {
        self.peers.read().len()
    }
}

async fn run_browser(
    daemon: ServiceDaemon,
    peers: PeerTable,
    estate_id: String,
    local_peer_id: String,
) -> Result<()> {
    let receiver = daemon
        .browse(SERVICE_TYPE)
        .context("browse mDNS service type")?;

    loop {
        let event = receiver
            .recv_async()
            .await
            .context("receive mDNS browse event")?;

        match event {
            ServiceEvent::ServiceResolved(info) => {
                let props = info.get_properties();
                let Some(remote_estate) = props.get("estate_id") else {
                    continue;
                };
                if remote_estate.val_str() != estate_id {
                    continue;
                }
                let Some(remote_peer) = props.get("peer_id") else {
                    continue;
                };
                let remote_peer = remote_peer.val_str().to_string();
                if remote_peer == local_peer_id {
                    continue;
                }

                let device_name = props
                    .get("device_name")
                    .map(|p| p.val_str().to_string())
                    .unwrap_or_else(|| "unknown".into());
                let device_type = props
                    .get("device_type")
                    .map(|p| p.val_str().to_string())
                    .unwrap_or_else(|| "child".into());

                let port = info.get_port();
                let addr = info
                    .get_addresses()
                    .iter()
                    .next()
                    .map(|ip| SocketAddr::new(*ip, port))
                    .unwrap_or_else(|| SocketAddr::new(std::net::IpAddr::V4(Ipv4Addr::LOCALHOST), port));

                peers.write().insert(
                    remote_peer.clone(),
                    PeerConnection {
                        peer_id: remote_peer,
                        device_name,
                        device_type,
                        last_seen: Instant::now(),
                        addr,
                    },
                );
            }
            ServiceEvent::ServiceRemoved(_, fullname) => {
                if let Some(peer_id) = fullname.split('.').next() {
                    peers.write().remove(peer_id);
                }
            }
            _ => {}
        }
    }
}

/// Prefer `TA_MESH_BIND_IP` when set; otherwise detect the LAN IPv4 used for outbound traffic.
fn local_ipv4() -> IpAddr {
    if let Ok(raw) = std::env::var("TA_MESH_BIND_IP") {
        if let Ok(ip) = raw.parse::<IpAddr>() {
            return ip;
        }
        tracing::warn!("TA_MESH_BIND_IP={raw:?} is not a valid IP; auto-detecting");
    }
    detect_lan_ipv4().unwrap_or(IpAddr::V4(Ipv4Addr::LOCALHOST))
}

/// UDP connect trick: local address after routing to a public resolver is usually the LAN IP.
fn detect_lan_ipv4() -> Option<IpAddr> {
    let socket = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
    socket.connect("8.8.8.8:80").ok()?;
    let ip = socket.local_addr().ok()?.ip();
    if ip.is_loopback() {
        None
    } else {
        Some(ip)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    /// Serializes tests that mutate `TA_MESH_BIND_IP` (parallel `cargo test` races otherwise).
    static BIND_IP_ENV_LOCK: Mutex<()> = Mutex::new(());

    #[test]
    fn service_type_matches_contract() {
        assert!(SERVICE_TYPE.ends_with("._udp.local."));
    }

    #[test]
    fn local_ipv4_respects_bind_env() {
        let _guard = BIND_IP_ENV_LOCK.lock().expect("bind ip env lock");
        std::env::set_var("TA_MESH_BIND_IP", "192.168.50.10");
        assert_eq!(
            local_ipv4(),
            IpAddr::V4(Ipv4Addr::new(192, 168, 50, 10))
        );
        std::env::remove_var("TA_MESH_BIND_IP");
    }

    #[test]
    fn local_ipv4_returns_valid_ip_without_panic() {
        let _guard = BIND_IP_ENV_LOCK.lock().expect("bind ip env lock");
        std::env::remove_var("TA_MESH_BIND_IP");
        let _ = local_ipv4();
    }
}

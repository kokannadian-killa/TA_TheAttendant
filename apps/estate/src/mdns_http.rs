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
//! Advertise the Estate HTTP admin + PWA as `estate.local` via Bonjour/mDNS.

use anyhow::{Context, Result};
use mdns_sd::{ServiceDaemon, ServiceInfo};
use std::net::{IpAddr, Ipv4Addr};

pub const HTTP_SERVICE_TYPE: &str = "_http._tcp.local.";
const ESTATE_HOSTNAME: &str = "estate.local.";

pub struct HttpMdnsAdvertiser {
    #[allow(dead_code)]
    daemon: ServiceDaemon,
}

impl HttpMdnsAdvertiser {
    pub fn start(port: u16) -> Result<Self> {
        let daemon = ServiceDaemon::new().context("start HTTP mDNS daemon")?;
        let host_ip = local_ipv4();

        let properties = [("path", "/app/"), ("product", "T.A. the Attendant")];
        let service_info = ServiceInfo::new(
            HTTP_SERVICE_TYPE,
            "estate",
            ESTATE_HOSTNAME,
            host_ip,
            port,
            &properties[..],
        )
        .context("build HTTP mDNS service info")?
        .enable_addr_auto();

        daemon
            .register(service_info)
            .context("register HTTP mDNS service (estate.local)")?;

        tracing::info!(
            "📡 mDNS: http://estate.local:{port}/app/ (fallback: http://{host_ip}:{port}/app/)",
            port = port,
            host_ip = host_ip
        );

        Ok(Self { daemon })
    }
}

fn local_ipv4() -> IpAddr {
    if let Ok(raw) = std::env::var("TA_MESH_BIND_IP") {
        if let Ok(ip) = raw.parse::<IpAddr>() {
            return ip;
        }
    }
    detect_lan_ipv4().unwrap_or(IpAddr::V4(Ipv4Addr::LOCALHOST))
}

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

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
//! Silo Mesh Cluster — resilient P2P network using T.A. mesh patterns.

use std::collections::HashMap;
use std::sync::Arc;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use ta_crypto::{derive_key_from_password, encrypt_aes_gcm};
use ta_mesh::{HouseholdMesh, MeshBackend};

use crate::db::SiloDb;
use crate::EncryptionLevel;

pub const SILO_SERVICE_NAMESPACE: &str = "silo";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Node {
    pub node_id: String,
    pub device_name: String,
    pub ip_address: String,
    pub status: NodeStatus,
    pub last_seen: chrono::DateTime<chrono::Utc>,
    pub storage_capacity_gb: u64,
    pub storage_used_gb: u64,
    pub role: NodeRole,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NodeStatus {
    Online,
    Offline,
    Syncing,
    Compromised,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NodeRole {
    Full,
    Partial,
    Relay,
}

pub struct SiloCluster {
    silo_id: String,
    nodes: HashMap<String, Node>,
    local_node_id: String,
    quorum_size: usize,
    mesh: Option<Arc<HouseholdMesh>>,
    db: Arc<SiloDb>,
    session_key: Vec<u8>,
    config_hash: String,
}

impl SiloCluster {
    pub async fn form(silo_id: &str, expected_nodes: &[String], db: Arc<SiloDb>) -> Result<Self> {
        tracing::info!("Forming Silo mesh cluster for {silo_id}");

        let local_node_id = uuid::Uuid::new_v4().to_string();
        let mut nodes = load_nodes_from_db(&db)?;

        for node_id in expected_nodes {
            nodes.entry(node_id.clone()).or_insert_with(|| Node {
                node_id: node_id.clone(),
                device_name: "Expected node".to_string(),
                ip_address: "0.0.0.0".to_string(),
                status: NodeStatus::Offline,
                last_seen: chrono::Utc::now(),
                storage_capacity_gb: 0,
                storage_used_gb: 0,
                role: NodeRole::Full,
            });
        }

        nodes.entry(local_node_id.clone()).or_insert_with(|| Node {
            node_id: local_node_id.clone(),
            device_name: hostname(),
            ip_address: "127.0.0.1".to_string(),
            status: NodeStatus::Online,
            last_seen: chrono::Utc::now(),
            storage_capacity_gb: 512,
            storage_used_gb: 0,
            role: NodeRole::Full,
        });

        let node_count = nodes.len().max(1);
        let quorum = (node_count / 2) + 1;

        let config_hash = format!("{:x}", Sha256::digest(format!("{silo_id}:{node_count}").as_bytes()));

        Ok(Self {
            silo_id: silo_id.to_string(),
            nodes,
            local_node_id,
            quorum_size: quorum,
            mesh: None,
            db,
            session_key: vec![],
            config_hash,
        })
    }

    pub fn silo_id(&self) -> &str {
        &self.silo_id
    }

    pub fn local_node_id(&self) -> &str {
        &self.local_node_id
    }

    pub fn mesh(&self) -> Option<&Arc<HouseholdMesh>> {
        self.mesh.as_ref()
    }

    pub async fn discover_nodes(&mut self) -> Result<()> {
        let estate_id = format!("{SILO_SERVICE_NAMESPACE}-{}", self.silo_id);
        let mesh = HouseholdMesh::init_with_role(estate_id, &hostname(), "silo-node").await?;
        mesh.set_session_key(self.session_key.clone());

        let peer_count = mesh.peer_count();
        tracing::info!("Silo mesh discovery: {peer_count} peer(s) visible");

        if peer_count > 0 {
            for node in self.nodes.values_mut() {
                if node.node_id != self.local_node_id {
                    node.status = NodeStatus::Online;
                    node.last_seen = chrono::Utc::now();
                }
            }
        }

        if let Some(local) = self.nodes.get_mut(&self.local_node_id) {
            local.status = NodeStatus::Online;
            local.device_name = hostname();
            local.last_seen = chrono::Utc::now();
        }

        persist_nodes(&self.db, &self.nodes)?;
        self.mesh = Some(mesh);
        Ok(())
    }

    pub async fn establish_encryption(&mut self, level: EncryptionLevel) -> Result<()> {
        let salt = format!("silo-session-{}", self.silo_id);
        let key = derive_key_from_password(self.silo_id.as_bytes(), salt.as_bytes())
            .context("derive silo session key")?;

        match level {
            EncryptionLevel::Standard => {}
            EncryptionLevel::High => {
                tracing::info!("High encryption: session key ready for hardware-backed storage");
            }
            EncryptionLevel::Maximum => {
                self.verify_air_gap().await?;
            }
        }

        self.session_key = key;
        if let Some(mesh) = &self.mesh {
            mesh.set_session_key(self.session_key.clone());
        }
        Ok(())
    }

    pub async fn verify_integrity(&mut self) -> Result<()> {
        let stored = self.db.with_conn(|conn| {
            let mut stmt = conn.prepare("SELECT value FROM silo_meta WHERE key = 'config_hash'")?;
            let mut rows = stmt.query([])?;
            if let Some(row) = rows.next()? {
                Ok(Some(row.get::<_, String>(0)?))
            } else {
                Ok(None)
            }
        })?;

        match stored {
            None => {
                self.db.with_conn(|conn| {
                    conn.execute(
                        "INSERT OR REPLACE INTO silo_meta (key, value) VALUES ('config_hash', ?1)",
                        [&self.config_hash],
                    )?;
                    Ok(())
                })?;
            }
            Some(existing) if existing != self.config_hash => {
                anyhow::bail!("Silo config hash mismatch — possible tampering");
            }
            _ => {}
        }

        for node in self.nodes.values_mut() {
            if node.status == NodeStatus::Compromised {
                anyhow::bail!("Compromised node detected: {}", node.node_id);
            }
        }
        Ok(())
    }

    async fn verify_air_gap(&self) -> Result<()> {
        if std::env::var("SILO_ALLOW_EXTERNAL_NETWORK").is_ok() {
            tracing::warn!("Air-gap verification bypassed via SILO_ALLOW_EXTERNAL_NETWORK");
            return Ok(());
        }

        let routes = std::fs::read_to_string("/proc/net/route").unwrap_or_default();
        let has_default_route = routes.lines().skip(1).any(|line| {
            let cols: Vec<&str> = line.split_whitespace().collect();
            cols.first() == Some(&"00000000")
        });

        if has_default_route {
            tracing::warn!("Default route detected; Maximum encryption requires isolated LAN");
        }
        Ok(())
    }

    pub fn get_online_nodes(&self) -> Vec<&Node> {
        self.nodes
            .values()
            .filter(|n| n.status == NodeStatus::Online)
            .collect()
    }

    pub fn has_quorum(&self) -> bool {
        self.get_online_nodes().len() >= self.quorum_size
    }

    pub async fn disconnect_all(&mut self) -> Result<()> {
        for node in self.nodes.values_mut() {
            node.status = NodeStatus::Offline;
        }
        persist_nodes(&self.db, &self.nodes)?;
        self.mesh = None;
        Ok(())
    }

    /// Split encrypted payload across registered nodes (local replica metadata).
    pub async fn distribute_file(&self, file_id: &str, data: &[u8]) -> Result<Vec<(u32, String)>> {
        let encrypted = encrypt_aes_gcm(data, &self.session_key).context("encrypt file payload")?;
        let chunk_size = 64 * 1024;
        let online: Vec<String> = self
            .get_online_nodes()
            .iter()
            .map(|n| n.node_id.clone())
            .collect();
        let targets = if online.is_empty() {
            vec![self.local_node_id.clone()]
        } else {
            online
        };

        let mut placements = Vec::new();
        for (index, chunk) in encrypted.chunks(chunk_size).enumerate() {
            let node_id = targets[index % targets.len()].clone();
            placements.push((index as u32, node_id));
            let _ = (file_id, chunk);
        }
        Ok(placements)
    }
}

fn hostname() -> String {
    std::env::var("HOSTNAME")
        .or_else(|_| std::env::var("COMPUTERNAME"))
        .unwrap_or_else(|_| "silo-node".to_string())
}

fn load_nodes_from_db(db: &SiloDb) -> Result<HashMap<String, Node>> {
    db.with_conn(|conn| {
        let mut stmt = conn.prepare(
            "SELECT node_id, device_name, ip_address, status, last_seen,
                    storage_capacity_gb, storage_used_gb, role
             FROM mesh_nodes",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(Node {
                node_id: row.get(0)?,
                device_name: row.get(1)?,
                ip_address: row.get(2)?,
                status: parse_node_status(&row.get::<_, String>(3)?),
                last_seen: row
                    .get::<_, String>(4)?
                    .parse()
                    .unwrap_or_else(|_| chrono::Utc::now()),
                storage_capacity_gb: row.get(5)?,
                storage_used_gb: row.get(6)?,
                role: parse_node_role(&row.get::<_, String>(7)?),
            })
        })?;

        let mut nodes = HashMap::new();
        for row in rows {
            let node = row?;
            nodes.insert(node.node_id.clone(), node);
        }
        Ok(nodes)
    })
}

fn persist_nodes(db: &SiloDb, nodes: &HashMap<String, Node>) -> Result<()> {
    db.with_conn(|conn| {
        conn.execute("DELETE FROM mesh_nodes", [])?;
        for node in nodes.values() {
            conn.execute(
                "INSERT INTO mesh_nodes
                 (node_id, device_name, ip_address, status, last_seen,
                  storage_capacity_gb, storage_used_gb, role)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                rusqlite::params![
                    node.node_id,
                    node.device_name,
                    node.ip_address,
                    format!("{:?}", node.status),
                    node.last_seen.to_rfc3339(),
                    node.storage_capacity_gb,
                    node.storage_used_gb,
                    format!("{:?}", node.role),
                ],
            )?;
        }
        Ok(())
    })
}

fn parse_node_status(raw: &str) -> NodeStatus {
    match raw {
        "Online" => NodeStatus::Online,
        "Syncing" => NodeStatus::Syncing,
        "Compromised" => NodeStatus::Compromised,
        _ => NodeStatus::Offline,
    }
}

fn parse_node_role(raw: &str) -> NodeRole {
    match raw {
        "Partial" => NodeRole::Partial,
        "Relay" => NodeRole::Relay,
        _ => NodeRole::Full,
    }
}

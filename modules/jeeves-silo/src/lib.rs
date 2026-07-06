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
//! Jeeves Silo — The Air-Gapped Workspace
//!
//! A self-contained collaboration suite that runs entirely on a local mesh of PCs.
//! No cloud. No server room. No internet required. Works in a Faraday cage.

use std::path::PathBuf;
use std::sync::Arc;

use anyhow::Result;
use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};
use tokio::sync::RwLock;

pub mod access_control;
pub mod audit_log;
pub mod collaborative_docs;
pub mod db;
pub mod distributed_files;
pub mod encrypted_chat;
pub mod guest_rooms;
pub mod mesh_cluster;
pub mod p2p_video;
pub mod shared_calendar;
mod ta_module;

pub use ta_core::module::TAModule;

/// Store SKU for the Base Station hardware required to operate Silo.
pub const BASE_STATION_SKU: &str = "HARDWARE-BASESTATION-001";

/// Jeeves Silo — The Air-Gapped Workspace
pub struct JeevesSilo {
    data_dir: PathBuf,
    active: Arc<RwLock<Option<SiloRuntime>>>,
    base_station_licensed: bool,
}

struct SiloRuntime {
    config: SiloConfig,
    db: Arc<db::SiloDb>,
    cluster: Arc<RwLock<mesh_cluster::SiloCluster>>,
    docs: Arc<RwLock<collaborative_docs::DocEngine>>,
    chat: Arc<RwLock<encrypted_chat::ChatEngine>>,
    video: Arc<RwLock<p2p_video::VideoEngine>>,
    files: Arc<RwLock<distributed_files::FileEngine>>,
    calendar: Arc<RwLock<shared_calendar::CalendarEngine>>,
    guests: Arc<RwLock<guest_rooms::GuestRoomManager>>,
    audit: Arc<RwLock<audit_log::AuditLogger>>,
    access: Arc<RwLock<access_control::AccessController>>,
    status: SiloStatus,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SiloConfig {
    pub silo_id: String,
    pub silo_name: String,
    pub owner_org: String,
    pub created_at: DateTime<Utc>,
    pub mesh_nodes: Vec<String>,
    pub encryption_level: EncryptionLevel,
    pub requires_mfa: bool,
    pub session_timeout: Duration,
    pub guest_room_ttl: Duration,
    pub audit_retention: Duration,
    pub compliance_framework: Option<ComplianceFramework>,
}

impl SiloConfig {
    pub fn bootstrap_default(data_dir: &PathBuf) -> Self {
        let name = data_dir
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("Silo Workspace");
        Self {
            silo_id: uuid::Uuid::new_v4().to_string(),
            silo_name: name.to_string(),
            owner_org: "Local Organization".to_string(),
            created_at: Utc::now(),
            mesh_nodes: vec![],
            encryption_level: EncryptionLevel::Standard,
            requires_mfa: false,
            session_timeout: Duration::hours(8),
            guest_room_ttl: Duration::hours(4),
            audit_retention: Duration::days(365),
            compliance_framework: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EncryptionLevel {
    Standard,
    High,
    Maximum,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ComplianceFramework {
    HIPAA,
    SOX,
    FISMA,
    GDPR,
    AttorneyClientPrivilege,
    JournalistProtection,
    Custom { name: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SiloStatus {
    Inactive,
    Initializing,
    Secure,
    Compromised,
    Maintenance,
    GuestSession,
}

impl JeevesSilo {
    pub fn new(data_dir: PathBuf) -> Self {
        Self::with_base_station_license(data_dir, false)
    }

    pub fn with_base_station_license(data_dir: PathBuf, base_station_licensed: bool) -> Self {
        Self {
            data_dir,
            active: Arc::new(RwLock::new(None)),
            base_station_licensed,
        }
    }

    pub fn base_station_licensed(&self) -> bool {
        self.base_station_licensed
    }

    pub fn data_dir(&self) -> &PathBuf {
        &self.data_dir
    }

    pub async fn is_active(&self) -> bool {
        self.active.read().await.is_some()
    }

    pub async fn status(&self) -> SiloStatus {
        self.active
            .read()
            .await
            .as_ref()
            .map(|rt| rt.status)
            .unwrap_or(SiloStatus::Inactive)
    }

    /// Bootstrap the air-gapped workspace ("Jeeves, open the silo").
    pub async fn bootstrap(&self) -> Result<()> {
        if self.active.read().await.is_some() {
            return Ok(());
        }

        let config = SiloConfig::bootstrap_default(&self.data_dir);
        let runtime = SiloRuntime::init(self.data_dir.clone(), config).await?;
        *self.active.write().await = Some(runtime);
        Ok(())
    }

    pub async fn init(
        data_dir: PathBuf,
        config: SiloConfig,
        base_station_licensed: bool,
    ) -> Result<Self> {
        let silo = Self::with_base_station_license(data_dir, base_station_licensed);
        let runtime = SiloRuntime::init(silo.data_dir.clone(), config).await?;
        *silo.active.write().await = Some(runtime);
        Ok(silo)
    }

    pub async fn create_document(
        &self,
        title: String,
        author: String,
    ) -> Result<collaborative_docs::Document> {
        let active = self.active.read().await;
        let rt = active
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("Silo not bootstrapped"))?;

        let mut docs = rt.docs.write().await;
        let doc = docs.create_doc(title, author.clone()).await?;
        drop(docs);

        let mut audit = rt.audit.write().await;
        audit
            .log_event(audit_log::AuditEvent::DocumentCreated {
                doc_id: doc.id.clone(),
                author,
                timestamp: Utc::now(),
            })
            .await?;

        Ok(doc)
    }

    pub async fn send_message(
        &self,
        channel: String,
        from: String,
        content: String,
    ) -> Result<encrypted_chat::Message> {
        let active = self.active.read().await;
        let rt = active
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("Silo not bootstrapped"))?;

        let mut chat = rt.chat.write().await;
        let msg = chat.send(channel.clone(), from.clone(), content).await?;
        drop(chat);

        let mut audit = rt.audit.write().await;
        audit
            .log_event(audit_log::AuditEvent::MessageSent {
                message_id: msg.id.clone(),
                channel,
                sender: from,
                timestamp: Utc::now(),
                content_hash: msg.content_hash.clone(),
            })
            .await?;

        Ok(msg)
    }

    pub async fn start_video_call(
        &self,
        room_id: String,
        participants: Vec<String>,
    ) -> Result<p2p_video::CallRoom> {
        let active = self.active.read().await;
        let rt = active
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("Silo not bootstrapped"))?;

        let mut video = rt.video.write().await;
        let room = video.create_room(room_id, participants).await?;
        drop(video);

        let mut audit = rt.audit.write().await;
        audit
            .log_event(audit_log::AuditEvent::VideoCallStarted {
                room_id: room.id.clone(),
                participants: room.participants.clone(),
                timestamp: Utc::now(),
            })
            .await?;

        Ok(room)
    }

    pub async fn create_guest_room(
        &self,
        host: String,
        purpose: String,
    ) -> Result<guest_rooms::GuestRoom> {
        let mut active = self.active.write().await;
        let rt = active
            .as_mut()
            .ok_or_else(|| anyhow::anyhow!("Silo not bootstrapped"))?;

        let mut guests = rt.guests.write().await;
        let room = guests
            .create_room(host.clone(), purpose.clone(), rt.config.guest_room_ttl)
            .await?;
        drop(guests);

        rt.status = SiloStatus::GuestSession;

        let mut audit = rt.audit.write().await;
        audit
            .log_event(audit_log::AuditEvent::GuestRoomCreated {
                room_id: room.id.clone(),
                host,
                purpose,
                expires_at: room.expires_at,
            })
            .await?;

        Ok(room)
    }

    pub async fn generate_audit_report(&self) -> Result<audit_log::AuditReport> {
        let active = self.active.read().await;
        let rt = active
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("Silo not bootstrapped"))?;
        let audit = rt.audit.read().await;
        audit.generate_report().await
    }

    pub async fn run_maintenance(&self) -> Result<()> {
        let active = self.active.read().await;
        let rt = active
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("Silo not bootstrapped"))?;

        let mut chat = rt.chat.write().await;
        chat.run_cleanup().await?;
        drop(chat);

        let mut guests = rt.guests.write().await;
        guests.run_expiration_cleanup().await?;
        Ok(())
    }

    pub async fn lockdown(&self, reason: String) -> Result<()> {
        let mut active = self.active.write().await;
        let rt = active
            .as_mut()
            .ok_or_else(|| anyhow::anyhow!("Silo not bootstrapped"))?;

        rt.status = SiloStatus::Compromised;

        let mut access = rt.access.write().await;
        access.emergency_lock().await?;

        let mut cluster = rt.cluster.write().await;
        cluster.disconnect_all().await?;

        let mut audit = rt.audit.write().await;
        audit
            .log_event(audit_log::AuditEvent::EmergencyLockdown {
                reason,
                timestamp: Utc::now(),
            })
            .await?;

        tracing::warn!("JEEVES SILO LOCKDOWN INITIATED");
        Ok(())
    }
}

impl SiloRuntime {
    async fn init(data_dir: PathBuf, config: SiloConfig) -> Result<Self> {
        tracing::info!("Jeeves Silo initializing: {}", config.silo_name);
        std::fs::create_dir_all(&data_dir)?;

        let db = Arc::new(db::SiloDb::open(&data_dir, &config.silo_id)?);

        let cluster = Arc::new(RwLock::new(
            mesh_cluster::SiloCluster::form(&config.silo_id, &config.mesh_nodes, db.clone()).await?,
        ));

        let docs = Arc::new(RwLock::new(
            collaborative_docs::DocEngine::new(data_dir.join("docs"), db.clone()).await?,
        ));
        let chat = Arc::new(RwLock::new(
            encrypted_chat::ChatEngine::new(data_dir.join("chat"), db.clone(), &config.silo_id)
                .await?,
        ));
        let video = Arc::new(RwLock::new(p2p_video::VideoEngine::new().await?));
        let files = Arc::new(RwLock::new(
            distributed_files::FileEngine::new(data_dir.join("files"), db.clone(), &config.silo_id)
                .await?,
        ));
        let calendar = Arc::new(RwLock::new(
            shared_calendar::CalendarEngine::new(data_dir.join("calendar"), db.clone()).await?,
        ));
        let guests = Arc::new(RwLock::new(
            guest_rooms::GuestRoomManager::new(data_dir.join("guests"), db.clone(), &config.silo_id)
                .await?,
        ));
        let audit = Arc::new(RwLock::new(
            audit_log::AuditLogger::new(data_dir.join("audit"), db.clone()).await?,
        ));
        let access = Arc::new(RwLock::new(
            access_control::AccessController::new(data_dir.join("access")).await?,
        ));

        let mut runtime = Self {
            config,
            db,
            cluster,
            docs,
            chat,
            video,
            files,
            calendar,
            guests,
            audit,
            access,
            status: SiloStatus::Initializing,
        };

        runtime.form_mesh().await?;
        Ok(runtime)
    }

    async fn form_mesh(&mut self) -> Result<()> {
        let mut cluster = self.cluster.write().await;
        cluster.discover_nodes().await?;
        cluster
            .establish_encryption(self.config.encryption_level)
            .await?;
        cluster.verify_integrity().await?;

        if let Some(mesh) = cluster.mesh().cloned() {
            collaborative_docs::set_mesh_for_doc_sync(mesh);
        }
        drop(cluster);

        self.status = SiloStatus::Secure;

        let mut audit = self.audit.write().await;
        audit
            .log_event(audit_log::AuditEvent::SiloActivated {
                silo_id: self.config.silo_id.clone(),
                timestamp: Utc::now(),
                node_count: self.config.mesh_nodes.len().max(1),
            })
            .await?;

        tracing::info!(
            "Jeeves Silo: SECURE. Mesh formed. Air-gapped workspace ready."
        );
        Ok(())
    }
}

/// Actions Jeeves Silo can request from T.A.
#[derive(Debug, Clone)]
pub enum SiloAction {
    SiloActivated { node_count: usize },
    SiloCompromised { reason: String },
    GuestRoomExpired { room_id: String },
    DocumentShared { doc_id: String, with: String },
    VideoCallEnded { room_id: String, duration: Duration },
    RequireMFA { user: String },
    AuditAlert { event: String },
}

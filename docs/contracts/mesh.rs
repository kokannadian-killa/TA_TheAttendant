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
//! Household mesh contract — Mesh agent implements; Core/Estate consume.

use anyhow::Result;
use async_trait::async_trait;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GeoLocation {
    pub lat: f64,
    pub lng: f64,
    pub accuracy: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RedButtonAlert {
    pub from_user: String,
    pub from_name: String,
    pub location: Option<GeoLocation>,
    pub timestamp: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum SyncPayload {
    CrdtDelta { doc_id: String, delta: Vec<u8> },
    Heartbeat { device_type: String, battery_pct: Option<u8> },
    AttendantState { user_id: String, status: String },
    VoiceRelay { target_user: String, audio_chunk: Vec<u8> },
    RedButtonAlert(RedButtonAlert),
    CrewVisit { from_family: String, from_user: String, message: String },
    SmartHomeCommand { device: String, action: String },
    ReleaseTheHounds { message: String, urgency: String },
}

/// PAKE pairing QR payload (Gate 4).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PairingPayload {
    pub estate_id: String,
    pub ephemeral_pubkey: Vec<u8>,
    pub nonce: String,
    pub expires_at: u64,
}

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

/// Production impl: `crates/ta-mesh/src/lib.rs` (`HouseholdMesh`).

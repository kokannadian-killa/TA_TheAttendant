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
//! Contract-aligned mesh types (`docs/contracts/mesh.rs`).

use serde::{Deserialize, Serialize};

/// CRDT doc id for parent-only encrypted relay payloads (Red Button).
pub const ENCRYPTED_PARENT_DOC_ID: &str = "encrypted-parent";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct GeoLocation {
    pub lat: f64,
    pub lng: f64,
    pub accuracy: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct RedButtonAlert {
    pub from_user: String,
    pub from_name: String,
    pub location: Option<GeoLocation>,
    pub timestamp: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CrewVisit {
    pub from_family: String,
    pub from_user: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum SyncPayload {
    CrdtDelta { doc_id: String, delta: Vec<u8> },
    Heartbeat { device_type: String, battery_pct: Option<u8> },
    AttendantState { user_id: String, status: String },
    VoiceRelay { target_user: String, audio_chunk: Vec<u8> },
    RedButtonAlert(RedButtonAlert),
    CrewVisit(CrewVisit),
    SmartHomeCommand { device: String, action: String },
    ReleaseTheHounds { message: String, urgency: String },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SyncMessage {
    pub from: String,
    pub to: Option<String>,
    pub payload: SyncPayload,
    pub timestamp: u64,
}

/// PAKE pairing QR payload (Gate 4 contract; implemented Gate 1).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PairingPayload {
    pub estate_id: String,
    pub ephemeral_pubkey: Vec<u8>,
    pub nonce: String,
    pub expires_at: u64,
}

/// Wire envelope for parent-only encrypted payloads (Red Button relay).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct EncryptedEnvelope {
    pub ciphertext: Vec<u8>,
}

impl SyncPayload {
    pub fn is_parent_only(&self) -> bool {
        matches!(self, SyncPayload::RedButtonAlert(_))
    }

    /// True when the wire payload is an encrypted parent relay envelope.
    pub fn is_encrypted_parent_delta(doc_id: &str) -> bool {
        doc_id == ENCRYPTED_PARENT_DOC_ID
    }
}

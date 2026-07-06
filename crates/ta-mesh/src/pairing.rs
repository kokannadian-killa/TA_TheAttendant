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
//! PAKE pairing flow for new household devices (QR payload per mesh contract).

use crate::types::PairingPayload;
use anyhow::{anyhow, Result};
use std::time::{SystemTime, UNIX_EPOCH};
use ta_crypto::derive_key_from_password;
use x25519_dalek::{EphemeralSecret, PublicKey, StaticSecret};

const PAIRING_TTL_SECS: u64 = 300;

/// Active pairing session on the estate side.
pub struct PairingSession {
    pub payload: PairingPayload,
    secret: StaticSecret,
}

/// Device-side pairing completion material.
pub struct PairingCompletion {
    pub session_key: Vec<u8>,
}

impl PairingSession {
    /// Generate a QR-ready pairing payload for a new device.
    pub fn begin(estate_id: impl Into<String>) -> Result<Self> {
        let estate_id = estate_id.into();
        let secret = StaticSecret::random_from_rng(rand::thread_rng());
        let public = PublicKey::from(&secret);

        let nonce = uuid::Uuid::new_v4().to_string();

        let expires_at = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs() + PAIRING_TTL_SECS)
            .unwrap_or(PAIRING_TTL_SECS);

        let payload = PairingPayload {
            estate_id,
            ephemeral_pubkey: public.as_bytes().to_vec(),
            nonce,
            expires_at,
        };

        Ok(Self { payload, secret })
    }

    pub fn qr_json(&self) -> Result<String> {
        Ok(serde_json::to_string(&self.payload)?)
    }

    /// Device-side ephemeral key used during PAKE completion.
    pub fn device_ephemeral() -> EphemeralSecret {
        EphemeralSecret::random_from_rng(rand::thread_rng())
    }

    /// Complete pairing from the joining device using the estate QR payload.
    pub fn complete_from_qr(
        qr_json: &str,
        device_id: &str,
        device_secret: EphemeralSecret,
    ) -> Result<PairingCompletion> {
        let payload: PairingPayload = serde_json::from_str(qr_json)?;
        payload.validate()?;

        let estate_pubkey = PublicKey::from(
            <[u8; 32]>::try_from(payload.ephemeral_pubkey.as_slice())
                .map_err(|_| anyhow!("invalid ephemeral_pubkey length"))?,
        );

        let shared = device_secret.diffie_hellman(&estate_pubkey);
        let session_key = derive_session_key(shared.as_bytes(), &payload.nonce, device_id)?;
        Ok(PairingCompletion { session_key })
    }

    /// Estate accepts the joining device's ephemeral public key and derives the mesh key.
    pub fn accept_device(
        &self,
        device_ephemeral_pubkey: &[u8],
        device_id: &str,
    ) -> Result<Vec<u8>> {
        self.payload.validate()?;
        let device_pubkey = PublicKey::from(
            <[u8; 32]>::try_from(device_ephemeral_pubkey)
                .map_err(|_| anyhow!("invalid device ephemeral_pubkey length"))?,
        );
        let shared = self.secret.diffie_hellman(&device_pubkey);
        derive_session_key(shared.as_bytes(), &self.payload.nonce, device_id)
    }
}

impl PairingPayload {
    pub fn validate(&self) -> Result<()> {
        if self.ephemeral_pubkey.len() != 32 {
            return Err(anyhow!("ephemeral_pubkey must be 32 bytes"));
        }
        if self.nonce.is_empty() {
            return Err(anyhow!("pairing nonce required"));
        }
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        if now > self.expires_at {
            return Err(anyhow!("pairing payload expired"));
        }
        Ok(())
    }
}

fn derive_session_key(shared_secret: &[u8], nonce: &str, device_id: &str) -> Result<Vec<u8>> {
    let mut material = shared_secret.to_vec();
    material.extend_from_slice(nonce.as_bytes());
    material.extend_from_slice(device_id.as_bytes());
    derive_key_from_password(&material, b"ta-mesh-pake-v1")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pairing_roundtrip_derives_matching_session_key() {
        let session = PairingSession::begin("estate-alpha").unwrap();
        let qr = session.qr_json().unwrap();

        let device_secret = PairingSession::device_ephemeral();
        let device_public = PublicKey::from(&device_secret);

        let estate_key = session
            .accept_device(device_public.as_bytes(), "phone-1")
            .unwrap();

        let completion =
            PairingSession::complete_from_qr(&qr, "phone-1", device_secret).unwrap();
        assert_eq!(estate_key, completion.session_key);
        assert_eq!(estate_key.len(), 32);
    }

    #[test]
    fn expired_pairing_payload_rejected() {
        let mut payload = PairingSession::begin("estate-beta").unwrap().payload;
        payload.expires_at = 1;
        assert!(payload.validate().is_err());
    }
}

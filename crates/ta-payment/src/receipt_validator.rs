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
//! Receipt Validator - Cryptographic verification of store receipts
//!
//! Verifies Ed25519 signatures from Apple/Google/AppImage stores.
//! The vendor public key is embedded in the binary at compile time.
//!
//! NO network calls. All verification is local math.

use anyhow::{Context, Result};
use base64::Engine;
use ed25519_dalek::{Signature, Verifier, VerifyingKey};
use ta_crypto::parse_ed25519_public_key;

use crate::{StoreReceipt, StoreType};

include!(concat!(env!("OUT_DIR"), "/vendor_key.rs"));

pub fn load_vendor_pubkey() -> Result<VerifyingKey> {
    let bytes = hex::decode(VENDOR_PUBLIC_KEY_HEX).context("invalid embedded vendor public key")?;
    parse_ed25519_public_key(&bytes)
}

pub fn load_dev_signing_key_bytes() -> Result<[u8; 32]> {
    let bytes = hex::decode(DEV_VENDOR_SIGNING_KEY_HEX).context("invalid dev signing key")?;
    bytes
        .try_into()
        .map_err(|_| anyhow::anyhow!("dev signing key must be 32 bytes"))
}

pub fn receipt_message(receipt: &StoreReceipt) -> String {
    format!(
        "TA-RECEIPT:{}:{}:{}:{}",
        receipt.store_type.as_str(),
        receipt.transaction_id,
        receipt.sku,
        receipt.purchase_date.timestamp()
    )
}

pub fn verify_receipt(receipt: &StoreReceipt, pubkey: &VerifyingKey) -> Result<()> {
    let sig_bytes = base64::engine::general_purpose::STANDARD
        .decode(&receipt.signature)
        .context("invalid receipt signature base64")?;
    let signature = Signature::from_bytes(
        &sig_bytes
            .try_into()
            .map_err(|_| anyhow::anyhow!("Ed25519 signature must be 64 bytes"))?,
    );

    let message = receipt_message(receipt);
    pubkey
        .verify(message.as_bytes(), &signature)
        .context("receipt Ed25519 verification failed")?;

    if receipt.purchase_date > chrono::Utc::now() {
        anyhow::bail!("Receipt from future - possible tampering");
    }

    Ok(())
}

/// Build a dev/test receipt signed with the embedded vendor dev key.
pub fn build_dev_receipt(sku: &str, transaction_id: &str) -> Result<StoreReceipt> {
    use ed25519_dalek::Signer;

    let signing_key = ed25519_dalek::SigningKey::from_bytes(&load_dev_signing_key_bytes()?);
    let receipt = StoreReceipt {
        store_type: StoreType::DirectDownload,
        transaction_id: transaction_id.to_string(),
        sku: sku.to_string(),
        purchase_date: chrono::Utc::now(),
        receipt_data: "dev".into(),
        signature: String::new(),
    };
    let message = receipt_message(&receipt);
    let signature = signing_key.sign(message.as_bytes());
    Ok(StoreReceipt {
        signature: base64::engine::general_purpose::STANDARD.encode(signature.to_bytes()),
        ..receipt
    })
}

impl StoreType {
    pub fn as_str(&self) -> &str {
        match self {
            StoreType::AppleAppStore => "apple",
            StoreType::GooglePlayStore => "google",
            StoreType::DirectDownload => "direct",
            StoreType::EstateBundle => "estate",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_tampered_receipt() {
        let receipt = build_dev_receipt("SKIN-CYBERPUNK-001", "tx-tamper").unwrap();
        let pubkey = load_vendor_pubkey().unwrap();
        verify_receipt(&receipt, &pubkey).unwrap();

        let mut bad = receipt.clone();
        bad.sku = "SKIN-WIZARD-001".into();
        assert!(verify_receipt(&bad, &pubkey).is_err());
    }
}

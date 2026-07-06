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
//! License Manager - Encrypted storage and hardware binding
//!
//! Licenses are stored in SQLCipher with AES-256 encryption.
//! Each license is cryptographically bound to the device's hardware fingerprint.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use anyhow::{Context, Result};
use base64::Engine;
use chrono::{DateTime, Utc};
use ed25519_dalek::VerifyingKey;
use once_cell::sync::Lazy;
use rusqlite::{params, Connection};
use ta_crypto::{sign_ed25519, verify_ed25519};

use crate::hardware_binding;
use crate::receipt_validator;
use crate::store_catalog;
use crate::{HardwareFingerprint, License, StoreReceipt};

const DB_KEYRING_ACCOUNT: &str = "license-db-salt";

static DB_KEY_CACHE: Lazy<Mutex<HashMap<PathBuf, String>>> =
    Lazy::new(|| Mutex::new(HashMap::new()));

fn open_db(db_path: &Path) -> Result<Connection> {
    let key_hex = db_key(db_path)?;
    let conn = Connection::open(db_path)?;
    conn.execute_batch(&format!("PRAGMA key = \"x'{key_hex}'\";"))?;
    Ok(conn)
}

pub fn license_binding_message(sku: &str, transaction_id: &str, hardware_fingerprint: &str) -> String {
    format!(
        "TA-LICENSE:{sku}:{transaction_id}:{hardware_fingerprint}"
    )
}

pub async fn init_license_db(db_path: &std::path::Path) -> Result<()> {
    let conn = open_db(db_path)?;

    conn.execute(
        "CREATE TABLE IF NOT EXISTS licenses (
            sku TEXT PRIMARY KEY,
            product_name TEXT NOT NULL,
            hardware_fingerprint TEXT NOT NULL,
            issued_at TEXT NOT NULL,
            expires_at TEXT,
            receipt_signature TEXT NOT NULL,
            license_signature TEXT NOT NULL,
            transaction_id TEXT NOT NULL UNIQUE
        )",
        [],
    )?;

    conn.execute(
        "CREATE TABLE IF NOT EXISTS redeemed_transactions (
            transaction_id TEXT PRIMARY KEY,
            redeemed_at TEXT NOT NULL
        )",
        [],
    )?;

    Ok(())
}

pub async fn create_license(
    receipt: &StoreReceipt,
    hw: &HardwareFingerprint,
    _vendor_pubkey: &VerifyingKey,
) -> Result<License> {
    let binding_message = license_binding_message(&receipt.sku, &receipt.transaction_id, &hw.combined_hash);

    let license_signature = if let Some(sig) = parse_license_signature_from_receipt_data(&receipt.receipt_data)? {
        sig
    } else if receipt.receipt_data == "dev" {
        let signing_key = receipt_validator::load_dev_signing_key_bytes()?;
        let signature = sign_ed25519(binding_message.as_bytes(), &signing_key)?;
        base64::engine::general_purpose::STANDARD.encode(signature)
    } else {
        anyhow::bail!("receipt_data missing license_signature for hardware binding");
    };

    let product_name = store_catalog::get_all_products()
        .into_iter()
        .find(|p| p.sku == receipt.sku)
        .map(|p| p.name)
        .unwrap_or_else(|| receipt.sku.clone());

    Ok(License {
        sku: receipt.sku.clone(),
        product_name,
        hardware_fingerprint: hw.combined_hash.clone(),
        issued_at: Utc::now(),
        expires_at: None,
        receipt_signature: receipt.signature.clone(),
        license_signature,
        transaction_id: receipt.transaction_id.clone(),
    })
}

fn parse_license_signature_from_receipt_data(receipt_data: &str) -> Result<Option<String>> {
    if receipt_data.is_empty() || receipt_data == "dev" || receipt_data == "stub" {
        return Ok(None);
    }

    let value: serde_json::Value = serde_json::from_str(receipt_data)
        .context("receipt_data must be JSON with license_signature when not dev")?;
    Ok(value
        .get("license_signature")
        .and_then(|v| v.as_str())
        .map(str::to_string))
}

pub async fn store_license(db_path: &std::path::Path, license: &License) -> Result<()> {
    let conn = open_db(db_path)?;

    conn.execute(
        "INSERT OR REPLACE INTO licenses 
         (sku, product_name, hardware_fingerprint, issued_at, expires_at, 
          receipt_signature, license_signature, transaction_id)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            license.sku,
            license.product_name,
            license.hardware_fingerprint,
            license.issued_at.to_rfc3339(),
            license.expires_at.map(|d| d.to_rfc3339()),
            license.receipt_signature,
            license.license_signature,
            license.transaction_id
        ],
    )?;

    conn.execute(
        "INSERT INTO redeemed_transactions (transaction_id, redeemed_at) VALUES (?1, ?2)",
        params![license.transaction_id, Utc::now().to_rfc3339()],
    )?;

    Ok(())
}

pub async fn get_license(db_path: &std::path::Path, sku: &str) -> Result<Option<License>> {
    let conn = open_db(db_path)?;

    let mut stmt = conn.prepare(
        "SELECT sku, product_name, hardware_fingerprint, issued_at, expires_at,
                receipt_signature, license_signature, transaction_id
         FROM licenses WHERE sku = ?1",
    )?;

    let license = stmt
        .query_row(params![sku], |row| {
            let issued_at: String = row.get(3)?;
            let expires_at: Option<String> = row.get(4)?;
            Ok(License {
                sku: row.get(0)?,
                product_name: row.get(1)?,
                hardware_fingerprint: row.get(2)?,
                issued_at: DateTime::parse_from_rfc3339(&issued_at)
                    .map(|dt| dt.with_timezone(&Utc))
                    .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?,
                expires_at: expires_at
                    .map(|s| DateTime::parse_from_rfc3339(&s).map(|dt| dt.with_timezone(&Utc)))
                    .transpose()
                    .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?,
                receipt_signature: row.get(5)?,
                license_signature: row.get(6)?,
                transaction_id: row.get(7)?,
            })
        })
        .ok();

    Ok(license)
}

pub async fn get_all_licenses(db_path: &std::path::Path) -> Result<Vec<License>> {
    let conn = open_db(db_path)?;

    let mut stmt = conn.prepare(
        "SELECT sku, product_name, hardware_fingerprint, issued_at, expires_at,
                receipt_signature, license_signature, transaction_id
         FROM licenses",
    )?;
    let licenses = stmt
        .query_map([], |row| {
            let issued_at: String = row.get(3)?;
            let expires_at: Option<String> = row.get(4)?;
            Ok(License {
                sku: row.get(0)?,
                product_name: row.get(1)?,
                hardware_fingerprint: row.get(2)?,
                issued_at: DateTime::parse_from_rfc3339(&issued_at)
                    .map(|dt| dt.with_timezone(&Utc))
                    .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?,
                expires_at: expires_at
                    .map(|s| DateTime::parse_from_rfc3339(&s).map(|dt| dt.with_timezone(&Utc)))
                    .transpose()
                    .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?,
                receipt_signature: row.get(5)?,
                license_signature: row.get(6)?,
                transaction_id: row.get(7)?,
            })
        })?
        .filter_map(|l| l.ok())
        .collect();

    Ok(licenses)
}

pub async fn is_transaction_redeemed(db_path: &std::path::Path, tx_id: &str) -> Result<bool> {
    let conn = open_db(db_path)?;

    let count: i64 = conn.query_row(
        "SELECT COUNT(*) FROM redeemed_transactions WHERE transaction_id = ?1",
        params![tx_id],
        |row| row.get(0),
    )?;

    Ok(count > 0)
}

/// Wipe all license rows after anti-tamper failure (requires store re-auth).
pub async fn invalidate_all_licenses(db_path: &Path) -> Result<()> {
    let conn = open_db(db_path)?;
    conn.execute("DELETE FROM licenses", [])?;
    tracing::warn!("All licenses invalidated in {}", db_path.display());
    Ok(())
}

pub fn verify_license_signature(license: &License, pubkey: &VerifyingKey) -> Result<()> {
    let binding_message = license_binding_message(
        &license.sku,
        &license.transaction_id,
        &license.hardware_fingerprint,
    );

    let sig_bytes = base64::engine::general_purpose::STANDARD
        .decode(&license.license_signature)
        .context("invalid license signature base64")?;

    let valid = verify_ed25519(binding_message.as_bytes(), &sig_bytes, pubkey.as_bytes())?;
    if !valid {
        anyhow::bail!("License signature mismatch - possible tampering");
    }

    Ok(())
}

fn db_key(db_path: &Path) -> Result<String> {
    if let Some(cached) = DB_KEY_CACHE.lock().unwrap().get(db_path) {
        return Ok(cached.clone());
    }

    let hw = hardware_binding::generate_fingerprint()?;
    let fallback_salt = db_path.with_extension("salt");
    let derived = ta_crypto::derive_hardware_db_key(
        &hw.combined_hash,
        DB_KEYRING_ACCOUNT,
        Some(&fallback_salt),
    )?;

    DB_KEY_CACHE
        .lock()
        .unwrap()
        .insert(db_path.to_path_buf(), derived.clone());

    Ok(derived)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::receipt_validator::build_dev_receipt;

    #[tokio::test]
    async fn license_signature_roundtrip() {
        let receipt = build_dev_receipt("SKIN-CYBERPUNK-001", "tx-bind").unwrap();
        let hw = hardware_binding::generate_fingerprint().unwrap();
        let pubkey = receipt_validator::load_vendor_pubkey().unwrap();

        let license = create_license(&receipt, &hw, &pubkey).await.unwrap();
        verify_license_signature(&license, &pubkey).unwrap();
    }
}

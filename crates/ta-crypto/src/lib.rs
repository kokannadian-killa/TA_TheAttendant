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
//! T.A. Crypto — AES-256-GCM, Argon2 key derivation, Ed25519, OS keyring.

pub mod receipt_tamper_detect;

use std::path::Path;

use aes_gcm::{
    aead::{Aead, KeyInit, OsRng},
    Aes256Gcm, Nonce,
};
use anyhow::{anyhow, Context, Result};
use argon2::{Algorithm, Argon2, Params, Version};
use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
use rand::RngCore;

pub const AES256_KEY_LEN: usize = 32;
pub const AES_GCM_NONCE_LEN: usize = 12;
pub const ED25519_PUBLIC_KEY_LEN: usize = 32;
pub const ED25519_SIGNATURE_LEN: usize = 64;

const KEYRING_SERVICE: &str = "ta-the-attendant";
const ARGON2_M_COST: u32 = 19_456; // ~19 MiB
const ARGON2_T_COST: u32 = 2;
const ARGON2_P_COST: u32 = 1;

/// Derive a 32-byte key from a password and salt using Argon2id.
pub fn derive_key_from_password(password: &[u8], salt: &[u8]) -> Result<Vec<u8>> {
    if salt.len() < 8 {
        anyhow::bail!("salt must be at least 8 bytes");
    }

    let params = Params::new(ARGON2_M_COST, ARGON2_T_COST, ARGON2_P_COST, Some(AES256_KEY_LEN))
        .map_err(|e| anyhow!("invalid Argon2 params: {e}"))?;
    let argon2 = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);

    let mut key = vec![0u8; AES256_KEY_LEN];
    argon2
        .hash_password_into(password, salt, &mut key)
        .map_err(|e| anyhow!("Argon2 key derivation failed: {e}"))?;

    Ok(key)
}

/// Encrypt with AES-256-GCM. Output is `nonce || ciphertext+tag`.
pub fn encrypt_aes_gcm(plaintext: &[u8], key: &[u8]) -> Result<Vec<u8>> {
    let cipher = Aes256Gcm::new_from_slice(key).context("invalid AES-256 key length")?;

    let mut nonce_bytes = [0u8; AES_GCM_NONCE_LEN];
    OsRng.fill_bytes(&mut nonce_bytes);
    let nonce = Nonce::from_slice(&nonce_bytes);

    let ciphertext = cipher
        .encrypt(nonce, plaintext)
        .map_err(|e| anyhow!("AES-GCM encryption failed: {e}"))?;

    let mut out = Vec::with_capacity(AES_GCM_NONCE_LEN + ciphertext.len());
    out.extend_from_slice(&nonce_bytes);
    out.extend_from_slice(&ciphertext);
    Ok(out)
}

/// Decrypt AES-256-GCM payload produced by [`encrypt_aes_gcm`].
pub fn decrypt_aes_gcm(ciphertext: &[u8], key: &[u8]) -> Result<Vec<u8>> {
    if ciphertext.len() <= AES_GCM_NONCE_LEN {
        anyhow::bail!("ciphertext too short");
    }

    let cipher = Aes256Gcm::new_from_slice(key).context("invalid AES-256 key length")?;
    let (nonce_bytes, encrypted) = ciphertext.split_at(AES_GCM_NONCE_LEN);
    let nonce = Nonce::from_slice(nonce_bytes);

    cipher
        .decrypt(nonce, encrypted)
        .map_err(|e| anyhow!("AES-GCM decryption failed: {e}"))
}

/// Sign a message with Ed25519. Returns 64-byte signature.
pub fn sign_ed25519(message: &[u8], signing_key_bytes: &[u8; 32]) -> Result<[u8; ED25519_SIGNATURE_LEN]> {
    let signing_key = SigningKey::from_bytes(signing_key_bytes);
    Ok(signing_key.sign(message).to_bytes())
}

/// Verify an Ed25519 signature.
pub fn verify_ed25519(message: &[u8], signature: &[u8], public_key: &[u8]) -> Result<bool> {
    if public_key.len() != ED25519_PUBLIC_KEY_LEN {
        anyhow::bail!("invalid Ed25519 public key length");
    }
    if signature.len() != ED25519_SIGNATURE_LEN {
        anyhow::bail!("invalid Ed25519 signature length");
    }

    let public_key: [u8; ED25519_PUBLIC_KEY_LEN] = public_key
        .try_into()
        .map_err(|_| anyhow!("invalid Ed25519 public key"))?;
    let signature: [u8; ED25519_SIGNATURE_LEN] = signature
        .try_into()
        .map_err(|_| anyhow!("invalid Ed25519 signature"))?;

    let verifying_key = VerifyingKey::from_bytes(&public_key)?;
    let sig = Signature::from_bytes(&signature);

    Ok(verifying_key.verify(message, &sig).is_ok())
}

/// Parse a 32-byte Ed25519 verifying key.
pub fn parse_ed25519_public_key(public_key: &[u8]) -> Result<VerifyingKey> {
    if public_key.len() != ED25519_PUBLIC_KEY_LEN {
        anyhow::bail!("invalid Ed25519 public key length");
    }
    let bytes: [u8; ED25519_PUBLIC_KEY_LEN] = public_key
        .try_into()
        .map_err(|_| anyhow!("invalid Ed25519 public key"))?;
    Ok(VerifyingKey::from_bytes(&bytes)?)
}

/// Store a secret in the OS keychain/credential manager.
pub fn keyring_store(account: &str, secret: &str) -> Result<()> {
    let entry = keyring::Entry::new(KEYRING_SERVICE, account)?;
    entry.set_password(secret).context("keyring store failed")
}

/// Load a secret from the OS keychain/credential manager.
pub fn keyring_get(account: &str) -> Result<Option<String>> {
    let entry = keyring::Entry::new(KEYRING_SERVICE, account)?;
    match entry.get_password() {
        Ok(value) => Ok(Some(value)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(e) => Err(e.into()),
    }
}

/// Delete a secret from the OS keychain/credential manager.
pub fn keyring_delete(account: &str) -> Result<()> {
    let entry = keyring::Entry::new(KEYRING_SERVICE, account)?;
    match entry.delete_password() {
        Ok(()) => Ok(()),
        Err(keyring::Error::NoEntry) => Ok(()),
        Err(e) => Err(e.into()),
    }
}

/// Derive a stable DB encryption passphrase from hardware material + keyring salt.
///
/// When the OS keychain is unavailable (CI, headless), an optional `fallback_salt_path`
/// stores the random salt alongside the encrypted database directory.
pub fn derive_hardware_db_key(
    hardware_fingerprint: &str,
    keyring_account: &str,
    fallback_salt_path: Option<&Path>,
) -> Result<String> {
    const SALT_PREFIX: &str = "ta-license-db-v1";

    if let Some(path) = fallback_salt_path {
        if path.exists() {
            let salt = std::fs::read_to_string(path).context("read fallback salt")?;
            return derive_key_with_salt(hardware_fingerprint, SALT_PREFIX, salt.trim());
        }
    }

    let salt = match keyring_get(keyring_account) {
        Ok(Some(existing)) => existing,
        Ok(None) => {
            let encoded = generate_random_salt_hex();
            if keyring_store(keyring_account, &encoded).is_ok() {
                encoded
            } else {
                String::from_utf8(load_or_create_fallback_salt(fallback_salt_path)?)?
            }
        }
        Err(_) => String::from_utf8(load_or_create_fallback_salt(fallback_salt_path)?)?,
    };

    if let Some(path) = fallback_salt_path {
        if !path.exists() {
            persist_fallback_salt(Some(path), &salt)?;
        }
    }

    derive_key_with_salt(hardware_fingerprint, SALT_PREFIX, &salt)
}

fn derive_key_with_salt(
    hardware_fingerprint: &str,
    salt_prefix: &str,
    salt: &str,
) -> Result<String> {
    let mut salt_material = Vec::with_capacity(salt_prefix.len() + salt.len());
    salt_material.extend_from_slice(salt_prefix.as_bytes());
    salt_material.extend_from_slice(salt.as_bytes());

    let key = derive_key_from_password(hardware_fingerprint.as_bytes(), &salt_material)?;
    Ok(hex::encode(key))
}

fn generate_random_salt_hex() -> String {
    let mut random_salt = [0u8; 16];
    OsRng.fill_bytes(&mut random_salt);
    hex::encode(random_salt)
}

fn load_or_create_fallback_salt(path: Option<&Path>) -> Result<Vec<u8>> {
    let Some(path) = path else {
        anyhow::bail!("OS keychain unavailable and no fallback salt path configured");
    };

    if path.exists() {
        let contents = std::fs::read_to_string(path).context("read fallback salt")?;
        return Ok(contents.trim().as_bytes().to_vec());
    }

    let encoded = generate_random_salt_hex();
    persist_fallback_salt(Some(path), &encoded)?;
    Ok(encoded.into_bytes())
}

fn persist_fallback_salt(path: Option<&Path>, encoded: &str) -> Result<()> {
    let Some(path) = path else {
        anyhow::bail!("OS keychain unavailable and no fallback salt path configured");
    };
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).context("create fallback salt directory")?;
    }
    std::fs::write(path, encoded).context("write fallback salt")?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aes_gcm_roundtrip() {
        let key = derive_key_from_password(b"test-password", b"test-salt-123").unwrap();
        let plaintext = b"T.A. the Attendant - zero servers.";
        let encrypted = encrypt_aes_gcm(plaintext, &key).unwrap();
        let decrypted = decrypt_aes_gcm(&encrypted, &key).unwrap();
        assert_eq!(decrypted, plaintext);
    }

    #[test]
    fn ed25519_sign_verify_roundtrip() {
        let signing_key = SigningKey::from_bytes(&[7u8; 32]);
        let verifying_key = signing_key.verifying_key();
        let message = b"TA-RECEIPT:test";
        let signature = sign_ed25519(message, signing_key.as_bytes()).unwrap();
        assert!(verify_ed25519(message, &signature, verifying_key.as_bytes()).unwrap());
    }

    #[test]
    fn argon2_is_deterministic() {
        let a = derive_key_from_password(b"pw", b"salt-abc").unwrap();
        let b = derive_key_from_password(b"pw", b"salt-abc").unwrap();
        assert_eq!(a, b);
    }
}

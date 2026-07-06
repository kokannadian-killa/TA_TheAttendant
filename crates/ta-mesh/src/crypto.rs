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
//! Encrypt/decrypt mesh payloads via `ta-crypto`.

use anyhow::{Context, Result};
use ta_crypto::{decrypt_aes_gcm, encrypt_aes_gcm};

pub fn encrypt_payload(key: &[u8], plaintext: &[u8]) -> Result<Vec<u8>> {
    encrypt_aes_gcm(plaintext, key).context("encrypt mesh payload")
}

pub fn decrypt_payload(key: &[u8], ciphertext: &[u8]) -> Result<Vec<u8>> {
    decrypt_aes_gcm(ciphertext, key).context("decrypt mesh payload")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encrypt_decrypt_roundtrip() {
        let key = vec![7u8; 32];
        let plain = b"red-button-alert";
        let cipher = encrypt_payload(&key, plain).unwrap();
        let decoded = decrypt_payload(&key, &cipher).unwrap();
        assert_eq!(decoded, plain);
    }
}

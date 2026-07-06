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
//! Helpers for detecting tampered receipt byte payloads.

use sha2::{Digest, Sha256};

/// SHA-256 digest of canonical receipt bytes (hex-encoded).
pub fn receipt_bytes_digest(receipt_bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(receipt_bytes))
}

/// Returns `true` when `current_bytes` no longer match `expected_digest_hex`.
pub fn receipt_bytes_tampered(expected_digest_hex: &str, current_bytes: &[u8]) -> bool {
    let current = receipt_bytes_digest(current_bytes);
    !current.eq_ignore_ascii_case(expected_digest_hex.trim())
}

/// Returns `true` when two receipt byte buffers differ.
pub fn receipts_differ(original: &[u8], modified: &[u8]) -> bool {
    original != modified
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn digest_is_stable_for_same_bytes() {
        let bytes = br#"{"sku":"SKIN-CYBERPUNK-001","tx":"abc"}"#;
        let a = receipt_bytes_digest(bytes);
        let b = receipt_bytes_digest(bytes);
        assert_eq!(a, b);
        assert_eq!(a.len(), 64);
    }

    #[test]
    fn tamper_detect_flags_modified_bytes() {
        let original = br#"{"sku":"SKIN-CYBERPUNK-001"}"#;
        let modified = br#"{"sku":"SKIN-WIZARD-001"}"#;
        let digest = receipt_bytes_digest(original);

        assert!(!receipt_bytes_tampered(&digest, original));
        assert!(receipt_bytes_tampered(&digest, modified));
        assert!(receipts_differ(original, modified));
    }
}

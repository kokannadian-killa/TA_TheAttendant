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
//! Hardware Binding - Prevent license sharing between devices
//! 
//! Collects hardware identifiers, hashes them, and combines into a fingerprint.
//! This fingerprint is embedded in every license. If the hardware changes
//! significantly, the license becomes invalid (prevents sharing).

use anyhow::Result;
use sha2::{Sha256, Digest};
use crate::HardwareFingerprint;

pub fn generate_fingerprint() -> Result<HardwareFingerprint> {
    let mut sys = sysinfo::System::new_all();
    sys.refresh_all();

    // Collect hardware identifiers
    let cpu_serial = get_cpu_serial()?;
    let motherboard = get_motherboard_id()?;
    let disk_uuid = get_disk_uuid()?;
    let mac = get_primary_mac()?;

    // Hash each individually (privacy - we don't store raw serials)
    let cpu_hash = hash(&cpu_serial);
    let mobo_hash = hash(&motherboard);
    let disk_hash = hash(&disk_uuid);
    let mac_hash = hash(&mac);

    // Combine into master fingerprint
    let combined = format!("{}:{}:{}:{}", cpu_hash, mobo_hash, disk_hash, mac_hash);
    let combined_hash = hash(&combined);

    Ok(HardwareFingerprint {
        cpu_serial_hash: cpu_hash,
        motherboard_hash: mobo_hash,
        disk_uuid_hash: disk_hash,
        mac_hash,
        combined_hash,
    })
}

fn hash(input: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(input.as_bytes());
    hasher.update(b"TA_SALT_2026"); // Static salt
    hex::encode(hasher.finalize())
}

fn get_cpu_serial() -> Result<String> {
    #[cfg(target_os = "linux")]
    {
        if let Ok(content) = std::fs::read_to_string("/proc/cpuinfo") {
            for line in content.lines() {
                if line.starts_with("Serial") {
                    return Ok(line.split(':').nth(1).unwrap_or("unknown").trim().to_string());
                }
            }
        }
    }
    #[cfg(target_os = "macos")]
    {
        if let Ok(output) = std::process::Command::new("sysctl")
            .args(["-n", "machdep.cpu.brand_string"])
            .output() {
            return Ok(String::from_utf8_lossy(&output.stdout).trim().to_string());
        }
    }
    #[cfg(target_os = "windows")]
    {
        use std::process::Command;
        if let Ok(output) = Command::new("wmic")
            .args(["cpu", "get", "ProcessorId", "/value"])
            .output() {
            return Ok(String::from_utf8_lossy(&output.stdout).trim().to_string());
        }
    }
    Ok("unknown_cpu".to_string())
}

fn get_motherboard_id() -> Result<String> {
    #[cfg(target_os = "linux")]
    {
        if let Ok(content) = std::fs::read_to_string("/sys/class/dmi/id/board_serial") {
            return Ok(content.trim().to_string());
        }
    }
    Ok("unknown_mobo".to_string())
}

fn get_disk_uuid() -> Result<String> {
    #[cfg(target_os = "linux")]
    {
        if let Ok(output) = std::process::Command::new("blkid")
            .args(["-s", "UUID", "-o", "value", "/dev/sda1"])
            .output() {
            return Ok(String::from_utf8_lossy(&output.stdout).trim().to_string());
        }
    }
    Ok("unknown_disk".to_string())
}

fn get_primary_mac() -> Result<String> {
    use sysinfo::Networks;
    let networks = Networks::new_with_refreshed_list();
    let mut candidates: Vec<_> = networks
        .iter()
        .filter(|(name, data)| {
            *name != "lo" && !data.mac_address().to_string().is_empty()
        })
        .map(|(name, data)| (name.clone(), data.mac_address().to_string()))
        .collect();
    candidates.sort_by(|a, b| a.0.cmp(&b.0));
    if let Some((_, mac)) = candidates.first() {
        return Ok(mac.clone());
    }
    Ok("unknown_mac".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fingerprint_is_stable_on_same_machine() {
        let a = generate_fingerprint().unwrap();
        let b = generate_fingerprint().unwrap();
        assert_eq!(a.combined_hash, b.combined_hash);
        assert_eq!(a.cpu_serial_hash, b.cpu_serial_hash);
    }
}

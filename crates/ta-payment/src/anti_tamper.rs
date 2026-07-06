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
//! Anti-Tamper - Detect debugging, emulation, and binary modification
//!
//! Run these checks periodically. If triggered, invalidate all licenses
//! and require re-authentication.
//!
//! ## Windows debugger detection
//!
//! `check_debugger_attached()` on Windows is a documented stub until Gate 5 wires
//! `IsDebuggerPresent` / `CheckRemoteDebuggerPresent` via `windows-sys`. Until then
//! the function always passes on Windows builds.

use anyhow::{bail, Context, Result};
use sha2::{Digest, Sha256};

/// Returns true when dev purchase / integrity bypass is enabled.
pub fn dev_tamper_bypass_enabled() -> bool {
    std::env::var("TA_DEV_PURCHASES")
        .ok()
        .as_deref()
        == Some("1")
}

pub fn check_debugger_attached() -> Result<()> {
    #[cfg(target_os = "linux")]
    {
        // Check /proc/self/status for TracerPid
        if let Ok(content) = std::fs::read_to_string("/proc/self/status") {
            for line in content.lines() {
                if line.starts_with("TracerPid:") {
                    let pid: i32 = line.split(':').nth(1).unwrap_or("0").trim().parse().unwrap_or(0);
                    if pid != 0 {
                        bail!("Debugger detected! TracerPid: {pid}");
                    }
                }
            }
        }
    }
    #[cfg(target_os = "macos")]
    {
        // Check sysctl for debug flag
        if let Ok(output) = std::process::Command::new("sysctl")
            .args(["-n", "kern.debugged"])
            .output()
        {
            let val = String::from_utf8_lossy(&output.stdout).trim().to_string();
            if val == "1" {
                bail!("Debugger detected on macOS");
            }
        }
    }
    #[cfg(target_os = "windows")]
    {
        use windows_sys::Win32::System::Diagnostics::Debug::IsDebuggerPresent;
        if unsafe { IsDebuggerPresent() } != 0 {
            bail!("Debugger detected on Windows");
        }
    }
    Ok(())
}

/// Verify the running binary matches `TA_BINARY_HASH` (hex SHA-256).
///
/// Skips when `TA_DEV_PURCHASES=1` or when `TA_BINARY_HASH` is unset (local dev).
pub fn check_binary_integrity() -> Result<()> {
    if dev_tamper_bypass_enabled() {
        return Ok(());
    }

    let expected = match std::env::var("TA_BINARY_HASH") {
        Ok(hash) if !hash.is_empty() => hash,
        _ => return Ok(()),
    };

    let exe_path = std::env::current_exe().context("resolve current executable path")?;
    let bytes = std::fs::read(&exe_path).context("read current executable for integrity check")?;
    let digest = hex::encode(Sha256::digest(&bytes));

    if !digest.eq_ignore_ascii_case(&expected) {
        bail!(
            "Binary integrity check failed (expected TA_BINARY_HASH, got {digest})"
        );
    }

    Ok(())
}

/// Detect hypervisor / emulator indicators.
///
/// On Linux reads `/proc/cpuinfo` for hypervisor flags. Skips when
/// `TA_DEV_PURCHASES=1` (dev builds commonly run inside VMs).
pub fn check_emulator() -> Result<()> {
    if dev_tamper_bypass_enabled() {
        return Ok(());
    }

    #[cfg(target_os = "linux")]
    {
        if let Ok(content) = std::fs::read_to_string("/proc/cpuinfo") {
            for line in content.lines() {
                let lower = line.to_ascii_lowercase();
                if lower.contains("hypervisor") {
                    bail!("Emulator/hypervisor detected in /proc/cpuinfo: {line}");
                }
                if lower.starts_with("vendor_id") && lower.contains("qemu") {
                    bail!("QEMU emulator detected in /proc/cpuinfo");
                }
            }
        }
    }

    Ok(())
}

pub fn check_root_jailbreak() -> Result<()> {
    #[cfg(target_os = "android")]
    {
        // Check for su binary, Magisk, etc.
        if std::path::Path::new("/system/bin/su").exists() {
            bail!("Rooted device detected");
        }
    }
    #[cfg(target_os = "ios")]
    {
        // Check for jailbreak files
        if std::path::Path::new("/var/lib/apt").exists() {
            bail!("Jailbroken device detected");
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_env;

    #[test]
    fn binary_integrity_skips_without_env_hash() {
        let _guard = test_env::lock();
        std::env::remove_var("TA_BINARY_HASH");
        std::env::remove_var("TA_DEV_PURCHASES");
        check_binary_integrity().unwrap();
    }

    #[test]
    fn binary_integrity_skips_in_dev_mode() {
        let _guard = test_env::lock();
        std::env::set_var("TA_DEV_PURCHASES", "1");
        std::env::set_var("TA_BINARY_HASH", "deadbeef");
        check_binary_integrity().unwrap();
        std::env::remove_var("TA_DEV_PURCHASES");
        std::env::remove_var("TA_BINARY_HASH");
    }

    #[test]
    fn binary_integrity_fails_on_hash_mismatch() {
        let _guard = test_env::lock();
        std::env::remove_var("TA_DEV_PURCHASES");
        std::env::set_var("TA_BINARY_HASH", "0000000000000000000000000000000000000000000000000000000000000000");
        let err = check_binary_integrity().unwrap_err();
        assert!(err.to_string().contains("Binary integrity check failed"));
        std::env::remove_var("TA_BINARY_HASH");
    }

    #[test]
    fn emulator_check_skips_in_dev_mode() {
        let _guard = test_env::lock();
        std::env::set_var("TA_DEV_PURCHASES", "1");
        check_emulator().unwrap();
        std::env::remove_var("TA_DEV_PURCHASES");
    }

    #[test]
    fn dev_tamper_bypass_reads_env() {
        let _guard = test_env::lock();
        std::env::set_var("TA_DEV_PURCHASES", "1");
        assert!(dev_tamper_bypass_enabled());
        std::env::remove_var("TA_DEV_PURCHASES");
        assert!(!dev_tamper_bypass_enabled());
    }
}

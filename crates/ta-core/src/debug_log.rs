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
//! Session debug logging (NDJSON) for agent troubleshooting.
//!
//! Disabled by default — set `TA_AGENT_DEBUG_LOG=1` to append NDJSON lines.

use std::fs::OpenOptions;
use std::io::Write;
use std::sync::atomic::{AtomicBool, Ordering};

const DEBUG_LOG_PATH: &str = "/home/ko/.cursor/debug-logs/debug-4e7b16.log";

static DEBUG_ENABLED: AtomicBool = AtomicBool::new(false);
static DEBUG_CONFIGURED: AtomicBool = AtomicBool::new(false);

fn debug_enabled() -> bool {
    if !DEBUG_CONFIGURED.swap(true, Ordering::Relaxed) {
        DEBUG_ENABLED.store(
            std::env::var("TA_AGENT_DEBUG_LOG").as_deref() == Ok("1"),
            Ordering::Relaxed,
        );
    }
    DEBUG_ENABLED.load(Ordering::Relaxed)
}

/// Append one NDJSON debug line for hypothesis testing.
pub fn agent_debug_log(
    hypothesis_id: &str,
    location: &str,
    message: &str,
    data: serde_json::Value,
    run_id: &str,
) {
    if !debug_enabled() {
        return;
    }
    // #region agent log
    let payload = serde_json::json!({
        "sessionId": "4e7b16",
        "runId": run_id,
        "hypothesisId": hypothesis_id,
        "location": location,
        "message": message,
        "data": data,
        "timestamp": chrono::Utc::now().timestamp_millis(),
    });
    if let Ok(mut file) = OpenOptions::new()
        .create(true)
        .append(true)
        .open(DEBUG_LOG_PATH)
    {
        let _ = writeln!(file, "{payload}");
    }
    // #endregion
}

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
//! C ABI exports for Android JNI (Wave C6 / Gate 5).
//!
//! `TaMobilePlugin.java` loads `libta_mobile_bridge.so` and calls these symbols when present.
//! Headless tests exercise the same code path without JNI.

use std::ffi::{CStr, CString};
use std::os::raw::c_char;
use std::path::PathBuf;
use std::sync::OnceLock;

use tokio::runtime::Runtime;

use crate::MobileBridge;

static RUNTIME: OnceLock<Runtime> = OnceLock::new();
static BRIDGE: OnceLock<MobileBridge> = OnceLock::new();

fn runtime() -> &'static Runtime {
    RUNTIME.get_or_init(|| Runtime::new().expect("ta_mobile_bridge tokio runtime"))
}

fn bridge() -> Result<&'static MobileBridge, String> {
    if let Some(b) = BRIDGE.get() {
        return Ok(b);
    }
    let data_dir = std::env::var("TA_MOBILE_DATA_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| {
            dirs::home_dir()
                .unwrap_or_else(|| PathBuf::from("/tmp"))
                .join(".ta/mobile")
        });
    let b = runtime()
        .block_on(MobileBridge::init(data_dir))
        .map_err(|e| e.to_string())?;
    let _ = BRIDGE.set(b);
    BRIDGE.get().ok_or_else(|| "bridge init race".into())
}

fn string_to_c(s: String) -> *mut c_char {
    CString::new(s).unwrap_or_default().into_raw()
}

/// Initialize the mobile bridge (idempotent). Returns 0 on success.
#[no_mangle]
pub extern "C" fn ta_mobile_init() -> i32 {
    match bridge() {
        Ok(_) => 0,
        Err(e) => {
            eprintln!("ta_mobile_init failed: {e}");
            -1
        }
    }
}

/// Run a text query; caller must free with `ta_mobile_free_string`.
#[no_mangle]
pub extern "C" fn ta_mobile_text_query(text: *const c_char) -> *mut c_char {
    let text = unsafe {
        if text.is_null() {
            return string_to_c("(Spark) Empty query.".into());
        }
        CStr::from_ptr(text).to_string_lossy().into_owned()
    };
    match bridge() {
        Ok(b) => match runtime().block_on(b.text_query(&text)) {
            Ok(reply) => string_to_c(reply),
            Err(e) => string_to_c(format!("(Spark) Bridge error: {e}")),
        },
        Err(e) => string_to_c(format!("(Spark) Init error: {e}")),
    }
}

/// Red Button with lat/lng; caller must free with `ta_mobile_free_string`.
#[no_mangle]
pub extern "C" fn ta_mobile_red_button(lat: f64, lng: f64) -> *mut c_char {
    match bridge() {
        Ok(b) => match runtime().block_on(b.red_button(lat, lng)) {
            Ok(reply) => string_to_c(reply),
            Err(e) => string_to_c(format!("Emergency relay error: {e}")),
        },
        Err(e) => string_to_c(format!("Init error: {e}")),
    }
}

#[no_mangle]
pub extern "C" fn ta_mobile_free_string(ptr: *mut c_char) {
    if !ptr.is_null() {
        unsafe {
            drop(CString::from_raw(ptr));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::CString;

    #[test]
    fn ffi_text_query_round_trip() {
        // Isolated data dir — default ~/.ta/mobile conflicts with parallel workspace tests.
        let dir = tempfile::tempdir().expect("ffi test tempdir");
        std::env::set_var("TA_MOBILE_DATA_DIR", dir.path());
        assert_eq!(ta_mobile_init(), 0);
        let query = CString::new("hello ffi").unwrap();
        let out = ta_mobile_text_query(query.as_ptr());
        assert!(!out.is_null());
        let reply = unsafe { CStr::from_ptr(out).to_string_lossy() };
        assert!(reply.contains("hello") || reply.contains("heard you say"));
        ta_mobile_free_string(out);
    }
}

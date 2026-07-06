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
//! Dev voice flag detection for CP-02/CP-03 (native whisper + Piper when compiled).

/// True when `TA_DEV_VOICE=1` at runtime (build-ta.py also passes `--features voice-native`).
pub fn dev_voice_enabled() -> bool {
    std::env::var("TA_DEV_VOICE").ok().as_deref() == Some("1")
}

/// Whether this binary was built with the `voice-native` feature.
pub fn voice_native_compiled() -> bool {
    cfg!(feature = "voice-native")
}

/// One-line status for the StatusBar / attendant status command.
pub fn status_line() -> String {
    match (voice_native_compiled(), dev_voice_enabled()) {
        (true, true) => "Voice: native (TA_DEV_VOICE=1)".into(),
        (true, false) => "Voice: native (compiled)".into(),
        (false, true) => {
            "Voice: mock (rebuild with TA_DEV_VOICE=1 for native)".into()
        }
        (false, false) => "Voice: mock".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dev_voice_respects_env() {
        let prior = std::env::var("TA_DEV_VOICE").ok();
        std::env::set_var("TA_DEV_VOICE", "1");
        assert!(dev_voice_enabled());
        std::env::remove_var("TA_DEV_VOICE");
        assert!(!dev_voice_enabled());
        if let Some(v) = prior {
            std::env::set_var("TA_DEV_VOICE", v);
        }
    }

    #[test]
    fn status_line_mentions_voice() {
        assert!(status_line().starts_with("Voice:"));
    }
}

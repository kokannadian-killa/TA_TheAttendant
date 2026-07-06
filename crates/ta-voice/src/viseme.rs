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
//! Viseme types and phoneme → viseme mapping (30 fps lip sync).

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[allow(non_camel_case_types)]
pub enum Viseme {
    Silence,
    AE_AH,
    AA,
    AO,
    EH_AY,
    ER,
    IY,
    UW,
    O_OY,
    SH_CH_JH,
    TH,
    F_V,
    S_Z,
    P_B_M,
    T_D_N,
    K_G_NG,
    W,
    L,
    R,
}

impl Viseme {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Silence => "silence",
            Self::AE_AH => "AE_AH",
            Self::AA => "AA",
            Self::AO => "AO",
            Self::EH_AY => "EH_AY",
            Self::ER => "ER",
            Self::IY => "IY",
            Self::UW => "UW",
            Self::O_OY => "O_OY",
            Self::SH_CH_JH => "SH_CH_JH",
            Self::TH => "TH",
            Self::F_V => "F_V",
            Self::S_Z => "S_Z",
            Self::P_B_M => "P_B_M",
            Self::T_D_N => "T_D_N",
            Self::K_G_NG => "K_G_NG",
            Self::W => "W",
            Self::L => "L",
            Self::R => "R",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VisemeFrame {
    pub timestamp_ms: f32,
    pub viseme: Viseme,
    pub intensity: f32,
    pub duration_ms: f32,
}

/// Maps ARPAbet / IPA phoneme strings to mouth visemes.
#[derive(Debug, Clone)]
pub struct PhonemeToVisemeMap {
    table: HashMap<String, Viseme>,
}

impl Default for PhonemeToVisemeMap {
    fn default() -> Self {
        let mut table = HashMap::new();
        let pairs: &[(&[&str], Viseme)] = &[
            (&["SIL", "sp", "sil"], Viseme::Silence),
            (&["AE", "AH", "AX", "a", "æ", "ə"], Viseme::AE_AH),
            (&["AA", "ɑ"], Viseme::AA),
            (&["AO", "ɔ"], Viseme::AO),
            (&["EH", "EY", "AY", "e", "ɛ", "eɪ", "aɪ"], Viseme::EH_AY),
            (&["ER", "AXR", "ɝ", "ɚ"], Viseme::ER),
            (&["IY", "IH", "i", "ɪ", "iː"], Viseme::IY),
            (&["UW", "UH", "u", "ʊ", "uː"], Viseme::UW),
            (&["OW", "OY", "o", "oʊ", "ɔɪ"], Viseme::O_OY),
            (&["SH", "CH", "JH", "ZH", "ʃ", "tʃ", "dʒ", "ʒ"], Viseme::SH_CH_JH),
            (&["TH", "DH", "θ", "ð"], Viseme::TH),
            (&["F", "V", "f", "v"], Viseme::F_V),
            (&["S", "Z", "s", "z"], Viseme::S_Z),
            (&["P", "B", "M", "p", "b", "m"], Viseme::P_B_M),
            (&["T", "D", "N", "t", "d", "n"], Viseme::T_D_N),
            (&["K", "G", "NG", "k", "g", "ŋ"], Viseme::K_G_NG),
            (&["W", "w"], Viseme::W),
            (&["L", "l"], Viseme::L),
            (&["R", "r", "ɹ"], Viseme::R),
        ];
        for (keys, viseme) in pairs {
            for key in *keys {
                table.insert(key.to_ascii_uppercase(), *viseme);
            }
        }
        Self { table }
    }
}

impl PhonemeToVisemeMap {
    pub fn lookup(&self, phoneme: &str) -> Viseme {
        let key = phoneme.trim().to_ascii_uppercase();
        self.table.get(&key).copied().unwrap_or(Viseme::Silence)
    }

    /// Convert `(phoneme, start_ms, duration_ms)` tuples to 30 fps viseme frames.
    pub fn map_phonemes(&self, phonemes: &[(String, f32, f32)]) -> Vec<VisemeFrame> {
        let mut frames = Vec::new();
        let frame_ms: f32 = 1000.0 / 30.0;

        for (phoneme, start_ms, duration_ms) in phonemes {
            let viseme = self.lookup(phoneme);
            let mut t = *start_ms;
            let end = start_ms + duration_ms;
            while t < end {
                let remaining = end - t;
                let dur = frame_ms.min(remaining);
                frames.push(VisemeFrame {
                    timestamp_ms: t,
                    viseme,
                    intensity: if viseme == Viseme::Silence { 0.0 } else { 0.85 },
                    duration_ms: dur,
                });
                t += frame_ms;
            }
        }

        if frames.is_empty() {
            frames.push(VisemeFrame {
                timestamp_ms: 0.0,
                viseme: Viseme::Silence,
                intensity: 0.0,
                duration_ms: frame_ms,
            });
        }

        frames
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_common_phonemes() {
        let map = PhonemeToVisemeMap::default();
        assert_eq!(map.lookup("AE"), Viseme::AE_AH);
        assert_eq!(map.lookup("M"), Viseme::P_B_M);
        assert_eq!(map.lookup("unknown"), Viseme::Silence);
    }

    #[test]
    fn generates_30fps_frames() {
        let map = PhonemeToVisemeMap::default();
        let phonemes = vec![("AE".into(), 0.0, 100.0)];
        let frames = map.map_phonemes(&phonemes);
        assert!(frames.len() >= 2);
        assert_eq!(frames[0].viseme, Viseme::AE_AH);
    }
}

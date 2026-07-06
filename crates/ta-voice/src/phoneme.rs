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
//! Lightweight English grapheme-to-phoneme for mock TTS viseme generation.

/// Rough phoneme estimate from text (ARPAbet-ish tokens).
pub fn text_to_phonemes(text: &str) -> Vec<(String, f32, f32)> {
    let cleaned: String = text
        .chars()
        .map(|c| if c.is_alphanumeric() || c.is_whitespace() { c } else { ' ' })
        .collect();
    let words: Vec<&str> = cleaned.split_whitespace().collect();
    if words.is_empty() {
        return vec![("SIL".into(), 0.0, 200.0)];
    }

    let ms_per_char = 55.0;
    let mut phonemes = Vec::new();
    let mut cursor = 0.0;

    for (wi, word) in words.iter().enumerate() {
        let tokens = word_to_phoneme_tokens(word);
        for token in tokens {
            let dur = (token.len().max(1) as f32) * ms_per_char;
            phonemes.push((token, cursor, dur));
            cursor += dur;
        }
        if wi + 1 < words.len() {
            phonemes.push(("SIL".into(), cursor, 40.0));
            cursor += 40.0;
        }
    }

    phonemes.push(("SIL".into(), cursor, 80.0));
    phonemes
}

fn word_to_phoneme_tokens(word: &str) -> Vec<String> {
    let upper = word.to_ascii_uppercase();
    let mut tokens = Vec::new();
    let chars: Vec<char> = upper.chars().collect();
    let mut i = 0;

    while i < chars.len() {
        if i + 1 < chars.len() {
            let pair = format!("{}{}", chars[i], chars[i + 1]);
            if let Some(p) = digraph_phoneme(&pair) {
                tokens.push(p.to_string());
                i += 2;
                continue;
            }
        }
        tokens.push(single_char_phoneme(chars[i]).to_string());
        i += 1;
    }

    if tokens.is_empty() {
        tokens.push("AH".into());
    }
    tokens
}

fn digraph_phoneme(pair: &str) -> Option<&'static str> {
    match pair {
        "TH" => Some("TH"),
        "SH" => Some("SH"),
        "CH" => Some("CH"),
        "NG" => Some("NG"),
        "PH" => Some("F"),
        "WH" => Some("W"),
        "EE" => Some("IY"),
        "OO" => Some("UW"),
        "AI" => Some("AY"),
        "AY" => Some("AY"),
        "EA" => Some("IY"),
        "OU" => Some("OW"),
        _ => None,
    }
}

fn single_char_phoneme(c: char) -> &'static str {
    match c {
        'A' => "AE",
        'B' => "B",
        'C' => "K",
        'D' => "D",
        'E' => "EH",
        'F' => "F",
        'G' => "G",
        'H' => "HH",
        'I' => "IH",
        'J' => "JH",
        'K' => "K",
        'L' => "L",
        'M' => "M",
        'N' => "N",
        'O' => "OW",
        'P' => "P",
        'Q' => "K",
        'R' => "R",
        'S' => "S",
        'T' => "T",
        'U' => "UH",
        'V' => "V",
        'W' => "W",
        'X' => "K",
        'Y' => "Y",
        'Z' => "Z",
        _ => "SIL",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_phonemes_from_hello() {
        let p = text_to_phonemes("hello");
        assert!(!p.is_empty());
        assert!(p.iter().any(|(t, _, _)| t == "EH" || t == "L"));
    }
}

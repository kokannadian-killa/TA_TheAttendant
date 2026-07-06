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
//! Estate `config.toml` parsing — family members and defaults.

use anyhow::{Context, Result};
use serde::Deserialize;
use std::path::Path;
use ta_core::FamilyRole;

#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct FamilyMemberConfig {
    pub id: String,
    pub name: String,
    pub attendant: String,
    pub role: String,
    #[serde(default = "default_skin")]
    pub avatar_skin: String,
}

fn default_skin() -> String {
    "default".into()
}

#[derive(Debug, Clone, Default, Deserialize)]
struct FamilySection {
    #[serde(default)]
    members: Vec<FamilyMemberConfig>,
}

#[derive(Debug, Clone, Default, Deserialize)]
struct EstateConfigFile {
    #[serde(default)]
    family: FamilySection,
}

impl FamilyMemberConfig {
    pub fn family_role(&self) -> FamilyRole {
        parse_family_role(&self.role)
    }
}

pub fn parse_family_role(role: &str) -> FamilyRole {
    match role.to_ascii_lowercase().as_str() {
        "child" => FamilyRole::Child,
        "teen" => FamilyRole::Teen,
        "elder" => FamilyRole::Elder,
        "guest" => FamilyRole::Guest,
        _ => FamilyRole::Parent,
    }
}

/// Default household: Sable, Spark, Vex, Griff (README personalities).
pub fn default_family_members() -> Vec<FamilyMemberConfig> {
    vec![
        FamilyMemberConfig {
            id: "sable".into(),
            name: "Commander".into(),
            attendant: "Sable".into(),
            role: "parent".into(),
            avatar_skin: "default".into(),
        },
        FamilyMemberConfig {
            id: "spark".into(),
            name: "Sprout".into(),
            attendant: "Spark".into(),
            role: "child".into(),
            avatar_skin: "default".into(),
        },
        FamilyMemberConfig {
            id: "vex".into(),
            name: "Raven".into(),
            attendant: "Vex".into(),
            role: "teen".into(),
            avatar_skin: "default".into(),
        },
        FamilyMemberConfig {
            id: "griff".into(),
            name: "Chief".into(),
            attendant: "Griff".into(),
            role: "parent".into(),
            avatar_skin: "default".into(),
        },
    ]
}

pub fn load_family_members(data_dir: &Path) -> Result<Vec<FamilyMemberConfig>> {
    let path = data_dir.join("config.toml");
    if !path.exists() {
        return Ok(default_family_members());
    }

    let text = std::fs::read_to_string(&path)
        .with_context(|| format!("read estate config {:?}", path))?;
    let parsed: EstateConfigFile =
        toml::from_str(&text).context("parse estate config.toml family section")?;

    if parsed.family.members.is_empty() {
        Ok(default_family_members())
    } else {
        Ok(parsed.family.members)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static TEST_COUNTER: AtomicU64 = AtomicU64::new(0);

    fn test_dir(label: &str) -> std::path::PathBuf {
        let n = TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
        let base = std::env::var("TMPDIR")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|_| std::env::temp_dir());
        let dir = base.join(format!("{label}-{n}"));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn defaults_when_no_config() {
        let dir = test_dir("estate-family-defaults");
        let members = load_family_members(&dir).unwrap();
        assert_eq!(members.len(), 4);
        assert_eq!(members[0].attendant, "Sable");
        assert_eq!(members[1].attendant, "Spark");
        assert_eq!(members[2].attendant, "Vex");
        assert_eq!(members[3].attendant, "Griff");
    }

    #[test]
    fn parses_custom_family_from_config() {
        let dir = test_dir("estate-family-custom");
        std::fs::write(
            dir.join("config.toml"),
            r#"
[[family.members]]
id = "mom"
name = "Alex"
attendant = "Sable"
role = "parent"

[[family.members]]
id = "kid"
name = "Jamie"
attendant = "Spark"
role = "child"
"#,
        )
        .unwrap();

        let members = load_family_members(&dir).unwrap();
        assert_eq!(members.len(), 2);
        assert_eq!(members[0].id, "mom");
        assert_eq!(members[1].attendant, "Spark");
        assert_eq!(members[1].family_role(), FamilyRole::Child);
    }

    #[test]
    fn empty_family_section_uses_defaults() {
        let dir = test_dir("estate-family-empty");
        std::fs::write(dir.join("config.toml"), "[llm]\ncontext_length = 4096\n").unwrap();
        let members = load_family_members(&dir).unwrap();
        assert_eq!(members.len(), 4);
    }

    #[test]
    fn parse_family_role_variants() {
        assert_eq!(parse_family_role("teen"), FamilyRole::Teen);
        assert_eq!(parse_family_role("Parent"), FamilyRole::Parent);
        assert_eq!(parse_family_role("unknown"), FamilyRole::Parent);
    }
}

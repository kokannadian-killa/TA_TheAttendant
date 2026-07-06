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
//! Recipe Preserver — Digitize handwritten and text family recipes

use anyhow::Result;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use crate::db::HearthDatabase;

pub struct RecipeArchive {
    data_dir: PathBuf,
    db: Arc<HearthDatabase>,
    recipes: HashMap<String, crate::PreservedRecipe>,
}

impl RecipeArchive {
    pub async fn new(data_dir: PathBuf, db: Arc<HearthDatabase>) -> Result<Self> {
        std::fs::create_dir_all(&data_dir)?;
        let mut archive = Self {
            data_dir,
            db,
            recipes: HashMap::new(),
        };
        for recipe in archive.db.list_recipes().await? {
            archive.recipes.insert(recipe.recipe_id.clone(), recipe);
        }
        Ok(archive)
    }

    pub async fn scan_and_preserve(
        &mut self,
        source_path: PathBuf,
        family_member: &str,
    ) -> Result<crate::PreservedRecipe> {
        let recipe_id = uuid::Uuid::new_v4().to_string();
        let ext = source_path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_lowercase();

        let (transcribed_text, name, ingredients, instructions, notes) =
            if matches!(ext.as_str(), "txt" | "md" | "text") {
                let text = tokio::fs::read_to_string(&source_path).await?;
                parse_recipe_text(&text)
            } else {
                (
                    format!("Recipe image archived at {}", source_path.display()),
                    source_path
                        .file_stem()
                        .and_then(|s| s.to_str())
                        .unwrap_or("Family Recipe")
                        .to_string(),
                    vec![],
                    vec![],
                    vec!["Handwritten image preserved; OCR pending".into()],
                )
            };

        let recipe = crate::PreservedRecipe {
            recipe_id: recipe_id.clone(),
            name,
            family_member: family_member.to_string(),
            handwritten_image: source_path,
            transcribed_text,
            ingredients,
            instructions,
            notes,
            difficulty: "Unknown".into(),
            prep_time: "Unknown".into(),
            cook_time: "Unknown".into(),
            servings: "Unknown".into(),
            occasions: vec![],
            tags: vec!["family".into()],
        };

        self.db.insert_recipe(&recipe).await?;
        let path = self.data_dir.join(format!("{}.json", recipe.recipe_id));
        tokio::fs::write(path, serde_json::to_string_pretty(&recipe)?).await?;
        self.recipes.insert(recipe_id, recipe.clone());

        Ok(recipe)
    }

    pub async fn scan_text_directory(&mut self, folder: PathBuf, family_member: &str) -> Result<usize> {
        let mut count = 0;
        let mut entries = tokio::fs::read_dir(folder).await?;
        while let Some(entry) = entries.next_entry().await? {
            let path = entry.path();
            if path.is_file() {
                let ext = path
                    .extension()
                    .and_then(|e| e.to_str())
                    .unwrap_or("")
                    .to_lowercase();
                if matches!(ext.as_str(), "txt" | "md" | "text") {
                    self.scan_and_preserve(path, family_member).await?;
                    count += 1;
                }
            }
        }
        Ok(count)
    }

    pub async fn get_recipes_by_member(&self, member: &str) -> Vec<crate::PreservedRecipe> {
        self.recipes
            .values()
            .filter(|r| r.family_member == member)
            .cloned()
            .collect()
    }

    pub async fn get_recipes_by_occasion(&self, occasion: &str) -> Vec<crate::PreservedRecipe> {
        self.recipes
            .values()
            .filter(|r| r.occasions.iter().any(|o| o.eq_ignore_ascii_case(occasion)))
            .cloned()
            .collect()
    }

    pub async fn total_recipes(&self) -> Result<usize> {
        Ok(self.recipes.len())
    }
}

fn parse_recipe_text(text: &str) -> (String, String, Vec<String>, Vec<String>, Vec<String>) {
    let lines: Vec<&str> = text.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    let name = lines.first().copied().unwrap_or("Family Recipe").to_string();

    let lower = text.to_lowercase();
    let instructions_idx = lower
        .find("instructions")
        .or_else(|| lower.find("directions"))
        .or_else(|| lower.find("method"));

    let ingredients_idx = lower.find("ingredients");

    let mut ingredients = Vec::new();
    let mut instructions = Vec::new();
    let mut notes = Vec::new();

    if let (Some(i_start), Some(inst_start)) = (ingredients_idx, instructions_idx) {
        if i_start < inst_start {
            for line in &lines {
                let pos = text.find(line).unwrap_or(0);
                if pos > i_start && pos < inst_start && looks_like_list_item(line) {
                    ingredients.push(strip_list_marker(line));
                }
            }
            for line in &lines {
                let pos = text.find(line).unwrap_or(0);
                if pos >= inst_start && looks_like_list_item(line) {
                    instructions.push(strip_list_marker(line));
                }
            }
        }
    } else {
        let mut in_instructions = false;
        for (idx, line) in lines.iter().enumerate().skip(1) {
            if line.ends_with(':') && line.to_lowercase().contains("note") {
                notes.push(line.to_string());
                continue;
            }
            if line.to_lowercase().starts_with("step ") || in_instructions {
                in_instructions = true;
                instructions.push(strip_list_marker(line));
            } else if idx <= 12 {
                ingredients.push(strip_list_marker(line));
            }
        }
    }

    if ingredients.is_empty() && instructions.is_empty() {
        instructions = lines.iter().skip(1).map(|l| (*l).to_string()).collect();
    }

    (text.to_string(), name, ingredients, instructions, notes)
}

fn looks_like_list_item(line: &str) -> bool {
    line.starts_with('-')
        || line.starts_with('*')
        || line.chars().next().is_some_and(|c| c.is_ascii_digit())
}

fn strip_list_marker(line: &str) -> String {
    let trimmed = line.trim_start_matches(|c: char| c == '-' || c == '*' || c == ' ');
    if let Some(idx) = trimmed.find('.') {
        if trimmed[..idx].chars().all(|c| c.is_ascii_digit()) {
            return trimmed[idx + 1..].trim().to_string();
        }
    }
    trimmed.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_structured_recipe() {
        let text = "Grandma's Pie\nIngredients\n- 2 cups flour\n- 1 cup sugar\nInstructions\n1. Mix\n2. Bake";
        let (_, name, ingredients, instructions, _) = parse_recipe_text(text);
        assert_eq!(name, "Grandma's Pie");
        assert!(ingredients.iter().any(|i| i.contains("flour")));
        assert!(instructions.iter().any(|i| i.contains("Mix")));
    }
}

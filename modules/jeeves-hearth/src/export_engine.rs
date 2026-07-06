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
//! Export Engine — Generate markdown/JSON family archive bundles

use anyhow::Result;
use chrono::Utc;
use serde_json::json;
use std::path::PathBuf;
use std::sync::Arc;

use crate::db::HearthDatabase;
use crate::{ExportResult, ExportType, HearthConfig};

pub struct ExportEngine {
    data_dir: PathBuf,
    db: Arc<HearthDatabase>,
}

impl ExportEngine {
    pub async fn new(data_dir: PathBuf, db: Arc<HearthDatabase>) -> Result<Self> {
        std::fs::create_dir_all(&data_dir)?;
        Ok(Self { data_dir, db })
    }

    pub async fn export(
        &mut self,
        export_type: ExportType,
        members: Vec<String>,
        config: &HearthConfig,
    ) -> Result<ExportResult> {
        match export_type {
            ExportType::HardcoverBook => self.export_book(members, config).await,
            ExportType::VideoDocumentary => self.export_bundle("video-documentary", members, config, "Video documentary manifest").await,
            ExportType::InteractiveWebsite => self.export_bundle("interactive-website", members, config, "Interactive website bundle").await,
            ExportType::AudioPodcast => self.export_bundle("audio-podcast", members, config, "Audio podcast episodes").await,
            ExportType::EncryptedArchive => self.export_encrypted_archive(members, config).await,
            ExportType::RecipeBook => self.export_recipe_book(members, config).await,
            ExportType::PhotoAlbum => self.export_photo_album(members, config).await,
            ExportType::FamilyTreePDF => self.export_family_tree(members, config).await,
            ExportType::TimeCapsulePackage => self.export_bundle("time-capsule-package", members, config, "Time capsule export package").await,
        }
    }

    async fn export_book(&self, members: Vec<String>, config: &HearthConfig) -> Result<ExportResult> {
        let bundle_dir = self
            .data_dir
            .join(format!("{}-book-{}", config.family_name, Utc::now().timestamp()));
        tokio::fs::create_dir_all(&bundle_dir).await?;

        let md = format!(
            "# {} Family History\n\nCompiled by Jeeves Hearth on {}.\n\n## Members\n\n{}\n\n## Stories\n\nInterview transcripts and compiled chapters are included in `stories/`.\n\n*Every story matters.*\n",
            config.family_name,
            Utc::now().format("%B %d, %Y"),
            members.join("\n- ")
        );
        tokio::fs::write(bundle_dir.join("book.md"), md).await?;

        let metadata = json!({
            "export_type": "HardcoverBook",
            "family_name": config.family_name,
            "members": members,
            "generated_at": Utc::now(),
            "format": "markdown",
        });
        tokio::fs::write(
            bundle_dir.join("index.json"),
            serde_json::to_string_pretty(&metadata)?,
        )
        .await?;

        let file_name = format!("{} Family History", config.family_name);
        Ok(self.finish_export(
            file_name,
            ExportType::HardcoverBook,
            bundle_dir.join("index.json"),
            members,
        )
        .await?)
    }

    async fn export_recipe_book(
        &self,
        members: Vec<String>,
        config: &HearthConfig,
    ) -> Result<ExportResult> {
        let bundle_dir = self
            .data_dir
            .join(format!("{}-recipes-{}", config.family_name, Utc::now().timestamp()));
        tokio::fs::create_dir_all(&bundle_dir).await?;

        let recipes = self.db.list_recipes().await?;
        let mut md = format!("# {} Family Recipe Book\n\n", config.family_name);
        for recipe in &recipes {
            md.push_str(&format!("## {}\n*By {}*\n\n", recipe.name, recipe.family_member));
            if !recipe.ingredients.is_empty() {
                md.push_str("### Ingredients\n");
                for item in &recipe.ingredients {
                    md.push_str(&format!("- {item}\n"));
                }
            }
            if !recipe.instructions.is_empty() {
                md.push_str("\n### Instructions\n");
                for step in &recipe.instructions {
                    md.push_str(&format!("1. {step}\n"));
                }
            }
            md.push('\n');
        }

        tokio::fs::write(bundle_dir.join("recipes.md"), md).await?;
        tokio::fs::write(
            bundle_dir.join("recipes.json"),
            serde_json::to_string_pretty(&recipes)?,
        )
        .await?;

        Ok(self
            .finish_export(
                format!("{} Recipe Book", config.family_name),
                ExportType::RecipeBook,
                bundle_dir.join("recipes.json"),
                members,
            )
            .await?)
    }

    async fn export_photo_album(
        &self,
        members: Vec<String>,
        config: &HearthConfig,
    ) -> Result<ExportResult> {
        let bundle_dir = self
            .data_dir
            .join(format!("{}-photos-{}", config.family_name, Utc::now().timestamp()));
        tokio::fs::create_dir_all(&bundle_dir).await?;

        let photos = self.db.list_photos().await?;
        let mut md = format!("# {} Photo Album\n\n", config.family_name);
        for photo in &photos {
            md.push_str(&format!(
                "- {} — {}\n",
                photo.file_path.display(),
                photo
                    .date_taken
                    .map(|d| d.to_string())
                    .unwrap_or_else(|| "undated".into())
            ));
        }

        tokio::fs::write(bundle_dir.join("album.md"), md).await?;
        tokio::fs::write(
            bundle_dir.join("photos.json"),
            serde_json::to_string_pretty(&photos)?,
        )
        .await?;

        Ok(self
            .finish_export(
                format!("{} Photo Album", config.family_name),
                ExportType::PhotoAlbum,
                bundle_dir.join("photos.json"),
                members,
            )
            .await?)
    }

    async fn export_family_tree(
        &self,
        members: Vec<String>,
        config: &HearthConfig,
    ) -> Result<ExportResult> {
        let bundle_dir = self
            .data_dir
            .join(format!("{}-tree-{}", config.family_name, Utc::now().timestamp()));
        tokio::fs::create_dir_all(&bundle_dir).await?;

        let family_members = self.db.load_members().await?;
        let relationships = self.db.load_relationships().await?;

        let md = render_tree_markdown(&family_members);
        tokio::fs::write(bundle_dir.join("family-tree.md"), md).await?;
        tokio::fs::write(
            bundle_dir.join("family-tree.json"),
            serde_json::to_string_pretty(&json!({
                "members": family_members,
                "relationships": relationships,
            }))?,
        )
        .await?;

        Ok(self
            .finish_export(
                format!("{} Family Tree", config.family_name),
                ExportType::FamilyTreePDF,
                bundle_dir.join("family-tree.json"),
                members,
            )
            .await?)
    }

    async fn export_encrypted_archive(
        &self,
        members: Vec<String>,
        config: &HearthConfig,
    ) -> Result<ExportResult> {
        let bundle_dir = self
            .data_dir
            .join(format!("{}-archive-{}", config.family_name, Utc::now().timestamp()));
        tokio::fs::create_dir_all(&bundle_dir).await?;

        let archive = json!({
            "family_name": config.family_name,
            "members": members,
            "recipes": self.db.list_recipes().await?,
            "photos": self.db.list_photos().await?,
            "generated_at": Utc::now(),
            "instructions": "Decrypt with your family passphrase via Jeeves Hearth Memory Vault.",
        });

        let plaintext = serde_json::to_vec_pretty(&archive)?;
        let key = ta_crypto::derive_key_from_password(
            config.family_name.as_bytes(),
            b"jeeves-hearth-archive-v1",
        )?;
        let encrypted = ta_crypto::encrypt_aes_gcm(&plaintext, &key)?;

        let enc_path = bundle_dir.join("archive.enc");
        tokio::fs::write(&enc_path, &encrypted).await?;
        tokio::fs::write(
            bundle_dir.join("README.md"),
            "# Encrypted Family Archive\n\nUse Jeeves Hearth to decrypt `archive.enc` with your family passphrase.\n",
        )
        .await?;

        Ok(self
            .finish_export(
                format!("{} Encrypted Archive", config.family_name),
                ExportType::EncryptedArchive,
                enc_path,
                members,
            )
            .await?)
    }

    async fn export_bundle(
        &self,
        slug: &str,
        members: Vec<String>,
        config: &HearthConfig,
        title: &str,
    ) -> Result<ExportResult> {
        let bundle_dir = self
            .data_dir
            .join(format!("{}-{}-{}", config.family_name, slug, Utc::now().timestamp()));
        tokio::fs::create_dir_all(&bundle_dir).await?;

        let metadata = json!({
            "title": title,
            "family_name": config.family_name,
            "members": members,
            "generated_at": Utc::now(),
            "format": "json+markdown",
        });
        tokio::fs::write(
            bundle_dir.join("index.json"),
            serde_json::to_string_pretty(&metadata)?,
        )
        .await?;
        tokio::fs::write(
            bundle_dir.join("README.md"),
            format!("# {title}\n\nExport bundle for the {} family.\n", config.family_name),
        )
        .await?;

        let export_type = match slug {
            "video-documentary" => ExportType::VideoDocumentary,
            "interactive-website" => ExportType::InteractiveWebsite,
            "audio-podcast" => ExportType::AudioPodcast,
            _ => ExportType::TimeCapsulePackage,
        };

        Ok(self
            .finish_export(
                format!("{} {title}", config.family_name),
                export_type,
                bundle_dir.join("index.json"),
                members,
            )
            .await?)
    }

    async fn finish_export(
        &self,
        file_name: String,
        export_type: ExportType,
        file_path: PathBuf,
        members: Vec<String>,
    ) -> Result<ExportResult> {
        let size_mb = tokio::fs::metadata(&file_path)
            .await
            .map(|m| m.len() as f32 / (1024.0 * 1024.0))
            .unwrap_or(0.0);

        Ok(ExportResult {
            file_name,
            export_type,
            file_path,
            size_mb,
            members_included: members,
            generated_at: Utc::now(),
        })
    }
}

fn render_tree_markdown(members: &[crate::FamilyMember]) -> String {
    let mut md = String::from("# Family Tree\n\n");
    for member in members {
        md.push_str(&format!(
            "- **{}** ({}) — {}\n",
            member.name, member.relationship, member.bio
        ));
    }
    md
}

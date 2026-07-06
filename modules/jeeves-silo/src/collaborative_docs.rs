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
//! Collaborative Docs — Automerge CRDT real-time editing.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use anyhow::{Context, Result};
use automerge::{transaction::Transactable, AutoCommit, ReadDoc, ROOT};
use serde::{Deserialize, Serialize};
use ta_mesh::{MeshBackend, SyncPayload};

use crate::db::SiloDb;

const DOC_CRDT_PREFIX: &str = "silo-doc-";

pub struct DocEngine {
    data_dir: PathBuf,
    documents: HashMap<String, Document>,
    db: Arc<SiloDb>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Document {
    pub id: String,
    pub title: String,
    pub author: String,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub modified_at: chrono::DateTime<chrono::Utc>,
    pub content: DocContent,
    pub collaborators: Vec<String>,
    pub permissions: DocPermissions,
    pub is_encrypted: bool,
    pub version: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DocContent {
    pub crdt_state: Vec<u8>,
    pub markdown_snapshot: String,
    pub word_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DocPermissions {
    pub owner: String,
    pub can_read: Vec<String>,
    pub can_write: Vec<String>,
    pub can_share: Vec<String>,
    pub can_delete: Vec<String>,
    pub watermark: bool,
    pub no_export: bool,
    pub self_destruct: Option<chrono::DateTime<chrono::Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum DocType {
    Standard,
    LegalContract,
    MedicalRecord,
    FinancialReport,
    JournalistNotes,
    ExecutiveMemo,
    Custom { template: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SharePermission {
    Read,
    Write,
}

#[derive(Debug, Clone)]
pub struct DocEdit {
    pub user_id: String,
    pub timestamp: chrono::DateTime<chrono::Utc>,
    pub text_append: Option<String>,
    pub crdt_op: Option<Vec<u8>>,
}

impl DocEngine {
    pub async fn new(data_dir: PathBuf, db: Arc<SiloDb>) -> Result<Self> {
        std::fs::create_dir_all(&data_dir)?;
        let documents = load_documents(&db)?;
        Ok(Self {
            data_dir,
            documents,
            db,
        })
    }

    pub async fn create_doc(&mut self, title: String, author: String) -> Result<Document> {
        let mut crdt = AutoCommit::new();
        crdt.put(ROOT, "title", &title).context("set doc title")?;
        crdt.put(ROOT, "body", "# New Document\n\n")
            .context("set doc body")?;
        let crdt_state = crdt.save();

        let doc = Document {
            id: uuid::Uuid::new_v4().to_string(),
            title: title.clone(),
            author: author.clone(),
            created_at: chrono::Utc::now(),
            modified_at: chrono::Utc::now(),
            content: DocContent {
                crdt_state,
                markdown_snapshot: "# New Document\n\n".to_string(),
                word_count: 3,
            },
            collaborators: vec![author.clone()],
            permissions: DocPermissions {
                owner: author,
                can_read: vec![],
                can_write: vec![],
                can_share: vec![],
                can_delete: vec![],
                watermark: true,
                no_export: false,
                self_destruct: None,
            },
            is_encrypted: true,
            version: 1,
        };

        self.documents.insert(doc.id.clone(), doc.clone());
        self.persist_doc(&doc).await?;
        Ok(doc)
    }

    pub async fn apply_edit(&mut self, doc_id: &str, edit: DocEdit) -> Result<()> {
        let doc = self
            .documents
            .get_mut(doc_id)
            .ok_or_else(|| anyhow::anyhow!("Document not found"))?;

        let mut crdt = AutoCommit::load(&doc.content.crdt_state)
            .map_err(|e| anyhow::anyhow!("load CRDT state: {e}"))?;

        if let Some(delta) = edit.crdt_op {
            crdt.load_incremental(&delta)
                .map_err(|e| anyhow::anyhow!("apply CRDT delta: {e}"))?;
        } else if let Some(text) = edit.text_append {
            let body = crdt
                .get(ROOT, "body")
                .ok()
                .flatten()
                .and_then(|(value, _)| value.to_str().map(|s| s.to_string()))
                .unwrap_or_default();
            crdt.put(ROOT, "body", format!("{body}{text}"))
                .context("append doc body")?;
        }

        doc.content.crdt_state = crdt.save();
        doc.content.markdown_snapshot = crdt
            .get(ROOT, "body")
            .ok()
            .flatten()
            .and_then(|(value, _)| value.to_str().map(|s| s.to_string()))
            .unwrap_or_default();
        doc.content.word_count = doc.content.markdown_snapshot.split_whitespace().count();
        doc.modified_at = chrono::Utc::now();
        doc.version += 1;

        let delta = crdt.save_incremental();
        let doc_snapshot = doc.clone();
        self.persist_doc(&doc_snapshot).await?;

        if let Some(cluster) = edit_sync_cluster() {
            let payload = SyncPayload::CrdtDelta {
                doc_id: format!("{DOC_CRDT_PREFIX}{doc_id}"),
                delta,
            };
            let _ = cluster.broadcast(payload).await;
        }

        Ok(())
    }

    pub async fn merge_remote_delta(&mut self, doc_id: &str, delta: &[u8]) -> Result<()> {
        let doc = self
            .documents
            .get_mut(doc_id)
            .ok_or_else(|| anyhow::anyhow!("Document not found"))?;

        let mut crdt = AutoCommit::load(&doc.content.crdt_state)
            .map_err(|e| anyhow::anyhow!("load CRDT state: {e}"))?;
        crdt.load_incremental(delta)
            .map_err(|e| anyhow::anyhow!("merge remote delta: {e}"))?;

        doc.content.crdt_state = crdt.save();
        doc.content.markdown_snapshot = crdt
            .get(ROOT, "body")
            .ok()
            .flatten()
            .and_then(|(value, _)| value.to_str().map(|s| s.to_string()))
            .unwrap_or_default();
        doc.content.word_count = doc.content.markdown_snapshot.split_whitespace().count();
        doc.modified_at = chrono::Utc::now();
        doc.version += 1;

        let doc_snapshot = doc.clone();
        self.persist_doc(&doc_snapshot).await?;
        Ok(())
    }

    pub async fn get_doc(&self, doc_id: &str) -> Result<Option<Document>> {
        Ok(self.documents.get(doc_id).cloned())
    }

    pub async fn share_doc(
        &mut self,
        doc_id: &str,
        with_user: String,
        permission: SharePermission,
    ) -> Result<()> {
        let doc = self
            .documents
            .get_mut(doc_id)
            .ok_or_else(|| anyhow::anyhow!("Document not found"))?;

        match permission {
            SharePermission::Read => doc.permissions.can_read.push(with_user),
            SharePermission::Write => doc.permissions.can_write.push(with_user),
        }

        let doc_snapshot = doc.clone();
        self.persist_doc(&doc_snapshot).await?;
        Ok(())
    }

    async fn persist_doc(&self, doc: &Document) -> Result<()> {
        let metadata = serde_json::json!({
            "collaborators": doc.collaborators,
            "permissions": doc.permissions,
            "is_encrypted": doc.is_encrypted,
            "version": doc.version,
        });

        self.db.with_conn(|conn| {
            conn.execute(
                "INSERT OR REPLACE INTO documents
                 (id, title, author, created_at, modified_at, crdt_state,
                  markdown_snapshot, word_count, metadata_json)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                rusqlite::params![
                    doc.id,
                    doc.title,
                    doc.author,
                    doc.created_at.to_rfc3339(),
                    doc.modified_at.to_rfc3339(),
                    doc.content.crdt_state,
                    doc.content.markdown_snapshot,
                    doc.content.word_count as i64,
                    metadata.to_string(),
                ],
            )?;
            Ok(())
        })?;

        let path = self.data_dir.join(format!("{}.json", doc.id));
        let json = serde_json::to_string_pretty(doc)?;
        tokio::fs::write(path, json).await?;
        Ok(())
    }
}

fn load_documents(db: &SiloDb) -> Result<HashMap<String, Document>> {
    db.with_conn(|conn| {
        let mut stmt = conn.prepare(
            "SELECT id, title, author, created_at, modified_at, crdt_state,
                    markdown_snapshot, word_count, metadata_json
             FROM documents",
        )?;
        let rows = stmt.query_map([], |row| {
            let metadata_json: String = row.get(8)?;
            let metadata: serde_json::Value = serde_json::from_str(&metadata_json)
                .unwrap_or_else(|_| serde_json::json!({}));

            Ok(Document {
                id: row.get(0)?,
                title: row.get(1)?,
                author: row.get(2)?,
                created_at: row.get::<_, String>(3)?.parse().unwrap_or_else(|_| chrono::Utc::now()),
                modified_at: row.get::<_, String>(4)?.parse().unwrap_or_else(|_| chrono::Utc::now()),
                content: DocContent {
                    crdt_state: row.get(5)?,
                    markdown_snapshot: row.get(6)?,
                    word_count: row.get::<_, i64>(7)? as usize,
                },
                collaborators: metadata
                    .get("collaborators")
                    .and_then(|v| serde_json::from_value(v.clone()).ok())
                    .unwrap_or_default(),
                permissions: metadata
                    .get("permissions")
                    .and_then(|v| serde_json::from_value(v.clone()).ok())
                    .unwrap_or(DocPermissions {
                        owner: row.get::<_, String>(2)?,
                        can_read: vec![],
                        can_write: vec![],
                        can_share: vec![],
                        can_delete: vec![],
                        watermark: true,
                        no_export: false,
                        self_destruct: None,
                    }),
                is_encrypted: metadata
                    .get("is_encrypted")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(true),
                version: metadata
                    .get("version")
                    .and_then(|v| v.as_u64())
                    .unwrap_or(1),
            })
        })?;

        let mut documents = HashMap::new();
        for row in rows {
            let doc = row?;
            documents.insert(doc.id.clone(), doc);
        }
        Ok(documents)
    })
}

thread_local! {
    static MESH_SYNC: std::cell::RefCell<Option<Arc<ta_mesh::HouseholdMesh>>> =
        const { std::cell::RefCell::new(None) };
}

pub fn set_mesh_for_doc_sync(mesh: Arc<ta_mesh::HouseholdMesh>) {
    MESH_SYNC.with(|slot| *slot.borrow_mut() = Some(mesh));
}

fn edit_sync_cluster() -> Option<Arc<ta_mesh::HouseholdMesh>> {
    MESH_SYNC.with(|slot| slot.borrow().clone())
}

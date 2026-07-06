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
//! Distributed Files — local replicated file metadata and encrypted chunks.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use anyhow::{Context, Result};
use rand::RngCore;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use ta_crypto::{decrypt_aes_gcm, encrypt_aes_gcm};

use crate::db::SiloDb;
use crate::mesh_cluster::SiloCluster;

const CHUNK_SIZE: usize = 64 * 1024;

pub struct FileEngine {
    data_dir: PathBuf,
    files: HashMap<String, DistributedFile>,
    db: Arc<SiloDb>,
    file_key: Vec<u8>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DistributedFile {
    pub file_id: String,
    pub file_name: String,
    pub size_bytes: u64,
    pub mime_type: String,
    pub uploaded_by: String,
    pub uploaded_at: chrono::DateTime<chrono::Utc>,
    pub chunk_map: Vec<ChunkLocation>,
    pub encryption_key_hash: String,
    pub integrity_hash: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChunkLocation {
    pub chunk_index: u32,
    pub node_id: String,
    pub chunk_hash: String,
}

impl FileEngine {
    pub async fn new(data_dir: PathBuf, db: Arc<SiloDb>, silo_id: &str) -> Result<Self> {
        std::fs::create_dir_all(data_dir.join("chunks"))?;
        let file_key = derive_file_key(silo_id);
        let files = load_files(&db)?;
        Ok(Self {
            data_dir,
            files,
            db,
            file_key,
        })
    }

    pub async fn store_file(
        &mut self,
        file_name: String,
        data: Vec<u8>,
        uploader: String,
        cluster: Option<&SiloCluster>,
    ) -> Result<DistributedFile> {
        let encrypted = encrypt_aes_gcm(&data, &self.file_key).context("encrypt file")?;
        let integrity_hash = format!("{:x}", Sha256::digest(&data));
        let encryption_key_hash = format!("{:x}", Sha256::digest(&self.file_key));

        let file_id = uuid::Uuid::new_v4().to_string();
        let mut chunk_map = Vec::new();
        let local_node = cluster
            .map(|c| c.local_node_id().to_string())
            .unwrap_or_else(|| "local".to_string());

        for (index, chunk) in encrypted.chunks(CHUNK_SIZE).enumerate() {
            let chunk_hash = format!("{:x}", Sha256::digest(chunk));
            let chunk_path = self
                .data_dir
                .join("chunks")
                .join(format!("{file_id}-{index}.bin"));
            tokio::fs::write(&chunk_path, chunk).await?;

            let replica_nodes = if let Some(cluster) = cluster {
                cluster
                    .distribute_file(&file_id, chunk)
                    .await
                    .unwrap_or_else(|_| vec![(index as u32, local_node.clone())])
            } else {
                vec![(index as u32, local_node.clone())]
            };

            for (chunk_index, node_id) in replica_nodes {
                chunk_map.push(ChunkLocation {
                    chunk_index,
                    node_id,
                    chunk_hash: chunk_hash.clone(),
                });
            }

            self.db.with_conn(|conn| {
                conn.execute(
                    "INSERT OR REPLACE INTO file_chunks
                     (file_id, chunk_index, node_id, chunk_hash, chunk_path)
                     VALUES (?1, ?2, ?3, ?4, ?5)",
                    rusqlite::params![
                        file_id,
                        index as i64,
                        local_node,
                        chunk_hash,
                        chunk_path.to_string_lossy().to_string(),
                    ],
                )?;
                Ok(())
            })?;
        }

        let file = DistributedFile {
            file_id: file_id.clone(),
            file_name,
            size_bytes: data.len() as u64,
            mime_type: "application/octet-stream".to_string(),
            uploaded_by: uploader,
            uploaded_at: chrono::Utc::now(),
            chunk_map,
            encryption_key_hash,
            integrity_hash,
        };

        self.files.insert(file_id, file.clone());
        self.persist_metadata(&file)?;
        Ok(file)
    }

    pub async fn retrieve_file(&self, file_id: &str) -> Result<Vec<u8>> {
        let file = self
            .files
            .get(file_id)
            .ok_or_else(|| anyhow::anyhow!("File not found"))?;

        let chunk_paths = self.db.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT chunk_index, chunk_path FROM file_chunks
                 WHERE file_id = ?1 ORDER BY chunk_index ASC",
            )?;
            let rows = stmt.query_map([file_id], |row| {
                Ok((row.get::<_, i64>(0)? as u32, row.get::<_, String>(1)?))
            })?;
            let mut paths = Vec::new();
            for row in rows {
                paths.push(row?);
            }
            Ok(paths)
        })?;

        let mut encrypted = Vec::new();
        for (_index, path) in chunk_paths {
            let chunk = tokio::fs::read(&path).await.context("read file chunk")?;
            encrypted.extend_from_slice(&chunk);
        }

        let decrypted = decrypt_aes_gcm(&encrypted, &self.file_key).context("decrypt file")?;
        let hash = format!("{:x}", Sha256::digest(&decrypted));
        if hash != file.integrity_hash {
            anyhow::bail!("File integrity check failed");
        }
        Ok(decrypted)
    }

    pub async fn delete_file(&mut self, file_id: &str) -> Result<()> {
        let chunk_paths = self.db.with_conn(|conn| {
            let mut stmt =
                conn.prepare("SELECT chunk_path FROM file_chunks WHERE file_id = ?1")?;
            let rows = stmt.query_map([file_id], |row| row.get::<_, String>(0))?;
            let mut paths = Vec::new();
            for row in rows {
                paths.push(row?);
            }
            Ok(paths)
        })?;

        for path in chunk_paths {
            if let Ok(mut file) = tokio::fs::OpenOptions::new()
                .write(true)
                .open(&path)
                .await
            {
                use tokio::io::AsyncWriteExt;
                let metadata = tokio::fs::metadata(&path).await?;
                let zeros = vec![0u8; metadata.len() as usize];
                let _ = file.write_all(&zeros).await;
            }
            let _ = tokio::fs::remove_file(path).await;
        }

        self.db.with_conn(|conn| {
            conn.execute("DELETE FROM file_chunks WHERE file_id = ?1", [file_id])?;
            conn.execute("DELETE FROM files WHERE file_id = ?1", [file_id])?;
            Ok(())
        })?;
        self.files.remove(file_id);
        Ok(())
    }

    fn persist_metadata(&self, file: &DistributedFile) -> Result<()> {
        let metadata = serde_json::json!({ "chunk_map": file.chunk_map });
        self.db.with_conn(|conn| {
            conn.execute(
                "INSERT OR REPLACE INTO files
                 (file_id, file_name, size_bytes, mime_type, uploaded_by, uploaded_at,
                  encryption_key_hash, integrity_hash, metadata_json)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                rusqlite::params![
                    file.file_id,
                    file.file_name,
                    file.size_bytes as i64,
                    file.mime_type,
                    file.uploaded_by,
                    file.uploaded_at.to_rfc3339(),
                    file.encryption_key_hash,
                    file.integrity_hash,
                    metadata.to_string(),
                ],
            )?;
            Ok(())
        })
    }
}

fn derive_file_key(silo_id: &str) -> Vec<u8> {
    let mut key = vec![0u8; 32];
    rand::thread_rng().fill_bytes(&mut key);
    let derived = Sha256::digest(format!("silo-files-{silo_id}").as_bytes());
    for (slot, byte) in key.iter_mut().zip(derived.iter()) {
        *slot ^= byte;
    }
    key
}

fn load_files(db: &SiloDb) -> Result<HashMap<String, DistributedFile>> {
    db.with_conn(|conn| {
        let mut stmt = conn.prepare(
            "SELECT file_id, file_name, size_bytes, mime_type, uploaded_by, uploaded_at,
                    encryption_key_hash, integrity_hash, metadata_json
             FROM files",
        )?;
        let rows = stmt.query_map([], |row| {
            let metadata_json: String = row.get(8)?;
            let metadata: serde_json::Value =
                serde_json::from_str(&metadata_json).unwrap_or_else(|_| serde_json::json!({}));
            Ok(DistributedFile {
                file_id: row.get(0)?,
                file_name: row.get(1)?,
                size_bytes: row.get::<_, i64>(2)? as u64,
                mime_type: row.get(3)?,
                uploaded_by: row.get(4)?,
                uploaded_at: row.get::<_, String>(5)?.parse().unwrap_or_else(|_| chrono::Utc::now()),
                chunk_map: metadata
                    .get("chunk_map")
                    .and_then(|v| serde_json::from_value(v.clone()).ok())
                    .unwrap_or_default(),
                encryption_key_hash: row.get(6)?,
                integrity_hash: row.get(7)?,
            })
        })?;

        let mut files = HashMap::new();
        for row in rows {
            let file = row?;
            files.insert(file.file_id.clone(), file);
        }
        Ok(files)
    })
}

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
//! Access Control — Role-based permissions with MFA
//!
//! Roles:
//! - Owner: Full control, can destroy Silo
//! - Admin: Manage users, rooms, exports
//! - Member: Standard access to docs/chat/files
//! - Guest: Temporary access to specific rooms only
//! - Auditor: Read-only access to audit logs (compliance officer)

use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::collections::HashMap;

pub struct AccessController {
    data_dir: PathBuf,
    users: HashMap<String, User>,
    roles: HashMap<String, Role>,
    emergency_locked: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct User {
    pub user_id: String,
    pub display_name: String,
    pub email: String,
    pub role: String, // Role ID
    pub mfa_enabled: bool,
    pub mfa_secret_hash: Option<String>,
    pub last_login: Option<chrono::DateTime<chrono::Utc>>,
    pub trusted_devices: Vec<String>, // Device fingerprints
    pub is_active: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Role {
    pub role_id: String,
    pub name: String,
    pub permissions: Vec<Permission>,
    pub description: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Permission {
    SiloAdmin,          // Destroy, lockdown, config
    UserManage,         // Add/remove users
    RoomManage,         // Create guest rooms
    DocCreate,
    DocRead,
    DocWrite,
    DocDelete,
    DocExport,
    ChatSend,
    ChatRead,
    ChatDelete,         // Moderate messages
    FileUpload,
    FileDownload,
    FileDelete,
    VideoStart,
    VideoJoin,
    VideoRecord,
    AuditRead,          // Read audit logs
    AuditExport,        // Export compliance reports
    GuestInvite,        // Create guest rooms
}

impl AccessController {
    pub async fn new(data_dir: PathBuf) -> Result<Self> {
        std::fs::create_dir_all(&data_dir)?;

        let mut roles = HashMap::new();
        roles.insert("owner".to_string(), Role {
            role_id: "owner".to_string(),
            name: "Owner".to_string(),
            permissions: vec![
                Permission::SiloAdmin, Permission::UserManage, Permission::RoomManage,
                Permission::DocCreate, Permission::DocRead, Permission::DocWrite, Permission::DocDelete, Permission::DocExport,
                Permission::ChatSend, Permission::ChatRead, Permission::ChatDelete,
                Permission::FileUpload, Permission::FileDownload, Permission::FileDelete,
                Permission::VideoStart, Permission::VideoJoin, Permission::VideoRecord,
                Permission::AuditRead, Permission::AuditExport, Permission::GuestInvite,
            ],
            description: "Full control over the Silo".to_string(),
        });

        roles.insert("admin".to_string(), Role {
            role_id: "admin".to_string(),
            name: "Administrator".to_string(),
            permissions: vec![
                Permission::UserManage, Permission::RoomManage,
                Permission::DocCreate, Permission::DocRead, Permission::DocWrite, Permission::DocDelete, Permission::DocExport,
                Permission::ChatSend, Permission::ChatRead, Permission::ChatDelete,
                Permission::FileUpload, Permission::FileDownload, Permission::FileDelete,
                Permission::VideoStart, Permission::VideoJoin, Permission::VideoRecord,
                Permission::AuditRead, Permission::AuditExport, Permission::GuestInvite,
            ],
            description: "Can manage users and content, but cannot destroy Silo".to_string(),
        });

        roles.insert("member".to_string(), Role {
            role_id: "member".to_string(),
            name: "Member".to_string(),
            permissions: vec![
                Permission::DocCreate, Permission::DocRead, Permission::DocWrite,
                Permission::ChatSend, Permission::ChatRead,
                Permission::FileUpload, Permission::FileDownload,
                Permission::VideoJoin,
            ],
            description: "Standard team member access".to_string(),
        });

        roles.insert("auditor".to_string(), Role {
            role_id: "auditor".to_string(),
            name: "Auditor".to_string(),
            permissions: vec![
                Permission::AuditRead, Permission::AuditExport,
            ],
            description: "Compliance officer — read-only access to audit logs".to_string(),
        });

        Ok(Self {
            data_dir,
            users: HashMap::new(),
            roles,
            emergency_locked: false,
        })
    }

    pub async fn add_user(&mut self, user: User) -> Result<()> {
        self.users.insert(user.user_id.clone(), user);
        Ok(())
    }

    pub fn check_permission(&self, user_id: &str, permission: Permission) -> bool {
        if self.emergency_locked {
            return false;
        }

        if let Some(user) = self.users.get(user_id) {
            if let Some(role) = self.roles.get(&user.role) {
                return role.permissions.contains(&permission);
            }
        }
        false
    }

    pub async fn emergency_lock(&mut self) -> Result<()> {
        self.emergency_locked = true;
        tracing::warn!("🔒 Emergency lock engaged. All access denied.");
        Ok(())
    }

    pub async fn emergency_unlock(&mut self, owner_id: &str) -> Result<()> {
        if self.check_permission(owner_id, Permission::SiloAdmin) {
            self.emergency_locked = false;
            tracing::info!("🔓 Emergency lock disengaged by owner.");
            Ok(())
        } else {
            anyhow::bail!("Only owner can disengage emergency lock")
        }
    }
}

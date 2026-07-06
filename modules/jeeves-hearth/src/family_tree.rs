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
//! Family Tree — Interactive genealogy with stories attached to each person

use anyhow::Result;
use chrono::Datelike;
use petgraph::graph::{DiGraph, NodeIndex};
use petgraph::visit::EdgeRef;
use petgraph::Direction;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use crate::db::HearthDatabase;
use crate::FamilyMember;

pub struct FamilyTreeEngine {
    data_dir: PathBuf,
    db: Arc<HearthDatabase>,
    members: HashMap<String, FamilyMember>,
    graph: DiGraph<String, String>,
    node_index: HashMap<String, NodeIndex>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TreeNode {
    pub member_id: String,
    pub name: String,
    pub birth_year: Option<u32>,
    pub death_year: Option<u32>,
    pub photo_url: Option<String>,
    pub children: Vec<TreeNode>,
    pub parents: Vec<String>,
    pub spouses: Vec<String>,
    pub story_summary: String,
}

impl FamilyTreeEngine {
    pub async fn new(data_dir: PathBuf, db: Arc<HearthDatabase>) -> Result<Self> {
        std::fs::create_dir_all(&data_dir)?;
        let mut engine = Self {
            data_dir,
            db,
            members: HashMap::new(),
            graph: DiGraph::new(),
            node_index: HashMap::new(),
        };
        engine.load_from_db().await?;
        Ok(engine)
    }

    async fn load_from_db(&mut self) -> Result<()> {
        for member in self.db.load_members().await? {
            self.ensure_node(&member.member_id);
            self.members.insert(member.member_id.clone(), member);
        }

        for (member_id, related_id, relation) in self.db.load_relationships().await? {
            self.ensure_node(&member_id);
            self.ensure_node(&related_id);
            match relation.as_str() {
                "parent" => self.add_edge(&related_id, &member_id, "parent_of"),
                "child" => self.add_edge(&member_id, &related_id, "parent_of"),
                "spouse" => {
                    self.add_edge(&member_id, &related_id, "spouse_of");
                    self.add_edge(&related_id, &member_id, "spouse_of");
                }
                _ => {}
            }
        }
        Ok(())
    }

    fn ensure_node(&mut self, member_id: &str) -> NodeIndex {
        if let Some(idx) = self.node_index.get(member_id) {
            *idx
        } else {
            let idx = self.graph.add_node(member_id.to_string());
            self.node_index.insert(member_id.to_string(), idx);
            idx
        }
    }

    fn add_edge(&mut self, from: &str, to: &str, label: &str) {
        let from_idx = self.ensure_node(from);
        let to_idx = self.ensure_node(to);
        if self
            .graph
            .edges_directed(from_idx, Direction::Outgoing)
            .all(|e| e.target() != to_idx || e.weight() != label)
        {
            self.graph.add_edge(from_idx, to_idx, label.to_string());
        }
    }

    pub async fn add_member(
        &mut self,
        member: FamilyMember,
        parents: Vec<String>,
        children: Vec<String>,
    ) -> Result<()> {
        self.ensure_node(&member.member_id);
        self.db.upsert_member(&member).await?;

        for parent_id in &parents {
            self.ensure_node(parent_id);
            self.add_edge(parent_id, &member.member_id, "parent_of");
            self.db
                .add_relationship(&member.member_id, parent_id, "parent")
                .await?;
        }

        for child_id in &children {
            self.ensure_node(child_id);
            self.add_edge(&member.member_id, child_id, "parent_of");
            self.db
                .add_relationship(&member.member_id, child_id, "child")
                .await?;
        }

        self.members.insert(member.member_id.clone(), member);
        self.save_snapshot().await?;
        Ok(())
    }

    pub async fn build_tree(&self, root_member_id: &str) -> Result<TreeNode> {
        Ok(self.build_node(root_member_id, 0, &mut HashMap::new()))
    }

    fn build_node(
        &self,
        member_id: &str,
        depth: u32,
        visited: &mut HashMap<String, bool>,
    ) -> TreeNode {
        if depth > 10 || visited.get(member_id).copied().unwrap_or(false) {
            return TreeNode {
                member_id: member_id.to_string(),
                name: self
                    .members
                    .get(member_id)
                    .map(|m| m.name.clone())
                    .unwrap_or_else(|| member_id.to_string()),
                birth_year: None,
                death_year: None,
                photo_url: None,
                children: vec![],
                parents: vec![],
                spouses: vec![],
                story_summary: String::new(),
            };
        }
        visited.insert(member_id.to_string(), true);

        let member = match self.members.get(member_id) {
            Some(m) => m,
            None => {
                return TreeNode {
                    member_id: member_id.to_string(),
                    name: member_id.to_string(),
                    birth_year: None,
                    death_year: None,
                    photo_url: None,
                    children: vec![],
                    parents: vec![],
                    spouses: vec![],
                    story_summary: String::new(),
                };
            }
        };

        let idx = self.node_index.get(member_id).copied();
        let mut children = Vec::new();
        let mut parents = Vec::new();
        let mut spouses = Vec::new();

        if let Some(node_idx) = idx {
            for edge in self.graph.edges_directed(node_idx, Direction::Outgoing) {
                let target_id = self.graph[edge.target()].clone();
                match edge.weight().as_str() {
                    "parent_of" => {
                        children.push(self.build_node(&target_id, depth + 1, visited));
                    }
                    "spouse_of" => spouses.push(target_id),
                    _ => {}
                }
            }
            for edge in self.graph.edges_directed(node_idx, Direction::Incoming) {
                let source_id = self.graph[edge.source()].clone();
                if edge.weight() == "parent_of" {
                    parents.push(source_id);
                }
            }
        }

        TreeNode {
            member_id: member.member_id.clone(),
            name: member.name.clone(),
            birth_year: member.birth_date.map(|d| d.year() as u32),
            death_year: member.death_date.map(|d| d.year() as u32),
            photo_url: None,
            children,
            parents,
            spouses,
            story_summary: member.bio.clone(),
        }
    }

    pub async fn member_count(&self) -> Result<usize> {
        Ok(self.members.len())
    }

    async fn save_snapshot(&self) -> Result<()> {
        let path = self.data_dir.join("family_tree.json");
        tokio::fs::write(path, serde_json::to_string_pretty(&self.members)?).await?;
        Ok(())
    }
}

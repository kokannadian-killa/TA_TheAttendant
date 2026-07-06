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
//! Shared rusqlite storage for Jeeves Hearth family archives.

use anyhow::{Context as AnyhowContext, Result};
use chrono::{DateTime, NaiveDate, Utc};
use rusqlite::{params, Connection};
use std::path::PathBuf;
use tokio::task;

use crate::{
    CapsuleContent, FamilyMember, InterviewAnswer, InterviewQuestion, PreservedRecipe,
    QuestionCategory, SessionStatus, TimeCapsule,
};

pub struct HearthDatabase {
    db_path: PathBuf,
}

impl HearthDatabase {
    pub async fn open(db_path: PathBuf) -> Result<Self> {
        if let Some(parent) = db_path.parent() {
            tokio::fs::create_dir_all(parent).await?;
        }
        let path = db_path.clone();
        task::spawn_blocking(move || init_schema(&path))
            .await
            .context("hearth db init")??;
        Ok(Self { db_path })
    }

    pub async fn with_db<F, T>(&self, f: F) -> Result<T>
    where
        F: FnOnce(&Connection) -> Result<T> + Send + 'static,
        T: Send + 'static,
    {
        let path = self.db_path.clone();
        task::spawn_blocking(move || {
            let conn = Connection::open(&path)?;
            conn.pragma_update(None, "journal_mode", "WAL")?;
            f(&conn)
        })
        .await
        .context("hearth db task")?
    }

    pub async fn insert_session(
        &self,
        session_id: &str,
        member_id: &str,
        member_name: &str,
        topic: Option<&str>,
        category: QuestionCategory,
        started_at: DateTime<Utc>,
        status: SessionStatus,
    ) -> Result<()> {
        let sid = session_id.to_string();
        let mid = member_id.to_string();
        let mname = member_name.to_string();
        let top = topic.map(str::to_string);
        let cat = category_label(category);
        let started = started_at.to_rfc3339();
        let stat = session_status_label(status);
        self.with_db(move |conn| {
            conn.execute(
                "INSERT OR REPLACE INTO interview_sessions
                 (session_id, member_id, member_name, topic, category, started_at, status)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![sid, mid, mname, top, cat, started, stat],
            )?;
            Ok(())
        })
        .await
    }

    pub async fn insert_question(&self, session_id: &str, question: &InterviewQuestion) -> Result<()> {
        let sid = session_id.to_string();
        let q = question.clone();
        self.with_db(move |conn| {
            conn.execute(
                "INSERT OR REPLACE INTO interview_questions
                 (question_id, session_id, text, category, emotional_tone, follow_ups_json)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    q.question_id,
                    sid,
                    q.text,
                    category_label(q.category),
                    q.emotional_tone,
                    serde_json::to_string(&q.follow_up_suggestions)?,
                ],
            )?;
            Ok(())
        })
        .await
    }

    pub async fn insert_answer(
        &self,
        session_id: &str,
        member_id: &str,
        answer: &InterviewAnswer,
    ) -> Result<()> {
        let sid = session_id.to_string();
        let mid = member_id.to_string();
        let a = answer.clone();
        self.with_db(move |conn| {
            conn.execute(
                "INSERT OR REPLACE INTO interview_answers
                 (answer_id, session_id, member_id, question_id, transcript, audio_path,
                  duration_seconds, emotion_detected, key_phrases_json, people_json,
                  places_json, dates_json, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
                params![
                    a.answer_id,
                    sid,
                    mid,
                    a.question_id,
                    a.transcript,
                    a.audio_path.to_string_lossy(),
                    a.duration_seconds,
                    a.emotion_detected,
                    serde_json::to_string(&a.key_phrases)?,
                    serde_json::to_string(&a.mentioned_people)?,
                    serde_json::to_string(&a.mentioned_places)?,
                    serde_json::to_string(&a.mentioned_dates)?,
                    Utc::now().to_rfc3339(),
                ],
            )?;
            Ok(())
        })
        .await
    }

    pub async fn complete_session(&self, session_id: &str, total_duration: u32) -> Result<()> {
        let sid = session_id.to_string();
        self.with_db(move |conn| {
            conn.execute(
                "UPDATE interview_sessions
                 SET status = 'completed', completed_at = ?2, total_duration_seconds = ?3
                 WHERE session_id = ?1",
                params![sid, Utc::now().to_rfc3339(), total_duration],
            )?;
            Ok(())
        })
        .await
    }

    pub async fn count_sessions(&self) -> Result<usize> {
        self.with_db(|conn| {
            let count: i64 =
                conn.query_row("SELECT COUNT(*) FROM interview_sessions", [], |row| row.get(0))?;
            Ok(count as usize)
        })
        .await
    }

    pub async fn total_recorded_seconds(&self) -> Result<u32> {
        self.with_db(|conn| {
            let total: i64 = conn.query_row(
                "SELECT COALESCE(SUM(total_duration_seconds), 0) FROM interview_sessions",
                [],
                |row| row.get(0),
            )?;
            Ok(total as u32)
        })
        .await
    }

    pub async fn answers_for_member(&self, member_id: &str) -> Result<Vec<StoredAnswer>> {
        let mid = member_id.to_string();
        self.with_db(move |conn| {
            let mut stmt = conn.prepare(
                "SELECT a.answer_id, a.session_id, a.question_id, a.transcript, a.audio_path,
                        a.duration_seconds, q.category, q.text
                 FROM interview_answers a
                 LEFT JOIN interview_questions q ON q.question_id = a.question_id
                 WHERE a.member_id = ?1
                 ORDER BY a.created_at ASC",
            )?;
            let rows = stmt.query_map(params![mid], |row| {
                Ok(StoredAnswer {
                    answer_id: row.get(0)?,
                    session_id: row.get(1)?,
                    question_id: row.get(2)?,
                    transcript: row.get(3)?,
                    audio_path: PathBuf::from(row.get::<_, String>(4)?),
                    duration_seconds: row.get(5)?,
                    category: row.get::<_, Option<String>>(6)?.unwrap_or_default(),
                    question_text: row.get::<_, Option<String>>(7)?.unwrap_or_default(),
                })
            })?;
            rows.collect::<Result<Vec<_>, _>>().map_err(Into::into)
        })
        .await
    }

    pub async fn member_name(&self, member_id: &str) -> Result<Option<String>> {
        let mid = member_id.to_string();
        self.with_db(move |conn| {
            let mut stmt = conn.prepare(
                "SELECT member_name FROM interview_sessions WHERE member_id = ?1 LIMIT 1",
            )?;
            let mut rows = stmt.query(params![mid])?;
            if let Some(row) = rows.next()? {
                Ok(Some(row.get(0)?))
            } else {
                Ok(None)
            }
        })
        .await
    }

    pub async fn insert_photo(&self, photo: &PhotoRecord) -> Result<()> {
        let p = photo.clone();
        self.with_db(move |conn| {
            conn.execute(
                "INSERT OR REPLACE INTO photos
                 (photo_id, file_path, date_taken, location, tags_json, album_ids_json, description)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    p.photo_id,
                    p.file_path.to_string_lossy(),
                    p.date_taken.map(|d| d.to_string()),
                    p.location,
                    serde_json::to_string(&p.tags)?,
                    serde_json::to_string(&p.album_ids)?,
                    p.description,
                ],
            )?;
            Ok(())
        })
        .await
    }

    pub async fn count_photos(&self) -> Result<usize> {
        self.with_db(|conn| {
            let count: i64 = conn.query_row("SELECT COUNT(*) FROM photos", [], |row| row.get(0))?;
            Ok(count as usize)
        })
        .await
    }

    pub async fn list_photos(&self) -> Result<Vec<PhotoRecord>> {
        self.with_db(|conn| {
            let mut stmt = conn.prepare(
                "SELECT photo_id, file_path, date_taken, location, tags_json, album_ids_json, description
                 FROM photos ORDER BY date_taken",
            )?;
            let rows = stmt.query_map([], |row| {
                let date_str: Option<String> = row.get(2)?;
                Ok(PhotoRecord {
                    photo_id: row.get(0)?,
                    file_path: PathBuf::from(row.get::<_, String>(1)?),
                    date_taken: date_str.and_then(|s| chrono::NaiveDateTime::parse_from_str(&s, "%Y-%m-%d %H:%M:%S").ok()),
                    location: row.get(3)?,
                    tags: serde_json::from_str(&row.get::<_, String>(4)?).unwrap_or_default(),
                    album_ids: serde_json::from_str(&row.get::<_, String>(5)?).unwrap_or_default(),
                    description: row.get(6)?,
                })
            })?;
            rows.collect::<Result<Vec<_>, _>>().map_err(Into::into)
        })
        .await
    }

    pub async fn insert_recipe(&self, recipe: &PreservedRecipe) -> Result<()> {
        let r = recipe.clone();
        self.with_db(move |conn| {
            conn.execute(
                "INSERT OR REPLACE INTO recipes
                 (recipe_id, name, family_member, image_path, transcribed_text,
                  ingredients_json, instructions_json, notes_json, tags_json, occasions_json)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                params![
                    r.recipe_id,
                    r.name,
                    r.family_member,
                    r.handwritten_image.to_string_lossy(),
                    r.transcribed_text,
                    serde_json::to_string(&r.ingredients)?,
                    serde_json::to_string(&r.instructions)?,
                    serde_json::to_string(&r.notes)?,
                    serde_json::to_string(&r.tags)?,
                    serde_json::to_string(&r.occasions)?,
                ],
            )?;
            Ok(())
        })
        .await
    }

    pub async fn count_recipes(&self) -> Result<usize> {
        self.with_db(|conn| {
            let count: i64 = conn.query_row("SELECT COUNT(*) FROM recipes", [], |row| row.get(0))?;
            Ok(count as usize)
        })
        .await
    }

    pub async fn list_recipes(&self) -> Result<Vec<PreservedRecipe>> {
        self.with_db(|conn| {
            let mut stmt = conn.prepare(
                "SELECT recipe_id, name, family_member, image_path, transcribed_text,
                        ingredients_json, instructions_json, notes_json, tags_json, occasions_json
                 FROM recipes ORDER BY name",
            )?;
            let rows = stmt.query_map([], |row| {
                Ok(PreservedRecipe {
                    recipe_id: row.get(0)?,
                    name: row.get(1)?,
                    family_member: row.get(2)?,
                    handwritten_image: PathBuf::from(row.get::<_, String>(3)?),
                    transcribed_text: row.get(4)?,
                    ingredients: serde_json::from_str(&row.get::<_, String>(5)?).unwrap_or_default(),
                    instructions: serde_json::from_str(&row.get::<_, String>(6)?).unwrap_or_default(),
                    notes: serde_json::from_str(&row.get::<_, String>(7)?).unwrap_or_default(),
                    difficulty: "Unknown".to_string(),
                    prep_time: "Unknown".to_string(),
                    cook_time: "Unknown".to_string(),
                    servings: "Unknown".to_string(),
                    tags: serde_json::from_str(&row.get::<_, String>(8)?).unwrap_or_default(),
                    occasions: serde_json::from_str(&row.get::<_, String>(9)?).unwrap_or_default(),
                })
            })?;
            rows.collect::<Result<Vec<_>, _>>().map_err(Into::into)
        })
        .await
    }

    pub async fn upsert_member(&self, member: &FamilyMember) -> Result<()> {
        let m = member.clone();
        self.with_db(move |conn| {
            conn.execute(
                "INSERT OR REPLACE INTO family_members
                 (member_id, name, relationship, birth_date, death_date, bio, is_living, privacy_level)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![
                    m.member_id,
                    m.name,
                    m.relationship,
                    m.birth_date.map(|d| d.to_string()),
                    m.death_date.map(|d| d.to_string()),
                    m.bio,
                    m.is_living as i32,
                    format!("{:?}", m.privacy_level),
                ],
            )?;
            Ok(())
        })
        .await
    }

    pub async fn add_relationship(&self, member_id: &str, related_id: &str, relation: &str) -> Result<()> {
        let mid = member_id.to_string();
        let rid = related_id.to_string();
        let rel = relation.to_string();
        self.with_db(move |conn| {
            conn.execute(
                "INSERT OR IGNORE INTO family_relationships (member_id, related_id, relation)
                 VALUES (?1, ?2, ?3)",
                params![mid, rid, rel],
            )?;
            Ok(())
        })
        .await
    }

    pub async fn count_members(&self) -> Result<usize> {
        self.with_db(|conn| {
            let count: i64 =
                conn.query_row("SELECT COUNT(*) FROM family_members", [], |row| row.get(0))?;
            Ok(count as usize)
        })
        .await
    }

    pub async fn load_members(&self) -> Result<Vec<FamilyMember>> {
        self.with_db(|conn| {
            let mut stmt = conn.prepare(
                "SELECT member_id, name, relationship, birth_date, death_date, bio, is_living
                 FROM family_members",
            )?;
            let rows = stmt.query_map([], |row| {
                let birth: Option<String> = row.get(3)?;
                let death: Option<String> = row.get(4)?;
                Ok(FamilyMember {
                    member_id: row.get(0)?,
                    name: row.get(1)?,
                    relationship: row.get(2)?,
                    birth_date: birth.and_then(|s| NaiveDate::parse_from_str(&s, "%Y-%m-%d").ok()),
                    death_date: death.and_then(|s| NaiveDate::parse_from_str(&s, "%Y-%m-%d").ok()),
                    bio: row.get(5)?,
                    interview_count: 0,
                    photo_count: 0,
                    recipe_count: 0,
                    voice_samples: vec![],
                    is_living: row.get::<_, i32>(6)? != 0,
                    privacy_level: crate::PrivacyLevel::FamilyOnly,
                })
            })?;
            rows.collect::<Result<Vec<_>, _>>().map_err(Into::into)
        })
        .await
    }

    pub async fn load_relationships(&self) -> Result<Vec<(String, String, String)>> {
        self.with_db(|conn| {
            let mut stmt =
                conn.prepare("SELECT member_id, related_id, relation FROM family_relationships")?;
            let rows = stmt.query_map([], |row| {
                Ok((row.get(0)?, row.get(1)?, row.get(2)?))
            })?;
            rows.collect::<Result<Vec<_>, _>>().map_err(Into::into)
        })
        .await
    }

    pub async fn insert_timeline_event(
        &self,
        event_id: &str,
        date: NaiveDate,
        event_type: &str,
        title: &str,
        description: &str,
        people_json: &str,
        importance: &str,
        historical_context: Option<&str>,
    ) -> Result<()> {
        let eid = event_id.to_string();
        let et = event_type.to_string();
        let tit = title.to_string();
        let desc = description.to_string();
        let people = people_json.to_string();
        let imp = importance.to_string();
        let hist = historical_context.map(str::to_string);
        let date_str = date.to_string();
        self.with_db(move |conn| {
            conn.execute(
                "INSERT OR REPLACE INTO timeline_events
                 (event_id, event_date, event_type, title, description, people_json, importance, historical_context)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![eid, date_str, et, tit, desc, people, imp, hist],
            )?;
            Ok(())
        })
        .await
    }

    pub async fn insert_oracle_entry(
        &self,
        entry_id: &str,
        member_id: &str,
        question_type: &str,
        transcript: &str,
        audio_path: &str,
        keywords_json: &str,
    ) -> Result<()> {
        let eid = entry_id.to_string();
        let mid = member_id.to_string();
        let qt = question_type.to_string();
        let tr = transcript.to_string();
        let ap = audio_path.to_string();
        let kw = keywords_json.to_string();
        self.with_db(move |conn| {
            conn.execute(
                "INSERT OR REPLACE INTO oracle_entries
                 (entry_id, member_id, question_type, transcript, audio_path, keywords_json)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![eid, mid, qt, tr, ap, kw],
            )?;
            Ok(())
        })
        .await
    }

    pub async fn search_oracle_entries(&self, member_id: &str) -> Result<Vec<OracleRecord>> {
        let mid = member_id.to_string();
        self.with_db(move |conn| {
            let mut stmt = conn.prepare(
                "SELECT entry_id, member_id, question_type, transcript, audio_path, keywords_json
                 FROM oracle_entries WHERE member_id = ?1",
            )?;
            let rows = stmt.query_map(params![mid], |row| {
                Ok(OracleRecord {
                    entry_id: row.get(0)?,
                    member_id: row.get(1)?,
                    question_type: row.get(2)?,
                    transcript: row.get(3)?,
                    audio_path: PathBuf::from(row.get::<_, String>(4)?),
                    keywords: serde_json::from_str(&row.get::<_, String>(5)?).unwrap_or_default(),
                })
            })?;
            rows.collect::<Result<Vec<_>, _>>().map_err(Into::into)
        })
        .await
    }

    pub async fn insert_capsule_meta(&self, capsule: &TimeCapsule) -> Result<()> {
        let c = capsule.clone();
        self.with_db(move |conn| {
            conn.execute(
                "INSERT OR REPLACE INTO time_capsules
                 (capsule_id, creator_name, created_at, unlock_date, is_unlocked, content_json)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    c.capsule_id,
                    c.creator_name,
                    c.created_at.to_rfc3339(),
                    c.unlock_date.to_rfc3339(),
                    c.is_unlocked as i32,
                    serde_json::to_string(&c.content)?,
                ],
            )?;
            Ok(())
        })
        .await
    }

    pub async fn pending_capsule_count(&self) -> Result<usize> {
        self.with_db(|conn| {
            let now = Utc::now().to_rfc3339();
            let count: i64 = conn.query_row(
                "SELECT COUNT(*) FROM time_capsules WHERE is_unlocked = 0 AND unlock_date > ?1",
                params![now],
                |row| row.get(0),
            )?;
            Ok(count as usize)
        })
        .await
    }

    pub async fn capsules_ready_to_unlock(&self) -> Result<Vec<TimeCapsule>> {
        self.with_db(|conn| {
            let now = Utc::now().to_rfc3339();
            let mut stmt = conn.prepare(
                "SELECT capsule_id, creator_name, created_at, unlock_date, is_unlocked, content_json
                 FROM time_capsules WHERE is_unlocked = 0 AND unlock_date <= ?1",
            )?;
            let rows = stmt.query_map(params![now], |row| {
                let content: String = row.get(5)?;
                Ok(TimeCapsule {
                    capsule_id: row.get(0)?,
                    creator_name: row.get(1)?,
                    created_at: DateTime::parse_from_rfc3339(&row.get::<_, String>(2)?)
                        .map(|d| d.with_timezone(&Utc))
                        .unwrap_or_else(|_| Utc::now()),
                    unlock_date: DateTime::parse_from_rfc3339(&row.get::<_, String>(3)?)
                        .map(|d| d.with_timezone(&Utc))
                        .unwrap_or_else(|_| Utc::now()),
                    is_unlocked: row.get::<_, i32>(4)? != 0,
                    unlock_notification_sent: false,
                    content: serde_json::from_str(&content).unwrap_or(CapsuleContent {
                        message: String::new(),
                        audio_recordings: vec![],
                        photos: vec![],
                        videos: vec![],
                        letters: vec![],
                        recipient: String::new(),
                        occasion: String::new(),
                    }),
                })
            })?;
            rows.collect::<Result<Vec<_>, _>>().map_err(Into::into)
        })
        .await
    }

    pub async fn mark_capsule_unlocked(&self, capsule_id: &str) -> Result<()> {
        let cid = capsule_id.to_string();
        self.with_db(move |conn| {
            conn.execute(
                "UPDATE time_capsules SET is_unlocked = 1 WHERE capsule_id = ?1",
                params![cid],
            )?;
            Ok(())
        })
        .await
    }

    pub async fn last_interview_date(&self) -> Result<Option<String>> {
        self.with_db(|conn| {
            let mut stmt = conn.prepare(
                "SELECT started_at FROM interview_sessions ORDER BY started_at DESC LIMIT 1",
            )?;
            let mut rows = stmt.query([])?;
            if let Some(row) = rows.next()? {
                Ok(Some(row.get(0)?))
            } else {
                Ok(None)
            }
        })
        .await
    }
}

#[derive(Debug, Clone)]
pub struct StoredAnswer {
    pub answer_id: String,
    pub session_id: String,
    pub question_id: String,
    pub transcript: String,
    pub audio_path: PathBuf,
    pub duration_seconds: u32,
    pub category: String,
    pub question_text: String,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct PhotoRecord {
    pub photo_id: String,
    pub file_path: PathBuf,
    pub date_taken: Option<chrono::NaiveDateTime>,
    pub location: Option<String>,
    pub tags: Vec<String>,
    pub album_ids: Vec<String>,
    pub description: Option<String>,
}

#[derive(Debug, Clone)]
pub struct OracleRecord {
    pub entry_id: String,
    pub member_id: String,
    pub question_type: String,
    pub transcript: String,
    pub audio_path: PathBuf,
    pub keywords: Vec<String>,
}

fn init_schema(path: &PathBuf) -> Result<()> {
    let conn = Connection::open(path)?;
    conn.execute_batch(
        "
        PRAGMA foreign_keys = ON;

        CREATE TABLE IF NOT EXISTS interview_sessions (
            session_id TEXT PRIMARY KEY,
            member_id TEXT NOT NULL,
            member_name TEXT NOT NULL,
            topic TEXT,
            category TEXT NOT NULL,
            started_at TEXT NOT NULL,
            completed_at TEXT,
            status TEXT NOT NULL DEFAULT 'active',
            total_duration_seconds INTEGER NOT NULL DEFAULT 0
        );

        CREATE TABLE IF NOT EXISTS interview_questions (
            question_id TEXT PRIMARY KEY,
            session_id TEXT NOT NULL,
            text TEXT NOT NULL,
            category TEXT NOT NULL,
            emotional_tone TEXT NOT NULL,
            follow_ups_json TEXT NOT NULL DEFAULT '[]',
            FOREIGN KEY (session_id) REFERENCES interview_sessions(session_id)
        );

        CREATE TABLE IF NOT EXISTS interview_answers (
            answer_id TEXT PRIMARY KEY,
            session_id TEXT NOT NULL,
            member_id TEXT NOT NULL,
            question_id TEXT NOT NULL,
            transcript TEXT NOT NULL,
            audio_path TEXT NOT NULL,
            duration_seconds INTEGER NOT NULL DEFAULT 0,
            emotion_detected TEXT,
            key_phrases_json TEXT NOT NULL DEFAULT '[]',
            people_json TEXT NOT NULL DEFAULT '[]',
            places_json TEXT NOT NULL DEFAULT '[]',
            dates_json TEXT NOT NULL DEFAULT '[]',
            created_at TEXT NOT NULL,
            FOREIGN KEY (session_id) REFERENCES interview_sessions(session_id)
        );

        CREATE TABLE IF NOT EXISTS photos (
            photo_id TEXT PRIMARY KEY,
            file_path TEXT NOT NULL,
            date_taken TEXT,
            location TEXT,
            tags_json TEXT NOT NULL DEFAULT '[]',
            album_ids_json TEXT NOT NULL DEFAULT '[]',
            description TEXT
        );

        CREATE TABLE IF NOT EXISTS recipes (
            recipe_id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            family_member TEXT NOT NULL,
            image_path TEXT NOT NULL,
            transcribed_text TEXT NOT NULL,
            ingredients_json TEXT NOT NULL DEFAULT '[]',
            instructions_json TEXT NOT NULL DEFAULT '[]',
            notes_json TEXT NOT NULL DEFAULT '[]',
            tags_json TEXT NOT NULL DEFAULT '[]',
            occasions_json TEXT NOT NULL DEFAULT '[]'
        );

        CREATE TABLE IF NOT EXISTS family_members (
            member_id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            relationship TEXT NOT NULL,
            birth_date TEXT,
            death_date TEXT,
            bio TEXT NOT NULL DEFAULT '',
            is_living INTEGER NOT NULL DEFAULT 1,
            privacy_level TEXT NOT NULL DEFAULT 'FamilyOnly'
        );

        CREATE TABLE IF NOT EXISTS family_relationships (
            member_id TEXT NOT NULL,
            related_id TEXT NOT NULL,
            relation TEXT NOT NULL,
            PRIMARY KEY (member_id, related_id, relation)
        );

        CREATE TABLE IF NOT EXISTS timeline_events (
            event_id TEXT PRIMARY KEY,
            event_date TEXT NOT NULL,
            event_type TEXT NOT NULL,
            title TEXT NOT NULL,
            description TEXT NOT NULL,
            people_json TEXT NOT NULL DEFAULT '[]',
            importance TEXT NOT NULL,
            historical_context TEXT
        );

        CREATE TABLE IF NOT EXISTS oracle_entries (
            entry_id TEXT PRIMARY KEY,
            member_id TEXT NOT NULL,
            question_type TEXT NOT NULL,
            transcript TEXT NOT NULL,
            audio_path TEXT NOT NULL,
            keywords_json TEXT NOT NULL DEFAULT '[]'
        );

        CREATE TABLE IF NOT EXISTS time_capsules (
            capsule_id TEXT PRIMARY KEY,
            creator_name TEXT NOT NULL,
            created_at TEXT NOT NULL,
            unlock_date TEXT NOT NULL,
            is_unlocked INTEGER NOT NULL DEFAULT 0,
            content_json TEXT NOT NULL
        );

        CREATE INDEX IF NOT EXISTS idx_answers_member ON interview_answers(member_id);
        CREATE INDEX IF NOT EXISTS idx_oracle_member ON oracle_entries(member_id);
        CREATE INDEX IF NOT EXISTS idx_timeline_date ON timeline_events(event_date);
        ",
    )?;
    Ok(())
}

pub fn category_label(category: QuestionCategory) -> String {
    match category {
        QuestionCategory::Childhood => "childhood",
        QuestionCategory::Family => "family",
        QuestionCategory::Career => "career",
        QuestionCategory::LoveAndMarriage => "love",
        QuestionCategory::Travel => "travel",
        QuestionCategory::Hardship => "hardship",
        QuestionCategory::Wisdom => "wisdom",
        QuestionCategory::FoodAndRecipes => "food",
        QuestionCategory::Traditions => "traditions",
        QuestionCategory::Hobbies => "hobbies",
        QuestionCategory::MilitaryService => "military",
        QuestionCategory::Immigration => "immigration",
        QuestionCategory::Faith => "faith",
        QuestionCategory::Dreams => "dreams",
        QuestionCategory::Legacy => "legacy",
        QuestionCategory::Custom => "custom",
    }
    .to_string()
}

pub fn session_status_label(status: SessionStatus) -> String {
    match status {
        SessionStatus::Active => "active",
        SessionStatus::Paused => "paused",
        SessionStatus::Completed => "completed",
        SessionStatus::Archived => "archived",
    }
    .to_string()
}

pub fn parse_category(topic: Option<&str>) -> QuestionCategory {
    match topic {
        Some("childhood") => QuestionCategory::Childhood,
        Some("food") => QuestionCategory::FoodAndRecipes,
        Some("wisdom") => QuestionCategory::Wisdom,
        Some("love") => QuestionCategory::LoveAndMarriage,
        Some("family") => QuestionCategory::Family,
        Some("career") => QuestionCategory::Career,
        Some("travel") => QuestionCategory::Travel,
        Some("legacy") => QuestionCategory::Legacy,
        _ => QuestionCategory::Childhood,
    }
}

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
//! Jeeves Hearth — The Family Time Capsule
//!
//! Every family has a shoebox of photos, a voicemail from a dead relative,
//! and a grandmother who knows the recipe but never wrote it down.
//! When people die, their stories evaporate. Ancestry.com charges $300/year
//! and sells your DNA. This is different.
//!
//! Jeeves Hearth interviews family members, organizes memories, and
//! generates heirloom-quality archives that stay in the family forever.
//!
//! What it does:
//! - Guided Interviews: T.A. asks questions, records voice/video, transcribes
//! - Photo Organization: Auto-tags faces, dates, locations from EXIF data
//! - Recipe Preservation: Scans handwritten cards, converts to printable format
//! - Life Story Compilation: Auto-generates narrative from interview transcripts
//! - Voice Archive: "Ask Grandma anything" — her recorded voice answers from beyond
//! - Family Tree: Interactive, expandable, with stories attached to each person
//! - Timeline View: Life events mapped across decades
//! - Export Options:
//!   - Hardcover book ($40 print cost, sell for $120)
//!   - Video documentary with voiceover and music
//!   - Interactive website for the family
//!   - Encrypted archive that unlocks 50 years from now
//!   - Audio "oracle" — ask questions, hear their voice respond
//!
//! Integration with T.A.:
//! - Jeeves Hearth is the "warm, nostalgic" persona
//! - Voice: Gentle, patient, encouraging. "Tell me about your first car, Grandpa."
//! - Avatar: Cozy sweater, holding a photo album, warm lighting
//! - Uses T.A.'s voice pipeline for recording and playback
//! - Uses T.A.'s memory for cross-referencing family stories
//! - Uses T.A.'s mesh to share capsules across family devices
//! - Uses T.A.'s scheduler for interview reminders ("It's been 6 months")

use std::path::PathBuf;
use anyhow::Result;
use serde::{Deserialize, Serialize};
use tokio::sync::RwLock;
use std::sync::Arc;
use chrono::{DateTime, Utc, NaiveDate};

pub mod db;
pub mod interview_engine;
pub mod photo_organizer;
pub mod recipe_preserver;
pub mod life_story_compiler;
pub mod voice_oracle;
pub mod family_tree;
pub mod timeline_view;
pub mod export_engine;
pub mod memory_vault;
mod ta_module;

pub use ta_core::module::TAModule;
pub use ta_module::default_hearth_config;

/// Jeeves Hearth — The family historian and memory keeper
///
/// Voice: Gentle, patient, encouraging. "Tell me about your first car, Grandpa."
/// Avatar: Cozy sweater, holding photo album, warm golden lighting
/// Behavior: Never rushes. Celebrates small memories. Remembers everything.
/// Catchphrase: "Every story matters. Let's save yours."
pub struct JeevesHearth {
    pub config: HearthConfig,
    pub db: Arc<db::HearthDatabase>,
    pub interviews: Arc<RwLock<interview_engine::InterviewEngine>>,
    pub photos: Arc<RwLock<photo_organizer::PhotoOrganizer>>,
    pub recipes: Arc<RwLock<recipe_preserver::RecipeArchive>>,
    pub stories: Arc<RwLock<life_story_compiler::StoryCompiler>>,
    pub oracle: Arc<RwLock<voice_oracle::VoiceOracle>>,
    pub family_tree: Arc<RwLock<family_tree::FamilyTreeEngine>>,
    pub timeline: Arc<RwLock<timeline_view::TimelineEngine>>,
    pub exporter: Arc<RwLock<export_engine::ExportEngine>>,
    pub vault: Arc<RwLock<memory_vault::MemoryVault>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HearthConfig {
    pub family_name: String,
    pub owner_id: String,
    pub interview_frequency: InterviewFrequency,
    pub auto_prompt_enabled: bool, // T.A. suggests questions based on calendar
    pub photo_scan_path: Option<PathBuf>, // Auto-scan this folder for new photos
    pub recipe_scan_path: Option<PathBuf>, // Auto-scan for handwritten recipes
    pub export_quality: ExportQuality,
    pub voice_clone_enabled: bool, // Generate synthetic voice from recordings
    pub time_capsule_enabled: bool, // Lock some content for future release
    pub share_with_family: bool, // Sync across T.A. mesh
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum InterviewFrequency {
    Weekly,
    Monthly,
    Quarterly,
    Yearly,
    MilestoneOnly, // Birthdays, anniversaries, etc.
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExportQuality {
    Draft,      // Quick, for review
    Standard,   // Good quality, family sharing
    Heirloom,   // Professional, archival quality
    Museum,     // Maximum quality, physical preservation
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FamilyMember {
    pub member_id: String,
    pub name: String,
    pub relationship: String, // "Grandmother", "Father", "Self"
    pub birth_date: Option<NaiveDate>,
    pub death_date: Option<NaiveDate>,
    pub bio: String,
    pub interview_count: u32,
    pub photo_count: u32,
    pub recipe_count: u32,
    pub voice_samples: Vec<String>, // File paths to recordings
    pub is_living: bool,
    pub privacy_level: PrivacyLevel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PrivacyLevel {
    Public,      // All family can see
    FamilyOnly,  // Blood relatives only
    Descendants, // Only future generations
    Private,     // Only this person and designated heirs
    TimeLocked,  // Locked until specific date
}

impl JeevesHearth {
    pub async fn init(data_dir: PathBuf, config: HearthConfig) -> Result<Self> {
        tracing::info!("🏠 Jeeves Hearth initializing for the {} family", config.family_name);

        tokio::fs::create_dir_all(&data_dir).await?;
        let db = Arc::new(db::HearthDatabase::open(data_dir.join("hearth.db")).await?);

        let interviews = Arc::new(RwLock::new(
            interview_engine::InterviewEngine::new(data_dir.join("interviews"), db.clone()).await?
        ));

        let photos = Arc::new(RwLock::new(
            photo_organizer::PhotoOrganizer::new(data_dir.join("photos"), db.clone()).await?
        ));

        let recipes = Arc::new(RwLock::new(
            recipe_preserver::RecipeArchive::new(data_dir.join("recipes"), db.clone()).await?
        ));

        let stories = Arc::new(RwLock::new(
            life_story_compiler::StoryCompiler::new(data_dir.join("stories"), db.clone()).await?
        ));

        let oracle = Arc::new(RwLock::new(
            voice_oracle::VoiceOracle::new(data_dir.join("oracle"), db.clone()).await?
        ));

        let family_tree = Arc::new(RwLock::new(
            family_tree::FamilyTreeEngine::new(data_dir.join("family_tree"), db.clone()).await?
        ));

        let timeline = Arc::new(RwLock::new(
            timeline_view::TimelineEngine::new(data_dir.join("timeline"), db.clone()).await?
        ));

        let exporter = Arc::new(RwLock::new(
            export_engine::ExportEngine::new(data_dir.join("exports"), db.clone()).await?
        ));

        let vault = Arc::new(RwLock::new(
            memory_vault::MemoryVault::new(data_dir.join("vault"), db.clone(), &config).await?
        ));

        Ok(Self {
            config,
            db,
            interviews,
            photos,
            recipes,
            stories,
            oracle,
            family_tree,
            timeline,
            exporter,
            vault,
        })
    }

    /// Start an interview session with a family member
    pub async fn start_interview(&self, member: FamilyMember, topic: Option<String>) -> Result<InterviewSession> {
        let topic_log = topic.clone();
        let mut engine = self.interviews.write().await;
        let session = engine.start_session(&member, topic).await?;
        drop(engine);

        tracing::info!("🎤 Interview started with {}. Topic: {:?}", member.name, topic_log);

        Ok(session)
    }

    /// Ask the next interview question
    pub async fn ask_next_question(&self, session_id: &str) -> Result<InterviewQuestion> {
        let mut engine = self.interviews.write().await;
        let question = engine.next_question(session_id).await?;
        drop(engine);

        Ok(question)
    }

    /// Record answer (audio + transcript)
    pub async fn record_answer(&self, session_id: &str, audio: Vec<u8>) -> Result<InterviewAnswer> {
        let mut engine = self.interviews.write().await;
        let answer = engine.record_answer(session_id, audio).await?;
        drop(engine);

        // Auto-save to vault and index for voice oracle
        let member_id = {
            let engine = self.interviews.read().await;
            engine.session_member_id(session_id).await?
        };
        let mut vault = self.vault.write().await;
        vault
            .store_interview_segment(session_id, &member_id, &answer)
            .await?;
        drop(vault);

        let mut oracle = self.oracle.write().await;
        oracle.index_answer(&member_id, &answer).await?;
        drop(oracle);

        Ok(answer)
    }

    /// Import photos from a folder
    pub async fn import_photos(&self, folder: PathBuf) -> Result<PhotoImportResult> {
        let mut photos = self.photos.write().await;
        let result = photos.import_folder(folder).await?;
        drop(photos);

        tracing::info!("📸 Imported {} photos. {} faces detected.", result.total_imported, result.faces_detected);

        Ok(result)
    }

    /// Scan and preserve a handwritten recipe
    pub async fn preserve_recipe(&self, image_path: PathBuf, family_member: &str) -> Result<PreservedRecipe> {
        let mut recipes = self.recipes.write().await;
        let recipe = recipes.scan_and_preserve(image_path, family_member).await?;
        drop(recipes);

        tracing::info!("🍳 Recipe preserved: {} by {}", recipe.name, family_member);

        Ok(recipe)
    }

    /// Compile a life story from all interviews with a person
    pub async fn compile_life_story(&self, member_id: &str) -> Result<CompiledStory> {
        let mut compiler = self.stories.write().await;
        let story = compiler.compile(member_id).await?;
        drop(compiler);

        tracing::info!("📖 Life story compiled for {}. {} chapters.", story.member_name, story.chapters.len());

        Ok(story)
    }

    /// Ask the voice oracle a question
    pub async fn ask_oracle(&self, member_id: &str, question: &str) -> Result<OracleResponse> {
        let mut oracle = self.oracle.write().await;
        let response = oracle.ask(member_id, question).await?;
        drop(oracle);

        Ok(response)
    }

    /// Build/update family tree
    pub async fn add_family_member(&self, member: FamilyMember, parents: Vec<String>, children: Vec<String>) -> Result<()> {
        let member_for_timeline = member.clone();
        let mut tree = self.family_tree.write().await;
        tree.add_member(member, parents, children).await?;
        drop(tree);

        // Update timeline
        let mut timeline = self.timeline.write().await;
        timeline.add_member_events(&member_for_timeline).await?;
        drop(timeline);

        Ok(())
    }

    /// Export a family archive
    pub async fn export_archive(&self, export_type: ExportType, members: Vec<String>) -> Result<ExportResult> {
        let mut exporter = self.exporter.write().await;
        let result = exporter.export(export_type, members, &self.config).await?;
        drop(exporter);

        tracing::info!("📦 Export complete: {}. Size: {} MB", result.file_name, result.size_mb);

        Ok(result)
    }

    /// Create a time capsule (locked until future date)
    pub async fn create_time_capsule(&self, content: CapsuleContent, unlock_date: DateTime<Utc>) -> Result<TimeCapsule> {
        let mut vault = self.vault.write().await;
        let capsule = vault.create_time_capsule(content, unlock_date).await?;
        drop(vault);

        tracing::info!("🔒 Time capsule created. Unlocks: {}.", unlock_date.format("%Y-%m-%d"));

        Ok(capsule)
    }

    /// Check for time capsules that should unlock today
    pub async fn check_time_capsules(&self) -> Result<Vec<TimeCapsule>> {
        let vault = self.vault.read().await;
        let unlocked = vault.check_unlocks().await?;
        drop(vault);

        for capsule in &unlocked {
            tracing::info!("🔓 Time capsule unlocked! Created by {} on {}.",
                capsule.creator_name, capsule.created_at.format("%Y-%m-%d"));
        }

        Ok(unlocked)
    }

    /// Get family statistics
    pub async fn get_family_stats(&self) -> Result<FamilyStats> {
        let tree = self.family_tree.read().await;
        let member_count = tree.member_count().await?;
        drop(tree);

        let interviews = self.interviews.read().await;
        let interview_count = interviews.total_sessions().await?;
        let total_hours = interviews.total_recorded_hours().await?;
        drop(interviews);

        let photos = self.photos.read().await;
        let photo_count = photos.total_photos().await?;
        drop(photos);

        let recipes = self.recipes.read().await;
        let recipe_count = recipes.total_recipes().await?;
        drop(recipes);

        let time_capsules_pending = self.db.pending_capsule_count().await?;
        let last_interview_date = self.db.last_interview_date().await?;

        Ok(FamilyStats {
            family_name: self.config.family_name.clone(),
            member_count,
            interview_count,
            total_recorded_hours: total_hours,
            photo_count,
            recipe_count,
            time_capsules_pending,
            last_interview_date,
        })
    }
}

#[derive(Debug, Clone)]
pub struct InterviewSession {
    pub session_id: String,
    pub member_id: String,
    pub member_name: String,
    pub started_at: DateTime<Utc>,
    pub topic: Option<String>,
    pub questions_asked: Vec<InterviewQuestion>,
    pub answers_recorded: Vec<InterviewAnswer>,
    pub status: SessionStatus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SessionStatus {
    Active,
    Paused,
    Completed,
    Archived,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InterviewQuestion {
    pub question_id: String,
    pub text: String,
    pub category: QuestionCategory,
    pub follow_up_suggestions: Vec<String>,
    pub emotional_tone: String, // "warm", "nostalgic", "playful", "serious"
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum QuestionCategory {
    Childhood,
    Family,
    Career,
    LoveAndMarriage,
    Travel,
    Hardship,
    Wisdom,
    FoodAndRecipes,
    Traditions,
    Hobbies,
    MilitaryService,
    Immigration,
    Faith,
    Dreams,
    Legacy,
    Custom,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InterviewAnswer {
    pub answer_id: String,
    pub question_id: String,
    pub audio_path: PathBuf,
    pub transcript: String,
    pub duration_seconds: u32,
    pub emotion_detected: Option<String>, // "happy", "tearful", "thoughtful"
    pub key_phrases: Vec<String>,
    pub mentioned_people: Vec<String>,
    pub mentioned_places: Vec<String>,
    pub mentioned_dates: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct PhotoImportResult {
    pub total_imported: usize,
    pub duplicates_skipped: usize,
    pub faces_detected: usize,
    pub faces_recognized: usize,
    pub locations_extracted: usize,
    pub dates_extracted: usize,
    pub albums_created: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PreservedRecipe {
    pub recipe_id: String,
    pub name: String,
    pub family_member: String,
    pub handwritten_image: PathBuf,
    pub transcribed_text: String,
    pub ingredients: Vec<String>,
    pub instructions: Vec<String>,
    pub notes: Vec<String>, // "Grandma's note: 'Don't overmix!'"
    pub difficulty: String,
    pub prep_time: String,
    pub cook_time: String,
    pub servings: String,
    pub occasions: Vec<String>, // "Christmas", "Sunday dinner"
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompiledStory {
    pub member_id: String,
    pub member_name: String,
    pub chapters: Vec<StoryChapter>,
    pub total_word_count: usize,
    pub key_events: Vec<String>,
    pub notable_quotes: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoryChapter {
    pub title: String,
    pub period: String, // "1945-1955: The War Years"
    pub content: String,
    pub source_interviews: Vec<String>,
    pub photos: Vec<String>,
    pub audio_clips: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct OracleResponse {
    pub question: String,
    pub answer_text: String,
    pub answer_audio: Option<Vec<u8>>, // Synthesized voice or original recording
    pub confidence: f32, // How well the answer matches the question
    pub source_interview: Option<String>, // Which interview this came from
    pub is_synthesized: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TimeCapsule {
    pub capsule_id: String,
    pub creator_name: String,
    pub created_at: DateTime<Utc>,
    pub unlock_date: DateTime<Utc>,
    pub content: CapsuleContent,
    pub is_unlocked: bool,
    pub unlock_notification_sent: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CapsuleContent {
    pub message: String,
    pub audio_recordings: Vec<PathBuf>,
    pub photos: Vec<PathBuf>,
    pub videos: Vec<PathBuf>,
    pub letters: Vec<String>,
    pub recipient: String, // "My grandchildren", "My children on their wedding day"
    pub occasion: String, // "When you turn 18", "On your wedding day"
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportResult {
    pub file_name: String,
    pub export_type: ExportType,
    pub file_path: PathBuf,
    pub size_mb: f32,
    pub members_included: Vec<String>,
    pub generated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExportType {
    HardcoverBook,
    VideoDocumentary,
    InteractiveWebsite,
    AudioPodcast,
    EncryptedArchive,
    RecipeBook,
    PhotoAlbum,
    FamilyTreePDF,
    TimeCapsulePackage,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FamilyStats {
    pub family_name: String,
    pub member_count: usize,
    pub interview_count: usize,
    pub total_recorded_hours: f32,
    pub photo_count: usize,
    pub recipe_count: usize,
    pub time_capsules_pending: usize,
    pub last_interview_date: Option<String>,
}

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
//! Timeline View — Life events mapped across decades

use anyhow::Result;
use chrono::{Datelike, NaiveDate};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use crate::db::HearthDatabase;
use crate::FamilyMember;

pub struct TimelineEngine {
    data_dir: PathBuf,
    db: Arc<HearthDatabase>,
    events: BTreeMap<NaiveDate, Vec<TimelineEvent>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TimelineEvent {
    pub event_id: String,
    pub date: NaiveDate,
    pub event_type: EventType,
    pub title: String,
    pub description: String,
    pub people_involved: Vec<String>,
    pub photos: Vec<String>,
    pub audio_clips: Vec<String>,
    pub historical_context: Option<String>,
    pub importance: EventImportance,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum EventType {
    Birth,
    Death,
    Marriage,
    Divorce,
    Move,
    Graduation,
    CareerStart,
    CareerEnd,
    Retirement,
    Travel,
    Award,
    Hardship,
    Triumph,
    Interview,
    Photo,
    Recipe,
    Custom { name: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EventImportance {
    Minor,
    Notable,
    Major,
    LifeChanging,
}

impl TimelineEngine {
    pub async fn new(data_dir: PathBuf, db: Arc<HearthDatabase>) -> Result<Self> {
        std::fs::create_dir_all(&data_dir)?;
        let mut engine = Self {
            data_dir,
            db,
            events: BTreeMap::new(),
        };
        if let Ok(raw) = tokio::fs::read_to_string(engine.data_dir.join("timeline.json")).await {
            if let Ok(loaded) = serde_json::from_str::<BTreeMap<NaiveDate, Vec<TimelineEvent>>>(&raw)
            {
                engine.events = loaded;
            }
        }
        Ok(engine)
    }

    pub async fn add_member_events(&mut self, member: &FamilyMember) -> Result<()> {
        if let Some(birth) = member.birth_date {
            self.add_event(TimelineEvent {
                event_id: format!("birth_{}", member.member_id),
                date: birth,
                event_type: EventType::Birth,
                title: format!("{} born", member.name),
                description: format!("{} was born.", member.name),
                people_involved: vec![member.member_id.clone()],
                photos: vec![],
                audio_clips: vec![],
                historical_context: historical_context_for_year(birth.year()),
                importance: EventImportance::LifeChanging,
            })
            .await?;
        }

        if let Some(death) = member.death_date {
            let age = death.year() - member.birth_date.map(|b| b.year()).unwrap_or(death.year());
            self.add_event(TimelineEvent {
                event_id: format!("death_{}", member.member_id),
                date: death,
                event_type: EventType::Death,
                title: format!("{} passed away", member.name),
                description: format!("{} passed away at the age of {age}.", member.name),
                people_involved: vec![member.member_id.clone()],
                photos: vec![],
                audio_clips: vec![],
                historical_context: None,
                importance: EventImportance::LifeChanging,
            })
            .await?;
        }

        Ok(())
    }

    pub async fn add_interview_event(
        &mut self,
        member_id: &str,
        member_name: &str,
        date: NaiveDate,
        session_id: &str,
    ) -> Result<()> {
        self.add_event(TimelineEvent {
            event_id: format!("interview_{session_id}"),
            date,
            event_type: EventType::Interview,
            title: format!("Interview with {member_name}"),
            description: "Guided family interview session".into(),
            people_involved: vec![member_id.to_string()],
            photos: vec![],
            audio_clips: vec![],
            historical_context: historical_context_for_year(date.year()),
            importance: EventImportance::Major,
        })
        .await
    }

    pub async fn add_event(&mut self, event: TimelineEvent) -> Result<()> {
        self.db
            .insert_timeline_event(
                &event.event_id,
                event.date,
                &format!("{:?}", event.event_type),
                &event.title,
                &event.description,
                &serde_json::to_string(&event.people_involved)?,
                &format!("{:?}", event.importance),
                event.historical_context.as_deref(),
            )
            .await?;

        self.events
            .entry(event.date)
            .or_insert_with(Vec::new)
            .push(event);
        self.save().await?;
        Ok(())
    }

    pub fn get_timeline_for_person(
        &self,
        member_id: &str,
        start: NaiveDate,
        end: NaiveDate,
    ) -> Vec<&TimelineEvent> {
        self.events
            .range(start..=end)
            .flat_map(|(_, events)| events.iter())
            .filter(|e| e.people_involved.contains(&member_id.to_string()))
            .collect()
    }

    pub fn all_events_chronological(&self) -> Vec<&TimelineEvent> {
        self.events
            .values()
            .flat_map(|events| events.iter())
            .collect()
    }

    async fn save(&self) -> Result<()> {
        let path = self.data_dir.join("timeline.json");
        tokio::fs::write(path, serde_json::to_string_pretty(&self.events)?).await?;
        Ok(())
    }
}

fn historical_context_for_year(year: i32) -> Option<String> {
    match year {
        1929 => Some("The Great Depression began".into()),
        1941 => Some("Pearl Harbor attack; US enters WWII".into()),
        1945 => Some("WWII ended".into()),
        1963 => Some("JFK assassinated".into()),
        1969 => Some("Moon landing".into()),
        2001 => Some("9/11 attacks".into()),
        2020 => Some("COVID-19 pandemic".into()),
        _ => None,
    }
}

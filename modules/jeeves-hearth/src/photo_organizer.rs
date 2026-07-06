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
//! Photo Organizer — Auto-tag and sort family photos

use anyhow::Result;
use chrono::{Datelike, NaiveDate, NaiveDateTime};
use serde::{Deserialize, Serialize};
use sha2::Digest;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::db::{HearthDatabase, PhotoRecord};

pub struct PhotoOrganizer {
    data_dir: PathBuf,
    db: Arc<HearthDatabase>,
    photos: HashMap<String, FamilyPhoto>,
    albums: HashMap<String, PhotoAlbum>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FamilyPhoto {
    pub photo_id: String,
    pub file_path: PathBuf,
    pub thumbnail_path: PathBuf,
    pub date_taken: Option<NaiveDateTime>,
    pub location: Option<String>,
    pub people: Vec<String>,
    pub tags: Vec<String>,
    pub album_ids: Vec<String>,
    pub description: Option<String>,
    pub related_interviews: Vec<String>,
    pub is_favorite: bool,
    pub is_time_capsule: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PhotoAlbum {
    pub album_id: String,
    pub name: String,
    pub description: String,
    pub cover_photo: Option<String>,
    pub photo_ids: Vec<String>,
    pub created_by: String,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub auto_generated: bool,
}

impl PhotoOrganizer {
    pub async fn new(data_dir: PathBuf, db: Arc<HearthDatabase>) -> Result<Self> {
        std::fs::create_dir_all(&data_dir)?;
        let mut organizer = Self {
            data_dir,
            db,
            photos: HashMap::new(),
            albums: HashMap::new(),
        };
        organizer.load_from_db().await?;
        Ok(organizer)
    }

    async fn load_from_db(&mut self) -> Result<()> {
        for record in self.db.list_photos().await? {
            self.photos.insert(
                record.photo_id.clone(),
                FamilyPhoto {
                    photo_id: record.photo_id,
                    file_path: record.file_path.clone(),
                    thumbnail_path: record.file_path,
                    date_taken: record.date_taken,
                    location: record.location,
                    people: vec![],
                    tags: record.tags,
                    album_ids: record.album_ids,
                    description: record.description,
                    related_interviews: vec![],
                    is_favorite: false,
                    is_time_capsule: false,
                },
            );
        }
        Ok(())
    }

    pub async fn import_folder(&mut self, folder: PathBuf) -> Result<crate::PhotoImportResult> {
        let mut imported = 0;
        let mut duplicates = 0;
        let mut locations = 0;
        let mut dates = 0;

        self.scan_directory(&folder, &mut imported, &mut duplicates, &mut locations, &mut dates)
            .await?;

        let albums_created = self.auto_create_albums().await?;

        Ok(crate::PhotoImportResult {
            total_imported: imported,
            duplicates_skipped: duplicates,
            faces_detected: 0,
            faces_recognized: 0,
            locations_extracted: locations,
            dates_extracted: dates,
            albums_created,
        })
    }

    async fn scan_directory(
        &mut self,
        folder: &Path,
        imported: &mut usize,
        duplicates: &mut usize,
        locations: &mut usize,
        dates: &mut usize,
    ) -> Result<()> {
        let mut entries = tokio::fs::read_dir(folder).await?;
        while let Some(entry) = entries.next_entry().await? {
            let path = entry.path();
            if path.is_dir() {
                Box::pin(self.scan_directory(&path, imported, duplicates, locations, dates)).await?;
                continue;
            }

            if !is_image(&path) {
                continue;
            }

            let photo = self.process_photo(path).await?;
            if self.photos.contains_key(&photo.photo_id) {
                *duplicates += 1;
            } else {
                self.persist_photo(&photo).await?;
                if photo.location.is_some() {
                    *locations += 1;
                }
                if photo.date_taken.is_some() {
                    *dates += 1;
                }
                self.photos.insert(photo.photo_id.clone(), photo);
                *imported += 1;
            }
        }
        Ok(())
    }

    async fn process_photo(&self, path: PathBuf) -> Result<FamilyPhoto> {
        let photo_id = format!("{:x}", sha2::Sha256::digest(path.to_string_lossy().as_bytes()));
        let date_taken = parse_date_from_path(&path);
        let location = parse_location_from_path(&path);
        let mut tags = Vec::new();

        #[cfg(feature = "exif-metadata")]
        {
            if let Some(exif_meta) = extract_exif(&path)? {
                if date_taken.is_none() {
                    date_taken = exif_meta.date_taken;
                }
                if location.is_none() {
                    location = exif_meta.location;
                }
                tags.extend(exif_meta.tags);
            }
        }

        if date_taken.is_some() {
            tags.push("dated".into());
        }

        Ok(FamilyPhoto {
            photo_id,
            file_path: path.clone(),
            thumbnail_path: path.clone(),
            date_taken,
            location,
            people: vec![],
            tags,
            album_ids: vec![],
            description: path.file_name().and_then(|n| n.to_str()).map(str::to_string),
            related_interviews: vec![],
            is_favorite: false,
            is_time_capsule: false,
        })
    }

    async fn persist_photo(&self, photo: &FamilyPhoto) -> Result<()> {
        self.db
            .insert_photo(&PhotoRecord {
                photo_id: photo.photo_id.clone(),
                file_path: photo.file_path.clone(),
                date_taken: photo.date_taken,
                location: photo.location.clone(),
                tags: photo.tags.clone(),
                album_ids: photo.album_ids.clone(),
                description: photo.description.clone(),
            })
            .await
    }

    async fn auto_create_albums(&mut self) -> Result<Vec<String>> {
        let mut by_month: HashMap<String, Vec<String>> = HashMap::new();

        for photo in self.photos.values() {
            if let Some(dt) = photo.date_taken {
                let key = format!("{}-{:02}", dt.year(), dt.month());
                by_month
                    .entry(key)
                    .or_default()
                    .push(photo.photo_id.clone());
            }
        }

        let mut created = Vec::new();
        for (month_key, photo_ids) in by_month {
            if photo_ids.len() < 2 {
                continue;
            }
            let album_id = format!("album_{month_key}");
            if self.albums.contains_key(&album_id) {
                continue;
            }
            let name = format!("Photos from {month_key}");
            self.albums.insert(
                album_id.clone(),
                PhotoAlbum {
                    album_id: album_id.clone(),
                    name: name.clone(),
                    description: "Auto-generated from photo dates".into(),
                    cover_photo: photo_ids.first().cloned(),
                    photo_ids: photo_ids.clone(),
                    created_by: "Jeeves Hearth".into(),
                    created_at: chrono::Utc::now(),
                    auto_generated: true,
                },
            );
            created.push(name);
        }

        Ok(created)
    }

    pub async fn total_photos(&self) -> Result<usize> {
        Ok(self.photos.len())
    }
}

fn is_image(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|e| matches!(e.to_lowercase().as_str(), "jpg" | "jpeg" | "png" | "tiff" | "webp"))
        .unwrap_or(false)
}

fn parse_date_from_path(path: &Path) -> Option<NaiveDateTime> {
    let haystack = path.to_string_lossy();

    for segment in path.components().flat_map(|c| c.as_os_str().to_str()) {
        if let Some(date) = parse_date_token(segment) {
            return Some(date.and_hms_opt(12, 0, 0)?);
        }
    }

    for token in haystack.split(|c: char| !c.is_ascii_digit()) {
        if let Some(date) = parse_date_token(token) {
            return Some(date.and_hms_opt(12, 0, 0)?);
        }
    }

    None
}

fn parse_date_token(token: &str) -> Option<NaiveDate> {
    if token.len() == 8 && token.chars().all(|c| c.is_ascii_digit()) {
        let year: i32 = token[0..4].parse().ok()?;
        let month: u32 = token[4..6].parse().ok()?;
        let day: u32 = token[6..8].parse().ok()?;
        return NaiveDate::from_ymd_opt(year, month, day);
    }

    if token.len() == 10 && token.as_bytes()[4] == b'-' && token.as_bytes()[7] == b'-' {
        return NaiveDate::parse_from_str(token, "%Y-%m-%d").ok();
    }

    None
}

fn parse_location_from_path(path: &Path) -> Option<String> {
    let parts: Vec<_> = path
        .components()
        .filter_map(|c| c.as_os_str().to_str().map(str::to_string))
        .collect();

    for (idx, part) in parts.iter().enumerate() {
        let lower = part.to_lowercase();
        if matches!(
            lower.as_str(),
            "vacation" | "trip" | "travel" | "holiday" | "visit"
        ) {
            return parts.get(idx + 1).cloned().or_else(|| Some(part.clone()));
        }
    }

    None
}

#[cfg(feature = "exif-metadata")]
struct ExifMeta {
    date_taken: Option<NaiveDateTime>,
    location: Option<String>,
    tags: Vec<String>,
}

#[cfg(feature = "exif-metadata")]
fn extract_exif(path: &Path) -> Result<Option<ExifMeta>> {
    use exif::{In, Reader, Tag, Value};

    let file = std::fs::File::open(path)?;
    let mut bufreader = std::io::BufReader::new(&file);
    let exif = match Reader::new().read_from_container(&mut bufreader) {
        Ok(exif) => exif,
        Err(_) => return Ok(None),
    };

    let mut date_taken = None;
    if let Some(field) = exif.get_field(Tag::DateTimeOriginal, In::PRIMARY) {
        if let Value::Ascii(ref vec) = field.value {
            if let Some(bytes) = vec.first() {
                let raw = String::from_utf8_lossy(bytes).trim_end_matches('\0').to_string();
                if let Ok(dt) = chrono::NaiveDateTime::parse_from_str(&raw, "%Y:%m:%d %H:%M:%S") {
                    date_taken = Some(dt);
                }
            }
        }
    }

    let mut location = None;
    if let (Some(lat), Some(lon)) = (
        exif.get_field(Tag::GPSLatitude, In::PRIMARY),
        exif.get_field(Tag::GPSLongitude, In::PRIMARY),
    ) {
        location = Some(format!("GPS {lat:?}, {lon:?}"));
    }

    Ok(Some(ExifMeta {
        date_taken,
        location,
        tags: vec!["exif".into()],
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_yyyymmdd_from_filename() {
        let path = PathBuf::from("/photos/IMG_20240315_120000.jpg");
        let dt = parse_date_from_path(&path).unwrap();
        assert_eq!(dt.date(), NaiveDate::from_ymd_opt(2024, 3, 15).unwrap());
    }
}

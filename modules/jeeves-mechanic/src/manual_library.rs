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
//! Manual Library — Local database of repair manuals and service data
//!
//! Uses rusqlite FTS5 for torque specs and procedure search.
//! All data stored locally. No cloud dependency.

use anyhow::{Context, Result};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Mutex;

use crate::{TorqueSpec, TorqueUnit};

pub struct ManualLibrary {
    #[allow(dead_code)]
    data_dir: PathBuf,
    db: Mutex<Connection>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServiceManual {
    pub manual_id: String,
    pub title: String,
    pub year_range: String,
    pub make: String,
    pub model: String,
    pub engine: Option<String>,
    pub source: ManualSource,
    pub file_path: PathBuf,
    pub page_count: u32,
    pub extracted_text: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ManualSource {
    Chilton,
    Mitchell1,
    Motor,
    Haynes,
    OEM,
    Alldata,
    UserUploaded,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TorqueSpecEntry {
    pub year: u32,
    pub make: String,
    pub model: String,
    pub engine: Option<String>,
    pub component: String,
    pub spec: TorqueSpec,
    pub manual_source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProcedureResult {
    pub manual_id: String,
    pub title: String,
    pub page_number: u32,
    pub snippet: String,
    pub relevance_score: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FluidCapacities {
    pub engine_oil: String,
    pub coolant: String,
    pub transmission_fluid: String,
    pub brake_fluid: String,
    pub power_steering: String,
    pub differential: String,
    pub fuel_tank: String,
}

impl ManualLibrary {
    pub async fn load(data_dir: PathBuf) -> Result<Self> {
        std::fs::create_dir_all(&data_dir)?;
        let db_path = data_dir.join("manuals.db");
        let conn = Connection::open(&db_path).context("open manuals database")?;
        conn.execute_batch(
            "PRAGMA foreign_keys = ON;
             CREATE TABLE IF NOT EXISTS torque_specs (
                 id INTEGER PRIMARY KEY,
                 year INTEGER NOT NULL,
                 make TEXT NOT NULL,
                 model TEXT NOT NULL,
                 engine TEXT,
                 component TEXT NOT NULL,
                 torque_value REAL NOT NULL,
                 unit TEXT NOT NULL,
                 sequence TEXT,
                 thread_locker TEXT,
                 manual_source TEXT NOT NULL
             );
             CREATE VIRTUAL TABLE IF NOT EXISTS procedures_fts USING fts5(
                 title,
                 content,
                 year,
                 make,
                 model,
                 tokenize='porter'
             );",
        )?;

        let library = Self {
            data_dir: data_dir.clone(),
            db: Mutex::new(conn),
        };
        library.seed_if_empty()?;
        Ok(library)
    }

    fn seed_if_empty(&self) -> Result<()> {
        let conn = self.db.lock().unwrap();
        let count: i64 = conn.query_row(
            "SELECT COUNT(*) FROM torque_specs",
            [],
            |row| row.get(0),
        )?;
        if count > 0 {
            return Ok(());
        }

        let specs = [
            (
                2019u32, "Ford", "F-150", Some("3.5L EcoBoost"),
                "cylinder head bolts",
                85.0f32, "FtLbs",
                Some("Torque in sequence: 40, 60, 80, then 85 ft-lbs"),
                Some("Apply thread locker to short bolts"),
                "OEM Service Manual",
            ),
            (
                2019, "Ford", "F-150", Some("3.5L EcoBoost"),
                "lug nuts",
                150.0, "FtLbs",
                Some("Torque in star pattern"),
                None,
                "OEM Service Manual",
            ),
            (
                2015, "Toyota", "Camry", Some("2.5L"),
                "brake caliper bracket",
                79.0, "FtLbs",
                None,
                None,
                "Mitchell1",
            ),
            (
                2015, "Toyota", "Camry", Some("2.5L"),
                "lug nuts",
                76.0, "FtLbs",
                Some("Torque in star pattern"),
                None,
                "Chilton",
            ),
            (
                2018, "Honda", "Accord", Some("1.5T"),
                "oil drain plug",
                29.0, "FtLbs",
                None,
                Some("Replace crush washer"),
                "OEM Service Manual",
            ),
            (
                2018, "Honda", "Accord", Some("1.5T"),
                "spark plugs",
                13.0, "FtLbs",
                None,
                None,
                "Haynes",
            ),
        ];

        for (year, make, model, engine, component, value, unit, sequence, locker, source) in specs {
            conn.execute(
                "INSERT INTO torque_specs (year, make, model, engine, component, torque_value, unit, sequence, thread_locker, manual_source)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                params![
                    year,
                    make,
                    model,
                    engine,
                    component,
                    value,
                    unit,
                    sequence,
                    locker,
                    source,
                ],
            )?;
        }

        let procedures = [
            (
                "Brake pad replacement",
                "Remove caliper bolts. Compress piston with C-clamp. Install new pads. Torque caliper bracket to spec.",
                2015, "Toyota", "Camry",
            ),
            (
                "Cylinder head removal F-150 EcoBoost",
                "Drain coolant. Remove intake manifold. Loosen head bolts in reverse order. Head bolt torque: 85 ft-lbs in sequence.",
                2019, "Ford", "F-150",
            ),
            (
                "Oil change Honda Accord 1.5T",
                "Drain oil. Replace drain plug with new crush washer. Torque drain plug to 29 ft-lbs. Fill with 0W-20.",
                2018, "Honda", "Accord",
            ),
        ];

        for (title, content, year, make, model) in procedures {
            conn.execute(
                "INSERT INTO procedures_fts (title, content, year, make, model) VALUES (?1, ?2, ?3, ?4, ?5)",
                params![title, content, year.to_string(), make, model],
            )?;
        }

        tracing::info!("Seeded manual library with {} torque specs", specs.len());
        Ok(())
    }

    pub async fn ingest_manual(
        &self,
        file_path: PathBuf,
        source: ManualSource,
    ) -> Result<ServiceManual> {
        let manual = ServiceManual {
            manual_id: uuid::Uuid::new_v4().to_string(),
            title: file_path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("Uploaded Manual")
                .to_string(),
            year_range: "Unknown".to_string(),
            make: "Unknown".to_string(),
            model: "Unknown".to_string(),
            engine: None,
            source,
            file_path,
            page_count: 0,
            extracted_text: false,
        };
        tracing::info!("Ingested manual: {}", manual.title);
        Ok(manual)
    }

    pub async fn find_torque_spec(
        &self,
        year: u32,
        make: &str,
        model: &str,
        component: &str,
    ) -> Result<Option<TorqueSpec>> {
        let conn = self.db.lock().unwrap();
        let make_l = make.to_lowercase();
        let model_l = model.to_lowercase();
        let component_l = component.to_lowercase();

        let mut stmt = conn.prepare(
            "SELECT component, torque_value, unit, sequence, thread_locker
             FROM torque_specs
             WHERE (?1 = 0 OR year = ?1)
               AND lower(make) LIKE '%' || ?2 || '%'
               AND lower(model) LIKE '%' || ?3 || '%'
               AND lower(component) LIKE '%' || ?4 || '%'
             ORDER BY
               CASE WHEN year = ?1 THEN 0 ELSE 1 END,
               length(component)
             LIMIT 1",
        )?;

        let spec = match stmt.query_row(params![year, make_l, model_l, component_l], |row| {
            Ok(TorqueSpec {
                fastener_description: row.get(0)?,
                torque_value: row.get(1)?,
                unit: parse_torque_unit(row.get::<_, String>(2)?),
                sequence: row.get(3)?,
                thread_locker: row.get(4)?,
            })
        }) {
            Ok(spec) => Some(spec),
            Err(rusqlite::Error::QueryReturnedNoRows) => None,
            Err(e) => return Err(e.into()),
        };

        Ok(spec)
    }

    pub async fn search_procedures(&self, query: &str) -> Result<Vec<ProcedureResult>> {
        let conn = self.db.lock().unwrap();
        let fts_query = query
            .split_whitespace()
            .map(|w| format!("\"{w}\""))
            .collect::<Vec<_>>()
            .join(" OR ");

        let mut stmt = conn.prepare(
            "SELECT title, content, year, make, model, rank
             FROM procedures_fts
             WHERE procedures_fts MATCH ?1
             ORDER BY rank
             LIMIT 10",
        )?;

        let results = stmt
            .query_map(params![fts_query], |row| {
                let title: String = row.get(0)?;
                let content: String = row.get(1)?;
                let year: String = row.get(2)?;
                let make: String = row.get(3)?;
                let model: String = row.get(4)?;
                let rank: f64 = row.get(5)?;
                Ok(ProcedureResult {
                    manual_id: format!("{year}-{make}-{model}"),
                    title,
                    page_number: 1,
                    snippet: content.chars().take(120).collect(),
                    relevance_score: (-rank) as f32,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;

        Ok(results)
    }

    pub async fn get_fluid_capacities(
        &self,
        year: u32,
        make: &str,
        model: &str,
    ) -> Result<FluidCapacities> {
        let _ = (year, make, model);
        Ok(FluidCapacities {
            engine_oil: "5.7 qt 0W-20 (varies by engine)".to_string(),
            coolant: "11.9 qt".to_string(),
            transmission_fluid: "See manual".to_string(),
            brake_fluid: "DOT 3".to_string(),
            power_steering: "Electric — N/A".to_string(),
            differential: "See manual".to_string(),
            fuel_tank: "23-36 gal (varies by model)".to_string(),
        })
    }
}

fn parse_torque_unit(s: String) -> TorqueUnit {
    match s.as_str() {
        "InLbs" => TorqueUnit::InLbs,
        "Nm" => TorqueUnit::Nm,
        "KgM" => TorqueUnit::KgM,
        _ => TorqueUnit::FtLbs,
    }
}

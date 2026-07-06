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
//! Parts Lookup — Local parts catalog with FTS search

use anyhow::{Context, Result};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;

pub struct PartsEngine {
    #[allow(dead_code)]
    data_dir: PathBuf,
    db: Mutex<Connection>,
    #[allow(dead_code)]
    suppliers: Vec<crate::PartsSupplier>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PartRecord {
    pub part_number: String,
    pub description: String,
    pub category: PartCategory,
    pub oem_number: Option<String>,
    pub aftermarket_numbers: Vec<String>,
    pub interchange_years: Vec<String>,
    pub interchange_models: Vec<String>,
    pub list_price: f32,
    pub cost_price: Option<f32>,
    pub suppliers: Vec<SupplierStock>,
    pub superseded_by: Option<String>,
    pub images: Vec<PathBuf>,
    pub specs: HashMap<String, String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PartCategory {
    Engine,
    Transmission,
    Brake,
    Suspension,
    Electrical,
    Body,
    Interior,
    HVAC,
    Exhaust,
    Fuel,
    Cooling,
    Accessory,
    Tool,
    Fluid,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SupplierStock {
    pub supplier_name: String,
    pub in_stock: bool,
    pub quantity_available: Option<u32>,
    pub price: f32,
    pub delivery_days: Option<u32>,
    pub last_updated: chrono::DateTime<chrono::Utc>,
}

impl PartsEngine {
    pub async fn new(data_dir: PathBuf, suppliers: &[crate::PartsSupplier]) -> Result<Self> {
        std::fs::create_dir_all(&data_dir)?;
        let db_path = data_dir.join("parts.db");
        let conn = Connection::open(&db_path).context("open parts database")?;
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS parts (
                 part_number TEXT PRIMARY KEY,
                 description TEXT NOT NULL,
                 category TEXT NOT NULL,
                 oem_number TEXT,
                 list_price REAL NOT NULL,
                 supplier_name TEXT NOT NULL,
                 in_stock INTEGER NOT NULL DEFAULT 1,
                 interchange TEXT
             );
             CREATE VIRTUAL TABLE IF NOT EXISTS parts_fts USING fts5(
                 part_number,
                 description,
                 interchange,
                 tokenize='porter'
             );",
        )?;

        let engine = Self {
            data_dir,
            db: Mutex::new(conn),
            suppliers: suppliers.to_vec(),
        };
        engine.seed_if_empty()?;
        Ok(engine)
    }

    fn seed_if_empty(&self) -> Result<()> {
        let conn = self.db.lock().unwrap();
        let count: i64 = conn.query_row("SELECT COUNT(*) FROM parts", [], |row| row.get(0))?;
        if count > 0 {
            return Ok(());
        }

        let parts = [
            (
                "D1210",
                "Front brake pads — ceramic",
                "Brake",
                Some("04465-06120"),
                89.99f32,
                "NAPA",
                "2015-2017 Toyota Camry",
            ),
            (
                "FL-500S",
                "Oil filter — Motorcraft",
                "Engine",
                Some("FL-500S"),
                12.49,
                "O'Reilly",
                "2019 Ford F-150 3.5L EcoBoost",
            ),
            (
                "15400-PLM-A02",
                "Oil filter — Honda OEM",
                "Engine",
                Some("15400-PLM-A02"),
                9.87,
                "Dealer",
                "2018-2020 Honda Accord 1.5T",
            ),
            (
                "SP-580",
                "Spark plug set — iridium",
                "Engine",
                Some("SP-580"),
                64.50,
                "AutoZone",
                "2019 Ford F-150 EcoBoost",
            ),
            (
                "BRK-4415",
                "Rear brake rotor",
                "Brake",
                None,
                54.00,
                "NAPA",
                "2015 Toyota Camry",
            ),
        ];

        for (pn, desc, cat, oem, price, supplier, interchange) in parts {
            conn.execute(
                "INSERT INTO parts (part_number, description, category, oem_number, list_price, supplier_name, in_stock, interchange)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, 1, ?7)",
                params![pn, desc, cat, oem, price, supplier, interchange],
            )?;
            conn.execute(
                "INSERT INTO parts_fts (part_number, description, interchange) VALUES (?1, ?2, ?3)",
                params![pn, desc, interchange],
            )?;
        }

        tracing::info!("Seeded parts catalog with {} parts", parts.len());
        Ok(())
    }

    pub async fn search(&self, query: &str) -> Result<Vec<crate::PartInfo>> {
        let conn = self.db.lock().unwrap();
        let query_lower = query.to_lowercase();

        let fts_query = query
            .split_whitespace()
            .map(|w| format!("\"{w}\""))
            .collect::<Vec<_>>()
            .join(" OR ");

        let mut results = Vec::new();

        if let Ok(mut stmt) = conn.prepare(
            "SELECT p.part_number, p.description, p.list_price, p.supplier_name, p.in_stock
             FROM parts_fts f
             JOIN parts p ON p.part_number = f.part_number
             WHERE parts_fts MATCH ?1
             ORDER BY rank
             LIMIT 10",
        ) {
            let fts_rows = stmt
                .query_map(params![fts_query], |row| {
                    Ok(crate::PartInfo {
                        part_number: row.get(0)?,
                        description: row.get(1)?,
                        list_price: row.get(2)?,
                        preferred_supplier: row.get(3)?,
                        in_stock: row.get::<_, i32>(4)? != 0,
                        alternate_parts: vec![],
                    })
                })?
                .collect::<Result<Vec<_>, _>>()?;
            results.extend(fts_rows);
        }

        if results.is_empty() {
            let mut stmt = conn.prepare(
                "SELECT part_number, description, list_price, supplier_name, in_stock
                 FROM parts
                 WHERE lower(description) LIKE '%' || ?1 || '%'
                    OR lower(part_number) LIKE '%' || ?1 || '%'
                    OR lower(interchange) LIKE '%' || ?1 || '%'
                 LIMIT 10",
            )?;
            results = stmt
                .query_map(params![query_lower], |row| {
                    Ok(crate::PartInfo {
                        part_number: row.get(0)?,
                        description: row.get(1)?,
                        list_price: row.get(2)?,
                        preferred_supplier: row.get(3)?,
                        in_stock: row.get::<_, i32>(4)? != 0,
                        alternate_parts: vec![],
                    })
                })?
                .collect::<Result<Vec<_>, _>>()?;
        }

        Ok(results)
    }

    pub async fn lookup_by_oem(&self, oem_number: &str) -> Result<Vec<PartRecord>> {
        let conn = self.db.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT part_number, description, category, oem_number, list_price, supplier_name, in_stock, interchange
             FROM parts WHERE oem_number = ?1",
        )?;
        let rows = stmt
            .query_map(params![oem_number], |row| row_to_part_record(row))?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub async fn get_interchange(&self, part_number: &str) -> Result<Vec<String>> {
        let conn = self.db.lock().unwrap();
        let interchange: Option<String> = match conn.query_row(
            "SELECT interchange FROM parts WHERE part_number = ?1",
            params![part_number],
            |row| row.get(0),
        ) {
            Ok(value) => Some(value),
            Err(rusqlite::Error::QueryReturnedNoRows) => None,
            Err(e) => return Err(e.into()),
        };
        Ok(interchange
            .map(|s| vec![s])
            .unwrap_or_default())
    }

}

fn row_to_part_record(row: &rusqlite::Row<'_>) -> Result<PartRecord, rusqlite::Error> {
    let category_str: String = row.get(2)?;
    let category = match category_str.as_str() {
        "Brake" => PartCategory::Brake,
        "Transmission" => PartCategory::Transmission,
        _ => PartCategory::Engine,
    };
    let interchange: String = row.get(7)?;
    Ok(PartRecord {
        part_number: row.get(0)?,
        description: row.get(1)?,
        category,
        oem_number: row.get(3)?,
        aftermarket_numbers: vec![],
        interchange_years: vec![interchange.clone()],
        interchange_models: vec![interchange],
        list_price: row.get(4)?,
        cost_price: None,
        suppliers: vec![SupplierStock {
            supplier_name: row.get(5)?,
            in_stock: row.get::<_, i32>(6)? != 0,
            quantity_available: Some(4),
            price: row.get(4)?,
            delivery_days: Some(0),
            last_updated: chrono::Utc::now(),
        }],
        superseded_by: None,
        images: vec![],
        specs: HashMap::new(),
    })
}

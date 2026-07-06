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
//! Customer History — Track every customer visit and vehicle

use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;

pub struct CustomerDatabase {
    data_dir: PathBuf,
    customers: HashMap<String, CustomerRecord>,
    plate_index: HashMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CustomerRecord {
    pub name: String,
    pub phone: Option<String>,
    pub email: Option<String>,
    pub address: Option<String>,
    pub license_plate: Option<String>,
    pub vehicles: Vec<VehicleHistory>,
    pub visits: Vec<VisitRecord>,
    pub total_lifetime_value: f32,
    pub first_visit: chrono::DateTime<chrono::Utc>,
    pub last_visit: chrono::DateTime<chrono::Utc>,
    pub preferred_contact: String,
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VehicleHistory {
    pub year: u32,
    pub make: String,
    pub model: String,
    pub vin: Option<String>,
    pub license_plate: Option<String>,
    pub mileage_at_last_visit: Option<u32>,
    pub jobs: Vec<JobRecord>,
    pub upcoming_maintenance: Vec<MaintenanceItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JobRecord {
    pub job_id: String,
    pub date: String,
    pub complaint: String,
    pub work_performed: String,
    pub parts_used: Vec<String>,
    pub total_cost: f32,
    pub technician: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MaintenanceItem {
    pub item: String,
    pub due_at_mileage: Option<u32>,
    pub due_at_date: Option<String>,
    pub urgency: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VisitRecord {
    pub date: String,
    pub vehicle: String,
    pub total: f32,
    pub satisfaction: Option<u8>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct CustomerStore {
    customers: HashMap<String, CustomerRecord>,
    plate_index: HashMap<String, String>,
}

impl CustomerDatabase {
    pub async fn new(data_dir: PathBuf) -> Result<Self> {
        std::fs::create_dir_all(&data_dir)?;
        let path = data_dir.join("customers.json");
        let mut db = if path.exists() {
            let json = tokio::fs::read_to_string(&path).await?;
            serde_json::from_str::<CustomerStore>(&json)?
        } else {
            CustomerStore {
                customers: HashMap::new(),
                plate_index: HashMap::new(),
            }
        };

        if db.customers.is_empty() {
            db = Self::seed_customers();
        }

        let customers = db.customers;
        let plate_index = db.plate_index;
        let db = Self {
            data_dir,
            customers,
            plate_index,
        };
        db.persist().await?;
        Ok(db)
    }

    fn seed_customers() -> CustomerStore {
        let now = chrono::Utc::now();
        let mut customers = HashMap::new();
        let mut plate_index = HashMap::new();

        let johnson = CustomerRecord {
            name: "Mrs. Johnson".to_string(),
            phone: Some("555-0142".to_string()),
            email: None,
            address: None,
            license_plate: Some("ABC1234".to_string()),
            vehicles: vec![VehicleHistory {
                year: 2015,
                make: "Toyota".to_string(),
                model: "Camry".to_string(),
                vin: Some("4T1BF1FK5FU123456".to_string()),
                license_plate: Some("ABC1234".to_string()),
                mileage_at_last_visit: Some(87_400),
                jobs: vec![JobRecord {
                    job_id: "job-johnson-001".to_string(),
                    date: "2025-11-12".to_string(),
                    complaint: "Brake noise at low speed".to_string(),
                    work_performed: "Replaced front brake pads and resurfaced rotors".to_string(),
                    parts_used: vec!["D1210".to_string()],
                    total_cost: 312.50,
                    technician: "Mike".to_string(),
                }],
                upcoming_maintenance: vec![MaintenanceItem {
                    item: "Transmission fluid".to_string(),
                    due_at_mileage: Some(90_000),
                    due_at_date: None,
                    urgency: "Due soon".to_string(),
                }],
            }],
            visits: vec![
                VisitRecord {
                    date: "2025-11-12".to_string(),
                    vehicle: "2015 Toyota Camry".to_string(),
                    total: 312.50,
                    satisfaction: Some(5),
                },
                VisitRecord {
                    date: "2024-06-03".to_string(),
                    vehicle: "2015 Toyota Camry".to_string(),
                    total: 189.00,
                    satisfaction: Some(4),
                },
            ],
            total_lifetime_value: 501.50,
            first_visit: now - chrono::Duration::days(600),
            last_visit: now - chrono::Duration::days(45),
            preferred_contact: "phone".to_string(),
            notes: vec!["Brings coffee on Saturdays".to_string()],
        };

        let torres = CustomerRecord {
            name: "Mike Torres".to_string(),
            phone: Some("555-0199".to_string()),
            email: Some("mike.t@example.com".to_string()),
            address: None,
            license_plate: Some("TXK7721".to_string()),
            vehicles: vec![VehicleHistory {
                year: 2019,
                make: "Ford".to_string(),
                model: "F-150".to_string(),
                vin: Some("1FTEW1EP5KFA12345".to_string()),
                license_plate: Some("TXK7721".to_string()),
                mileage_at_last_visit: Some(62_100),
                jobs: vec![JobRecord {
                    job_id: "job-torres-001".to_string(),
                    date: "2025-12-01".to_string(),
                    complaint: "Check engine light — misfire".to_string(),
                    work_performed: "Replaced spark plugs and coil pack cylinder 3".to_string(),
                    parts_used: vec!["SP-580".to_string()],
                    total_cost: 428.00,
                    technician: "Dave".to_string(),
                }],
                upcoming_maintenance: vec![],
            }],
            visits: vec![VisitRecord {
                date: "2025-12-01".to_string(),
                vehicle: "2019 Ford F-150".to_string(),
                total: 428.00,
                satisfaction: Some(5),
            }],
            total_lifetime_value: 428.00,
            first_visit: now - chrono::Duration::days(90),
            last_visit: now - chrono::Duration::days(25),
            preferred_contact: "text".to_string(),
            notes: vec![],
        };

        let chen = CustomerRecord {
            name: "Sarah Chen".to_string(),
            phone: Some("555-0177".to_string()),
            email: None,
            address: None,
            license_plate: Some("HCJ8820".to_string()),
            vehicles: vec![VehicleHistory {
                year: 2018,
                make: "Honda".to_string(),
                model: "Accord".to_string(),
                vin: Some("1HGCV1F13JA123789".to_string()),
                license_plate: Some("HCJ8820".to_string()),
                mileage_at_last_visit: Some(54_200),
                jobs: vec![JobRecord {
                    job_id: "job-chen-001".to_string(),
                    date: "2025-10-20".to_string(),
                    complaint: "Oil change due".to_string(),
                    work_performed: "Oil and filter change, tire rotation".to_string(),
                    parts_used: vec!["15400-PLM-A02".to_string()],
                    total_cost: 89.99,
                    technician: "Mike".to_string(),
                }],
                upcoming_maintenance: vec![MaintenanceItem {
                    item: "Cabin air filter".to_string(),
                    due_at_mileage: Some(55_000),
                    due_at_date: None,
                    urgency: "Upcoming".to_string(),
                }],
            }],
            visits: vec![VisitRecord {
                date: "2025-10-20".to_string(),
                vehicle: "2018 Honda Accord".to_string(),
                total: 89.99,
                satisfaction: Some(5),
            }],
            total_lifetime_value: 89.99,
            first_visit: now - chrono::Duration::days(120),
            last_visit: now - chrono::Duration::days(70),
            preferred_contact: "phone".to_string(),
            notes: vec![],
        };

        plate_index.insert("ABC1234".to_string(), "Mrs. Johnson".to_string());
        plate_index.insert("TXK7721".to_string(), "Mike Torres".to_string());
        plate_index.insert("HCJ8820".to_string(), "Sarah Chen".to_string());

        customers.insert("Mrs. Johnson".to_string(), johnson);
        customers.insert("Mike Torres".to_string(), torres);
        customers.insert("Sarah Chen".to_string(), chen);

        CustomerStore {
            customers,
            plate_index,
        }
    }

    pub async fn get_history(&self, name: &str) -> Result<Option<crate::CustomerHistory>> {
        let name_lower = name.to_lowercase();
        let record = self
            .customers
            .iter()
            .find(|(k, _)| k.to_lowercase().contains(&name_lower) || name_lower.contains(&k.to_lowercase()))
            .map(|(_, v)| v);

        if let Some(record) = record {
            let common_issues = self.extract_common_issues(record);
            return Ok(Some(crate::CustomerHistory {
                customer_name: record.name.clone(),
                visit_count: record.visits.len() as u32,
                last_visit_date: record.last_visit.format("%Y-%m-%d").to_string(),
                common_issues,
                total_spent: record.total_lifetime_value,
                vehicles_serviced: record
                    .vehicles
                    .iter()
                    .map(|v| format!("{} {} {}", v.year, v.make, v.model))
                    .collect(),
            }));
        }
        Ok(None)
    }

    pub async fn lookup_by_plate(&self, plate: &str) -> Result<Option<crate::CustomerHistory>> {
        let plate_upper = plate.to_uppercase().replace([' ', '-'], "");
        let customer_name = self
            .plate_index
            .iter()
            .find(|(p, _)| p.to_uppercase().replace([' ', '-'], "") == plate_upper)
            .map(|(_, name)| name.clone())
            .or_else(|| {
                self.customers.values().find_map(|c| {
                    c.license_plate
                        .as_ref()
                        .filter(|p| p.to_uppercase().replace([' ', '-'], "") == plate_upper)
                        .map(|_| c.name.clone())
                })
            });

        if let Some(name) = customer_name {
            return self.get_history(&name).await;
        }
        Ok(None)
    }

    pub async fn add_visit(&mut self, job: &crate::ActiveJob, invoice_total: f32) -> Result<()> {
        let record = self
            .customers
            .entry(job.customer_name.clone())
            .or_insert_with(|| CustomerRecord {
                name: job.customer_name.clone(),
                phone: None,
                email: None,
                address: None,
                license_plate: None,
                vehicles: vec![],
                visits: vec![],
                total_lifetime_value: 0.0,
                first_visit: chrono::Utc::now(),
                last_visit: chrono::Utc::now(),
                preferred_contact: "phone".to_string(),
                notes: vec![],
            });

        record.last_visit = chrono::Utc::now();
        record.total_lifetime_value += invoice_total;
        record.visits.push(VisitRecord {
            date: chrono::Utc::now().format("%Y-%m-%d").to_string(),
            vehicle: format!(
                "{} {} {}",
                job.vehicle_or_equipment.year,
                job.vehicle_or_equipment.make,
                job.vehicle_or_equipment.model
            ),
            total: invoice_total,
            satisfaction: None,
        });

        self.persist().await?;
        Ok(())
    }

    fn extract_common_issues(&self, record: &CustomerRecord) -> Vec<String> {
        let mut issues: HashMap<String, u32> = HashMap::new();
        for vehicle in &record.vehicles {
            for job in &vehicle.jobs {
                *issues.entry(job.complaint.clone()).or_insert(0) += 1;
            }
        }
        issues
            .into_iter()
            .filter(|(_, count)| *count > 0)
            .map(|(issue, count)| {
                if count > 1 {
                    format!("{issue} ({count}x)")
                } else {
                    issue
                }
            })
            .collect()
    }

    async fn persist(&self) -> Result<()> {
        let store = CustomerStore {
            customers: self.customers.clone(),
            plate_index: self.plate_index.clone(),
        };
        let path = self.data_dir.join("customers.json");
        let json = serde_json::to_string_pretty(&store)?;
        tokio::fs::write(path, json).await?;
        Ok(())
    }
}

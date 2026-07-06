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
//! Invoice Generator — Auto-generate itemized invoices from completed jobs

use anyhow::Result;
use std::path::PathBuf;

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
struct InvoiceCounter {
    next_invoice_number: u32,
}

pub struct InvoiceEngine {
    data_dir: PathBuf,
    hourly_rate: f32,
    next_invoice_number: u32,
}

impl InvoiceEngine {
    pub async fn new(data_dir: PathBuf, hourly_rate: f32) -> Result<Self> {
        std::fs::create_dir_all(&data_dir)?;
        let counter_path = data_dir.join("counter.json");
        let next_invoice_number = if counter_path.exists() {
            let json = tokio::fs::read_to_string(&counter_path).await?;
            serde_json::from_str::<InvoiceCounter>(&json)
                .map(|c| c.next_invoice_number)
                .unwrap_or(1001)
        } else {
            1001
        };

        Ok(Self {
            data_dir,
            hourly_rate,
            next_invoice_number,
        })
    }

    async fn persist_counter(&self) -> Result<()> {
        let counter = InvoiceCounter {
            next_invoice_number: self.next_invoice_number,
        };
        let path = self.data_dir.join("counter.json");
        tokio::fs::write(path, serde_json::to_string_pretty(&counter)?).await?;
        Ok(())
    }

    pub async fn generate_invoice(
        &mut self,
        job: &crate::ActiveJob,
        summary: &crate::JobTimeSummary,
    ) -> Result<crate::Invoice> {
        let labor_total = summary.total_hours * self.hourly_rate;

        let parts: Vec<crate::PartLineItem> = job
            .parts_used
            .iter()
            .map(|p| crate::PartLineItem {
                part_number: p.part_number.clone(),
                description: p.description.clone(),
                quantity: p.quantity,
                unit_price: if p.is_customer_supplied {
                    0.0
                } else {
                    p.list_price
                },
                line_total: if p.is_customer_supplied {
                    0.0
                } else {
                    p.list_price * p.quantity as f32
                },
            })
            .collect();

        let parts_total: f32 = parts.iter().map(|p| p.line_total).sum();
        let tax = (labor_total + parts_total) * 0.08;
        let total = labor_total + parts_total + tax;

        let invoice = crate::Invoice {
            invoice_number: format!("INV-{}", self.next_invoice_number),
            customer_name: job.customer_name.clone(),
            vehicle: format!(
                "{} {} {}",
                job.vehicle_or_equipment.year,
                job.vehicle_or_equipment.make,
                job.vehicle_or_equipment.model
            ),
            labor_hours: summary.total_hours,
            labor_rate: self.hourly_rate,
            labor_total,
            parts,
            parts_total,
            tax,
            total,
            date: chrono::Utc::now().format("%Y-%m-%d").to_string(),
        };

        self.next_invoice_number += 1;
        self.persist_counter().await?;

        let path = self
            .data_dir
            .join(format!("{}.json", invoice.invoice_number));
        let json = serde_json::to_string_pretty(&invoice)?;
        tokio::fs::write(path, json).await?;

        Ok(invoice)
    }

    pub async fn generate_pdf(&self, invoice: &crate::Invoice) -> Result<PathBuf> {
        let path = self
            .data_dir
            .join(format!("{}.txt", invoice.invoice_number));
        let text = format!(
            "INVOICE {}\nCustomer: {}\nVehicle: {}\nLabor: {:.2} hrs @ ${:.2}/hr = ${:.2}\nParts: ${:.2}\nTax: ${:.2}\nTOTAL: ${:.2}\n",
            invoice.invoice_number,
            invoice.customer_name,
            invoice.vehicle,
            invoice.labor_hours,
            invoice.labor_rate,
            invoice.labor_total,
            invoice.parts_total,
            invoice.tax,
            invoice.total,
        );
        tokio::fs::write(&path, text).await?;
        Ok(path)
    }

    pub async fn email_invoice(&self, _invoice: &crate::Invoice, _email: &str) -> Result<()> {
        tracing::info!("Invoice email stub — configure shop SMTP to enable delivery");
        Ok(())
    }
}

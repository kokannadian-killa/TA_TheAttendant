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
//! Time Tracking — Job timer and labor efficiency analytics

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;

pub struct JobTracker {
    data_dir: PathBuf,
    active_jobs: HashMap<String, JobTimer>,
    completed_jobs: Vec<CompletedJobRecord>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JobTimer {
    pub job_id: String,
    pub customer_name: String,
    pub vehicle: String,
    pub started_at: chrono::DateTime<chrono::Utc>,
    pub stopped_at: Option<chrono::DateTime<chrono::Utc>>,
    pub paused_at: Option<chrono::DateTime<chrono::Utc>>,
    pub total_paused_seconds: i64,
    pub tasks: Vec<TaskTimer>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaskTimer {
    pub task_name: String,
    pub started_at: chrono::DateTime<chrono::Utc>,
    pub completed_at: Option<chrono::DateTime<chrono::Utc>>,
    pub guide_hours: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompletedJobRecord {
    pub job_id: String,
    pub customer_name: String,
    pub vehicle: String,
    pub total_actual_hours: f32,
    pub total_guide_hours: f32,
    pub efficiency: f32,
    pub completed_at: chrono::DateTime<chrono::Utc>,
    pub tasks: Vec<CompletedTask>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompletedTask {
    pub task_name: String,
    pub actual_hours: f32,
    pub guide_hours: f32,
    pub variance: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct TrackerState {
    active_jobs: HashMap<String, JobTimer>,
    completed_jobs: Vec<CompletedJobRecord>,
}

impl JobTracker {
    pub async fn new(data_dir: PathBuf) -> Result<Self> {
        std::fs::create_dir_all(&data_dir)?;
        let state_path = data_dir.join("tracker_state.json");
        let (active_jobs, completed_jobs) = if state_path.exists() {
            let json = tokio::fs::read_to_string(&state_path).await?;
            let state: TrackerState = serde_json::from_str(&json)?;
            (state.active_jobs, state.completed_jobs)
        } else {
            (HashMap::new(), Vec::new())
        };

        Ok(Self {
            data_dir,
            active_jobs,
            completed_jobs,
        })
    }

    async fn persist(&self) -> Result<()> {
        let state = TrackerState {
            active_jobs: self.active_jobs.clone(),
            completed_jobs: self.completed_jobs.clone(),
        };
        let path = self.data_dir.join("tracker_state.json");
        let json = serde_json::to_string_pretty(&state)?;
        tokio::fs::write(path, json).await?;
        Ok(())
    }

    pub async fn start_job(&mut self, job: &crate::ActiveJob) -> Result<()> {
        let timer = JobTimer {
            job_id: job.job_id.clone(),
            customer_name: job.customer_name.clone(),
            vehicle: format!(
                "{} {} {}",
                job.vehicle_or_equipment.year,
                job.vehicle_or_equipment.make,
                job.vehicle_or_equipment.model
            ),
            started_at: chrono::Utc::now(),
            stopped_at: None,
            paused_at: None,
            total_paused_seconds: 0,
            tasks: vec![],
        };
        self.active_jobs.insert(job.job_id.clone(), timer);
        self.persist().await
    }

    pub async fn stop_job(&mut self, job_id: &str) -> Result<f32> {
        let timer = self
            .active_jobs
            .get_mut(job_id)
            .context("job not found for stop")?;
        timer.stopped_at = Some(chrono::Utc::now());
        let end = timer.stopped_at.unwrap();
        let total_seconds =
            (end - timer.started_at).num_seconds() - timer.total_paused_seconds;
        let elapsed = total_seconds.max(0) as f32 / 3600.0;
        self.persist().await?;
        Ok(elapsed)
    }

    pub async fn start_task(
        &mut self,
        job_id: &str,
        task_name: String,
        guide_hours: f32,
    ) -> Result<()> {
        if let Some(timer) = self.active_jobs.get_mut(job_id) {
            timer.tasks.push(TaskTimer {
                task_name,
                started_at: chrono::Utc::now(),
                completed_at: None,
                guide_hours,
            });
            self.persist().await?;
        }
        Ok(())
    }

    pub async fn complete_task(&mut self, job_id: &str, task_name: &str) -> Result<()> {
        if let Some(timer) = self.active_jobs.get_mut(job_id) {
            for task in &mut timer.tasks {
                if task.task_name == task_name && task.completed_at.is_none() {
                    task.completed_at = Some(chrono::Utc::now());
                }
            }
            self.persist().await?;
        }
        Ok(())
    }

    pub async fn complete_job(&mut self, job_id: &str) -> Result<crate::JobTimeSummary> {
        let timer = self
            .active_jobs
            .remove(job_id)
            .context("job not found")?;

        let total_hours = self.elapsed_hours(&timer);

        let task_times: Vec<crate::TaskTime> = timer
            .tasks
            .iter()
            .map(|t| {
                let actual = if let Some(end) = t.completed_at {
                    (end - t.started_at).num_seconds() as f32 / 3600.0
                } else {
                    0.0
                };
                crate::TaskTime {
                    task_name: t.task_name.clone(),
                    actual_hours: actual,
                    guide_hours: t.guide_hours,
                    variance: actual - t.guide_hours,
                }
            })
            .collect();

        let guide_total: f32 = task_times.iter().map(|t| t.guide_hours).sum();
        let efficiency = if guide_total > 0.0 {
            total_hours / guide_total
        } else {
            1.0
        };

        let completed_tasks: Vec<CompletedTask> = task_times
            .iter()
            .map(|t| CompletedTask {
                task_name: t.task_name.clone(),
                actual_hours: t.actual_hours,
                guide_hours: t.guide_hours,
                variance: t.variance,
            })
            .collect();

        self.completed_jobs.push(CompletedJobRecord {
            job_id: timer.job_id.clone(),
            customer_name: timer.customer_name,
            vehicle: timer.vehicle,
            total_actual_hours: total_hours,
            total_guide_hours: guide_total,
            efficiency,
            completed_at: chrono::Utc::now(),
            tasks: completed_tasks,
        });

        self.persist().await?;

        Ok(crate::JobTimeSummary {
            total_hours,
            tasks: task_times,
            efficiency_rating: efficiency,
        })
    }

    pub async fn get_active_job_hours(&self, job_id: &str) -> Result<f32> {
        let timer = self
            .active_jobs
            .get(job_id)
            .context("job not found")?;
        Ok(self.elapsed_hours(timer))
    }

    pub async fn get_efficiency_trends(&self) -> Result<Vec<(String, f32)>> {
        let mut by_task: HashMap<String, (f32, u32)> = HashMap::new();
        for job in &self.completed_jobs {
            for task in &job.tasks {
                let entry = by_task.entry(task.task_name.clone()).or_insert((0.0, 0));
                if task.guide_hours > 0.0 {
                    entry.0 += task.actual_hours / task.guide_hours;
                    entry.1 += 1;
                }
            }
        }
        Ok(by_task
            .into_iter()
            .map(|(name, (sum, count))| (name, sum / count as f32))
            .collect())
    }

    fn elapsed_hours(&self, timer: &JobTimer) -> f32 {
        let end = timer.stopped_at.unwrap_or_else(chrono::Utc::now);
        let total_seconds = (end - timer.started_at).num_seconds() - timer.total_paused_seconds;
        total_seconds.max(0) as f32 / 3600.0
    }
}

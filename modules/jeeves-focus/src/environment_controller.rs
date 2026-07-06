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
//! Environment Controller — Block list enforcement and desktop notifications.

use std::collections::HashSet;

use anyhow::Result;

use crate::WorkContext;
use crate::cognitive_sensor::CognitiveReading;

pub struct EnvironmentController {
    blocklist: HashSet<String>,
    is_focus_active: bool,
    blocked_apps: Vec<String>,
    temporarily_blocked: Vec<String>,
}

impl EnvironmentController {
    pub async fn new(blocklist: &[String]) -> Result<Self> {
        Ok(Self {
            blocklist: blocklist
                .iter()
                .map(|s| s.to_lowercase())
                .collect(),
            is_focus_active: false,
            blocked_apps: Vec::new(),
            temporarily_blocked: Vec::new(),
        })
    }

    pub fn is_blocked(&self, app: &str) -> bool {
        let app_lower = app.to_lowercase();
        self.blocklist.contains(&app_lower)
            || self
                .blocked_apps
                .iter()
                .any(|a| a.eq_ignore_ascii_case(app))
            || self
                .temporarily_blocked
                .iter()
                .any(|a| a.eq_ignore_ascii_case(app))
    }

    pub fn blocklist(&self) -> Vec<String> {
        self.blocklist.iter().cloned().collect()
    }

    pub fn add_to_blocklist(&mut self, app: &str) {
        self.blocklist.insert(app.to_lowercase());
    }

    pub fn remove_from_blocklist(&mut self, app: &str) -> bool {
        self.blocklist.remove(&app.to_lowercase())
    }

    pub async fn activate_focus_mode(&mut self, context: &WorkContext) -> Result<()> {
        self.is_focus_active = true;

        self.enable_dnd().await?;

        let apps: Vec<String> = self.blocklist.iter().cloned().collect();
        for app in &apps {
            self.block_app(app).await?;
        }

        self.collapse_to_single_window(&context.current_app).await?;
        self.hide_notifications().await?;
        self.dim_secondary_displays().await?;
        self.post_focus_status(&context.project_tag).await?;

        let project = context
            .project_tag
            .clone()
            .unwrap_or_else(|| "deep work".to_string());
        self.notify(
            "Jeeves Focus",
            &format!("Focus mode engaged, sir. Protecting: {project}"),
        )?;

        tracing::info!("Jeeves Focus: Environment locked. Distractions neutralized.");
        Ok(())
    }

    pub async fn deactivate_focus_mode(&mut self) -> Result<()> {
        self.is_focus_active = false;

        self.disable_dnd().await?;
        self.unblock_all_apps().await?;
        self.restore_windows().await?;
        self.show_notifications().await?;
        self.restore_display_brightness().await?;
        self.clear_focus_status().await?;

        self.notify("Jeeves Focus", "Focus mode ended. Environment restored, sir.")?;

        tracing::info!("Jeeves Focus: Environment restored.");
        Ok(())
    }

    pub async fn apply_distraction_correction(&mut self, state: &CognitiveReading) -> Result<()> {
        if self.is_blocked(&state.active_app) {
            self.notify(
                "Jeeves Focus",
                &format!(
                    "Sir, {} is blocked during focus. Please return to your work.",
                    state.active_app
                ),
            )?;
        }

        if state.time_in_state > chrono::Duration::minutes(2) {
            self.show_gentle_reminder().await?;
        }

        if state.time_in_state > chrono::Duration::minutes(5) {
            self.minimize_distracting_app(&state.active_app).await?;
        }

        if state.time_in_state > chrono::Duration::minutes(10) {
            self.close_distracting_app(&state.active_app).await?;
        }

        Ok(())
    }

    pub async fn enforce_break(&mut self) -> Result<()> {
        self.block_all_apps_except(&[
            "meditation".to_string(),
            "spotify".to_string(),
            "music".to_string(),
        ])
        .await?;
        self.show_break_overlay().await?;
        Ok(())
    }

    pub async fn enforce_meeting_recovery(&mut self) -> Result<()> {
        self.block_apps(&[
            "slack".to_string(),
            "teams".to_string(),
            "email".to_string(),
        ])
        .await?;
        self.show_recovery_prompt().await?;
        Ok(())
    }

    pub fn notify_recovery(&self, body: &str) -> Result<()> {
        self.notify("Jeeves Focus — Recovery", body)
    }

    fn notify(&self, title: &str, body: &str) -> Result<()> {
        match notify_rust::Notification::new()
            .summary(title)
            .body(body)
            .appname("Jeeves Focus")
            .timeout(notify_rust::Timeout::Milliseconds(8000))
            .show()
        {
            Ok(_) => Ok(()),
            Err(err) => {
                tracing::warn!("Notification failed (desktop may lack notifier): {err}");
                Ok(())
            }
        }
    }

    // Platform-specific hooks — stubs until feature flags wire OS APIs.
    async fn enable_dnd(&self) -> Result<()> {
        tracing::debug!("DND enable requested (platform hook stub)");
        Ok(())
    }

    async fn disable_dnd(&self) -> Result<()> {
        tracing::debug!("DND disable requested (platform hook stub)");
        Ok(())
    }

    async fn block_app(&mut self, app: &str) -> Result<()> {
        let app = app.to_lowercase();
        if !self.blocked_apps.iter().any(|a| a == &app) {
            self.blocked_apps.push(app);
        }
        Ok(())
    }

    async fn unblock_all_apps(&mut self) -> Result<()> {
        self.blocked_apps.clear();
        self.temporarily_blocked.clear();
        Ok(())
    }

    async fn collapse_to_single_window(&self, _app: &str) -> Result<()> {
        tracing::debug!("collapse_to_single_window stub");
        Ok(())
    }

    async fn restore_windows(&self) -> Result<()> {
        tracing::debug!("restore_windows stub");
        Ok(())
    }

    async fn hide_notifications(&self) -> Result<()> {
        tracing::debug!("hide_notifications stub");
        Ok(())
    }

    async fn show_notifications(&self) -> Result<()> {
        tracing::debug!("show_notifications stub");
        Ok(())
    }

    async fn dim_secondary_displays(&self) -> Result<()> {
        tracing::debug!("dim_secondary_displays stub");
        Ok(())
    }

    async fn restore_display_brightness(&self) -> Result<()> {
        tracing::debug!("restore_display_brightness stub");
        Ok(())
    }

    async fn post_focus_status(&self, project: &Option<String>) -> Result<()> {
        tracing::debug!("post_focus_status stub: {:?}", project);
        Ok(())
    }

    async fn clear_focus_status(&self) -> Result<()> {
        tracing::debug!("clear_focus_status stub");
        Ok(())
    }

    async fn show_gentle_reminder(&self) -> Result<()> {
        self.notify(
            "Jeeves Focus",
            "Sir, your attention is wandering. Please return to your work.",
        )
    }

    async fn minimize_distracting_app(&self, app: &str) -> Result<()> {
        tracing::info!("Would minimize distracting app: {app}");
        self.notify(
            "Jeeves Focus",
            &format!("Minimizing {app}. Back to work, sir."),
        )
    }

    async fn close_distracting_app(&self, app: &str) -> Result<()> {
        tracing::info!("Would close distracting app: {app}");
        self.notify(
            "Jeeves Focus",
            &format!("Closing {app}. I must insist you focus, sir."),
        )
    }

    pub(crate) async fn block_all_apps_except(&mut self, allowed: &[String]) -> Result<()> {
        self.temporarily_blocked.clear();
        tracing::info!("Break mode: only allowing {:?}", allowed);
        Ok(())
    }

    async fn block_apps(&mut self, apps: &[String]) -> Result<()> {
        for app in apps {
            let app = app.to_lowercase();
            if !self.temporarily_blocked.contains(&app) {
                self.temporarily_blocked.push(app);
            }
        }
        Ok(())
    }

    async fn show_break_overlay(&self) -> Result<()> {
        self.notify(
            "Jeeves Focus — Rest Required",
            "Your cognitive load is critical, sir. Rest is mandatory.",
        )
    }

    async fn show_recovery_prompt(&self) -> Result<()> {
        self.notify(
            "Jeeves Focus — Recovery",
            "Your meeting has concluded. Five minutes to reset before resuming work, sir.",
        )
    }
}

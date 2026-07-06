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
//! Jeeves Focus — The Cognitive OS Layer
//!
//! A T.A. module that reads your cognitive state and protects your attention.
//! When activated, Jeeves becomes a strict butler who guards your focus.

use std::path::PathBuf;
use std::sync::Arc;

use anyhow::Result;
use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};
use tokio::sync::RwLock;

pub mod cognitive_sensor;
pub mod environment_controller;
pub mod flow_detector;
pub mod focus_sessions;
pub mod kid_mode;
pub mod recovery_engine;
pub mod team_dashboard;
mod ta_module;

pub use cognitive_sensor::{ActivityInput, CognitiveReading, CognitiveSensor};
pub use flow_detector::{FlowDetector, FlowSample, FlowState as DetectorFlowState};
pub use ta_core::module::TAModule;

/// Mutable runtime state for focus sessions.
#[derive(Debug, Clone)]
struct FocusRuntime {
    status: FocusStatus,
    current_context: WorkContext,
}

/// Jeeves Focus — The strict butler who guards your attention.
pub struct JeevesFocus {
    pub config: FocusConfig,
    pub sensor: Arc<RwLock<CognitiveSensor>>,
    pub flow: Arc<RwLock<FlowDetector>>,
    pub controller: Arc<RwLock<environment_controller::EnvironmentController>>,
    pub sessions: Arc<RwLock<focus_sessions::SessionManager>>,
    pub recovery: Arc<RwLock<recovery_engine::RecoveryEngine>>,
    pub kid: Option<Arc<RwLock<kid_mode::KidFocusMode>>>,
    runtime: Arc<RwLock<FocusRuntime>>,
    data_dir: PathBuf,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FocusConfig {
    pub owner_id: String,
    pub focus_mode_shortcut: String,
    pub default_focus_duration: Duration,
    pub distraction_blocklist: Vec<String>,
    pub allowed_emergency_contacts: Vec<String>,
    pub webcam_enabled: bool,
    pub audio_stress_detection: bool,
    pub auto_detect_flow: bool,
    pub kid_mode_enabled: bool,
    pub team_mode_enabled: bool,
}

impl Default for FocusConfig {
    fn default() -> Self {
        Self {
            owner_id: "default".to_string(),
            focus_mode_shortcut: "Ctrl+Shift+F".to_string(),
            default_focus_duration: Duration::minutes(25),
            distraction_blocklist: vec![
                "discord".into(),
                "twitter".into(),
                "reddit".into(),
                "facebook".into(),
                "instagram".into(),
                "youtube".into(),
                "tiktok".into(),
            ],
            allowed_emergency_contacts: vec![],
            webcam_enabled: false,
            audio_stress_detection: false,
            auto_detect_flow: false,
            kid_mode_enabled: false,
            team_mode_enabled: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FocusStatus {
    Inactive,
    Activating,
    Focusing,
    ShallowWork,
    Distracted,
    Exhausted,
    Recovery,
    KidMode,
    Suspended,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WorkContext {
    pub current_app: String,
    pub current_document: Option<String>,
    pub project_tag: Option<String>,
    pub start_time: DateTime<Utc>,
    pub estimated_duration: Duration,
    pub interrupt_count: u32,
    pub flow_score: f32,
}

impl WorkContext {
    pub fn new(project: impl Into<String>) -> Self {
        Self {
            project_tag: Some(project.into()),
            start_time: Utc::now(),
            estimated_duration: Duration::minutes(25),
            ..Default::default()
        }
    }
}

impl JeevesFocus {
    pub async fn init(data_dir: PathBuf, config: FocusConfig) -> Result<Self> {
        tracing::info!("Jeeves Focus initializing for {}", config.owner_id);

        let sensor = Arc::new(RwLock::new(
            CognitiveSensor::new(config.webcam_enabled, config.audio_stress_detection).await?,
        ));

        let flow = Arc::new(RwLock::new(FlowDetector::new()));

        let controller = Arc::new(RwLock::new(
            environment_controller::EnvironmentController::new(&config.distraction_blocklist).await?,
        ));

        let sessions = Arc::new(RwLock::new(
            focus_sessions::SessionManager::new(data_dir.join("sessions")).await?,
        ));

        let recovery = Arc::new(RwLock::new(recovery_engine::RecoveryEngine::new()?));

        let kid = if config.kid_mode_enabled {
            Some(Arc::new(RwLock::new(
                kid_mode::KidFocusMode::new(data_dir.join("kid")).await?,
            )))
        } else {
            None
        };

        Ok(Self {
            config,
            sensor,
            flow,
            controller,
            sessions,
            recovery,
            kid,
            runtime: Arc::new(RwLock::new(FocusRuntime {
                status: FocusStatus::Inactive,
                current_context: WorkContext::default(),
            })),
            data_dir,
        })
    }

    pub fn data_dir(&self) -> &PathBuf {
        &self.data_dir
    }

    pub async fn status(&self) -> FocusStatus {
        self.runtime.read().await.status
    }

    /// Feed keyboard/mouse/window activity from API or simulated sources.
    pub async fn ingest_activity(&self, input: ActivityInput) -> Result<()> {
        let mut sensor = self.sensor.write().await;
        sensor.ingest(input.clone());
        let reading = sensor.read_state().await?;
        drop(sensor);

        let mut flow = self.flow.write().await;
        let sample = flow.update(&reading);
        drop(flow);

        let mut sessions = self.sessions.write().await;
        sessions.record_flow_sample(sample.score).await?;
        sessions.record_app(&reading.active_app).await?;
        drop(sessions);

        let runtime = self.runtime.read().await;
        if runtime.status == FocusStatus::Focusing {
            let controller = self.controller.read().await;
            if controller.is_blocked(&reading.active_app) {
                drop(controller);
                drop(runtime);
                let mut sessions = self.sessions.write().await;
                sessions.record_interrupt().await?;
            }
        }

        Ok(())
    }

    /// Main loop — call every 1-5 seconds via T.A. scheduler.
    pub async fn tick(&self) -> Result<FocusAction> {
        let mut recovery = self.recovery.write().await;
        if let Some(scheduled) = recovery.poll_due_break() {
            drop(recovery);
            let mut runtime = self.runtime.write().await;
            runtime.status = FocusStatus::Recovery;
            return Ok(FocusAction::ForceBreak {
                reason: scheduled.reason,
                break_duration: scheduled.duration,
            });
        }
        drop(recovery);

        let mut sensor = self.sensor.write().await;
        let cognitive_state = sensor.read_state().await?;
        drop(sensor);

        let mut flow = self.flow.write().await;
        let flow_sample = flow.update(&cognitive_state);
        let flow_state_changed = flow_sample.state;
        drop(flow);

        let mut sessions = self.sessions.write().await;
        sessions.record_flow_sample(flow_sample.score).await?;
        drop(sessions);

        let mut runtime = self.runtime.write().await;

        match runtime.status {
            FocusStatus::Inactive => {
                if self.config.auto_detect_flow && flow_sample.score > 0.7 {
                    drop(runtime);
                    return self.activate_focus(None).await;
                }
                Ok(FocusAction::Nothing)
            }
            FocusStatus::Focusing | FocusStatus::Activating => {
                if sessions_paused(&self.sessions).await {
                    return Ok(FocusAction::Nothing);
                }

                let elapsed = self.sessions.read().await.elapsed();
                if elapsed >= self.config.default_focus_duration {
                    drop(runtime);
                    return self.deactivate(true).await;
                }

                if flow_sample.score < 0.3
                    && cognitive_state.time_in_state > Duration::minutes(5)
                {
                    runtime.status = FocusStatus::Distracted;
                    return Ok(FocusAction::GentlyRedirect {
                        reason: "Your attention has wandered, sir.".to_string(),
                        suggestion: "Return to your document.".to_string(),
                    });
                }

                if cognitive_state.cognitive_load > 0.9 {
                    runtime.status = FocusStatus::Exhausted;
                    drop(runtime);
                    let mut recovery = self.recovery.write().await;
                    recovery.begin_exhaustion_recovery().await?;
                    drop(recovery);
                    let mut controller = self.controller.write().await;
                    controller.enforce_break().await?;
                    return Ok(FocusAction::ForceBreak {
                        reason: "Your cognitive load is critical, sir. You require rest."
                            .to_string(),
                        break_duration: Duration::minutes(15),
                    });
                }

                let controller = self.controller.read().await;
                if controller.is_blocked(&cognitive_state.active_app) {
                    drop(controller);
                    drop(runtime);
                    let mut sessions = self.sessions.write().await;
                    sessions.record_interrupt().await?;
                    return Ok(FocusAction::DistractionBlocked {
                        app_name: cognitive_state.active_app,
                    });
                }

                Ok(FocusAction::MaintainFocus)
            }
            FocusStatus::Distracted => {
                drop(runtime);
                let mut controller = self.controller.write().await;
                controller
                    .apply_distraction_correction(&cognitive_state)
                    .await?;
                drop(controller);

                let mut runtime = self.runtime.write().await;
                if flow_sample.score > 0.5 {
                    runtime.status = FocusStatus::Focusing;
                }
                Ok(FocusAction::Nothing)
            }
            FocusStatus::Exhausted => {
                drop(runtime);
                let mut controller = self.controller.write().await;
                controller.enforce_break().await?;
                Ok(FocusAction::Nothing)
            }
            FocusStatus::Recovery => {
                let complete = {
                    let recovery = self.recovery.read().await;
                    recovery.is_complete()
                };
                if complete {
                    runtime.status = FocusStatus::Inactive;
                    let mut recovery = self.recovery.write().await;
                    recovery.clear_recovery();
                    return Ok(FocusAction::RecoveryComplete);
                }
                drop(runtime);
                let mut recovery = self.recovery.write().await;
                if recovery.should_remind() {
                    let msg = recovery.recovery_message();
                    drop(recovery);
                    let controller = self.controller.read().await;
                    controller.notify_recovery(&msg)?;
                    return Ok(FocusAction::RecoveryReminder { message: msg });
                }
                Ok(FocusAction::Nothing)
            }
            FocusStatus::KidMode => {
                drop(runtime);
                self.tick_kid_mode().await
            }
            FocusStatus::Suspended => Ok(FocusAction::Nothing),
            FocusStatus::ShallowWork => Ok(FocusAction::FlowStateChanged {
                new_state: map_flow_state(flow_state_changed),
            }),
        }
    }

    async fn tick_kid_mode(&self) -> Result<FocusAction> {
        let kid = self
            .kid
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("Kid mode not enabled"))?;

        let kid_guard = kid.read().await;
        if let Some(progress) = kid_guard.tick().await {
            if kid_guard.is_complete() {
                drop(kid_guard);
                let mut kid_mut = kid.write().await;
                let reward = kid_mut.complete().await?;
                let mut runtime = self.runtime.write().await;
                runtime.status = FocusStatus::Inactive;
                let mut controller = self.controller.write().await;
                controller.deactivate_focus_mode().await?;
                return Ok(FocusAction::KidHomeworkComplete { reward });
            }
            return Ok(FocusAction::KidProgress { progress });
        }
        Ok(FocusAction::Nothing)
    }

    pub async fn activate_focus(&self, context: Option<WorkContext>) -> Result<FocusAction> {
        let mut runtime = self.runtime.write().await;
        runtime.status = FocusStatus::Activating;

        if let Some(ctx) = context {
            runtime.current_context = ctx;
        } else {
            runtime.current_context = WorkContext {
                estimated_duration: self.config.default_focus_duration,
                ..WorkContext::default()
            };
        }

        let ctx = runtime.current_context.clone();
        drop(runtime);

        let mut controller = self.controller.write().await;
        controller.activate_focus_mode(&ctx).await?;
        drop(controller);

        let mut sessions = self.sessions.write().await;
        sessions.start_session(&ctx).await?;
        drop(sessions);

        let mut recovery = self.recovery.write().await;
        recovery.schedule_recurring_breaks(
            self.config.default_focus_duration,
            Duration::minutes(5),
            1,
            "Pomodoro break, sir.",
        );
        drop(recovery);

        let mut runtime = self.runtime.write().await;
        runtime.status = FocusStatus::Focusing;

        let project = runtime
            .current_context
            .project_tag
            .clone()
            .unwrap_or_else(|| "unnamed task".to_string());
        tracing::info!("Jeeves Focus: Focus mode activated for '{project}'");

        Ok(FocusAction::FocusActivated {
            duration: self.config.default_focus_duration,
            project: runtime.current_context.project_tag.clone(),
        })
    }

    pub async fn pause_focus(&self) -> Result<FocusAction> {
        let mut sessions = self.sessions.write().await;
        if sessions.pause_session().await? {
            let mut runtime = self.runtime.write().await;
            runtime.status = FocusStatus::Suspended;
            Ok(FocusAction::FocusPaused)
        } else {
            Ok(FocusAction::Nothing)
        }
    }

    pub async fn resume_focus(&self) -> Result<FocusAction> {
        let mut sessions = self.sessions.write().await;
        if sessions.resume_session().await? {
            let mut runtime = self.runtime.write().await;
            runtime.status = FocusStatus::Focusing;
            Ok(FocusAction::FocusResumed)
        } else {
            Ok(FocusAction::Nothing)
        }
    }

    pub async fn deactivate(&self, completed: bool) -> Result<FocusAction> {
        let mut sessions = self.sessions.write().await;
        let session_summary = sessions.end_session(completed).await?;
        drop(sessions);

        let mut runtime = self.runtime.write().await;
        runtime.status = FocusStatus::Recovery;
        drop(runtime);

        let mut recovery = self.recovery.write().await;
        recovery.begin_recovery(session_summary.duration).await?;
        drop(recovery);

        let mut controller = self.controller.write().await;
        controller.deactivate_focus_mode().await?;
        drop(controller);

        tracing::info!(
            "Jeeves Focus: Session complete. {} minutes logged.",
            session_summary.duration.num_minutes()
        );

        Ok(FocusAction::FocusDeactivated {
            summary: session_summary,
        })
    }

    pub async fn meeting_ended(&self) -> Result<FocusAction> {
        let mut runtime = self.runtime.write().await;
        runtime.status = FocusStatus::Recovery;
        drop(runtime);

        let mut controller = self.controller.write().await;
        controller.enforce_meeting_recovery().await?;
        drop(controller);

        let mut recovery = self.recovery.write().await;
        recovery.begin_meeting_recovery().await?;
        drop(recovery);

        Ok(FocusAction::MeetingRecovery {
            duration: Duration::minutes(5),
            reason: "Your meeting has concluded, sir. I shall require five minutes to reset your context.".to_string(),
        })
    }

    pub async fn activate_kid_mode(
        &self,
        child_name: String,
        homework_duration: Duration,
    ) -> Result<FocusAction> {
        let kid = self
            .kid
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("Kid mode not enabled in config"))?;

        let mut kid_mode = kid.write().await;
        let mut controller = self.controller.write().await;
        kid_mode
            .activate(child_name, homework_duration, &mut controller)
            .await?;
        drop(controller);
        drop(kid_mode);

        let mut runtime = self.runtime.write().await;
        runtime.status = FocusStatus::KidMode;

        Ok(FocusAction::KidModeActivated {
            duration: homework_duration,
            reward: "Screen time unlocked upon completion.".to_string(),
        })
    }

    pub async fn get_stats(&self) -> Result<FocusStats> {
        let sessions = self.sessions.read().await;
        sessions.get_statistics().await
    }
}

async fn sessions_paused(sessions: &Arc<RwLock<focus_sessions::SessionManager>>) -> bool {
    sessions.read().await.is_paused()
}

fn map_flow_state(state: DetectorFlowState) -> FlowState {
    match state {
        DetectorFlowState::DeepFlow => FlowState::DeepFlow,
        DetectorFlowState::ShallowWork => FlowState::ShallowWork,
        DetectorFlowState::Transition => FlowState::Transition,
        DetectorFlowState::Distracted => FlowState::Distracted,
        DetectorFlowState::Exhausted => FlowState::Exhausted,
        DetectorFlowState::Recovering => FlowState::Recovering,
    }
}

#[derive(Debug, Clone)]
pub enum FocusAction {
    Nothing,
    MaintainFocus,
    FocusActivated {
        duration: Duration,
        project: Option<String>,
    },
    FocusDeactivated { summary: SessionSummary },
    FocusPaused,
    FocusResumed,
    GentlyRedirect {
        reason: String,
        suggestion: String,
    },
    ForceBreak {
        reason: String,
        break_duration: Duration,
    },
    MeetingRecovery {
        duration: Duration,
        reason: String,
    },
    RecoveryComplete,
    RecoveryReminder { message: String },
    KidModeActivated {
        duration: Duration,
        reward: String,
    },
    KidProgress { progress: kid_mode::KidProgress },
    KidHomeworkComplete { reward: kid_mode::KidReward },
    DistractionBlocked { app_name: String },
    FlowStateChanged { new_state: FlowState },
}

#[derive(Debug, Clone)]
pub struct SessionSummary {
    pub duration: Duration,
    pub flow_score_avg: f32,
    pub interrupt_count: u32,
    pub apps_used: Vec<String>,
    pub productivity_rating: f32,
}

#[derive(Debug, Clone, Default)]
pub struct FocusStats {
    pub total_focus_hours_this_week: f32,
    pub avg_flow_score: f32,
    pub avg_interrupts_per_hour: f32,
    pub best_focus_day: String,
    pub current_streak_days: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlowState {
    DeepFlow,
    ShallowWork,
    Transition,
    Distracted,
    Exhausted,
    Recovering,
}

use std::collections::BTreeMap;

use unbound_app::prelude::{AppRuntime, Application};
use unbound_ui::theme::ThemeKind;

use crate::views::release_hub::copy::{
    COPY_RH_STATUS_HEALTH_REFRESHED, COPY_RH_STATUS_READY, format_export_success,
};
use crate::views::release_hub::diagnostics::{
    AudioDiagnosticsSummary, DiagnosticsBundle, DiagnosticsBundleInput, DiagnosticsError,
    DiagnosticsPreviewEntry, HardwarePrefsSnapshot, RecoveryAuditSnapshot, RedactionConfig,
    build_diagnostics_bundle, build_diagnostics_preview,
};
use crate::views::release_hub::types::{
    AudioLatencyPreset, HealthCheckItem, HealthLevel, ReleaseChannel, ReleaseHubAction,
    ReleaseHubEvent, ReleaseHubTab, UpdateStage, UpdateTransitionError,
};

#[derive(Debug, Clone)]
pub struct ReleaseHubState {
    pub theme: ThemeKind,
    pub active_tab: ReleaseHubTab,
    pub current_version: String,
    pub channel: ReleaseChannel,
    pub update_stage: UpdateStage,
    pub audio_preset: AudioLatencyPreset,
    pub health_items: Vec<HealthCheckItem>,
    pub diagnostics_input: DiagnosticsBundleInput,
    pub diagnostics_preview: Vec<DiagnosticsPreviewEntry>,
    pub preview_expanded: bool,
    pub last_exported_bundle: Option<DiagnosticsBundle>,
    pub status_notice: String,
    pending_events: Vec<ReleaseHubEvent>,
}

impl Default for ReleaseHubState {
    fn default() -> Self {
        Self::new_sample(ThemeKind::Dark)
    }
}

impl ReleaseHubState {
    pub fn new_sample(theme: ThemeKind) -> Self {
        let mut env_vars = BTreeMap::new();
        env_vars.insert("UNBOUND_THEME".to_string(), "dark".to_string());
        env_vars.insert("UNBOUND_AUDIO_BACKEND".to_string(), "auto".to_string());
        env_vars.insert("RUST_LOG".to_string(), "info".to_string());
        env_vars.insert("LANG".to_string(), "zh_CN.UTF-8".to_string());

        let diagnostics_input = DiagnosticsBundleInput {
            app_version: "1.0.0".to_string(),
            channel: ReleaseChannel::Stable,
            os_family: std::env::consts::OS.to_string(),
            arch: std::env::consts::ARCH.to_string(),
            locale: "zh-CN".to_string(),
            theme: if theme == ThemeKind::Light {
                "light".to_string()
            } else {
                "dark".to_string()
            },
            window_logical_size: [1280, 800],
            audio_summary: AudioDiagnosticsSummary {
                backend_kind: "系统默认音频驱动".to_string(),
                sample_rate_hz: 48_000,
                buffer_frames: 256,
                round_trip_latency_ms: 10.67,
                xrun_count: 0,
            },
            crash_loop_count: 0,
            recovery_audit: RecoveryAuditSnapshot {
                status: "healthy".to_string(),
                read_only: true,
                project_path: None,
                autosave_dir: None,
                valid_slots: 3,
                corrupt_slots: 0,
                recovery_ready: true,
                recommendations: vec!["自动保存快照完整，无需手动干预".to_string()],
            },
            hardware_prefs: HardwarePrefsSnapshot {
                theme: "dark".to_string(),
                locale: "zh-CN".to_string(),
                preferred_sample_rate_hz: 48_000,
                preferred_buffer_frames: 256,
                auto_fallback_safe_audio: true,
            },
            recent_logs: vec![
                "[INFO] 音频引擎已就绪：48000 Hz / 256 帧 / 往返延迟 10.67 ms".to_string(),
                "[INFO] 自动保存守护线程已启动，快照校验全部通过".to_string(),
                "[INFO] 商业发布中心已初始化，离线隐私脱敏引擎待命".to_string(),
            ],
            raw_env_vars: env_vars,
            redaction_config: RedactionConfig::default(),
            extra_attachment_names: Vec::new(),
        };

        let diagnostics_preview = build_diagnostics_preview(&diagnostics_input).unwrap_or_default();

        let health_items = vec![
            HealthCheckItem {
                id: "audio_engine".to_string(),
                title: "音频引擎与时钟同步".to_string(),
                detail: "48000 Hz · 256 帧缓冲 · 零掉帧运行".to_string(),
                level: HealthLevel::Healthy,
                metric_badge: "10.7 ms".to_string(),
            },
            HealthCheckItem {
                id: "render_backend".to_string(),
                title: "图形渲染与高分屏缩放".to_string(),
                detail: "硬件加速渲染链路就绪，帧时稳定低于 16.6 ms".to_string(),
                level: HealthLevel::Healthy,
                metric_badge: "60 Hz".to_string(),
            },
            HealthCheckItem {
                id: "autosave_recovery".to_string(),
                title: "自动保存与崩溃自愈槽位".to_string(),
                detail: "检测到 3 份有效原子快照，无损坏记录".to_string(),
                level: HealthLevel::Healthy,
                metric_badge: "3/3 有效".to_string(),
            },
            HealthCheckItem {
                id: "updater_channel".to_string(),
                title: "增量更新与数字签名校验".to_string(),
                detail: "已绑定商业发行通道，支持离线签名验真与增量差分包".to_string(),
                level: HealthLevel::Healthy,
                metric_badge: "已签名".to_string(),
            },
            HealthCheckItem {
                id: "privacy_guard".to_string(),
                title: "离线隐私脱敏防护".to_string(),
                detail: "路径匿名化、白名单环境过滤与零媒体内容打包已启用".to_string(),
                level: HealthLevel::Healthy,
                metric_badge: "零遥测".to_string(),
            },
        ];

        Self {
            theme,
            active_tab: ReleaseHubTab::Overview,
            current_version: "1.0.0".to_string(),
            channel: ReleaseChannel::Stable,
            update_stage: UpdateStage::UpdateAvailable {
                latest_version: "1.0.1".to_string(),
                release_notes_summary: "优化多轨混音低延迟稳定性，增强离线诊断包脱敏覆盖"
                    .to_string(),
                delta_patch_bytes: 3_450_000,
                full_package_bytes: 28_600_000,
                signature_verified: true,
            },
            audio_preset: AudioLatencyPreset::Balanced,
            health_items,
            diagnostics_input,
            diagnostics_preview,
            preview_expanded: true,
            last_exported_bundle: None,
            status_notice: COPY_RH_STATUS_READY.to_string(),
            pending_events: Vec::new(),
        }
    }

    pub fn refresh_diagnostics_preview(&mut self) -> Result<(), DiagnosticsError> {
        self.diagnostics_preview = build_diagnostics_preview(&self.diagnostics_input)?;
        Ok(())
    }

    pub fn estimated_bundle_bytes(&self) -> usize {
        self.diagnostics_preview
            .iter()
            .map(|entry| entry.estimated_bytes + 128)
            .sum::<usize>()
            + 256
    }

    pub fn begin_update_check(&mut self) -> Result<(), UpdateTransitionError> {
        match self.update_stage {
            UpdateStage::Idle
            | UpdateStage::UpToDate
            | UpdateStage::UpdateAvailable { .. }
            | UpdateStage::Error { .. } => {
                self.update_stage = UpdateStage::Checking;
                Ok(())
            }
            UpdateStage::Checking
            | UpdateStage::Downloading { .. }
            | UpdateStage::Verifying { .. }
            | UpdateStage::ReadyToRestart { .. } => Err(UpdateTransitionError::InvalidTransition),
        }
    }

    pub fn mark_up_to_date(&mut self) -> Result<(), UpdateTransitionError> {
        if matches!(self.update_stage, UpdateStage::Checking) {
            self.update_stage = UpdateStage::UpToDate;
            Ok(())
        } else {
            Err(UpdateTransitionError::InvalidTransition)
        }
    }

    pub fn mark_update_available(
        &mut self,
        latest_version: String,
        release_notes_summary: String,
        delta_patch_bytes: u64,
        full_package_bytes: u64,
        signature_verified: bool,
    ) -> Result<(), UpdateTransitionError> {
        if matches!(self.update_stage, UpdateStage::Checking) {
            self.update_stage = UpdateStage::UpdateAvailable {
                latest_version,
                release_notes_summary,
                delta_patch_bytes,
                full_package_bytes,
                signature_verified,
            };
            Ok(())
        } else {
            Err(UpdateTransitionError::InvalidTransition)
        }
    }

    pub fn start_download(&mut self) -> Result<String, UpdateTransitionError> {
        if let UpdateStage::UpdateAvailable { latest_version, .. } = &self.update_stage {
            let target = latest_version.clone();
            self.update_stage = UpdateStage::Downloading {
                target_version: target.clone(),
                progress_percent: 0,
            };
            Ok(target)
        } else {
            Err(UpdateTransitionError::InvalidTransition)
        }
    }

    pub fn update_download_progress(
        &mut self,
        progress_percent: u8,
    ) -> Result<(), UpdateTransitionError> {
        if progress_percent > 100 {
            return Err(UpdateTransitionError::InvalidProgress(progress_percent));
        }
        if let UpdateStage::Downloading {
            progress_percent: current,
            ..
        } = &mut self.update_stage
        {
            *current = progress_percent;
            Ok(())
        } else {
            Err(UpdateTransitionError::InvalidTransition)
        }
    }

    pub fn begin_verify(&mut self) -> Result<(), UpdateTransitionError> {
        if let UpdateStage::Downloading {
            target_version,
            progress_percent,
        } = &self.update_stage
            && *progress_percent == 100
        {
            self.update_stage = UpdateStage::Verifying {
                target_version: target_version.clone(),
            };
            return Ok(());
        }
        Err(UpdateTransitionError::InvalidTransition)
    }

    pub fn mark_ready_to_restart(&mut self) -> Result<(), UpdateTransitionError> {
        if let UpdateStage::Verifying { target_version } = &self.update_stage {
            self.update_stage = UpdateStage::ReadyToRestart {
                target_version: target_version.clone(),
            };
            Ok(())
        } else {
            Err(UpdateTransitionError::InvalidTransition)
        }
    }

    pub fn fail_update(&mut self, message: String) -> Result<(), UpdateTransitionError> {
        match self.update_stage {
            UpdateStage::Checking
            | UpdateStage::Downloading { .. }
            | UpdateStage::Verifying { .. } => {
                self.update_stage = UpdateStage::Error { message };
                Ok(())
            }
            UpdateStage::Idle
            | UpdateStage::UpToDate
            | UpdateStage::UpdateAvailable { .. }
            | UpdateStage::ReadyToRestart { .. }
            | UpdateStage::Error { .. } => Err(UpdateTransitionError::InvalidTransition),
        }
    }

    pub fn export_offline_diagnostics(
        &mut self,
        timestamp_utc: &str,
    ) -> Result<&DiagnosticsBundle, DiagnosticsError> {
        let bundle = build_diagnostics_bundle(&self.diagnostics_input, timestamp_utc)?;
        let file_name = bundle.file_name.clone();
        let total_bytes = bundle.zip_bytes.len();
        let redaction_count = bundle.redaction_report.total_redactions();
        self.status_notice = format_export_success(&file_name, total_bytes, redaction_count);
        self.pending_events
            .push(ReleaseHubEvent::DiagnosticsBundleExported {
                file_name,
                total_bytes,
                redaction_count,
            });
        self.last_exported_bundle = Some(bundle);
        self.last_exported_bundle
            .as_ref()
            .ok_or(DiagnosticsError::SerializationFailed)
    }

    pub fn apply_action(&mut self, action: ReleaseHubAction) -> bool {
        match action {
            ReleaseHubAction::SelectTab(tab) => {
                if self.active_tab == tab {
                    return false;
                }
                self.active_tab = tab;
                true
            }
            ReleaseHubAction::SelectChannel(channel) => {
                if self.channel == channel {
                    return false;
                }
                self.channel = channel;
                self.diagnostics_input.channel = channel;
                let _ = self.refresh_diagnostics_preview();
                self.pending_events
                    .push(ReleaseHubEvent::ChannelChanged(channel));
                true
            }
            ReleaseHubAction::SelectLatencyPreset(preset) => {
                if self.audio_preset == preset {
                    return false;
                }
                self.audio_preset = preset;
                self.diagnostics_input.audio_summary.sample_rate_hz = preset.sample_rate_hz();
                self.diagnostics_input.audio_summary.buffer_frames =
                    preset.recommended_buffer_frames();
                self.diagnostics_input.audio_summary.round_trip_latency_ms =
                    preset.estimated_round_trip_ms();
                self.diagnostics_input
                    .hardware_prefs
                    .preferred_sample_rate_hz = preset.sample_rate_hz();
                self.diagnostics_input
                    .hardware_prefs
                    .preferred_buffer_frames = preset.recommended_buffer_frames();
                let _ = self.refresh_diagnostics_preview();
                self.pending_events
                    .push(ReleaseHubEvent::LatencyPresetSelected(preset));
                true
            }
            ReleaseHubAction::CheckForUpdates => {
                if self.begin_update_check().is_ok() {
                    self.pending_events
                        .push(ReleaseHubEvent::UpdateCheckRequested);
                    true
                } else {
                    false
                }
            }
            ReleaseHubAction::StartUpdateDownload => {
                if let Ok(target) = self.start_download() {
                    self.pending_events
                        .push(ReleaseHubEvent::UpdateDownloadStarted(target));
                    true
                } else {
                    false
                }
            }
            ReleaseHubAction::RequestRestartToApply => {
                if let UpdateStage::ReadyToRestart { target_version } = &self.update_stage {
                    self.pending_events
                        .push(ReleaseHubEvent::RestartToApplyRequested(
                            target_version.clone(),
                        ));
                    true
                } else {
                    false
                }
            }
            ReleaseHubAction::RefreshHealthChecks => {
                let _ = self.refresh_diagnostics_preview();
                self.status_notice = COPY_RH_STATUS_HEALTH_REFRESHED.to_string();
                self.pending_events
                    .push(ReleaseHubEvent::HealthCheckRefreshed);
                true
            }
            ReleaseHubAction::ToggleDiagnosticsPreview => {
                self.preview_expanded = !self.preview_expanded;
                true
            }
            ReleaseHubAction::ExportDiagnosticsBundle => {
                self.export_offline_diagnostics("20261230-120000").is_ok()
            }
        }
    }

    pub fn drain_events(&mut self) -> Vec<ReleaseHubEvent> {
        std::mem::take(&mut self.pending_events)
    }
}

pub fn apply_release_hub_action<A: Application<State = ReleaseHubState>>(
    state: &mut ReleaseHubState,
    runtime: &mut AppRuntime<A>,
    action: ReleaseHubAction,
) -> bool {
    let changed = state.apply_action(action);
    if changed {
        runtime.state_mut().clone_from(state);
    }
    changed
}

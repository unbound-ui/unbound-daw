use unbound_app::prelude::{AppRuntime, Application};
use unbound_ui::theme::ThemeKind;

use crate::views::perf_export_hud::a11y::A11yFocusRing;
use crate::views::perf_export_hud::copy::{
    COPY_STATUS_BACKUP_REQUESTED, COPY_STATUS_CEILING_REJECTED, COPY_STATUS_CEILING_UPDATED,
    COPY_STATUS_EXPORT_CANCELLED, COPY_STATUS_EXPORT_NO_STEMS, COPY_STATUS_EXPORT_STARTED,
    COPY_STATUS_FOCUS_MOVED, COPY_STATUS_FORMAT_UPDATED, COPY_STATUS_FREEZE_EMITTED,
    COPY_STATUS_HUD_MODE_UPDATED, COPY_STATUS_LOUDNESS_UPDATED, COPY_STATUS_NO_FREEZABLE_TRACK,
    COPY_STATUS_PRESET_LOADED, COPY_STATUS_READY, COPY_STATUS_RECOVER_REQUESTED,
    COPY_STATUS_SCOPE_UPDATED, COPY_STATUS_XRUN_RESET,
};
use crate::views::perf_export_hud::types::{
    A11yNavKey, CrashBackupStatus, ExportAuditSummary, ExportJobRequest, ExportProgressState,
    ExportScope, ExportWizardConfig, HudDisplayMode, KEY_EXPORT_BACKUP_BTN, KEY_EXPORT_RECOVER_BTN,
    KEY_EXPORT_START_BTN, KEY_HUD_FREEZE_HOTSPOT_BTN, KEY_HUD_RESET_XRUN_BTN,
    KEY_HUD_TOGGLE_MODE_BTN, MAX_TRUE_PEAK_CEILING_DBTP, MIN_TRUE_PEAK_CEILING_DBTP,
    PerfExportHudAction, PerfExportHudError, PerfExportHudEvent, PerfTelemetrySnapshot,
    PresetRowItem,
};

#[derive(Debug, Clone, PartialEq)]
pub struct PerfExportHudState {
    pub theme: ThemeKind,
    pub hud_mode: HudDisplayMode,
    pub telemetry: PerfTelemetrySnapshot,
    pub export_config: ExportWizardConfig,
    pub export_progress: ExportProgressState,
    pub last_audit_summary: Option<ExportAuditSummary>,
    pub backup_status: CrashBackupStatus,
    pub preset_rows: Vec<PresetRowItem>,
    pub focus_ring: A11yFocusRing,
    pub status_message: String,
    pub emitted_events: Vec<PerfExportHudEvent>,
    pub revision: u64,
}

impl Default for PerfExportHudState {
    fn default() -> Self {
        let presets = default_preset_rows();
        let focus_ring = A11yFocusRing::build(&presets);
        Self {
            theme: ThemeKind::Dark,
            hud_mode: HudDisplayMode::ExpandedDetail,
            telemetry: PerfTelemetrySnapshot::default(),
            export_config: ExportWizardConfig::default(),
            export_progress: ExportProgressState::Idle,
            last_audit_summary: None,
            backup_status: CrashBackupStatus::default(),
            preset_rows: presets,
            focus_ring,
            status_message: COPY_STATUS_READY.to_string(),
            emitted_events: Vec::new(),
            revision: 0,
        }
    }
}

pub fn default_preset_rows() -> Vec<PresetRowItem> {
    vec![
        PresetRowItem {
            preset_id: "synth-warm-pad".to_string(),
            display_name: "温暖模拟铺底".to_string(),
            category_label: "合成音色".to_string(),
            is_loaded: true,
        },
        PresetRowItem {
            preset_id: "drum-punch-kit".to_string(),
            display_name: "紧凑流行鼓组".to_string(),
            category_label: "鼓组采样".to_string(),
            is_loaded: false,
        },
        PresetRowItem {
            preset_id: "master-streaming-clean".to_string(),
            display_name: "流媒体透明母带".to_string(),
            category_label: "母带链路".to_string(),
            is_loaded: false,
        },
    ]
}

impl PerfExportHudState {
    pub fn new(theme: ThemeKind, hud_mode: HudDisplayMode, presets: Vec<PresetRowItem>) -> Self {
        let focus_ring = A11yFocusRing::build(&presets);
        Self {
            theme,
            hud_mode,
            focus_ring,
            preset_rows: presets,
            ..Self::default()
        }
    }

    pub fn validate_export_config(&self) -> Result<ExportJobRequest, PerfExportHudError> {
        let ceiling = self.export_config.true_peak_ceiling_dbtp;
        if !ceiling.is_finite() {
            return Err(PerfExportHudError::NonFiniteValue);
        }
        if ceiling > MAX_TRUE_PEAK_CEILING_DBTP {
            return Err(PerfExportHudError::TruePeakCeilingAboveLimit {
                ceiling,
                max_allowed: MAX_TRUE_PEAK_CEILING_DBTP,
            });
        }
        if ceiling < MIN_TRUE_PEAK_CEILING_DBTP {
            return Err(PerfExportHudError::TruePeakCeilingBelowMinimum {
                ceiling,
                min_allowed: MIN_TRUE_PEAK_CEILING_DBTP,
            });
        }
        if self.export_config.output_title.trim().is_empty() {
            return Err(PerfExportHudError::EmptyOutputTitle);
        }
        if self.export_config.scope == ExportScope::SelectedStems
            && self.export_config.selected_stem_ids.is_empty()
        {
            return Err(PerfExportHudError::NoSelectedStemsForScope);
        }
        Ok(ExportJobRequest {
            format: self.export_config.format,
            scope: self.export_config.scope,
            loudness_target: self.export_config.loudness_target,
            true_peak_ceiling_dbtp: ceiling,
            selected_stem_ids: self.export_config.selected_stem_ids.clone(),
            output_title: self.export_config.output_title.trim().to_string(),
        })
    }

    pub fn drain_events(&mut self) -> Vec<PerfExportHudEvent> {
        std::mem::take(&mut self.emitted_events)
    }

    pub fn apply_action(
        &mut self,
        action: PerfExportHudAction,
    ) -> Result<bool, PerfExportHudError> {
        let changed = match action {
            PerfExportHudAction::ToggleHudDisplayMode => {
                self.hud_mode = match self.hud_mode {
                    HudDisplayMode::CompactTopBar => HudDisplayMode::ExpandedDetail,
                    HudDisplayMode::ExpandedDetail => HudDisplayMode::CompactTopBar,
                };
                self.status_message = COPY_STATUS_HUD_MODE_UPDATED.to_string();
                true
            }
            PerfExportHudAction::SetHudDisplayMode(mode) => {
                let diff = self.hud_mode != mode;
                self.hud_mode = mode;
                if diff {
                    self.status_message = COPY_STATUS_HUD_MODE_UPDATED.to_string();
                }
                diff
            }
            PerfExportHudAction::UpdateTelemetry(snapshot) => {
                let diff = self.telemetry != snapshot;
                self.telemetry = snapshot;
                diff
            }
            PerfExportHudAction::ResetXrunCounter => {
                let diff = self.telemetry.xrun_count != 0;
                self.telemetry.xrun_count = 0;
                self.status_message = COPY_STATUS_XRUN_RESET.to_string();
                diff
            }
            PerfExportHudAction::TriggerFreezeHotspotSuggestion => {
                let Some(hotspot) = self.telemetry.top_freezable_hotspot().cloned() else {
                    self.status_message = COPY_STATUS_NO_FREEZABLE_TRACK.to_string();
                    return Err(PerfExportHudError::NoFreezableHotspotTrack);
                };
                self.emitted_events
                    .push(PerfExportHudEvent::SuggestFreezeHotspotTrack {
                        track_id: hotspot.track_id,
                        track_name: hotspot.track_name,
                    });
                self.status_message = COPY_STATUS_FREEZE_EMITTED.to_string();
                true
            }
            PerfExportHudAction::SelectExportFormat(format) => {
                let diff = self.export_config.format != format;
                self.export_config.format = format;
                self.status_message = COPY_STATUS_FORMAT_UPDATED.to_string();
                diff
            }
            PerfExportHudAction::SelectExportScope(scope) => {
                let diff = self.export_config.scope != scope;
                self.export_config.scope = scope;
                self.status_message = COPY_STATUS_SCOPE_UPDATED.to_string();
                diff
            }
            PerfExportHudAction::SelectLoudnessTarget(target) => {
                let diff = self.export_config.loudness_target != target;
                self.export_config.loudness_target = target;
                self.status_message = COPY_STATUS_LOUDNESS_UPDATED.to_string();
                diff
            }
            PerfExportHudAction::SetTruePeakCeiling(ceiling) => {
                if !ceiling.is_finite() {
                    return Err(PerfExportHudError::NonFiniteValue);
                }
                if ceiling > MAX_TRUE_PEAK_CEILING_DBTP {
                    self.status_message = COPY_STATUS_CEILING_REJECTED.to_string();
                    return Err(PerfExportHudError::TruePeakCeilingAboveLimit {
                        ceiling,
                        max_allowed: MAX_TRUE_PEAK_CEILING_DBTP,
                    });
                }
                if ceiling < MIN_TRUE_PEAK_CEILING_DBTP {
                    return Err(PerfExportHudError::TruePeakCeilingBelowMinimum {
                        ceiling,
                        min_allowed: MIN_TRUE_PEAK_CEILING_DBTP,
                    });
                }
                let diff = (self.export_config.true_peak_ceiling_dbtp - ceiling).abs() > 1e-6;
                self.export_config.true_peak_ceiling_dbtp = ceiling;
                self.status_message = COPY_STATUS_CEILING_UPDATED.to_string();
                diff
            }
            PerfExportHudAction::StepTruePeakCeiling(delta) => {
                if !delta.is_finite() {
                    return Err(PerfExportHudError::NonFiniteValue);
                }
                let target = (self.export_config.true_peak_ceiling_dbtp + delta)
                    .clamp(MIN_TRUE_PEAK_CEILING_DBTP, MAX_TRUE_PEAK_CEILING_DBTP);
                let rounded = (target * 10.0).round() / 10.0;
                let diff = (self.export_config.true_peak_ceiling_dbtp - rounded).abs() > 1e-6;
                self.export_config.true_peak_ceiling_dbtp = rounded;
                self.status_message = COPY_STATUS_CEILING_UPDATED.to_string();
                diff
            }
            PerfExportHudAction::SetSelectedStemIds(ids) => {
                let diff = self.export_config.selected_stem_ids != ids;
                self.export_config.selected_stem_ids = ids;
                diff
            }
            PerfExportHudAction::SetOutputTitle(title) => {
                let diff = self.export_config.output_title != title;
                self.export_config.output_title = title;
                diff
            }
            PerfExportHudAction::StartExport => match self.validate_export_config() {
                Ok(request) => {
                    self.export_progress = ExportProgressState::Running {
                        progress_percent: 5.0,
                        current_item: request.output_title.clone(),
                    };
                    self.emitted_events
                        .push(PerfExportHudEvent::ExportRequested(request));
                    self.status_message = COPY_STATUS_EXPORT_STARTED.to_string();
                    true
                }
                Err(err) => {
                    if matches!(err, PerfExportHudError::NoSelectedStemsForScope) {
                        self.status_message = COPY_STATUS_EXPORT_NO_STEMS.to_string();
                    } else if matches!(err, PerfExportHudError::TruePeakCeilingAboveLimit { .. }) {
                        self.status_message = COPY_STATUS_CEILING_REJECTED.to_string();
                    }
                    return Err(err);
                }
            },
            PerfExportHudAction::CancelExport => {
                let diff = !matches!(self.export_progress, ExportProgressState::Idle);
                self.export_progress = ExportProgressState::Idle;
                self.emitted_events
                    .push(PerfExportHudEvent::ExportCancelled);
                self.status_message = COPY_STATUS_EXPORT_CANCELLED.to_string();
                diff
            }
            PerfExportHudAction::UpdateExportProgress(progress) => {
                let diff = self.export_progress != progress;
                self.export_progress = progress;
                diff
            }
            PerfExportHudAction::RecordExportAudit(summary) => {
                self.export_progress = ExportProgressState::Completed;
                self.last_audit_summary = Some(summary);
                true
            }
            PerfExportHudAction::SetBackupStatus(status) => {
                let diff = self.backup_status != status;
                self.backup_status = status;
                diff
            }
            PerfExportHudAction::RequestManualBackup => {
                self.backup_status = CrashBackupStatus::BackupInProgress;
                self.emitted_events
                    .push(PerfExportHudEvent::BackupSnapshotRequested);
                self.status_message = COPY_STATUS_BACKUP_REQUESTED.to_string();
                true
            }
            PerfExportHudAction::RecoverLatestSnapshot => {
                self.emitted_events
                    .push(PerfExportHudEvent::RecoverSnapshotRequested);
                self.status_message = COPY_STATUS_RECOVER_REQUESTED.to_string();
                true
            }
            PerfExportHudAction::LoadPresetRow(preset_id) => {
                if !self
                    .preset_rows
                    .iter()
                    .any(|item| item.preset_id == preset_id)
                {
                    return Err(PerfExportHudError::UnknownPresetId(preset_id));
                }
                for item in &mut self.preset_rows {
                    item.is_loaded = item.preset_id == preset_id;
                }
                self.emitted_events
                    .push(PerfExportHudEvent::LoadPresetRequested(preset_id));
                self.status_message = COPY_STATUS_PRESET_LOADED.to_string();
                true
            }
            PerfExportHudAction::NavigateFocus(key) => match key {
                A11yNavKey::Tab | A11yNavKey::ArrowDown => {
                    let moved = self.focus_ring.move_next();
                    if moved {
                        self.status_message = COPY_STATUS_FOCUS_MOVED.to_string();
                    }
                    moved
                }
                A11yNavKey::ShiftTab | A11yNavKey::ArrowUp => {
                    let moved = self.focus_ring.move_prev();
                    if moved {
                        self.status_message = COPY_STATUS_FOCUS_MOVED.to_string();
                    }
                    moved
                }
                A11yNavKey::Enter | A11yNavKey::Space => {
                    if let Some(preset_id) = self.focus_ring.focused_preset_id().map(str::to_string)
                    {
                        return self.apply_action(PerfExportHudAction::LoadPresetRow(preset_id));
                    }
                    match self.focus_ring.active_widget_key() {
                        Some(KEY_HUD_TOGGLE_MODE_BTN) => {
                            return self.apply_action(PerfExportHudAction::ToggleHudDisplayMode);
                        }
                        Some(KEY_HUD_FREEZE_HOTSPOT_BTN) => {
                            return self
                                .apply_action(PerfExportHudAction::TriggerFreezeHotspotSuggestion);
                        }
                        Some(KEY_HUD_RESET_XRUN_BTN) => {
                            return self.apply_action(PerfExportHudAction::ResetXrunCounter);
                        }
                        Some(KEY_EXPORT_START_BTN) => {
                            return self.apply_action(PerfExportHudAction::StartExport);
                        }
                        Some(KEY_EXPORT_BACKUP_BTN) => {
                            return self.apply_action(PerfExportHudAction::RequestManualBackup);
                        }
                        Some(KEY_EXPORT_RECOVER_BTN) => {
                            return self.apply_action(PerfExportHudAction::RecoverLatestSnapshot);
                        }
                        _ => false,
                    }
                }
                A11yNavKey::Escape => {
                    if self.hud_mode == HudDisplayMode::ExpandedDetail {
                        self.hud_mode = HudDisplayMode::CompactTopBar;
                        self.status_message = COPY_STATUS_HUD_MODE_UPDATED.to_string();
                        true
                    } else {
                        false
                    }
                }
            },
            PerfExportHudAction::FocusWidget(widget_key) => {
                let moved = self.focus_ring.focus_widget(widget_key);
                if moved {
                    self.status_message = COPY_STATUS_FOCUS_MOVED.to_string();
                }
                moved
            }
            PerfExportHudAction::SetTheme(theme) => {
                let diff = self.theme != theme;
                self.theme = theme;
                diff
            }
        };

        if changed {
            self.revision = self.revision.saturating_add(1);
        }
        Ok(changed)
    }
}

pub fn apply_perf_export_action<A: Application>(
    state: &mut PerfExportHudState,
    runtime: &mut AppRuntime<A>,
    action: PerfExportHudAction,
) -> Result<bool, PerfExportHudError> {
    let result = state.apply_action(action);
    if matches!(result, Ok(true)) || result.is_err() {
        runtime.invalidate();
    }
    result
}

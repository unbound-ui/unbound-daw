use unbound_app::prelude::{AppRuntime, Application, DirtyFlags};
use unbound_ui::theme::ThemeKind;

use crate::views::streaming_delivery::copy::{
    COPY_STATUS_EMPTY_STEMS, COPY_STATUS_EXPORT_CANCELLED, COPY_STATUS_EXPORT_STARTED,
    COPY_STATUS_INVALID_CEILING, COPY_STATUS_INVALID_TARGET, COPY_STATUS_READY,
};
use crate::views::streaming_delivery::types::{
    ComplianceCertificatePreview, DeliveryNavKey, DeliveryProgressState, DitherModeOption,
    KEY_DELIVERY_CEILING_DOWN_BTN, KEY_DELIVERY_CEILING_UP_BTN, KEY_DELIVERY_DITHER_BTN_BASE,
    KEY_DELIVERY_FORMAT_BTN_BASE, KEY_DELIVERY_LIMITER_BTN, KEY_DELIVERY_PRESET_BTN_BASE,
    KEY_DELIVERY_SCOPE_BTN_BASE, KEY_DELIVERY_SELECT_ALL_STEMS_BTN, KEY_DELIVERY_START_BTN,
    KEY_DELIVERY_TARGET_DOWN_BTN, KEY_DELIVERY_TARGET_UP_BTN, StemExportScopeOption,
    StemSelectionItem, StreamingDeliveryAction, StreamingDeliveryConfig, StreamingDeliveryError,
    StreamingDeliveryEvent, StreamingDeliveryRequest, StreamingFormatOption,
    StreamingPresetOption, indexed_delivery_key,
};

#[derive(Debug, Clone)]
pub struct StreamingDeliveryWizardState {
    pub theme: ThemeKind,
    pub config: StreamingDeliveryConfig,
    pub stems: Vec<StemSelectionItem>,
    pub progress: DeliveryProgressState,
    pub certificate_preview: Option<ComplianceCertificatePreview>,
    pub status_message: String,
    pub focused_widget: Option<u64>,
    pub revision: u64,
    pending_events: Vec<StreamingDeliveryEvent>,
}

impl Default for StreamingDeliveryWizardState {
    fn default() -> Self {
        Self::new(ThemeKind::Dark, default_stem_items())
    }
}

pub fn default_stem_items() -> Vec<StemSelectionItem> {
    vec![
        StemSelectionItem {
            track_id: 1,
            track_name: "主合成器铺底".to_string(),
            selected: true,
        },
        StemSelectionItem {
            track_id: 2,
            track_name: "律动鼓组".to_string(),
            selected: true,
        },
        StemSelectionItem {
            track_id: 3,
            track_name: "低音贝斯".to_string(),
            selected: true,
        },
    ]
}

impl StreamingDeliveryWizardState {
    pub fn new(theme: ThemeKind, stems: Vec<StemSelectionItem>) -> Self {
        Self {
            theme,
            config: StreamingDeliveryConfig::default(),
            stems,
            progress: DeliveryProgressState::Idle,
            certificate_preview: None,
            status_message: COPY_STATUS_READY.to_string(),
            focused_widget: None,
            revision: 0,
            pending_events: Vec::new(),
        }
    }

    pub fn drain_events(&mut self) -> Vec<StreamingDeliveryEvent> {
        std::mem::take(&mut self.pending_events)
    }

    pub fn selected_stem_ids(&self) -> Vec<u64> {
        self.stems
            .iter()
            .filter(|s| s.selected)
            .map(|s| s.track_id)
            .collect()
    }

    pub fn focus_ring(&self) -> Vec<u64> {
        let mut keys = Vec::new();
        for idx in 0..StreamingPresetOption::ALL.len() {
            keys.push(indexed_delivery_key(KEY_DELIVERY_PRESET_BTN_BASE, idx));
        }
        for idx in 0..StreamingFormatOption::ALL.len() {
            keys.push(indexed_delivery_key(KEY_DELIVERY_FORMAT_BTN_BASE, idx));
        }
        for idx in 0..DitherModeOption::ALL.len() {
            keys.push(indexed_delivery_key(KEY_DELIVERY_DITHER_BTN_BASE, idx));
        }
        keys.push(KEY_DELIVERY_LIMITER_BTN);
        for idx in 0..StemExportScopeOption::ALL.len() {
            keys.push(indexed_delivery_key(KEY_DELIVERY_SCOPE_BTN_BASE, idx));
        }
        keys.push(KEY_DELIVERY_SELECT_ALL_STEMS_BTN);
        keys.push(KEY_DELIVERY_TARGET_DOWN_BTN);
        keys.push(KEY_DELIVERY_TARGET_UP_BTN);
        keys.push(KEY_DELIVERY_CEILING_DOWN_BTN);
        keys.push(KEY_DELIVERY_CEILING_UP_BTN);
        keys.push(KEY_DELIVERY_START_BTN);
        keys
    }

    pub fn apply_action(
        &mut self,
        action: StreamingDeliveryAction,
    ) -> Result<bool, StreamingDeliveryError> {
        match action {
            StreamingDeliveryAction::SelectPreset(preset) => {
                self.config.preset = preset;
                if preset != StreamingPresetOption::Custom {
                    self.config.target_lufs = preset.default_target_lufs();
                    self.config.true_peak_ceiling_dbtp = preset.default_ceiling_dbtp();
                }
                self.revision = self.revision.wrapping_add(1);
                Ok(true)
            }
            StreamingDeliveryAction::SelectFormat(format) => {
                self.config.format = format;
                self.revision = self.revision.wrapping_add(1);
                Ok(true)
            }
            StreamingDeliveryAction::SelectDitherMode(mode) => {
                self.config.dither_mode = mode;
                self.revision = self.revision.wrapping_add(1);
                Ok(true)
            }
            StreamingDeliveryAction::ToggleTruePeakLimiter => {
                self.config.enable_true_peak_limiter = !self.config.enable_true_peak_limiter;
                self.revision = self.revision.wrapping_add(1);
                Ok(true)
            }
            StreamingDeliveryAction::SelectScope(scope) => {
                self.config.scope = scope;
                self.revision = self.revision.wrapping_add(1);
                Ok(true)
            }
            StreamingDeliveryAction::ToggleStemTrack(track_id) => {
                if let Some(item) = self.stems.iter_mut().find(|s| s.track_id == track_id) {
                    item.selected = !item.selected;
                    self.revision = self.revision.wrapping_add(1);
                    return Ok(true);
                }
                Ok(false)
            }
            StreamingDeliveryAction::SelectAllStems => {
                for item in &mut self.stems {
                    item.selected = true;
                }
                self.revision = self.revision.wrapping_add(1);
                Ok(true)
            }
            StreamingDeliveryAction::StepTargetLufs(delta) => {
                let next = (self.config.target_lufs + delta).clamp(-70.0, -0.5);
                self.config.preset = StreamingPresetOption::Custom;
                self.config.target_lufs = next;
                self.revision = self.revision.wrapping_add(1);
                Ok(true)
            }
            StreamingDeliveryAction::SetTargetLufs(value) => {
                if !value.is_finite() || !(-70.0..=-0.1).contains(&value) {
                    self.status_message = COPY_STATUS_INVALID_TARGET.to_string();
                    return Err(StreamingDeliveryError::InvalidTargetLufs(value));
                }
                self.config.preset = StreamingPresetOption::Custom;
                self.config.target_lufs = value;
                self.revision = self.revision.wrapping_add(1);
                Ok(true)
            }
            StreamingDeliveryAction::StepTruePeakCeiling(delta) => {
                let next = (self.config.true_peak_ceiling_dbtp + delta).clamp(-12.0, 0.0);
                self.config.preset = StreamingPresetOption::Custom;
                self.config.true_peak_ceiling_dbtp = next;
                self.revision = self.revision.wrapping_add(1);
                Ok(true)
            }
            StreamingDeliveryAction::SetTruePeakCeiling(value) => {
                if !value.is_finite() || !(-48.0..=0.0).contains(&value) {
                    self.status_message = COPY_STATUS_INVALID_CEILING.to_string();
                    return Err(StreamingDeliveryError::InvalidTruePeakCeiling(value));
                }
                self.config.preset = StreamingPresetOption::Custom;
                self.config.true_peak_ceiling_dbtp = value;
                self.revision = self.revision.wrapping_add(1);
                Ok(true)
            }
            StreamingDeliveryAction::StartExport => {
                let selected = self.selected_stem_ids();
                if self.config.scope == StemExportScopeOption::SelectedStems && selected.is_empty()
                {
                    self.status_message = COPY_STATUS_EMPTY_STEMS.to_string();
                    return Err(StreamingDeliveryError::EmptyStemSelection);
                }
                self.progress = DeliveryProgressState::Running {
                    progress_percent: 5.0,
                    current_label: self.config.output_title.clone(),
                };
                self.status_message = COPY_STATUS_EXPORT_STARTED.to_string();
                self.pending_events
                    .push(StreamingDeliveryEvent::ExportRequested(
                        StreamingDeliveryRequest {
                            config: self.config.clone(),
                            selected_stem_ids: selected,
                        },
                    ));
                self.revision = self.revision.wrapping_add(1);
                Ok(true)
            }
            StreamingDeliveryAction::CancelExport => {
                self.progress = DeliveryProgressState::Idle;
                self.status_message = COPY_STATUS_EXPORT_CANCELLED.to_string();
                self.pending_events
                    .push(StreamingDeliveryEvent::ExportCancelled);
                self.revision = self.revision.wrapping_add(1);
                Ok(true)
            }
            StreamingDeliveryAction::UpdateProgress {
                progress_percent,
                current_label,
            } => {
                self.progress = DeliveryProgressState::Running {
                    progress_percent: progress_percent.clamp(0.0, 100.0),
                    current_label,
                };
                self.revision = self.revision.wrapping_add(1);
                Ok(true)
            }
            StreamingDeliveryAction::RecordCertificatePreview(preview) => {
                self.progress = DeliveryProgressState::Completed;
                self.certificate_preview = Some(preview);
                self.revision = self.revision.wrapping_add(1);
                Ok(true)
            }
            StreamingDeliveryAction::RecordExportFailure(reason) => {
                self.progress = DeliveryProgressState::Failed(reason.clone());
                self.status_message = reason;
                self.revision = self.revision.wrapping_add(1);
                Ok(true)
            }
            StreamingDeliveryAction::SetTheme(theme) => {
                self.theme = theme;
                self.revision = self.revision.wrapping_add(1);
                Ok(true)
            }
            StreamingDeliveryAction::FocusWidget(key) => {
                self.focused_widget = Some(key);
                self.revision = self.revision.wrapping_add(1);
                Ok(true)
            }
            StreamingDeliveryAction::NavigateFocus(key) => self.handle_nav_key(key),
        }
    }

    fn handle_nav_key(&mut self, key: DeliveryNavKey) -> Result<bool, StreamingDeliveryError> {
        let ring = self.focus_ring();
        if ring.is_empty() {
            return Ok(false);
        }
        match key {
            DeliveryNavKey::Tab => {
                let next_idx = self
                    .focused_widget
                    .and_then(|k| ring.iter().position(|&item| item == k))
                    .map_or(0, |idx| (idx + 1) % ring.len());
                self.focused_widget = Some(ring[next_idx]);
                self.revision = self.revision.wrapping_add(1);
                Ok(true)
            }
            DeliveryNavKey::ShiftTab => {
                let prev_idx = self
                    .focused_widget
                    .and_then(|k| ring.iter().position(|&item| item == k))
                    .map_or(ring.len() - 1, |idx| {
                        if idx == 0 { ring.len() - 1 } else { idx - 1 }
                    });
                self.focused_widget = Some(ring[prev_idx]);
                self.revision = self.revision.wrapping_add(1);
                Ok(true)
            }
            DeliveryNavKey::Enter | DeliveryNavKey::Space => {
                let Some(focused) = self.focused_widget else {
                    return Ok(false);
                };
                if focused == KEY_DELIVERY_LIMITER_BTN {
                    return self.apply_action(StreamingDeliveryAction::ToggleTruePeakLimiter);
                }
                if focused == KEY_DELIVERY_START_BTN {
                    return self.apply_action(StreamingDeliveryAction::StartExport);
                }
                if focused == KEY_DELIVERY_SELECT_ALL_STEMS_BTN {
                    return self.apply_action(StreamingDeliveryAction::SelectAllStems);
                }
                for (idx, preset) in StreamingPresetOption::ALL.iter().copied().enumerate() {
                    if focused == indexed_delivery_key(KEY_DELIVERY_PRESET_BTN_BASE, idx) {
                        return self.apply_action(StreamingDeliveryAction::SelectPreset(preset));
                    }
                }
                for (idx, fmt) in StreamingFormatOption::ALL.iter().copied().enumerate() {
                    if focused == indexed_delivery_key(KEY_DELIVERY_FORMAT_BTN_BASE, idx) {
                        return self.apply_action(StreamingDeliveryAction::SelectFormat(fmt));
                    }
                }
                Ok(false)
            }
        }
    }
}

pub fn apply_streaming_delivery_action<A: Application>(
    state: &mut StreamingDeliveryWizardState,
    runtime: &mut AppRuntime<A>,
    action: StreamingDeliveryAction,
) -> Result<bool, StreamingDeliveryError> {
    let changed = state.apply_action(action)?;
    if changed {
        runtime.invalidate(DirtyFlags::ALL);
    }
    Ok(changed)
}

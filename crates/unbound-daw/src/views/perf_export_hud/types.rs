use unbound_ui::math::Vec2;
use unbound_ui::theme::ThemeKind;

pub const TRUE_PEAK_ALERT_THRESHOLD_DBTP: f64 = -1.0;
pub const MIN_TRUE_PEAK_CEILING_DBTP: f64 = -6.0;
pub const MAX_TRUE_PEAK_CEILING_DBTP: f64 = -1.0;
pub const CPU_WARNING_THRESHOLD_PERCENT: f32 = 70.0;
pub const CPU_CRITICAL_THRESHOLD_PERCENT: f32 = 88.0;

pub const fn perf_hud_key(name: &str) -> u64 {
    let bytes = name.as_bytes();
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut i = 0;
    while i < bytes.len() {
        hash ^= bytes[i] as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
        i += 1;
    }
    hash
}

pub const fn indexed_perf_key(base: u64, index: usize) -> u64 {
    base ^ ((index as u64 + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15))
}

pub const KEY_PERF_EXPORT_ROOT: u64 = perf_hud_key("daw_perf_export_root");
pub const KEY_PERF_EXPORT_SCROLL: u64 = perf_hud_key("daw_perf_export_scroll");
pub const KEY_HUD_PANEL: u64 = perf_hud_key("daw_perf_hud_panel");
pub const KEY_HUD_HEADER: u64 = perf_hud_key("daw_perf_hud_header");
pub const KEY_HUD_TOGGLE_MODE_BTN: u64 = perf_hud_key("daw_perf_hud_toggle_mode_btn");
pub const KEY_HUD_FREEZE_HOTSPOT_BTN: u64 = perf_hud_key("daw_perf_hud_freeze_hotspot_btn");
pub const KEY_HUD_RESET_XRUN_BTN: u64 = perf_hud_key("daw_perf_hud_reset_xrun_btn");
pub const KEY_HUD_BUDGET_CANVAS: u64 = perf_hud_key("daw_perf_hud_budget_canvas");
pub const KEY_HUD_HOTSPOT_LIST: u64 = perf_hud_key("daw_perf_hud_hotspot_list");
pub const KEY_HUD_HOTSPOT_ROW_BASE: u64 = perf_hud_key("daw_perf_hud_hotspot_row");

pub const KEY_EXPORT_PANEL: u64 = perf_hud_key("daw_export_wizard_panel");
pub const KEY_EXPORT_HEADER: u64 = perf_hud_key("daw_export_wizard_header");
pub const KEY_EXPORT_FORMAT_ROW: u64 = perf_hud_key("daw_export_wizard_format_row");
pub const KEY_EXPORT_FORMAT_BTN_BASE: u64 = perf_hud_key("daw_export_wizard_format_btn");
pub const KEY_EXPORT_SCOPE_ROW: u64 = perf_hud_key("daw_export_wizard_scope_row");
pub const KEY_EXPORT_SCOPE_BTN_BASE: u64 = perf_hud_key("daw_export_wizard_scope_btn");
pub const KEY_EXPORT_LOUDNESS_ROW: u64 = perf_hud_key("daw_export_wizard_loudness_row");
pub const KEY_EXPORT_LOUDNESS_BTN_BASE: u64 = perf_hud_key("daw_export_wizard_loudness_btn");
pub const KEY_EXPORT_CEILING_DOWN_BTN: u64 = perf_hud_key("daw_export_wizard_ceiling_down_btn");
pub const KEY_EXPORT_CEILING_UP_BTN: u64 = perf_hud_key("daw_export_wizard_ceiling_up_btn");
pub const KEY_EXPORT_START_BTN: u64 = perf_hud_key("daw_export_wizard_start_btn");
pub const KEY_EXPORT_CANCEL_BTN: u64 = perf_hud_key("daw_export_wizard_cancel_btn");
pub const KEY_EXPORT_PROGRESS_CANVAS: u64 = perf_hud_key("daw_export_wizard_progress_canvas");
pub const KEY_EXPORT_BACKUP_BTN: u64 = perf_hud_key("daw_export_wizard_backup_btn");
pub const KEY_EXPORT_RECOVER_BTN: u64 = perf_hud_key("daw_export_wizard_recover_btn");

pub const KEY_PRESET_LIST_PANEL: u64 = perf_hud_key("daw_perf_preset_list_panel");
pub const KEY_PRESET_ROW_BASE: u64 = perf_hud_key("daw_perf_preset_row");
pub const KEY_PRESET_LOAD_BTN_BASE: u64 = perf_hud_key("daw_perf_preset_load_btn");

pub const KEY_A11Y_BAR: u64 = perf_hud_key("daw_perf_a11y_bar");
pub const KEY_A11Y_PREV_BTN: u64 = perf_hud_key("daw_perf_a11y_prev_btn");
pub const KEY_A11Y_NEXT_BTN: u64 = perf_hud_key("daw_perf_a11y_next_btn");
pub const KEY_STATUS_LINE: u64 = perf_hud_key("daw_perf_status_line");

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HudDisplayMode {
    CompactTopBar,
    #[default]
    ExpandedDetail,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HudAlertLevel {
    Normal,
    Warning,
    Critical,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HotspotTrackMetric {
    pub track_id: u64,
    pub track_name: String,
    pub cpu_percent: f32,
    pub active_voices: u32,
    pub frozen: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PerfTelemetrySnapshot {
    pub cpu_load_percent: f32,
    pub callback_p99_us: u32,
    pub callback_budget_us: u32,
    pub buffer_frames: u32,
    pub sample_rate_hz: u32,
    pub active_voices: u32,
    pub max_voices: u32,
    pub xrun_count: u32,
    pub master_true_peak_dbtp: f64,
    pub hotspot_tracks: Vec<HotspotTrackMetric>,
}

impl Default for PerfTelemetrySnapshot {
    fn default() -> Self {
        Self {
            cpu_load_percent: 24.5,
            callback_p99_us: 1_850,
            callback_budget_us: 5_333,
            buffer_frames: 256,
            sample_rate_hz: 48_000,
            active_voices: 18,
            max_voices: 128,
            xrun_count: 0,
            master_true_peak_dbtp: -1.6,
            hotspot_tracks: vec![
                HotspotTrackMetric {
                    track_id: 1,
                    track_name: "主合成器铺底".to_string(),
                    cpu_percent: 11.2,
                    active_voices: 8,
                    frozen: false,
                },
                HotspotTrackMetric {
                    track_id: 2,
                    track_name: "多采样弦乐组".to_string(),
                    cpu_percent: 8.4,
                    active_voices: 6,
                    frozen: false,
                },
            ],
        }
    }
}

impl PerfTelemetrySnapshot {
    pub fn budget_ratio(&self) -> f32 {
        if self.callback_budget_us == 0 {
            return 0.0;
        }
        (self.callback_p99_us as f32 / self.callback_budget_us as f32).clamp(0.0, 1.5)
    }

    pub fn has_xrun_alert(&self) -> bool {
        self.xrun_count > 0
    }

    pub fn has_true_peak_alert(&self) -> bool {
        self.master_true_peak_dbtp.is_finite()
            && self.master_true_peak_dbtp > TRUE_PEAK_ALERT_THRESHOLD_DBTP
    }

    pub fn alert_level(&self) -> HudAlertLevel {
        if self.has_xrun_alert()
            || self.has_true_peak_alert()
            || self.cpu_load_percent >= CPU_CRITICAL_THRESHOLD_PERCENT
            || self.budget_ratio() >= 0.90
        {
            HudAlertLevel::Critical
        } else if self.cpu_load_percent >= CPU_WARNING_THRESHOLD_PERCENT
            || self.budget_ratio() >= 0.70
        {
            HudAlertLevel::Warning
        } else {
            HudAlertLevel::Normal
        }
    }

    pub fn top_freezable_hotspot(&self) -> Option<&HotspotTrackMetric> {
        self.hotspot_tracks
            .iter()
            .filter(|track| !track.frozen)
            .max_by(|a, b| a.cpu_percent.total_cmp(&b.cpu_percent))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ExportAudioFormat {
    Wav16Bit,
    #[default]
    Wav24Bit,
    Wav32BitFloat,
    Flac16Bit,
    Flac24Bit,
}

impl ExportAudioFormat {
    pub const ALL: [Self; 5] = [
        Self::Wav16Bit,
        Self::Wav24Bit,
        Self::Wav32BitFloat,
        Self::Flac16Bit,
        Self::Flac24Bit,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ExportScope {
    #[default]
    MasterMix,
    SelectedStems,
    AllStemsAndMaster,
}

impl ExportScope {
    pub const ALL: [Self; 3] = [
        Self::MasterMix,
        Self::SelectedStems,
        Self::AllStemsAndMaster,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LoudnessTarget {
    #[default]
    StreamingMinus14,
    ReleaseMinus9,
    OriginalDynamics,
}

impl LoudnessTarget {
    pub const ALL: [Self; 3] = [
        Self::StreamingMinus14,
        Self::ReleaseMinus9,
        Self::OriginalDynamics,
    ];

    pub const fn target_lufs(self) -> Option<f64> {
        match self {
            Self::StreamingMinus14 => Some(-14.0),
            Self::ReleaseMinus9 => Some(-9.0),
            Self::OriginalDynamics => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ExportProgressState {
    Idle,
    Running {
        progress_percent: f32,
        current_item: String,
    },
    Completed,
    Failed(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct ExportAuditSummary {
    pub exported_file_count: usize,
    pub measured_lufs: f64,
    pub measured_true_peak_dbtp: f64,
    pub clipped: bool,
    pub output_folder_label: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CrashBackupStatus {
    Healthy { minutes_since_last: u32 },
    BackupInProgress,
    NeedsRecovery { recoverable_snapshots: usize },
    Unavailable,
}

impl Default for CrashBackupStatus {
    fn default() -> Self {
        Self::Healthy {
            minutes_since_last: 2,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ExportWizardConfig {
    pub format: ExportAudioFormat,
    pub scope: ExportScope,
    pub loudness_target: LoudnessTarget,
    pub true_peak_ceiling_dbtp: f64,
    pub selected_stem_ids: Vec<u64>,
    pub output_title: String,
}

impl Default for ExportWizardConfig {
    fn default() -> Self {
        Self {
            format: ExportAudioFormat::Wav24Bit,
            scope: ExportScope::MasterMix,
            loudness_target: LoudnessTarget::StreamingMinus14,
            true_peak_ceiling_dbtp: -1.0,
            selected_stem_ids: vec![1, 2],
            output_title: "新工程母带成品".to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ExportJobRequest {
    pub format: ExportAudioFormat,
    pub scope: ExportScope,
    pub loudness_target: LoudnessTarget,
    pub true_peak_ceiling_dbtp: f64,
    pub selected_stem_ids: Vec<u64>,
    pub output_title: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PresetRowItem {
    pub preset_id: String,
    pub display_name: String,
    pub category_label: String,
    pub is_loaded: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PresetRowAction {
    LoadPreset(String),
}

impl PresetRowAction {
    pub fn into_preset_id(self) -> String {
        match self {
            Self::LoadPreset(id) => id,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum A11yNavKey {
    Tab,
    ShiftTab,
    Enter,
    Space,
    ArrowUp,
    ArrowDown,
    Escape,
}

#[derive(Debug, Clone, PartialEq)]
pub enum PerfExportHudEvent {
    SuggestFreezeHotspotTrack { track_id: u64, track_name: String },
    ExportRequested(ExportJobRequest),
    ExportCancelled,
    BackupSnapshotRequested,
    RecoverSnapshotRequested,
    LoadPresetRequested(String),
}

#[derive(Debug, Clone, PartialEq)]
pub enum PerfExportHudAction {
    ToggleHudDisplayMode,
    SetHudDisplayMode(HudDisplayMode),
    UpdateTelemetry(PerfTelemetrySnapshot),
    ResetXrunCounter,
    TriggerFreezeHotspotSuggestion,
    SelectExportFormat(ExportAudioFormat),
    SelectExportScope(ExportScope),
    SelectLoudnessTarget(LoudnessTarget),
    SetTruePeakCeiling(f64),
    StepTruePeakCeiling(f64),
    SetSelectedStemIds(Vec<u64>),
    SetOutputTitle(String),
    StartExport,
    CancelExport,
    UpdateExportProgress(ExportProgressState),
    RecordExportAudit(ExportAuditSummary),
    SetBackupStatus(CrashBackupStatus),
    RequestManualBackup,
    RecoverLatestSnapshot,
    LoadPresetRow(String),
    NavigateFocus(A11yNavKey),
    FocusWidget(u64),
    SetTheme(ThemeKind),
}

#[derive(Debug, Clone, PartialEq)]
pub enum PerfExportHudError {
    NonFiniteValue,
    TruePeakCeilingAboveLimit { ceiling: f64, max_allowed: f64 },
    TruePeakCeilingBelowMinimum { ceiling: f64, min_allowed: f64 },
    NoSelectedStemsForScope,
    EmptyOutputTitle,
    NoFreezableHotspotTrack,
    UnknownPresetId(String),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PerfExportViewportMetrics {
    pub width_logical: f32,
    pub height_logical: f32,
    pub scale_factor: f32,
    pub narrow: bool,
    pub budget_bar_size: Vec2,
    pub progress_bar_size: Vec2,
}

impl PerfExportViewportMetrics {
    pub fn from_viewport(width_logical: f32, height_logical: f32, scale_factor: f32) -> Self {
        let width = width_logical.max(640.0);
        let height = height_logical.max(480.0);
        let scale = if scale_factor.is_finite() && scale_factor > 0.0 {
            scale_factor
        } else {
            1.0
        };
        let narrow = width <= 1080.0 || height <= 740.0;
        let bar_w = (width - 64.0).clamp(240.0, 820.0);
        let budget_h = if narrow { 22.0 } else { 28.0 };
        let progress_h = if narrow { 18.0 } else { 24.0 };
        Self {
            width_logical: width,
            height_logical: height,
            scale_factor: scale,
            narrow,
            budget_bar_size: Vec2::new(bar_w, budget_h),
            progress_bar_size: Vec2::new(bar_w, progress_h),
        }
    }
}

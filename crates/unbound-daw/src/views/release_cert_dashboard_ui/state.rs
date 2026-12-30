use unbound_ui::math::Vec2;

use crate::views::release_cert_dashboard_ui::copy::{
    COPY_FILTER_ALL, COPY_FILTER_ATTENTION, COPY_FILTER_PASSED, COPY_SCENARIO_128_TRACK_DESC,
    COPY_SCENARIO_128_TRACK_NAME, COPY_SCENARIO_AUTOMATION_DESC, COPY_SCENARIO_AUTOMATION_NAME,
    COPY_SCENARIO_LONG_MIXDOWN_DESC, COPY_SCENARIO_LONG_MIXDOWN_NAME,
    COPY_SCENARIO_MULTI_STUDIO_DESC, COPY_SCENARIO_MULTI_STUDIO_NAME, COPY_SCENARIO_UNDO_REDO_DESC,
    COPY_SCENARIO_UNDO_REDO_NAME, COPY_SERIES_CPU, COPY_SERIES_FPS, COPY_SERIES_MEMORY,
    COPY_SLA_CPU_THRESHOLD, COPY_SLA_CPU_TITLE, COPY_SLA_FPS_THRESHOLD, COPY_SLA_FPS_TITLE,
    COPY_SLA_MEM_THRESHOLD, COPY_SLA_MEM_TITLE, COPY_SLA_PRIM_THRESHOLD, COPY_SLA_PRIM_TITLE,
    COPY_SLA_REPLAY_THRESHOLD, COPY_SLA_REPLAY_TITLE, COPY_SLA_RTO_THRESHOLD, COPY_SLA_RTO_TITLE,
    COPY_STATUS_CERT_BLOCKED, COPY_STATUS_CERT_COMPLETED, COPY_STATUS_CERT_DEGRADED,
    COPY_STATUS_FILTER_UPDATED, COPY_STATUS_READY, COPY_STATUS_RESET_DONE,
    COPY_STATUS_SCENARIO_SELECTED, COPY_STATUS_SERIES_UPDATED, COPY_UNIT_FPS, COPY_UNIT_MIB,
    COPY_UNIT_MS, COPY_UNIT_PRIMITIVES, COPY_VERDICT_APPROVED, COPY_VERDICT_BLOCKED,
    COPY_VERDICT_DEGRADED,
};
use crate::views::studio_theme::ssot::DawThemeId;

pub const RELEASE_CERT_DASHBOARD_MAX_PRIMITIVES: usize = 1150;
pub const RELEASE_CERT_TREND_POINT_CAP: usize = 64;
pub const RELEASE_CERT_SCENARIO_COUNT: usize = 5;
pub const RELEASE_CERT_SLA_CARD_COUNT: usize = 6;

pub const CERT_SLA_AUDIO_CPU_P99_MAX_PERCENT: f32 = 65.0;
pub const CERT_SLA_AUDIO_CPU_P99_WARN_PERCENT: f32 = 58.0;
pub const CERT_SLA_MEMORY_PEAK_MAX_MIB: f32 = 1024.0;
pub const CERT_SLA_MEMORY_PEAK_WARN_MIB: f32 = 900.0;
pub const CERT_SLA_UI_FPS_P01_MIN: f32 = 60.0;
pub const CERT_SLA_UI_FPS_P01_WARN: f32 = 64.0;
pub const CERT_SLA_PRIMITIVES_MAX: usize = 2400;
pub const CERT_SLA_PRIMITIVES_WARN: usize = 2150;
pub const CERT_SLA_RT_OFFLINE_ERR_MAX: f64 = 1e-6;
pub const CERT_SLA_RT_OFFLINE_ERR_WARN: f64 = 5e-7;
pub const CERT_SLA_RECOVERY_RTO_MAX_MS: u32 = 1500;
pub const CERT_SLA_RECOVERY_RTO_WARN_MS: u32 = 1200;

#[must_use]
pub const fn cert_ui_key(name: &str) -> u64 {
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

#[must_use]
pub const fn indexed_cert_key(base: u64, index: usize) -> u64 {
    base ^ ((index as u64).wrapping_add(1).wrapping_mul(0x9e37_79b9))
}

pub const KEY_CERT_ROOT: u64 = cert_ui_key("daw_release_cert_root");
pub const KEY_CERT_HEADER: u64 = cert_ui_key("daw_release_cert_header");
pub const KEY_CERT_CONTROLS_BAR: u64 = cert_ui_key("daw_release_cert_controls_bar");
pub const KEY_CERT_RUN_BTN: u64 = cert_ui_key("daw_release_cert_run_btn");
pub const KEY_CERT_RESET_BTN: u64 = cert_ui_key("daw_release_cert_reset_btn");
pub const KEY_CERT_COMPACT_BTN: u64 = cert_ui_key("daw_release_cert_compact_btn");
pub const KEY_CERT_FILTER_BTN_BASE: u64 = cert_ui_key("daw_release_cert_filter_btn");
pub const KEY_CERT_SERIES_BTN_BASE: u64 = cert_ui_key("daw_release_cert_series_btn");
pub const KEY_CERT_SCENARIO_BTN_BASE: u64 = cert_ui_key("daw_release_cert_scenario_btn");
pub const KEY_CERT_MAIN_CANVAS: u64 = cert_ui_key("daw_release_cert_main_canvas");
pub const KEY_CERT_FOOTER_BAR: u64 = cert_ui_key("daw_release_cert_footer_bar");

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum ReleaseGateVerdict {
    #[default]
    Approved,
    DegradedWarning,
    Blocked,
}

impl ReleaseGateVerdict {
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Approved => COPY_VERDICT_APPROVED,
            Self::DegradedWarning => COPY_VERDICT_DEGRADED,
            Self::Blocked => COPY_VERDICT_BLOCKED,
        }
    }

    #[must_use]
    pub const fn combine(self, other: Self) -> Self {
        match (self, other) {
            (Self::Blocked, _) | (_, Self::Blocked) => Self::Blocked,
            (Self::DegradedWarning, _) | (_, Self::DegradedWarning) => Self::DegradedWarning,
            (Self::Approved, Self::Approved) => Self::Approved,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum CertScenarioProfile {
    #[default]
    Commercial128TrackFullStudio,
    DenseAutomationStorm,
    RapidUndoRedoThrash,
    MultiStudioSwitchTorture,
    LongForm60MinMixdown,
}

impl CertScenarioProfile {
    pub const ALL: [Self; RELEASE_CERT_SCENARIO_COUNT] = [
        Self::Commercial128TrackFullStudio,
        Self::DenseAutomationStorm,
        Self::RapidUndoRedoThrash,
        Self::MultiStudioSwitchTorture,
        Self::LongForm60MinMixdown,
    ];

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Commercial128TrackFullStudio => COPY_SCENARIO_128_TRACK_NAME,
            Self::DenseAutomationStorm => COPY_SCENARIO_AUTOMATION_NAME,
            Self::RapidUndoRedoThrash => COPY_SCENARIO_UNDO_REDO_NAME,
            Self::MultiStudioSwitchTorture => COPY_SCENARIO_MULTI_STUDIO_NAME,
            Self::LongForm60MinMixdown => COPY_SCENARIO_LONG_MIXDOWN_NAME,
        }
    }

    #[must_use]
    pub const fn description(self) -> &'static str {
        match self {
            Self::Commercial128TrackFullStudio => COPY_SCENARIO_128_TRACK_DESC,
            Self::DenseAutomationStorm => COPY_SCENARIO_AUTOMATION_DESC,
            Self::RapidUndoRedoThrash => COPY_SCENARIO_UNDO_REDO_DESC,
            Self::MultiStudioSwitchTorture => COPY_SCENARIO_MULTI_STUDIO_DESC,
            Self::LongForm60MinMixdown => COPY_SCENARIO_LONG_MIXDOWN_DESC,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum ScenarioFilterMode {
    #[default]
    All,
    PassedOnly,
    WarningOrBlocked,
}

impl ScenarioFilterMode {
    pub const ALL: [Self; 3] = [Self::All, Self::PassedOnly, Self::WarningOrBlocked];

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::All => COPY_FILTER_ALL,
            Self::PassedOnly => COPY_FILTER_PASSED,
            Self::WarningOrBlocked => COPY_FILTER_ATTENTION,
        }
    }

    #[must_use]
    pub const fn matches(self, verdict: ReleaseGateVerdict) -> bool {
        match self {
            Self::All => true,
            Self::PassedOnly => matches!(verdict, ReleaseGateVerdict::Approved),
            Self::WarningOrBlocked => {
                matches!(
                    verdict,
                    ReleaseGateVerdict::DegradedWarning | ReleaseGateVerdict::Blocked
                )
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum TelemetrySeriesMode {
    #[default]
    AudioCpuLoad,
    MemoryFootprint,
    FrameRateFloor,
}

impl TelemetrySeriesMode {
    pub const ALL: [Self; 3] = [
        Self::AudioCpuLoad,
        Self::MemoryFootprint,
        Self::FrameRateFloor,
    ];

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::AudioCpuLoad => COPY_SERIES_CPU,
            Self::MemoryFootprint => COPY_SERIES_MEMORY,
            Self::FrameRateFloor => COPY_SERIES_FPS,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SlaMetricId {
    AudioCpuP99,
    PeakMemoryMib,
    UiFpsP01,
    FramePrimitivesPeak,
    RtOfflineMaxError,
    CrashRecoveryRtoMs,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SlaComplianceCard {
    pub id: SlaMetricId,
    pub title: &'static str,
    pub measured_display: String,
    pub threshold_display: &'static str,
    pub utilization_ratio: f32,
    pub verdict: ReleaseGateVerdict,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ScenarioCertRow {
    pub profile: CertScenarioProfile,
    pub track_count: u32,
    pub audio_cpu_p99_percent: f32,
    pub peak_memory_mib: f32,
    pub ui_fps_p01: f32,
    pub frame_primitives_peak: usize,
    pub rt_offline_max_error: f64,
    pub xrun_count: u32,
    pub nan_inf_count: u32,
    pub recovery_rto_ms: u32,
    pub golden_checksum_hex: String,
    pub verdict: ReleaseGateVerdict,
}

impl ScenarioCertRow {
    #[must_use]
    pub fn evaluate_verdict(&self) -> ReleaseGateVerdict {
        let hard_fail = self.audio_cpu_p99_percent > CERT_SLA_AUDIO_CPU_P99_MAX_PERCENT
            || self.peak_memory_mib > CERT_SLA_MEMORY_PEAK_MAX_MIB
            || self.ui_fps_p01 < CERT_SLA_UI_FPS_P01_MIN
            || self.frame_primitives_peak > CERT_SLA_PRIMITIVES_MAX
            || self.rt_offline_max_error > CERT_SLA_RT_OFFLINE_ERR_MAX
            || self.xrun_count > 0
            || self.nan_inf_count > 0
            || self.recovery_rto_ms > CERT_SLA_RECOVERY_RTO_MAX_MS;
        if hard_fail {
            return ReleaseGateVerdict::Blocked;
        }
        let degraded = self.audio_cpu_p99_percent >= CERT_SLA_AUDIO_CPU_P99_WARN_PERCENT
            || self.peak_memory_mib >= CERT_SLA_MEMORY_PEAK_WARN_MIB
            || self.ui_fps_p01 <= CERT_SLA_UI_FPS_P01_WARN
            || self.frame_primitives_peak >= CERT_SLA_PRIMITIVES_WARN
            || self.rt_offline_max_error >= CERT_SLA_RT_OFFLINE_ERR_WARN
            || self.recovery_rto_ms >= CERT_SLA_RECOVERY_RTO_WARN_MS;
        if degraded {
            ReleaseGateVerdict::DegradedWarning
        } else {
            ReleaseGateVerdict::Approved
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TelemetrySamplePoint {
    pub tick_index: u32,
    pub audio_cpu_percent: f32,
    pub memory_mib: f32,
    pub ui_fps: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ReleaseCertSnapshot {
    pub global_verdict: ReleaseGateVerdict,
    pub golden_checksum_fingerprint: String,
    pub xrun_total: u32,
    pub nan_inf_total: u32,
    pub rt_replay_certified: bool,
    pub scenarios: Vec<ScenarioCertRow>,
    pub telemetry_history: Vec<TelemetrySamplePoint>,
    pub last_run_sequence: u32,
}

impl ReleaseCertSnapshot {
    #[must_use]
    pub fn recompute_aggregates(&mut self) -> ReleaseGateVerdict {
        let mut combined = ReleaseGateVerdict::Approved;
        let mut xrun_sum = 0u32;
        let mut nan_sum = 0u32;
        let mut replay_ok = true;
        for row in &mut self.scenarios {
            row.verdict = row.evaluate_verdict();
            combined = combined.combine(row.verdict);
            xrun_sum = xrun_sum.saturating_add(row.xrun_count);
            nan_sum = nan_sum.saturating_add(row.nan_inf_count);
            if row.rt_offline_max_error > CERT_SLA_RT_OFFLINE_ERR_MAX || row.nan_inf_count > 0 {
                replay_ok = false;
            }
        }
        self.xrun_total = xrun_sum;
        self.nan_inf_total = nan_sum;
        self.rt_replay_certified = replay_ok;
        self.global_verdict = combined;
        combined
    }

    #[must_use]
    pub fn worst_audio_cpu_p99(&self) -> f32 {
        self.scenarios
            .iter()
            .map(|r| r.audio_cpu_p99_percent)
            .fold(0.0_f32, f32::max)
    }

    #[must_use]
    pub fn worst_memory_mib(&self) -> f32 {
        self.scenarios
            .iter()
            .map(|r| r.peak_memory_mib)
            .fold(0.0_f32, f32::max)
    }

    #[must_use]
    pub fn lowest_ui_fps_p01(&self) -> f32 {
        self.scenarios
            .iter()
            .map(|r| r.ui_fps_p01)
            .fold(f32::INFINITY, f32::min)
            .min(240.0)
    }

    #[must_use]
    pub fn peak_primitives(&self) -> usize {
        self.scenarios
            .iter()
            .map(|r| r.frame_primitives_peak)
            .max()
            .unwrap_or(0)
    }

    #[must_use]
    pub fn max_rt_offline_error(&self) -> f64 {
        self.scenarios
            .iter()
            .map(|r| r.rt_offline_max_error)
            .fold(0.0_f64, f64::max)
    }

    #[must_use]
    pub fn worst_recovery_rto_ms(&self) -> u32 {
        self.scenarios
            .iter()
            .map(|r| r.recovery_rto_ms)
            .max()
            .unwrap_or(0)
    }

    #[must_use]
    pub fn build_sla_cards(&self) -> [SlaComplianceCard; RELEASE_CERT_SLA_CARD_COUNT] {
        let cpu = self.worst_audio_cpu_p99();
        let cpu_verdict = if cpu > CERT_SLA_AUDIO_CPU_P99_MAX_PERCENT {
            ReleaseGateVerdict::Blocked
        } else if cpu >= CERT_SLA_AUDIO_CPU_P99_WARN_PERCENT {
            ReleaseGateVerdict::DegradedWarning
        } else {
            ReleaseGateVerdict::Approved
        };

        let mem = self.worst_memory_mib();
        let mem_verdict = if mem > CERT_SLA_MEMORY_PEAK_MAX_MIB {
            ReleaseGateVerdict::Blocked
        } else if mem >= CERT_SLA_MEMORY_PEAK_WARN_MIB {
            ReleaseGateVerdict::DegradedWarning
        } else {
            ReleaseGateVerdict::Approved
        };

        let fps = if self.scenarios.is_empty() {
            120.0
        } else {
            self.lowest_ui_fps_p01()
        };
        let fps_verdict = if fps < CERT_SLA_UI_FPS_P01_MIN {
            ReleaseGateVerdict::Blocked
        } else if fps <= CERT_SLA_UI_FPS_P01_WARN {
            ReleaseGateVerdict::DegradedWarning
        } else {
            ReleaseGateVerdict::Approved
        };

        let prim = self.peak_primitives();
        let prim_verdict = if prim > CERT_SLA_PRIMITIVES_MAX {
            ReleaseGateVerdict::Blocked
        } else if prim >= CERT_SLA_PRIMITIVES_WARN {
            ReleaseGateVerdict::DegradedWarning
        } else {
            ReleaseGateVerdict::Approved
        };

        let err = self.max_rt_offline_error();
        let err_verdict = if err > CERT_SLA_RT_OFFLINE_ERR_MAX {
            ReleaseGateVerdict::Blocked
        } else if err >= CERT_SLA_RT_OFFLINE_ERR_WARN {
            ReleaseGateVerdict::DegradedWarning
        } else {
            ReleaseGateVerdict::Approved
        };

        let rto = self.worst_recovery_rto_ms();
        let rto_verdict = if rto > CERT_SLA_RECOVERY_RTO_MAX_MS {
            ReleaseGateVerdict::Blocked
        } else if rto >= CERT_SLA_RECOVERY_RTO_WARN_MS {
            ReleaseGateVerdict::DegradedWarning
        } else {
            ReleaseGateVerdict::Approved
        };

        [
            SlaComplianceCard {
                id: SlaMetricId::AudioCpuP99,
                title: COPY_SLA_CPU_TITLE,
                measured_display: format!("{cpu:.1}%"),
                threshold_display: COPY_SLA_CPU_THRESHOLD,
                utilization_ratio: (cpu / CERT_SLA_AUDIO_CPU_P99_MAX_PERCENT).clamp(0.0, 1.0),
                verdict: cpu_verdict,
            },
            SlaComplianceCard {
                id: SlaMetricId::PeakMemoryMib,
                title: COPY_SLA_MEM_TITLE,
                measured_display: format!("{mem:.0} {COPY_UNIT_MIB}"),
                threshold_display: COPY_SLA_MEM_THRESHOLD,
                utilization_ratio: (mem / CERT_SLA_MEMORY_PEAK_MAX_MIB).clamp(0.0, 1.0),
                verdict: mem_verdict,
            },
            SlaComplianceCard {
                id: SlaMetricId::UiFpsP01,
                title: COPY_SLA_FPS_TITLE,
                measured_display: format!("{fps:.1} {COPY_UNIT_FPS}"),
                threshold_display: COPY_SLA_FPS_THRESHOLD,
                utilization_ratio: (fps / 120.0).clamp(0.0, 1.0),
                verdict: fps_verdict,
            },
            SlaComplianceCard {
                id: SlaMetricId::FramePrimitivesPeak,
                title: COPY_SLA_PRIM_TITLE,
                measured_display: format!("{prim} {COPY_UNIT_PRIMITIVES}"),
                threshold_display: COPY_SLA_PRIM_THRESHOLD,
                utilization_ratio: (prim as f32 / CERT_SLA_PRIMITIVES_MAX as f32).clamp(0.0, 1.0),
                verdict: prim_verdict,
            },
            SlaComplianceCard {
                id: SlaMetricId::RtOfflineMaxError,
                title: COPY_SLA_REPLAY_TITLE,
                measured_display: format!("{err:.1e}"),
                threshold_display: COPY_SLA_REPLAY_THRESHOLD,
                utilization_ratio: ((err / CERT_SLA_RT_OFFLINE_ERR_MAX) as f32).clamp(0.0, 1.0),
                verdict: err_verdict,
            },
            SlaComplianceCard {
                id: SlaMetricId::CrashRecoveryRtoMs,
                title: COPY_SLA_RTO_TITLE,
                measured_display: format!("{rto} {COPY_UNIT_MS}"),
                threshold_display: COPY_SLA_RTO_THRESHOLD,
                utilization_ratio: (rto as f32 / CERT_SLA_RECOVERY_RTO_MAX_MS as f32)
                    .clamp(0.0, 1.0),
                verdict: rto_verdict,
            },
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ReleaseCertViewportMetrics {
    pub viewport_width: f32,
    pub viewport_height: f32,
    pub canvas_size: Vec2,
    pub scale_factor: f32,
    pub compact: bool,
}

impl ReleaseCertViewportMetrics {
    #[must_use]
    pub fn from_viewport(width: f32, height: f32, scale_factor: f32) -> Self {
        let clamped_w = width.max(720.0);
        let clamped_h = height.max(540.0);
        let compact = clamped_w < 1120.0 || clamped_h < 760.0;
        let chrome_h = if compact { 124.0 } else { 136.0 };
        let canvas_w = (clamped_w - 32.0).max(640.0);
        let canvas_h = (clamped_h - chrome_h).max(380.0);
        let safe_scale = if scale_factor.is_finite() && scale_factor > 0.0 {
            scale_factor
        } else {
            1.0
        };
        Self {
            viewport_width: clamped_w,
            viewport_height: clamped_h,
            canvas_size: Vec2::new(canvas_w, canvas_h),
            scale_factor: safe_scale,
            compact,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReleaseCertDashboardAction {
    Run128TrackCert,
    SelectScenario(CertScenarioProfile),
    SetScenarioFilter(ScenarioFilterMode),
    SelectTelemetrySeries(TelemetrySeriesMode),
    SetTheme(DawThemeId),
    ToggleCompactSummary,
    ResetCertification,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ReleaseCertDashboardState {
    pub theme_id: DawThemeId,
    pub selected_scenario: CertScenarioProfile,
    pub filter_mode: ScenarioFilterMode,
    pub telemetry_series: TelemetrySeriesMode,
    pub compact_summary: bool,
    pub snapshot: ReleaseCertSnapshot,
    pub status_notice: String,
}

impl ReleaseCertDashboardState {
    #[must_use]
    pub fn new(theme_id: DawThemeId) -> Self {
        Self::new_full_load_sample(theme_id)
    }

    #[must_use]
    pub fn new_full_load_sample(theme_id: DawThemeId) -> Self {
        let mut snapshot = build_approved_snapshot(1);
        let _ = snapshot.recompute_aggregates();
        Self {
            theme_id,
            selected_scenario: CertScenarioProfile::Commercial128TrackFullStudio,
            filter_mode: ScenarioFilterMode::All,
            telemetry_series: TelemetrySeriesMode::AudioCpuLoad,
            compact_summary: false,
            snapshot,
            status_notice: COPY_STATUS_READY.to_string(),
        }
    }

    #[must_use]
    pub fn new_degraded_sample(theme_id: DawThemeId) -> Self {
        let mut state = Self::new_full_load_sample(theme_id);
        if let Some(row) = state.snapshot.scenarios.first_mut() {
            row.audio_cpu_p99_percent = 61.8;
            row.peak_memory_mib = 948.0;
        }
        let _ = state.snapshot.recompute_aggregates();
        state.status_notice = COPY_STATUS_CERT_DEGRADED.to_string();
        state
    }

    #[must_use]
    pub fn new_blocked_sample(theme_id: DawThemeId) -> Self {
        let mut state = Self::new_full_load_sample(theme_id);
        if let Some(row) = state.snapshot.scenarios.first_mut() {
            row.audio_cpu_p99_percent = 72.4;
            row.xrun_count = 2;
            row.rt_offline_max_error = 3.2e-6;
        }
        let _ = state.snapshot.recompute_aggregates();
        state.status_notice = COPY_STATUS_CERT_BLOCKED.to_string();
        state
    }

    #[must_use]
    pub fn filtered_scenarios(&self) -> Vec<&ScenarioCertRow> {
        self.snapshot
            .scenarios
            .iter()
            .filter(|row| self.filter_mode.matches(row.verdict))
            .collect()
    }

    #[must_use]
    pub fn selected_scenario_row(&self) -> Option<&ScenarioCertRow> {
        self.snapshot
            .scenarios
            .iter()
            .find(|row| row.profile == self.selected_scenario)
    }

    pub fn apply_action(&mut self, action: ReleaseCertDashboardAction) -> bool {
        match action {
            ReleaseCertDashboardAction::Run128TrackCert => {
                let next_seq = self.snapshot.last_run_sequence.saturating_add(1);
                let mut next = build_approved_snapshot(next_seq);
                let verdict = next.recompute_aggregates();
                self.snapshot = next;
                self.selected_scenario = CertScenarioProfile::Commercial128TrackFullStudio;
                self.status_notice = match verdict {
                    ReleaseGateVerdict::Approved => COPY_STATUS_CERT_COMPLETED.to_string(),
                    ReleaseGateVerdict::DegradedWarning => COPY_STATUS_CERT_DEGRADED.to_string(),
                    ReleaseGateVerdict::Blocked => COPY_STATUS_CERT_BLOCKED.to_string(),
                };
                true
            }
            ReleaseCertDashboardAction::SelectScenario(profile) => {
                if self.selected_scenario == profile {
                    return false;
                }
                self.selected_scenario = profile;
                self.status_notice = COPY_STATUS_SCENARIO_SELECTED.to_string();
                true
            }
            ReleaseCertDashboardAction::SetScenarioFilter(mode) => {
                if self.filter_mode == mode {
                    return false;
                }
                self.filter_mode = mode;
                self.status_notice = COPY_STATUS_FILTER_UPDATED.to_string();
                true
            }
            ReleaseCertDashboardAction::SelectTelemetrySeries(series) => {
                if self.telemetry_series == series {
                    return false;
                }
                self.telemetry_series = series;
                self.status_notice = COPY_STATUS_SERIES_UPDATED.to_string();
                true
            }
            ReleaseCertDashboardAction::SetTheme(theme_id) => {
                if self.theme_id == theme_id {
                    return false;
                }
                self.theme_id = theme_id;
                true
            }
            ReleaseCertDashboardAction::ToggleCompactSummary => {
                self.compact_summary = !self.compact_summary;
                true
            }
            ReleaseCertDashboardAction::ResetCertification => {
                let mut reset_snap = build_approved_snapshot(1);
                let _ = reset_snap.recompute_aggregates();
                self.snapshot = reset_snap;
                self.filter_mode = ScenarioFilterMode::All;
                self.telemetry_series = TelemetrySeriesMode::AudioCpuLoad;
                self.selected_scenario = CertScenarioProfile::Commercial128TrackFullStudio;
                self.compact_summary = false;
                self.status_notice = COPY_STATUS_RESET_DONE.to_string();
                true
            }
        }
    }
}

#[must_use]
fn build_approved_snapshot(run_seq: u32) -> ReleaseCertSnapshot {
    let phase = (run_seq % 4) as f32;
    let scenarios = vec![
        ScenarioCertRow {
            profile: CertScenarioProfile::Commercial128TrackFullStudio,
            track_count: 128,
            audio_cpu_p99_percent: 48.2 + phase * 0.4,
            peak_memory_mib: 742.0 + phase * 4.0,
            ui_fps_p01: 94.5 - phase * 0.5,
            frame_primitives_peak: 1840,
            rt_offline_max_error: 1.8e-7,
            xrun_count: 0,
            nan_inf_count: 0,
            recovery_rto_ms: 480,
            golden_checksum_hex: format!("A7F3-{run_seq:02X}91-4C2E-8B10"),
            verdict: ReleaseGateVerdict::Approved,
        },
        ScenarioCertRow {
            profile: CertScenarioProfile::DenseAutomationStorm,
            track_count: 96,
            audio_cpu_p99_percent: 44.6 + phase * 0.3,
            peak_memory_mib: 688.0 + phase * 3.0,
            ui_fps_p01: 98.2,
            frame_primitives_peak: 1710,
            rt_offline_max_error: 1.4e-7,
            xrun_count: 0,
            nan_inf_count: 0,
            recovery_rto_ms: 420,
            golden_checksum_hex: format!("B4D1-{run_seq:02X}6A-9E04-1F7C"),
            verdict: ReleaseGateVerdict::Approved,
        },
        ScenarioCertRow {
            profile: CertScenarioProfile::RapidUndoRedoThrash,
            track_count: 64,
            audio_cpu_p99_percent: 36.4,
            peak_memory_mib: 612.0,
            ui_fps_p01: 108.0,
            frame_primitives_peak: 1490,
            rt_offline_max_error: 9.0e-8,
            xrun_count: 0,
            nan_inf_count: 0,
            recovery_rto_ms: 390,
            golden_checksum_hex: format!("C9E2-{run_seq:02X}3B-7A11-5D40"),
            verdict: ReleaseGateVerdict::Approved,
        },
        ScenarioCertRow {
            profile: CertScenarioProfile::MultiStudioSwitchTorture,
            track_count: 80,
            audio_cpu_p99_percent: 41.8,
            peak_memory_mib: 704.0,
            ui_fps_p01: 88.4,
            frame_primitives_peak: 1920,
            rt_offline_max_error: 1.2e-7,
            xrun_count: 0,
            nan_inf_count: 0,
            recovery_rto_ms: 530,
            golden_checksum_hex: format!("D2A8-{run_seq:02X}7F-3C65-8E22"),
            verdict: ReleaseGateVerdict::Approved,
        },
        ScenarioCertRow {
            profile: CertScenarioProfile::LongForm60MinMixdown,
            track_count: 128,
            audio_cpu_p99_percent: 51.4,
            peak_memory_mib: 796.0,
            ui_fps_p01: 91.0,
            frame_primitives_peak: 1785,
            rt_offline_max_error: 2.1e-7,
            xrun_count: 0,
            nan_inf_count: 0,
            recovery_rto_ms: 560,
            golden_checksum_hex: format!("E6C4-{run_seq:02X}1D-2B98-4A0F"),
            verdict: ReleaseGateVerdict::Approved,
        },
    ];

    let mut telemetry_history = Vec::with_capacity(RELEASE_CERT_TREND_POINT_CAP);
    for idx in 0..RELEASE_CERT_TREND_POINT_CAP {
        let t = idx as f32;
        let wave = ((t * 0.27 + phase).sin()) * 4.5 + ((t * 0.11).cos()) * 2.2;
        let audio_cpu_percent = (44.0 + wave).clamp(22.0, 62.0);
        let memory_mib = (710.0 + t * 1.1 + wave * 4.0).clamp(520.0, 860.0);
        let ui_fps = (98.0 - wave * 1.4).clamp(72.0, 120.0);
        telemetry_history.push(TelemetrySamplePoint {
            tick_index: idx as u32,
            audio_cpu_percent,
            memory_mib,
            ui_fps,
        });
    }

    ReleaseCertSnapshot {
        global_verdict: ReleaseGateVerdict::Approved,
        golden_checksum_fingerprint: format!("M15A-{run_seq:02X}F8-9C42-7E1B"),
        xrun_total: 0,
        nan_inf_total: 0,
        rt_replay_certified: true,
        scenarios,
        telemetry_history,
        last_run_sequence: run_seq,
    }
}

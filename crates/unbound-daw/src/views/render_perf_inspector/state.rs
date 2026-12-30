use std::collections::BTreeMap;

use unbound_ui::math::Vec2;

use crate::views::render_perf_inspector::copy::{
    COPY_HEALTH_BUSY, COPY_HEALTH_SMOOTH, COPY_HEALTH_STEADY, COPY_METRIC_DRAW_COST,
    COPY_METRIC_FLUENCY, COPY_METRIC_RENDER_MODE, COPY_METRIC_REUSE_RATE, COPY_METRIC_SCALE,
    COPY_MODE_BALANCED, COPY_MODE_FULL, COPY_MODE_INTERACTIVE, COPY_MODE_SMOOTH, COPY_QUALITY_AUTO,
    COPY_QUALITY_AUTO_DESC, COPY_QUALITY_HIGH, COPY_QUALITY_HIGH_DESC, COPY_QUALITY_SMOOTH,
    COPY_QUALITY_SMOOTH_DESC, COPY_STATUS_COLLAPSED, COPY_STATUS_DEFAULT, COPY_STATUS_EXPANDED,
    COPY_STATUS_QUALITY_UPDATED, COPY_STATUS_RESET_DONE, COPY_STATUS_STRESS_COMPLETED,
    COPY_UNIT_FPS, COPY_UNIT_MS,
};
use crate::views::render_perf_inspector::stress_bench_suite::{
    STRESS_AUTOMATION_POINT_COUNT, STRESS_HIDPI_SCALES, STRESS_MAX_FRAME_PRIMITIVES,
    STRESS_NOTE_COUNT, STRESS_TRACK_COUNT, StressBenchReport, run_stress_bench_suite,
};
use crate::views::studio_theme::ssot::DawThemeId;

pub const RENDER_PERF_INSPECTOR_MAX_FRAME_PRIMITIVES: usize = 360;

#[must_use]
pub const fn perf_ui_key(name: &str) -> u64 {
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
pub const fn indexed_perf_key(base: u64, index: usize) -> u64 {
    base ^ ((index as u64).wrapping_add(1).wrapping_mul(0x9e37_79b9))
}

pub const KEY_PERF_ROOT: u64 = perf_ui_key("daw_render_perf_root");
pub const KEY_PERF_HEADER: u64 = perf_ui_key("daw_render_perf_header");
pub const KEY_PERF_CONTROLS_BAR: u64 = perf_ui_key("daw_render_perf_controls_bar");
pub const KEY_PERF_QUALITY_BTN_BASE: u64 = perf_ui_key("daw_render_perf_quality_btn");
pub const KEY_PERF_SCALE_BTN_BASE: u64 = perf_ui_key("daw_render_perf_scale_btn");
pub const KEY_PERF_TOGGLE_BTN: u64 = perf_ui_key("daw_render_perf_toggle_btn");
pub const KEY_PERF_STRESS_BTN: u64 = perf_ui_key("daw_render_perf_stress_btn");
pub const KEY_PERF_RESET_BTN: u64 = perf_ui_key("daw_render_perf_reset_btn");
pub const KEY_PERF_MAIN_CANVAS: u64 = perf_ui_key("daw_render_perf_main_canvas");
pub const KEY_PERF_FOOTER_BAR: u64 = perf_ui_key("daw_render_perf_footer_bar");

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum RenderQualityPreference {
    #[default]
    AutoBalanced,
    HighClarity,
    SmoothFirst,
}

impl RenderQualityPreference {
    pub const ALL: [Self; 3] = [Self::AutoBalanced, Self::HighClarity, Self::SmoothFirst];

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::AutoBalanced => COPY_QUALITY_AUTO,
            Self::HighClarity => COPY_QUALITY_HIGH,
            Self::SmoothFirst => COPY_QUALITY_SMOOTH,
        }
    }

    #[must_use]
    pub const fn description(self) -> &'static str {
        match self {
            Self::AutoBalanced => COPY_QUALITY_AUTO_DESC,
            Self::HighClarity => COPY_QUALITY_HIGH_DESC,
            Self::SmoothFirst => COPY_QUALITY_SMOOTH_DESC,
        }
    }

    #[must_use]
    pub const fn target_fps(self) -> f32 {
        match self {
            Self::AutoBalanced => 60.0,
            Self::HighClarity => 60.0,
            Self::SmoothFirst => 120.0,
        }
    }

    #[must_use]
    pub const fn primitive_soft_limit(self) -> usize {
        match self {
            Self::AutoBalanced => 2_400,
            Self::HighClarity => 2_400,
            Self::SmoothFirst => 1_800,
        }
    }

    #[must_use]
    pub const fn default_render_mode(self) -> RenderModeLabel {
        match self {
            Self::AutoBalanced => RenderModeLabel::BalancedDetail,
            Self::HighClarity => RenderModeLabel::FullDetail,
            Self::SmoothFirst => RenderModeLabel::SmoothPriority,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RenderHealthLevel {
    Smooth,
    Steady,
    Busy,
}

impl RenderHealthLevel {
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Smooth => COPY_HEALTH_SMOOTH,
            Self::Steady => COPY_HEALTH_STEADY,
            Self::Busy => COPY_HEALTH_BUSY,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RenderModeLabel {
    FullDetail,
    BalancedDetail,
    SmoothPriority,
    InteractiveSafe,
}

impl RenderModeLabel {
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::FullDetail => COPY_MODE_FULL,
            Self::BalancedDetail => COPY_MODE_BALANCED,
            Self::SmoothPriority => COPY_MODE_SMOOTH,
            Self::InteractiveSafe => COPY_MODE_INTERACTIVE,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RenderPerfMetricsSnapshot {
    pub fps: f32,
    pub frame_time_ms: f32,
    pub p50_frame_ms: f32,
    pub p95_frame_ms: f32,
    pub p99_frame_ms: f32,
    pub cache_reuse_percent: f32,
    pub display_scale: f32,
    pub primitive_count: usize,
    pub primitive_limit: usize,
    pub track_count: usize,
    pub note_count: usize,
    pub automation_point_count: usize,
    pub hidpi_alignment_error_px: f32,
    pub playback_speedup_percent: f32,
    pub render_mode: RenderModeLabel,
    pub history_frame_ms: Vec<f32>,
    pub layer_breakdown: BTreeMap<String, usize>,
}

impl RenderPerfMetricsSnapshot {
    #[must_use]
    pub fn sample_full_load(preference: RenderQualityPreference) -> Self {
        let mut layer_breakdown = BTreeMap::new();
        layer_breakdown.insert("timeline".to_string(), 312);
        layer_breakdown.insert("piano_roll".to_string(), 256);
        layer_breakdown.insert("automation".to_string(), 160);
        layer_breakdown.insert("meters".to_string(), 48);
        layer_breakdown.insert("dynamic".to_string(), 9);

        let history_frame_ms = vec![
            4.6, 4.4, 4.9, 5.1, 4.8, 5.3, 4.7, 4.5, 5.6, 6.2, 5.4, 4.9, 4.7, 5.0, 5.2, 4.8, 4.6,
            5.1, 5.8, 6.4, 5.2, 4.9, 4.7, 4.5, 4.8, 5.0, 4.6, 4.4, 4.7, 4.9, 4.5, 4.6,
        ];

        Self {
            fps: 118.4,
            frame_time_ms: 4.8,
            p50_frame_ms: 4.8,
            p95_frame_ms: 6.1,
            p99_frame_ms: 6.4,
            cache_reuse_percent: 99.2,
            display_scale: 1.5,
            primitive_count: 785,
            primitive_limit: preference.primitive_soft_limit(),
            track_count: STRESS_TRACK_COUNT,
            note_count: STRESS_NOTE_COUNT,
            automation_point_count: STRESS_AUTOMATION_POINT_COUNT,
            hidpi_alignment_error_px: 0.0,
            playback_speedup_percent: 78.5,
            render_mode: preference.default_render_mode(),
            history_frame_ms,
            layer_breakdown,
        }
    }

    #[must_use]
    pub fn health_level(&self) -> RenderHealthLevel {
        if self.fps >= 58.0 && self.frame_time_ms <= 12.0 {
            RenderHealthLevel::Smooth
        } else if self.fps >= 45.0 && self.frame_time_ms <= 18.0 {
            RenderHealthLevel::Steady
        } else {
            RenderHealthLevel::Busy
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderPerfSummary {
    pub fluency_label: &'static str,
    pub fluency_value: String,
    pub draw_cost_label: &'static str,
    pub draw_cost_value: String,
    pub reuse_rate_label: &'static str,
    pub reuse_rate_value: String,
    pub scale_label: &'static str,
    pub scale_value: String,
    pub mode_label: &'static str,
    pub mode_value: &'static str,
    pub health_level: RenderHealthLevel,
    pub health_badge: &'static str,
    pub preference_label: &'static str,
    pub preference_description: &'static str,
}

impl RenderPerfSummary {
    #[must_use]
    pub fn from_snapshot(
        snapshot: &RenderPerfMetricsSnapshot,
        preference: RenderQualityPreference,
    ) -> Self {
        let safe_fps = if snapshot.fps.is_finite() {
            snapshot.fps.clamp(0.0, 999.0)
        } else {
            0.0
        };
        let safe_ms = if snapshot.frame_time_ms.is_finite() {
            snapshot.frame_time_ms.clamp(0.0, 999.9)
        } else {
            0.0
        };
        let safe_reuse = if snapshot.cache_reuse_percent.is_finite() {
            snapshot.cache_reuse_percent.clamp(0.0, 100.0)
        } else {
            0.0
        };
        let safe_scale = if snapshot.display_scale.is_finite() && snapshot.display_scale > 0.0 {
            snapshot.display_scale.clamp(0.5, 4.0)
        } else {
            1.0
        };
        let health_level = snapshot.health_level();

        Self {
            fluency_label: COPY_METRIC_FLUENCY,
            fluency_value: format!("{safe_fps:.0} {COPY_UNIT_FPS}"),
            draw_cost_label: COPY_METRIC_DRAW_COST,
            draw_cost_value: format!("{safe_ms:.1} {COPY_UNIT_MS}"),
            reuse_rate_label: COPY_METRIC_REUSE_RATE,
            reuse_rate_value: format!("{safe_reuse:.1}%"),
            scale_label: COPY_METRIC_SCALE,
            scale_value: format!("{safe_scale:.2}×"),
            mode_label: COPY_METRIC_RENDER_MODE,
            mode_value: snapshot.render_mode.label(),
            health_level,
            health_badge: health_level.label(),
            preference_label: preference.label(),
            preference_description: preference.description(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RenderPerfInspectorAction {
    SelectQuality(RenderQualityPreference),
    ToggleExpanded,
    SetExpanded(bool),
    SelectTheme(DawThemeId),
    SelectScalePreview(f32),
    RunStressBenchmark,
    ResetMetrics,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RenderPerfInspectorViewportMetrics {
    pub viewport_width: f32,
    pub viewport_height: f32,
    pub scale_factor: f32,
    pub compact: bool,
    pub canvas_size: Vec2,
}

impl RenderPerfInspectorViewportMetrics {
    #[must_use]
    pub fn from_viewport(width: f32, height: f32, scale_factor: f32) -> Self {
        let w = if width.is_finite() {
            width.max(640.0)
        } else {
            1280.0
        };
        let h = if height.is_finite() {
            height.max(480.0)
        } else {
            800.0
        };
        let scale = if scale_factor.is_finite() && scale_factor > 0.0 {
            scale_factor
        } else {
            1.0
        };
        let compact = w < 1140.0 || h < 760.0;
        let canvas_w = (w - 32.0).max(600.0);
        let chrome_h = if compact { 172.0 } else { 184.0 };
        let canvas_h = (h - chrome_h).max(280.0);
        Self {
            viewport_width: w,
            viewport_height: h,
            scale_factor: scale,
            compact,
            canvas_size: Vec2::new(canvas_w, canvas_h),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RenderPerfInspectorState {
    pub theme_id: DawThemeId,
    pub quality_preference: RenderQualityPreference,
    pub expanded: bool,
    pub snapshot: RenderPerfMetricsSnapshot,
    pub summary: RenderPerfSummary,
    pub last_stress_report: Option<StressBenchReport>,
    pub status_notice: String,
    pub frame_revision: u64,
}

impl RenderPerfInspectorState {
    #[must_use]
    pub fn new(theme_id: DawThemeId) -> Self {
        let quality_preference = RenderQualityPreference::AutoBalanced;
        let snapshot = RenderPerfMetricsSnapshot::sample_full_load(quality_preference);
        let summary = RenderPerfSummary::from_snapshot(&snapshot, quality_preference);
        Self {
            theme_id,
            quality_preference,
            expanded: true,
            snapshot,
            summary,
            last_stress_report: None,
            status_notice: COPY_STATUS_DEFAULT.to_string(),
            frame_revision: 1,
        }
    }

    #[must_use]
    pub fn new_full_load_sample(theme_id: DawThemeId) -> Self {
        let mut state = Self::new(theme_id);
        let report = run_stress_bench_suite();
        state.apply_stress_report(report);
        state
    }

    pub fn update_snapshot(&mut self, snapshot: RenderPerfMetricsSnapshot) {
        self.snapshot = snapshot;
        self.summary = RenderPerfSummary::from_snapshot(&self.snapshot, self.quality_preference);
        self.frame_revision = self.frame_revision.saturating_add(1);
    }

    pub fn apply_stress_report(&mut self, report: StressBenchReport) {
        self.snapshot.track_count = report.track_count;
        self.snapshot.note_count = report.note_count;
        self.snapshot.automation_point_count = report.automation_point_count;
        self.snapshot.primitive_count = report.frame_primitives;
        self.snapshot.primitive_limit = STRESS_MAX_FRAME_PRIMITIVES;
        self.snapshot.cache_reuse_percent = report.cache_hit_rate_percent;
        self.snapshot.hidpi_alignment_error_px = report.max_hidpi_error_px;
        self.snapshot.playback_speedup_percent = report.cache_speedup_percent;
        self.snapshot.layer_breakdown = report.layer_breakdown.clone();
        self.last_stress_report = Some(report);
        self.summary = RenderPerfSummary::from_snapshot(&self.snapshot, self.quality_preference);
        self.status_notice = COPY_STATUS_STRESS_COMPLETED.to_string();
        self.frame_revision = self.frame_revision.saturating_add(1);
    }

    pub fn apply_action(&mut self, action: RenderPerfInspectorAction) -> bool {
        match action {
            RenderPerfInspectorAction::SelectQuality(pref) => {
                self.quality_preference = pref;
                self.snapshot.render_mode = pref.default_render_mode();
                self.snapshot.primitive_limit = pref.primitive_soft_limit();
                self.summary =
                    RenderPerfSummary::from_snapshot(&self.snapshot, self.quality_preference);
                self.status_notice = COPY_STATUS_QUALITY_UPDATED.to_string();
                self.frame_revision = self.frame_revision.saturating_add(1);
                true
            }
            RenderPerfInspectorAction::ToggleExpanded => {
                self.expanded = !self.expanded;
                self.status_notice = if self.expanded {
                    COPY_STATUS_EXPANDED.to_string()
                } else {
                    COPY_STATUS_COLLAPSED.to_string()
                };
                self.frame_revision = self.frame_revision.saturating_add(1);
                true
            }
            RenderPerfInspectorAction::SetExpanded(expanded) => {
                if self.expanded == expanded {
                    return false;
                }
                self.expanded = expanded;
                self.status_notice = if self.expanded {
                    COPY_STATUS_EXPANDED.to_string()
                } else {
                    COPY_STATUS_COLLAPSED.to_string()
                };
                self.frame_revision = self.frame_revision.saturating_add(1);
                true
            }
            RenderPerfInspectorAction::SelectTheme(theme_id) => {
                if self.theme_id == theme_id {
                    return false;
                }
                self.theme_id = theme_id;
                self.frame_revision = self.frame_revision.saturating_add(1);
                true
            }
            RenderPerfInspectorAction::SelectScalePreview(scale) => {
                let matched = STRESS_HIDPI_SCALES
                    .iter()
                    .copied()
                    .find(|s| (*s - scale).abs() < 0.01)
                    .unwrap_or(1.0);
                self.snapshot.display_scale = matched;
                self.summary =
                    RenderPerfSummary::from_snapshot(&self.snapshot, self.quality_preference);
                self.frame_revision = self.frame_revision.saturating_add(1);
                true
            }
            RenderPerfInspectorAction::RunStressBenchmark => {
                let report = run_stress_bench_suite();
                self.apply_stress_report(report);
                true
            }
            RenderPerfInspectorAction::ResetMetrics => {
                self.snapshot =
                    RenderPerfMetricsSnapshot::sample_full_load(self.quality_preference);
                self.summary =
                    RenderPerfSummary::from_snapshot(&self.snapshot, self.quality_preference);
                self.status_notice = COPY_STATUS_RESET_DONE.to_string();
                self.frame_revision = self.frame_revision.saturating_add(1);
                true
            }
        }
    }

    #[must_use]
    pub fn summary(&self) -> &RenderPerfSummary {
        &self.summary
    }
}

pub mod copy;
pub mod fft_spectrum;
pub mod goniometer;
pub mod lufs_master_meter;
pub mod telemetry_feed;

#[cfg(test)]
mod tests;

use unbound_app::prelude::{
    AppRuntime, Application, BadgeDesc, ButtonDesc, ButtonVariant, Dim, RawNodeDesc, Role,
    TextStyle,
};
use unbound_app::{Edges, ViewBuilder};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::{ThemeKind, Token};

use crate::views::render_frame_guard::{
    CanvasBudgetAllocator, CanvasDemand, CanvasRole, DegradationTier, ProtectedQuota,
};
use crate::views::tracks::is_dark_theme;
use crate::views::visualizers::copy::{
    COPY_ACC_GONIOMETER_CANVAS, COPY_ACC_LOUDNESS_CANVAS, COPY_ACC_RESET_LOUDNESS_BTN,
    COPY_ACC_RESET_PEAK_BTN, COPY_ACC_SPECTRUM_CANVAS, COPY_ACC_SUITE_ROOT, COPY_BTN_CLEAR_TRAIL,
    COPY_BTN_RESET_LOUDNESS, COPY_BTN_RESET_PEAK_HOLD, COPY_CORRELATION_LABEL, COPY_HOVER_IDLE,
    COPY_LOUDNESS_INTEGRATED, COPY_LOUDNESS_MOMENTARY, COPY_LOUDNESS_RANGE,
    COPY_LOUDNESS_SHORT_TERM, COPY_SECTION_GONIOMETER, COPY_SECTION_LOUDNESS,
    COPY_SECTION_SPECTRUM, COPY_STATUS_LOUDNESS_RESET, COPY_STATUS_PEAK_RESET, COPY_STATUS_READY,
    COPY_STATUS_SLOPE_CHANGED, COPY_STATUS_SMOOTHING_CHANGED, COPY_STATUS_TARGET_CHANGED,
    COPY_STATUS_TRAIL_CLEARED, COPY_SUITE_SUBTITLE, COPY_SUITE_TITLE, COPY_THEME_DARK,
    COPY_THEME_LIGHT, COPY_TRUE_PEAK_LABEL, format_correlation_value, format_db_value,
    format_loudness_value, format_lra_value,
};
use crate::views::visualizers::fft_spectrum::{
    FftSpectrumState, MAX_SPECTRUM_DRAW_COMMANDS, SpectrumHoverCursor, SpectrumSmoothingPreset,
    SpectrumTiltSlope, build_fft_spectrum_draw_commands_scaled,
};
use crate::views::visualizers::goniometer::{
    GoniometerState, MAX_GONIOMETER_DRAW_COMMANDS, build_goniometer_draw_commands_scaled,
};
use crate::views::visualizers::lufs_master_meter::{
    LoudnessTargetPreset, LufsMasterMeterState, MAX_LOUDNESS_DRAW_COMMANDS,
    build_lufs_meter_draw_commands_scaled,
};
use crate::views::visualizers::telemetry_feed::RealtimeAcousticFrame;

pub const fn visualizer_key(name: &str) -> u64 {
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

pub const KEY_VISUALIZER_ROOT: u64 = visualizer_key("daw_visualizer_suite_root");
pub const KEY_VISUALIZER_HEADER: u64 = visualizer_key("daw_visualizer_suite_header");
pub const KEY_VISUALIZER_SPECTRUM_PANEL: u64 = visualizer_key("daw_visualizer_spectrum_panel");
pub const KEY_VISUALIZER_SPECTRUM_CANVAS: u64 = visualizer_key("daw_visualizer_spectrum_canvas");
pub const KEY_VISUALIZER_GONIOMETER_PANEL: u64 = visualizer_key("daw_visualizer_goniometer_panel");
pub const KEY_VISUALIZER_GONIOMETER_CANVAS: u64 =
    visualizer_key("daw_visualizer_goniometer_canvas");
pub const KEY_VISUALIZER_LOUDNESS_PANEL: u64 = visualizer_key("daw_visualizer_loudness_panel");
pub const KEY_VISUALIZER_LOUDNESS_CANVAS: u64 = visualizer_key("daw_visualizer_loudness_canvas");
pub const KEY_VISUALIZER_RESET_PEAK_BTN: u64 = visualizer_key("daw_visualizer_reset_peak_btn");
pub const KEY_VISUALIZER_CLEAR_TRAIL_BTN: u64 = visualizer_key("daw_visualizer_clear_trail_btn");
pub const KEY_VISUALIZER_RESET_LOUDNESS_BTN: u64 =
    visualizer_key("daw_visualizer_reset_loudness_btn");
pub const KEY_VISUALIZER_STATUS_BAR: u64 = visualizer_key("daw_visualizer_status_bar");

#[derive(Debug, Clone, PartialEq)]
pub enum VisualizerSuiteAction {
    SetTiltSlope(SpectrumTiltSlope),
    SetSmoothing(SpectrumSmoothingPreset),
    ResetSpectrumPeakHold,
    SetSpectrumHover(Option<SpectrumHoverCursor>),
    ClearGoniometerTrail,
    SetLoudnessTarget(LoudnessTargetPreset),
    ResetLoudnessAndClip,
    SetTheme(ThemeKind),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VisualizerViewportMetrics {
    pub width_logical: f32,
    pub height_logical: f32,
    pub scale_factor: f32,
    pub compact: bool,
    pub spectrum_canvas_size: Vec2,
    pub goniometer_canvas_size: Vec2,
    pub loudness_canvas_size: Vec2,
}

impl VisualizerViewportMetrics {
    pub fn from_viewport(width_logical: f32, height_logical: f32, scale_factor: f32) -> Self {
        let w = if width_logical.is_finite() {
            width_logical.max(640.0)
        } else {
            1280.0
        };
        let h = if height_logical.is_finite() {
            height_logical.max(480.0)
        } else {
            800.0
        };
        let scale = if scale_factor.is_finite() {
            scale_factor.max(1.0)
        } else {
            1.0
        };
        let compact = w < 1100.0 || h < 740.0;
        let inner_w = (w - 32.0).max(580.0);
        let spectrum_w = (inner_w - 16.0).clamp(420.0, 1400.0);
        let spectrum_h = if compact { 164.0 } else { 210.0 };
        let half_w = ((inner_w - 28.0) * 0.5).clamp(240.0, 680.0);
        let lower_h = if compact { 176.0 } else { 216.0 };
        Self {
            width_logical: w,
            height_logical: h,
            scale_factor: scale,
            compact,
            spectrum_canvas_size: Vec2::new(spectrum_w, spectrum_h),
            goniometer_canvas_size: Vec2::new(half_w, lower_h),
            loudness_canvas_size: Vec2::new(half_w, lower_h),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct VisualizerSuiteState {
    pub theme: ThemeKind,
    pub spectrum: FftSpectrumState,
    pub goniometer: GoniometerState,
    pub loudness: LufsMasterMeterState,
    pub last_frame_sequence: u64,
    pub revision: u64,
    pub status_message: String,
}

impl Default for VisualizerSuiteState {
    fn default() -> Self {
        Self::new(ThemeKind::Dark)
    }
}

impl VisualizerSuiteState {
    pub fn new(theme: ThemeKind) -> Self {
        Self {
            theme,
            spectrum: FftSpectrumState::default(),
            goniometer: GoniometerState::default(),
            loudness: LufsMasterMeterState::default(),
            last_frame_sequence: 0,
            revision: 0,
            status_message: COPY_STATUS_READY.to_string(),
        }
    }

    pub fn ingest_frame(&mut self, frame: &RealtimeAcousticFrame, dt_secs: f32) {
        let clean = frame.sanitized();
        self.spectrum.ingest(&clean.spectrum, dt_secs);
        self.goniometer.ingest(&clean.scope, dt_secs);
        self.loudness.ingest(&clean.loudness);
        self.last_frame_sequence = clean.sequence;
        self.revision = self.revision.saturating_add(1);
    }

    pub fn apply_action(&mut self, action: VisualizerSuiteAction) -> bool {
        match action {
            VisualizerSuiteAction::SetTiltSlope(slope) => {
                if self.spectrum.slope == slope {
                    return false;
                }
                self.spectrum.slope = slope;
                self.status_message = COPY_STATUS_SLOPE_CHANGED.to_string();
            }
            VisualizerSuiteAction::SetSmoothing(preset) => {
                if self.spectrum.smoothing == preset {
                    return false;
                }
                self.spectrum.smoothing = preset;
                self.status_message = COPY_STATUS_SMOOTHING_CHANGED.to_string();
            }
            VisualizerSuiteAction::ResetSpectrumPeakHold => {
                self.spectrum.reset_peak_hold();
                self.status_message = COPY_STATUS_PEAK_RESET.to_string();
            }
            VisualizerSuiteAction::SetSpectrumHover(cursor) => {
                self.spectrum.set_hover(cursor);
            }
            VisualizerSuiteAction::ClearGoniometerTrail => {
                self.goniometer.clear_trails();
                self.status_message = COPY_STATUS_TRAIL_CLEARED.to_string();
            }
            VisualizerSuiteAction::SetLoudnessTarget(target) => {
                if self.loudness.target == target {
                    return false;
                }
                self.loudness.target = target;
                self.status_message = COPY_STATUS_TARGET_CHANGED.to_string();
            }
            VisualizerSuiteAction::ResetLoudnessAndClip => {
                self.loudness.reset_integrated_and_clip();
                self.status_message = COPY_STATUS_LOUDNESS_RESET.to_string();
            }
            VisualizerSuiteAction::SetTheme(theme) => {
                if self.theme == theme {
                    return false;
                }
                self.theme = theme;
            }
        }
        self.revision = self.revision.saturating_add(1);
        true
    }
}

pub fn apply_visualizer_action<A: Application>(
    state: &mut VisualizerSuiteState,
    runtime: &mut AppRuntime<A>,
    action: VisualizerSuiteAction,
) -> bool {
    let changed = state.apply_action(action);
    if changed {
        runtime.invalidate();
    }
    changed
}

pub fn build_visualizer_suite_view(
    state: &VisualizerSuiteState,
    metrics: VisualizerViewportMetrics,
    builder: &mut ViewBuilder<'_>,
) {
    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::percent(100.0))
        .height(Dim::percent(100.0))
        .padding(Edges::all(if metrics.compact { 8.0 } else { 12.0 }))
        .gap(if metrics.compact { 8.0 } else { 10.0 })
        .fill(Token::SURFACE_SUNKEN.raw());

    builder.container(KEY_VISUALIZER_ROOT, root_desc, |root| {
        build_header(state, root);
        build_spectrum_section(state, metrics, root);

        let lower_row_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(if metrics.compact { 8.0 } else { 10.0 });
        root.container(
            visualizer_key("daw_visualizer_lower_row"),
            lower_row_desc,
            |row| {
                build_goniometer_section(state, metrics, row);
                build_loudness_section(state, metrics, row);
            },
        );

        let status_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .padding(Edges::xy(8.0, 4.0))
            .fill(Token::SURFACE.raw());
        root.container(KEY_VISUALIZER_STATUS_BAR, status_desc, |bar| {
            bar.text(
                visualizer_key("daw_visualizer_status_text"),
                state.status_message.clone(),
                TextStyle::sized(11.0),
            );
        });
    });

    builder.declare_semantic(KEY_VISUALIZER_ROOT, Role::Region, COPY_ACC_SUITE_ROOT);
}

fn build_header(state: &VisualizerSuiteState, root: &mut ViewBuilder<'_>) {
    let header_desc = RawNodeDesc::container()
        .row()
        .width(Dim::percent(100.0))
        .padding(Edges::xy(10.0, 8.0))
        .gap(10.0)
        .fill(Token::SURFACE.raw());

    root.container(KEY_VISUALIZER_HEADER, header_desc, |header| {
        let title_col = RawNodeDesc::container().column().flex_grow(1.0).gap(2.0);
        header.container(
            visualizer_key("daw_visualizer_title_col"),
            title_col,
            |col| {
                col.text(
                    visualizer_key("daw_visualizer_title"),
                    COPY_SUITE_TITLE,
                    TextStyle::sized(15.0),
                );
                col.text(
                    visualizer_key("daw_visualizer_subtitle"),
                    COPY_SUITE_SUBTITLE,
                    TextStyle::sized(11.0),
                );
            },
        );

        header.badge(
            visualizer_key("daw_visualizer_theme_badge"),
            BadgeDesc::label(if is_dark_theme(state.theme) {
                COPY_THEME_DARK
            } else {
                COPY_THEME_LIGHT
            }),
        );
    });
}

fn build_spectrum_section(
    state: &VisualizerSuiteState,
    metrics: VisualizerViewportMetrics,
    root: &mut ViewBuilder<'_>,
) {
    let panel_desc = RawNodeDesc::container()
        .column()
        .width(Dim::percent(100.0))
        .padding(Edges::all(8.0))
        .gap(6.0)
        .fill(Token::SURFACE.raw());

    root.container(KEY_VISUALIZER_SPECTRUM_PANEL, panel_desc, |panel| {
        let toolbar_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(6.0);
        panel.container(
            visualizer_key("daw_visualizer_spectrum_toolbar"),
            toolbar_desc,
            |bar| {
                bar.text(
                    visualizer_key("daw_visualizer_spectrum_title"),
                    COPY_SECTION_SPECTRUM,
                    TextStyle::sized(12.5),
                );
                for (idx, slope) in SpectrumTiltSlope::ALL.iter().enumerate() {
                    let active = state.spectrum.slope == *slope;
                    let key = visualizer_key("daw_visualizer_slope_btn").wrapping_add(idx as u64);
                    bar.button_action(
                        key,
                        ButtonDesc::new(Rect::ZERO, slope.label())
                            .with_variant(if active {
                                ButtonVariant::Primary
                            } else {
                                ButtonVariant::Subtle
                            })
                            .compact(),
                        VisualizerSuiteAction::SetTiltSlope(*slope),
                    );
                }
                for (idx, smooth) in SpectrumSmoothingPreset::ALL.iter().enumerate() {
                    let active = state.spectrum.smoothing == *smooth;
                    let key = visualizer_key("daw_visualizer_smooth_btn").wrapping_add(idx as u64);
                    bar.button_action(
                        key,
                        ButtonDesc::new(Rect::ZERO, smooth.label())
                            .with_variant(if active {
                                ButtonVariant::Primary
                            } else {
                                ButtonVariant::Subtle
                            })
                            .compact(),
                        VisualizerSuiteAction::SetSmoothing(*smooth),
                    );
                }
                bar.button_action(
                    KEY_VISUALIZER_RESET_PEAK_BTN,
                    ButtonDesc::new(Rect::ZERO, COPY_BTN_RESET_PEAK_HOLD)
                        .with_variant(ButtonVariant::Subtle)
                        .compact(),
                    VisualizerSuiteAction::ResetSpectrumPeakHold,
                );
                bar.declare_semantic(
                    KEY_VISUALIZER_RESET_PEAK_BTN,
                    Role::Button,
                    COPY_ACC_RESET_PEAK_BTN,
                );
            },
        );

        let hover_text = state
            .spectrum
            .hover_readout()
            .map(|r| r.formatted)
            .unwrap_or_else(|| COPY_HOVER_IDLE.to_string());
        panel.text(
            visualizer_key("daw_visualizer_hover_readout"),
            hover_text,
            TextStyle::sized(10.5),
        );

        let allocator = CanvasBudgetAllocator::new();
        let plan = allocator.allocate(
            MAX_SPECTRUM_DRAW_COMMANDS as u32,
            DegradationTier::Full,
            &[CanvasDemand {
                role: CanvasRole::Spectrum,
                visible: true,
                focused: true,
                requested_primitives: MAX_SPECTRUM_DRAW_COMMANDS as u32,
                protected_elements: ProtectedQuota::none(),
            }],
        );
        let budget = plan
            .allocation_for(CanvasRole::Spectrum)
            .map_or(MAX_SPECTRUM_DRAW_COMMANDS, |a| a.total_quota as usize)
            .max(32);
        let cmds = build_fft_spectrum_draw_commands_scaled(
            &state.spectrum,
            metrics.spectrum_canvas_size.x,
            metrics.spectrum_canvas_size.y,
            state.theme,
            metrics.scale_factor,
            budget,
        );
        panel.canvas_draw_list(
            KEY_VISUALIZER_SPECTRUM_CANVAS,
            Some(metrics.spectrum_canvas_size),
            cmds,
        );
        panel.declare_semantic(
            KEY_VISUALIZER_SPECTRUM_CANVAS,
            Role::Canvas,
            COPY_ACC_SPECTRUM_CANVAS,
        );
    });
}

fn build_goniometer_section(
    state: &VisualizerSuiteState,
    metrics: VisualizerViewportMetrics,
    row: &mut ViewBuilder<'_>,
) {
    let panel_desc = RawNodeDesc::container()
        .column()
        .flex_grow(1.0)
        .padding(Edges::all(8.0))
        .gap(6.0)
        .fill(Token::SURFACE.raw());

    row.container(KEY_VISUALIZER_GONIOMETER_PANEL, panel_desc, |panel| {
        let head_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(6.0);
        panel.container(
            visualizer_key("daw_visualizer_goniometer_head"),
            head_desc,
            |head| {
                head.text(
                    visualizer_key("daw_visualizer_goniometer_title"),
                    COPY_SECTION_GONIOMETER,
                    TextStyle::sized(12.5),
                );
                head.badge(
                    visualizer_key("daw_visualizer_phase_health_badge"),
                    BadgeDesc::label(state.goniometer.health.label()),
                );
                head.button_action(
                    KEY_VISUALIZER_CLEAR_TRAIL_BTN,
                    ButtonDesc::new(Rect::ZERO, COPY_BTN_CLEAR_TRAIL)
                        .with_variant(ButtonVariant::Subtle)
                        .compact(),
                    VisualizerSuiteAction::ClearGoniometerTrail,
                );
            },
        );

        panel.text(
            visualizer_key("daw_visualizer_corr_summary"),
            format!(
                "{}：{}",
                COPY_CORRELATION_LABEL,
                format_correlation_value(state.goniometer.smoothed_correlation)
            ),
            TextStyle::sized(10.5),
        );

        let cmds = build_goniometer_draw_commands_scaled(
            &state.goniometer,
            metrics.goniometer_canvas_size.x,
            metrics.goniometer_canvas_size.y,
            state.theme,
            metrics.scale_factor,
            MAX_GONIOMETER_DRAW_COMMANDS,
        );
        panel.canvas_draw_list(
            KEY_VISUALIZER_GONIOMETER_CANVAS,
            Some(metrics.goniometer_canvas_size),
            cmds,
        );
        panel.declare_semantic(
            KEY_VISUALIZER_GONIOMETER_CANVAS,
            Role::Canvas,
            COPY_ACC_GONIOMETER_CANVAS,
        );
    });
}

fn build_loudness_section(
    state: &VisualizerSuiteState,
    metrics: VisualizerViewportMetrics,
    row: &mut ViewBuilder<'_>,
) {
    let panel_desc = RawNodeDesc::container()
        .column()
        .flex_grow(1.0)
        .padding(Edges::all(8.0))
        .gap(6.0)
        .fill(Token::SURFACE.raw());

    row.container(KEY_VISUALIZER_LOUDNESS_PANEL, panel_desc, |panel| {
        let head_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(6.0);
        panel.container(
            visualizer_key("daw_visualizer_loudness_head"),
            head_desc,
            |head| {
                head.text(
                    visualizer_key("daw_visualizer_loudness_title"),
                    COPY_SECTION_LOUDNESS,
                    TextStyle::sized(12.5),
                );
                head.badge(
                    visualizer_key("daw_visualizer_clip_badge"),
                    BadgeDesc::label(state.loudness.alarm_state().label()),
                );
                head.button_action(
                    KEY_VISUALIZER_RESET_LOUDNESS_BTN,
                    ButtonDesc::new(Rect::ZERO, COPY_BTN_RESET_LOUDNESS)
                        .with_variant(ButtonVariant::Subtle)
                        .compact(),
                    VisualizerSuiteAction::ResetLoudnessAndClip,
                );
                head.declare_semantic(
                    KEY_VISUALIZER_RESET_LOUDNESS_BTN,
                    Role::Button,
                    COPY_ACC_RESET_LOUDNESS_BTN,
                );
            },
        );

        let target_row = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(4.0);
        panel.container(
            visualizer_key("daw_visualizer_target_row"),
            target_row,
            |targets| {
                for (idx, preset) in LoudnessTargetPreset::ALL.iter().enumerate() {
                    let active = state.loudness.target == *preset;
                    let key = visualizer_key("daw_visualizer_target_btn").wrapping_add(idx as u64);
                    targets.button_action(
                        key,
                        ButtonDesc::new(Rect::ZERO, preset.label())
                            .with_variant(if active {
                                ButtonVariant::Primary
                            } else {
                                ButtonVariant::Subtle
                            })
                            .compact(),
                        VisualizerSuiteAction::SetLoudnessTarget(*preset),
                    );
                }
            },
        );

        panel.text(
            visualizer_key("daw_visualizer_loudness_metrics"),
            format!(
                "{} {}  |  {} {}  |  {} {}  |  {} {}  |  {} {} / {}",
                COPY_LOUDNESS_MOMENTARY,
                format_loudness_value(state.loudness.momentary_lufs),
                COPY_LOUDNESS_SHORT_TERM,
                format_loudness_value(state.loudness.short_term_lufs),
                COPY_LOUDNESS_INTEGRATED,
                format_loudness_value(state.loudness.integrated_lufs),
                COPY_LOUDNESS_RANGE,
                format_lra_value(state.loudness.loudness_range_lu),
                COPY_TRUE_PEAK_LABEL,
                format_db_value(state.loudness.true_peak_l_dbtp),
                format_db_value(state.loudness.true_peak_r_dbtp),
            ),
            TextStyle::sized(10.0),
        );

        let cmds = build_lufs_meter_draw_commands_scaled(
            &state.loudness,
            metrics.loudness_canvas_size.x,
            metrics.loudness_canvas_size.y,
            state.theme,
            metrics.scale_factor,
            MAX_LOUDNESS_DRAW_COMMANDS,
        );
        panel.canvas_draw_list(
            KEY_VISUALIZER_LOUDNESS_CANVAS,
            Some(metrics.loudness_canvas_size),
            cmds,
        );
        panel.declare_semantic(
            KEY_VISUALIZER_LOUDNESS_CANVAS,
            Role::Canvas,
            COPY_ACC_LOUDNESS_CANVAS,
        );
    });
}

pub mod copy;
pub mod fft_spectrum;
pub mod goniometer;
pub mod lufs_master_meter;
pub mod telemetry_feed;

#[cfg(test)]
mod tests;

use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, ButtonVariant, Dim, RawNodeDesc, Role, TextStyle,
};
use unbound_app::{Edges, ViewBuilder};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::{ThemeKind, Token};

use crate::views::tracks::is_dark_theme;
use crate::views::visualizers::copy::{
    COPY_ACC_FFT_CANVAS, COPY_ACC_GONIOMETER_CANVAS, COPY_ACC_LUFS_CANVAS,
    COPY_ACC_LUFS_RESET_BTN, COPY_ACC_PANEL_ROOT, COPY_ACC_PEAK_RESET_BTN, COPY_CLIP_LATCHED,
    COPY_CLIP_SAFE, COPY_HOVER_IDLE, COPY_LABEL_CORRELATION, COPY_LABEL_INTEGRATED,
    COPY_LABEL_LRA, COPY_LABEL_MOMENTARY, COPY_LABEL_SHORT_TERM, COPY_LABEL_TRUE_PEAK,
    COPY_LUFS_RESET, COPY_PANEL_SUBTITLE, COPY_PANEL_TITLE, COPY_PEAK_HOLD_OFF,
    COPY_PEAK_HOLD_ON, COPY_PEAK_HOLD_RESET, COPY_PERSISTENCE_OFF, COPY_PERSISTENCE_ON,
    COPY_SECTION_FFT, COPY_SECTION_GONIOMETER, COPY_SECTION_LUFS, COPY_STATUS_LUFS_RESET,
    COPY_STATUS_PEAK_RESET, COPY_STATUS_PEAK_TOGGLED, COPY_STATUS_PERSISTENCE_TOGGLED,
    COPY_STATUS_READY, COPY_STATUS_SLOPE_CHANGED, COPY_STATUS_SMOOTH_CHANGED,
    COPY_STATUS_TARGET_CHANGED, COPY_THEME_DARK, COPY_THEME_LIGHT, format_correlation,
    format_hover_readout, format_lra, format_lufs, format_true_peak,
};

pub use copy::UI_COPY_CATALOG;
pub use fft_spectrum::{
    FftSpectrumState, SPECTRUM_GRID_DB, SPECTRUM_GRID_FREQS_HZ, SpectrumHoverReadout,
    SpectrumSlope, SpectrumSmoothing, apply_slope_db, build_fft_spectrum_draw_commands,
    db_to_norm_y, freq_hz_to_norm_x, frequency_to_nearest_note, norm_x_to_freq_hz,
};
pub use goniometer::{
    GONIOMETER_POINTS_PER_FRAME, GONIOMETER_TRAIL_FRAMES, GoniometerState, PhaseCorrelationZone,
    build_goniometer_draw_commands, stereo_to_ms_point,
};
pub use lufs_master_meter::{
    LUFS_METER_MAX, LUFS_METER_MIN, LUFS_SCALE_TICKS, LoudnessTargetPreset, LufsMasterMeterState,
    build_lufs_meter_draw_commands, lufs_to_norm,
};
pub use telemetry_feed::{
    FFT_WINDOW_SIZE, LUFS_SILENCE_FLOOR, MAX_SPECTRUM_FREQ_HZ, MIN_SPECTRUM_FREQ_HZ,
    RealtimeAcousticAnalyzer, RealtimeAcousticFrame, SCOPE_SAMPLE_COUNT, SPECTRUM_BIN_COUNT,
    SPECTRUM_FLOOR_DB, TRUE_PEAK_CLIP_THRESHOLD_DBTP, build_demo_acoustic_frame,
    generate_antiphase_sine_block, generate_clipping_block, generate_nan_inf_block,
    generate_pink_noise_block, generate_sine_block, spectrum_bin_frequency_hz,
};

const fn vis_key(name: &str) -> u64 {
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

pub const KEY_VISUALIZERS_ROOT: u64 = vis_key("daw_vis_root");
pub const KEY_VISUALIZERS_HEADER: u64 = vis_key("daw_vis_header");
pub const KEY_VISUALIZERS_STATUS: u64 = vis_key("daw_vis_status");
pub const KEY_VISUALIZERS_BODY: u64 = vis_key("daw_vis_body");
pub const KEY_VISUALIZERS_FFT_CARD: u64 = vis_key("daw_vis_fft_card");
pub const KEY_VISUALIZERS_FFT_CANVAS: u64 = vis_key("daw_vis_fft_canvas");
pub const KEY_VISUALIZERS_GONIOMETER_CARD: u64 = vis_key("daw_vis_goniometer_card");
pub const KEY_VISUALIZERS_GONIOMETER_CANVAS: u64 = vis_key("daw_vis_goniometer_canvas");
pub const KEY_VISUALIZERS_LUFS_CARD: u64 = vis_key("daw_vis_lufs_card");
pub const KEY_VISUALIZERS_LUFS_CANVAS: u64 = vis_key("daw_vis_lufs_canvas");

pub const KEY_VIS_SLOPE_CYCLE_BTN: u64 = vis_key("daw_vis_slope_cycle_btn");
pub const KEY_VIS_SMOOTHING_CYCLE_BTN: u64 = vis_key("daw_vis_smoothing_cycle_btn");
pub const KEY_VIS_PEAK_HOLD_TOGGLE_BTN: u64 = vis_key("daw_vis_peak_hold_toggle_btn");
pub const KEY_VIS_PEAK_HOLD_RESET_BTN: u64 = vis_key("daw_vis_peak_hold_reset_btn");
pub const KEY_VIS_PERSISTENCE_TOGGLE_BTN: u64 = vis_key("daw_vis_persistence_toggle_btn");
pub const KEY_VIS_TARGET_CYCLE_BTN: u64 = vis_key("daw_vis_target_cycle_btn");
pub const KEY_VIS_LUFS_RESET_BTN: u64 = vis_key("daw_vis_lufs_reset_btn");

pub const MAX_STUDIO_VISUALIZERS_DRAW_COMMANDS: usize = 600;

#[derive(Debug, Clone, PartialEq)]
pub enum StudioVisualizersAction {
    CycleSpectrumSlope,
    SetSpectrumSlope(SpectrumSlope),
    CycleSpectrumSmoothing,
    SetSpectrumSmoothing(SpectrumSmoothing),
    TogglePeakHold,
    ResetPeakHold,
    ToggleGoniometerPersistence,
    CycleLoudnessTarget,
    SetLoudnessTarget(LoudnessTargetPreset),
    ResetIntegratedAndClips,
    UpdateSpectrumHover(Option<Vec2>),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StudioVisualizersViewportMetrics {
    pub width_logical: f32,
    pub height_logical: f32,
    pub scale_factor: f32,
    pub compact: bool,
    pub fft_canvas_size: Vec2,
    pub goniometer_canvas_size: Vec2,
    pub lufs_canvas_size: Vec2,
}

impl StudioVisualizersViewportMetrics {
    pub fn from_viewport(width_logical: f32, height_logical: f32, scale_factor: f32) -> Self {
        let w = if width_logical.is_finite() {
            width_logical.max(640.0)
        } else {
            1024.0
        };
        let h = if height_logical.is_finite() {
            height_logical.max(480.0)
        } else {
            720.0
        };
        let scale = if scale_factor.is_finite() {
            scale_factor.max(1.0)
        } else {
            1.0
        };
        let compact = w < 1140.0 || h < 740.0;

        if compact {
            let fft_w = (w - 40.0).clamp(360.0, 960.0);
            let fft_h = ((h - 210.0) * 0.44).clamp(150.0, 240.0);
            let lower_h = ((h - 210.0) * 0.46).clamp(160.0, 240.0);
            let lower_half_w = ((w - 52.0) * 0.5).clamp(220.0, 480.0);
            Self {
                width_logical: w,
                height_logical: h,
                scale_factor: scale,
                compact: true,
                fft_canvas_size: Vec2::new(fft_w, fft_h),
                goniometer_canvas_size: Vec2::new(lower_half_w, lower_h),
                lufs_canvas_size: Vec2::new(lower_half_w, lower_h),
            }
        } else {
            let body_h = (h - 170.0).clamp(240.0, 560.0);
            let usable_w = (w - 64.0).max(900.0);
            let fft_w = (usable_w * 0.48).clamp(420.0, 760.0);
            let gonio_w = (usable_w * 0.25).clamp(220.0, 360.0);
            let lufs_w = (usable_w - fft_w - gonio_w - 24.0).clamp(220.0, 360.0);
            Self {
                width_logical: w,
                height_logical: h,
                scale_factor: scale,
                compact: false,
                fft_canvas_size: Vec2::new(fft_w, body_h),
                goniometer_canvas_size: Vec2::new(gonio_w, body_h),
                lufs_canvas_size: Vec2::new(lufs_w, body_h),
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct StudioVisualizersState {
    pub theme: ThemeKind,
    pub fft: FftSpectrumState,
    pub goniometer: GoniometerState,
    pub lufs: LufsMasterMeterState,
    pub latest_frame: RealtimeAcousticFrame,
    pub status_message: String,
}

impl Default for StudioVisualizersState {
    fn default() -> Self {
        Self {
            theme: ThemeKind::Dark,
            fft: FftSpectrumState::default(),
            goniometer: GoniometerState::default(),
            lufs: LufsMasterMeterState::default(),
            latest_frame: RealtimeAcousticFrame::default(),
            status_message: COPY_STATUS_READY.to_string(),
        }
    }
}

impl StudioVisualizersState {
    pub fn with_demo_signal(theme: ThemeKind) -> Self {
        let mut state = Self {
            theme,
            ..Self::default()
        };
        let frame = build_demo_acoustic_frame(48_000);
        for _ in 0..4 {
            state.ingest_frame(frame, 1.0 / 60.0);
        }
        state
    }

    pub fn ingest_frame(&mut self, mut frame: RealtimeAcousticFrame, dt_secs: f32) {
        frame.sanitize();
        self.fft.ingest_frame(&frame, dt_secs);
        self.goniometer.ingest_frame(&frame, dt_secs);
        self.lufs.ingest_frame(&frame);
        self.latest_frame = frame;
    }

    pub fn apply_action(&mut self, action: &StudioVisualizersAction) -> bool {
        match action {
            StudioVisualizersAction::CycleSpectrumSlope => {
                self.fft.slope = self.fft.slope.next();
                self.status_message = COPY_STATUS_SLOPE_CHANGED.to_string();
                true
            }
            StudioVisualizersAction::SetSpectrumSlope(slope) => {
                if self.fft.slope == *slope {
                    return false;
                }
                self.fft.slope = *slope;
                self.status_message = COPY_STATUS_SLOPE_CHANGED.to_string();
                true
            }
            StudioVisualizersAction::CycleSpectrumSmoothing => {
                self.fft.smoothing = self.fft.smoothing.next();
                self.status_message = COPY_STATUS_SMOOTH_CHANGED.to_string();
                true
            }
            StudioVisualizersAction::SetSpectrumSmoothing(smoothing) => {
                if self.fft.smoothing == *smoothing {
                    return false;
                }
                self.fft.smoothing = *smoothing;
                self.status_message = COPY_STATUS_SMOOTH_CHANGED.to_string();
                true
            }
            StudioVisualizersAction::TogglePeakHold => {
                self.fft.peak_hold_enabled = !self.fft.peak_hold_enabled;
                if !self.fft.peak_hold_enabled {
                    self.fft.reset_peak_hold();
                }
                self.status_message = COPY_STATUS_PEAK_TOGGLED.to_string();
                true
            }
            StudioVisualizersAction::ResetPeakHold => {
                self.fft.reset_peak_hold();
                self.status_message = COPY_STATUS_PEAK_RESET.to_string();
                true
            }
            StudioVisualizersAction::ToggleGoniometerPersistence => {
                self.goniometer.persistence_enabled = !self.goniometer.persistence_enabled;
                self.status_message = COPY_STATUS_PERSISTENCE_TOGGLED.to_string();
                true
            }
            StudioVisualizersAction::CycleLoudnessTarget => {
                self.lufs.target_preset = self.lufs.target_preset.next();
                self.status_message = COPY_STATUS_TARGET_CHANGED.to_string();
                true
            }
            StudioVisualizersAction::SetLoudnessTarget(preset) => {
                if self.lufs.target_preset == *preset {
                    return false;
                }
                self.lufs.target_preset = *preset;
                self.status_message = COPY_STATUS_TARGET_CHANGED.to_string();
                true
            }
            StudioVisualizersAction::ResetIntegratedAndClips => {
                self.lufs.reset_integrated_and_clips();
                self.status_message = COPY_STATUS_LUFS_RESET.to_string();
                true
            }
            StudioVisualizersAction::UpdateSpectrumHover(norm_pos) => {
                let sanitized = norm_pos.and_then(|p| {
                    if p.x.is_finite() && p.y.is_finite() {
                        Some(Vec2::new(p.x.clamp(0.0, 1.0), p.y.clamp(0.0, 1.0)))
                    } else {
                        None
                    }
                });
                if self.fft.hover_norm == sanitized {
                    return false;
                }
                self.fft.hover_norm = sanitized;
                true
            }
        }
    }

    pub fn total_draw_command_count(&self, metrics: StudioVisualizersViewportMetrics) -> usize {
        let dark = is_dark_theme(self.theme);
        let fft_n = build_fft_spectrum_draw_commands(&self.fft, metrics.fft_canvas_size, dark).len();
        let gonio_n =
            build_goniometer_draw_commands(&self.goniometer, metrics.goniometer_canvas_size, dark)
                .len();
        let lufs_n =
            build_lufs_meter_draw_commands(&self.lufs, metrics.lufs_canvas_size, dark).len();
        fft_n + gonio_n + lufs_n
    }
}

pub fn build_studio_visualizers_panel(
    state: &StudioVisualizersState,
    metrics: StudioVisualizersViewportMetrics,
    root: &mut ViewBuilder<'_>,
) {
    let dark = is_dark_theme(state.theme);
    let pad = if metrics.compact { 8.0 } else { 12.0 };
    let gap = if metrics.compact { 6.0 } else { 10.0 };

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(metrics.width_logical))
        .height(Dim::px(metrics.height_logical))
        .padding(Edges::all(pad))
        .gap(gap)
        .fill(Token::SURFACE_SUNKEN.raw());

    root.container(KEY_VISUALIZERS_ROOT, root_desc, |panel| {
        build_header(state, metrics, dark, panel);
        build_body(state, metrics, dark, panel);
    });
    root.declare_semantic(KEY_VISUALIZERS_ROOT, Role::Group, COPY_ACC_PANEL_ROOT);
}

fn build_header(
    state: &StudioVisualizersState,
    metrics: StudioVisualizersViewportMetrics,
    dark: bool,
    root: &mut ViewBuilder<'_>,
) {
    let header_desc = RawNodeDesc::container()
        .row()
        .width(Dim::percent(100.0))
        .padding(Edges::xy(10.0, 6.0))
        .gap(8.0)
        .fill(Token::SURFACE.raw());

    root.container(KEY_VISUALIZERS_HEADER, header_desc, |header| {
        let title_col = RawNodeDesc::container().column().flex_grow(1.0).gap(2.0);
        header.container(vis_key("daw_vis_header_titles"), title_col, |col| {
            col.text(
                vis_key("daw_vis_title"),
                COPY_PANEL_TITLE,
                TextStyle::sized(if metrics.compact { 13.5 } else { 15.0 }),
            );
            col.text(
                vis_key("daw_vis_subtitle"),
                COPY_PANEL_SUBTITLE,
                TextStyle::sized(10.5),
            );
        });

        let pills = RawNodeDesc::container().row().gap(6.0);
        header.container(vis_key("daw_vis_header_pills"), pills, |row| {
            row.badge(
                vis_key("daw_vis_sr_badge"),
                BadgeDesc::label(format!("{} Hz", state.latest_frame.sample_rate_hz)),
            );
            row.badge(
                vis_key("daw_vis_clip_badge"),
                BadgeDesc::label(if state.lufs.is_any_clip_latched() {
                    COPY_CLIP_LATCHED
                } else {
                    COPY_CLIP_SAFE
                }),
            );
            row.badge(
                vis_key("daw_vis_theme_badge"),
                BadgeDesc::label(if dark {
                    COPY_THEME_DARK
                } else {
                    COPY_THEME_LIGHT
                }),
            );
        });
    });

    let status_desc = RawNodeDesc::container()
        .row()
        .width(Dim::percent(100.0))
        .padding(Edges::xy(10.0, 4.0))
        .fill(Token::SURFACE.raw());
    root.container(KEY_VISUALIZERS_STATUS, status_desc, |bar| {
        bar.text(
            vis_key("daw_vis_status_text"),
            state.status_message.clone(),
            TextStyle::sized(10.5),
        );
    });
}

fn build_body(
    state: &StudioVisualizersState,
    metrics: StudioVisualizersViewportMetrics,
    dark: bool,
    root: &mut ViewBuilder<'_>,
) {
    if metrics.compact {
        let body_desc = RawNodeDesc::container()
            .column()
            .width(Dim::percent(100.0))
            .flex_grow(1.0)
            .gap(8.0);
        root.container(KEY_VISUALIZERS_BODY, body_desc, |col| {
            build_fft_card(state, metrics.fft_canvas_size, dark, col);
            let lower_row = RawNodeDesc::container()
                .row()
                .width(Dim::percent(100.0))
                .flex_grow(1.0)
                .gap(8.0);
            col.container(vis_key("daw_vis_lower_row"), lower_row, |row| {
                build_goniometer_card(state, metrics.goniometer_canvas_size, dark, row);
                build_lufs_card(state, metrics.lufs_canvas_size, dark, row);
            });
        });
    } else {
        let body_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .flex_grow(1.0)
            .gap(10.0);
        root.container(KEY_VISUALIZERS_BODY, body_desc, |row| {
            build_fft_card(state, metrics.fft_canvas_size, dark, row);
            build_goniometer_card(state, metrics.goniometer_canvas_size, dark, row);
            build_lufs_card(state, metrics.lufs_canvas_size, dark, row);
        });
    }
}

fn build_fft_card(
    state: &StudioVisualizersState,
    canvas_size: Vec2,
    dark: bool,
    parent: &mut ViewBuilder<'_>,
) {
    let card_desc = RawNodeDesc::container()
        .column()
        .flex_grow(1.0)
        .padding(Edges::all(8.0))
        .gap(6.0)
        .fill(Token::SURFACE.raw());

    parent.container(KEY_VISUALIZERS_FFT_CARD, card_desc, |card| {
        let top_row = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(6.0);
        card.container(vis_key("daw_vis_fft_head"), top_row, |row| {
            row.text(
                vis_key("daw_vis_fft_title"),
                COPY_SECTION_FFT,
                TextStyle::sized(12.0),
            );
            let hover_label = state.fft.hover_readout().map_or_else(
                || COPY_HOVER_IDLE.to_string(),
                |r| format_hover_readout(&r.note_name, r.freq_hz, r.level_db),
            );
            row.badge(vis_key("daw_vis_fft_hover"), BadgeDesc::label(hover_label));
        });

        let ctrl_row = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(4.0);
        card.container(vis_key("daw_vis_fft_controls"), ctrl_row, |ctrl| {
            ctrl.button_action(
                KEY_VIS_SLOPE_CYCLE_BTN,
                ButtonDesc::new(Rect::ZERO, state.fft.slope.label())
                    .with_variant(ButtonVariant::Subtle)
                    .compact(),
                StudioVisualizersAction::CycleSpectrumSlope,
            );
            ctrl.button_action(
                KEY_VIS_SMOOTHING_CYCLE_BTN,
                ButtonDesc::new(Rect::ZERO, state.fft.smoothing.label())
                    .with_variant(ButtonVariant::Subtle)
                    .compact(),
                StudioVisualizersAction::CycleSpectrumSmoothing,
            );
            ctrl.button_action(
                KEY_VIS_PEAK_HOLD_TOGGLE_BTN,
                ButtonDesc::new(
                    Rect::ZERO,
                    if state.fft.peak_hold_enabled {
                        COPY_PEAK_HOLD_ON
                    } else {
                        COPY_PEAK_HOLD_OFF
                    },
                )
                .with_variant(if state.fft.peak_hold_enabled {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Subtle
                })
                .compact(),
                StudioVisualizersAction::TogglePeakHold,
            );
            ctrl.button_action(
                KEY_VIS_PEAK_HOLD_RESET_BTN,
                ButtonDesc::new(Rect::ZERO, COPY_PEAK_HOLD_RESET)
                    .with_variant(ButtonVariant::Subtle)
                    .compact()
                    .with_accessible_name(COPY_ACC_PEAK_RESET_BTN),
                StudioVisualizersAction::ResetPeakHold,
            );
        });

        let cmds = build_fft_spectrum_draw_commands(&state.fft, canvas_size, dark);
        card.canvas_draw_list(KEY_VISUALIZERS_FFT_CANVAS, Some(canvas_size), cmds);
        card.declare_semantic(KEY_VISUALIZERS_FFT_CANVAS, Role::Canvas, COPY_ACC_FFT_CANVAS);
    });
}

fn build_goniometer_card(
    state: &StudioVisualizersState,
    canvas_size: Vec2,
    dark: bool,
    parent: &mut ViewBuilder<'_>,
) {
    let card_desc = RawNodeDesc::container()
        .column()
        .flex_grow(1.0)
        .padding(Edges::all(8.0))
        .gap(6.0)
        .fill(Token::SURFACE.raw());

    parent.container(KEY_VISUALIZERS_GONIOMETER_CARD, card_desc, |card| {
        let top_row = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(6.0);
        card.container(vis_key("daw_vis_gonio_head"), top_row, |row| {
            row.text(
                vis_key("daw_vis_gonio_title"),
                COPY_SECTION_GONIOMETER,
                TextStyle::sized(12.0),
            );
            row.badge(
                vis_key("daw_vis_gonio_zone"),
                BadgeDesc::label(state.goniometer.correlation_zone().label()),
            );
        });

        let ctrl_row = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(6.0);
        card.container(vis_key("daw_vis_gonio_controls"), ctrl_row, |ctrl| {
            ctrl.button_action(
                KEY_VIS_PERSISTENCE_TOGGLE_BTN,
                ButtonDesc::new(
                    Rect::ZERO,
                    if state.goniometer.persistence_enabled {
                        COPY_PERSISTENCE_ON
                    } else {
                        COPY_PERSISTENCE_OFF
                    },
                )
                .with_variant(if state.goniometer.persistence_enabled {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Subtle
                })
                .compact(),
                StudioVisualizersAction::ToggleGoniometerPersistence,
            );
            ctrl.badge(
                vis_key("daw_vis_corr_value"),
                BadgeDesc::label(format!(
                    "{COPY_LABEL_CORRELATION} {}",
                    format_correlation(state.goniometer.smoothed_correlation)
                )),
            );
        });

        let cmds = build_goniometer_draw_commands(&state.goniometer, canvas_size, dark);
        card.canvas_draw_list(KEY_VISUALIZERS_GONIOMETER_CANVAS, Some(canvas_size), cmds);
        card.declare_semantic(
            KEY_VISUALIZERS_GONIOMETER_CANVAS,
            Role::Meter,
            COPY_ACC_GONIOMETER_CANVAS,
        );
    });
}

fn build_lufs_card(
    state: &StudioVisualizersState,
    canvas_size: Vec2,
    dark: bool,
    parent: &mut ViewBuilder<'_>,
) {
    let card_desc = RawNodeDesc::container()
        .column()
        .flex_grow(1.0)
        .padding(Edges::all(8.0))
        .gap(6.0)
        .fill(Token::SURFACE.raw());

    parent.container(KEY_VISUALIZERS_LUFS_CARD, card_desc, |card| {
        let top_row = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(6.0);
        card.container(vis_key("daw_vis_lufs_head"), top_row, |row| {
            row.text(
                vis_key("daw_vis_lufs_title"),
                COPY_SECTION_LUFS,
                TextStyle::sized(12.0),
            );
            row.button_action(
                KEY_VIS_TARGET_CYCLE_BTN,
                ButtonDesc::new(Rect::ZERO, state.lufs.target_preset.label())
                    .with_variant(ButtonVariant::Primary)
                    .compact(),
                StudioVisualizersAction::CycleLoudnessTarget,
            );
            row.button_action(
                KEY_VIS_LUFS_RESET_BTN,
                ButtonDesc::new(Rect::ZERO, COPY_LUFS_RESET)
                    .with_variant(ButtonVariant::Subtle)
                    .compact()
                    .with_accessible_name(COPY_ACC_LUFS_RESET_BTN),
                StudioVisualizersAction::ResetIntegratedAndClips,
            );
        });

        let metrics_row = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(6.0);
        card.container(vis_key("daw_vis_lufs_metrics"), metrics_row, |row| {
            row.badge(
                vis_key("daw_vis_lufs_m"),
                BadgeDesc::label(format!(
                    "{COPY_LABEL_MOMENTARY} {}",
                    format_lufs(state.lufs.momentary_lufs)
                )),
            );
            row.badge(
                vis_key("daw_vis_lufs_s"),
                BadgeDesc::label(format!(
                    "{COPY_LABEL_SHORT_TERM} {}",
                    format_lufs(state.lufs.short_term_lufs)
                )),
            );
            row.badge(
                vis_key("daw_vis_lufs_i"),
                BadgeDesc::label(format!(
                    "{COPY_LABEL_INTEGRATED} {}",
                    format_lufs(state.lufs.integrated_lufs)
                )),
            );
            row.badge(
                vis_key("daw_vis_lufs_lra"),
                BadgeDesc::label(format!(
                    "{COPY_LABEL_LRA} {}",
                    format_lra(state.lufs.loudness_range_lu)
                )),
            );
            row.badge(
                vis_key("daw_vis_lufs_tp"),
                BadgeDesc::label(format!(
                    "{COPY_LABEL_TRUE_PEAK} {} / {}",
                    format_true_peak(state.lufs.max_true_peak_left_dbtp),
                    format_true_peak(state.lufs.max_true_peak_right_dbtp)
                )),
            );
        });

        let cmds = build_lufs_meter_draw_commands(&state.lufs, canvas_size, dark);
        card.canvas_draw_list(KEY_VISUALIZERS_LUFS_CANVAS, Some(canvas_size), cmds);
        card.declare_semantic(
            KEY_VISUALIZERS_LUFS_CANVAS,
            Role::Meter,
            COPY_ACC_LUFS_CANVAS,
        );
    });
}

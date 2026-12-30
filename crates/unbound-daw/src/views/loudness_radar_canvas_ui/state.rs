use unbound_ui::math::{Rect, Vec2};

use crate::views::loudness_radar_canvas_ui::copy::{
    COPY_PRESET_BROADCAST, COPY_PRESET_MASTERING, COPY_PRESET_STREAMING, COPY_PRESET_TELEVISION,
    COPY_STATUS_COMPLIANT, COPY_STATUS_IDLE, COPY_STATUS_LATCH_CLEARED, COPY_STATUS_METER_CLEARED,
    COPY_STATUS_OVERLOAD, COPY_SWEEP_1_MIN, COPY_SWEEP_2_MIN, COPY_SWEEP_4_MIN,
};
use crate::views::studio_theme::ssot::DawThemeId;

pub const CHROME_MAX_PRIMITIVES: usize = 80;
pub const RADAR_CANVAS_MAX_PRIMITIVES: usize = 560;
pub const READOUT_PANEL_MAX_PRIMITIVES: usize = 260;
pub const HISTORY_CHART_MAX_PRIMITIVES: usize = 450;
pub const LOUDNESS_RADAR_CANVAS_MAX_PRIMITIVES: usize = 1350;

pub const RADAR_RING_SLICE_COUNT: usize = 60;
pub const HISTORY_MAX_SAMPLES: usize = 72;
pub const LOUDNESS_MIN_LUFS: f32 = -48.0;
pub const LOUDNESS_MAX_LUFS: f32 = -6.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PointerPhase {
    Down,
    Move,
    Up,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoudnessTargetPreset {
    Broadcast,
    Television,
    Streaming,
    Mastering,
}

impl LoudnessTargetPreset {
    pub const ALL: [Self; 4] = [
        Self::Broadcast,
        Self::Television,
        Self::Streaming,
        Self::Mastering,
    ];

    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Broadcast => COPY_PRESET_BROADCAST,
            Self::Television => COPY_PRESET_TELEVISION,
            Self::Streaming => COPY_PRESET_STREAMING,
            Self::Mastering => COPY_PRESET_MASTERING,
        }
    }

    #[must_use]
    pub const fn target_lufs(self) -> f32 {
        match self {
            Self::Broadcast => -23.0,
            Self::Television => -24.0,
            Self::Streaming => -14.0,
            Self::Mastering => -16.0,
        }
    }

    #[must_use]
    pub const fn true_peak_ceiling_dbtp(self) -> f32 {
        match self {
            Self::Broadcast | Self::Streaming | Self::Mastering => -1.0,
            Self::Television => -2.0,
        }
    }

    #[must_use]
    pub const fn comfort_band_half_lu(self) -> f32 {
        match self {
            Self::Broadcast | Self::Television => 3.0,
            Self::Streaming => 2.5,
            Self::Mastering => 3.5,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RadarSweepSpeed {
    OneMinute,
    TwoMinutes,
    FourMinutes,
}

impl RadarSweepSpeed {
    pub const ALL: [Self; 3] = [Self::OneMinute, Self::TwoMinutes, Self::FourMinutes];

    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::OneMinute => COPY_SWEEP_1_MIN,
            Self::TwoMinutes => COPY_SWEEP_2_MIN,
            Self::FourMinutes => COPY_SWEEP_4_MIN,
        }
    }

    #[must_use]
    pub const fn revolution_seconds(self) -> f32 {
        match self {
            Self::OneMinute => 60.0,
            Self::TwoMinutes => 120.0,
            Self::FourMinutes => 240.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LoudnessRadarRingSlice {
    pub short_term_lufs: f32,
    pub momentary_lufs: f32,
    pub exceeded_target: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LoudnessHistorySample {
    pub momentary_lufs: f32,
    pub short_term_lufs: f32,
    pub integrated_lufs: f32,
    pub true_peak_dbtp: f32,
    pub true_peak_exceeded: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LoudnessReadoutSnapshot {
    pub momentary_lufs: f32,
    pub short_term_lufs: f32,
    pub integrated_lufs: f32,
    pub loudness_range_lu: f32,
    pub true_peak_dbtp: f32,
    pub phase_correlation: f32,
    pub true_peak_latched: bool,
    pub loudness_over_latched: bool,
    pub target_lufs: f32,
    pub true_peak_ceiling_dbtp: f32,
    pub comfort_band_half_lu: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LoudnessRadarCanvasState {
    pub theme_id: DawThemeId,
    pub target_preset: LoudnessTargetPreset,
    pub sweep_speed: RadarSweepSpeed,
    pub readout: LoudnessReadoutSnapshot,
    pub radar_slices: Vec<LoudnessRadarRingSlice>,
    pub sweep_head_index: usize,
    pub history: Vec<LoudnessHistorySample>,
    pub reset_latch_count: u32,
    pub clear_meter_count: u32,
    pub status_notice: &'static str,
}

#[derive(Debug, Clone, PartialEq)]
pub enum LoudnessRadarCanvasAction {
    SelectTargetPreset(LoudnessTargetPreset),
    SelectSweepSpeed(RadarSweepSpeed),
    ResetPeakLatch,
    ResetMeasurement,
    PushSample {
        momentary_lufs: f32,
        short_term_lufs: f32,
        integrated_lufs: f32,
        loudness_range_lu: f32,
        true_peak_dbtp: f32,
        phase_correlation: f32,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LoudnessRadarCanvasRenderStats {
    pub chrome_primitives: usize,
    pub radar_primitives: usize,
    pub readout_primitives: usize,
    pub history_primitives: usize,
    pub total_primitives: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LoudnessRadarCanvasLayout {
    pub root_rect: Rect,
    pub header_rect: Rect,
    pub preset_rects: [Rect; 4],
    pub sweep_rects: [Rect; 3],
    pub reset_latch_btn_rect: Rect,
    pub clear_meter_btn_rect: Rect,
    pub radar_panel_rect: Rect,
    pub readout_panel_rect: Rect,
    pub readout_card_rects: [Rect; 6],
    pub latch_banner_rect: Rect,
    pub history_panel_rect: Rect,
    pub footer_rect: Rect,
}

impl LoudnessRadarCanvasLayout {
    #[must_use]
    pub fn compute(viewport_size: Vec2) -> Self {
        let w = viewport_size.x.max(960.0);
        let h = viewport_size.y.max(660.0);
        let pad = 12.0;
        let gap = 10.0;
        let header_h = 58.0;
        let footer_h = 30.0;

        let root_rect = Rect::new(0.0, 0.0, w, h);
        let header_rect = Rect::new(pad, pad, w - pad * 2.0, header_h);
        let footer_rect = Rect::new(pad, h - pad - footer_h, w - pad * 2.0, footer_h);

        let btn_h = 26.0;
        let btn_y = header_rect.origin.y + (header_h - btn_h) * 0.5;
        let clear_w = 78.0;
        let reset_w = 78.0;
        let right_edge = header_rect.origin.x + header_rect.size.x - 10.0;
        let clear_meter_btn_rect = Rect::new(right_edge - clear_w, btn_y, clear_w, btn_h);
        let reset_latch_btn_rect = Rect::new(
            clear_meter_btn_rect.origin.x - 8.0 - reset_w,
            btn_y,
            reset_w,
            btn_h,
        );

        let sweep_w = 70.0;
        let sweep_gap = 6.0;
        let sweep_total_w = sweep_w * 3.0 + sweep_gap * 2.0;
        let sweep_start_x = reset_latch_btn_rect.origin.x - 12.0 - sweep_total_w;
        let sweep_rects = [
            Rect::new(sweep_start_x, btn_y, sweep_w, btn_h),
            Rect::new(sweep_start_x + sweep_w + sweep_gap, btn_y, sweep_w, btn_h),
            Rect::new(
                sweep_start_x + (sweep_w + sweep_gap) * 2.0,
                btn_y,
                sweep_w,
                btn_h,
            ),
        ];

        let preset_w = 76.0;
        let preset_gap = 6.0;
        let preset_total_w = preset_w * 4.0 + preset_gap * 3.0;
        let preset_start_x =
            (sweep_start_x - 14.0 - preset_total_w).max(header_rect.origin.x + 250.0);
        let preset_rects = [
            Rect::new(preset_start_x, btn_y, preset_w, btn_h),
            Rect::new(
                preset_start_x + preset_w + preset_gap,
                btn_y,
                preset_w,
                btn_h,
            ),
            Rect::new(
                preset_start_x + (preset_w + preset_gap) * 2.0,
                btn_y,
                preset_w,
                btn_h,
            ),
            Rect::new(
                preset_start_x + (preset_w + preset_gap) * 3.0,
                btn_y,
                preset_w,
                btn_h,
            ),
        ];

        let body_y = header_rect.origin.y + header_rect.size.y + gap;
        let body_h = (footer_rect.origin.y - gap - body_y).max(400.0);
        let body_w = w - pad * 2.0;

        let radar_w = (body_w * 0.44).clamp(400.0, 560.0);
        let right_x = pad + radar_w + gap;
        let right_w = (body_w - radar_w - gap).max(420.0);

        let radar_panel_rect = Rect::new(pad, body_y, radar_w, body_h);

        let readout_h = (body_h * 0.48).clamp(240.0, 340.0);
        let readout_panel_rect = Rect::new(right_x, body_y, right_w, readout_h);

        let history_y = body_y + readout_h + gap;
        let history_h = (body_h - readout_h - gap).max(180.0);
        let history_panel_rect = Rect::new(right_x, history_y, right_w, history_h);

        let banner_h = 26.0;
        let latch_banner_rect = Rect::new(
            readout_panel_rect.origin.x + 12.0,
            readout_panel_rect.origin.y + readout_panel_rect.size.y - banner_h - 10.0,
            readout_panel_rect.size.x - 24.0,
            banner_h,
        );

        let grid_top = readout_panel_rect.origin.y + 38.0;
        let grid_bottom = latch_banner_rect.origin.y - 8.0;
        let grid_h = (grid_bottom - grid_top).max(140.0);
        let grid_left = readout_panel_rect.origin.x + 12.0;
        let grid_w = readout_panel_rect.size.x - 24.0;
        let card_gap = 8.0;
        let card_w = (grid_w - card_gap * 2.0) / 3.0;
        let card_h = (grid_h - card_gap) / 2.0;

        let mut readout_card_rects = [Rect::new(0.0, 0.0, 0.0, 0.0); 6];
        for row in 0..2 {
            for col in 0..3 {
                let idx = row * 3 + col;
                readout_card_rects[idx] = Rect::new(
                    grid_left + col as f32 * (card_w + card_gap),
                    grid_top + row as f32 * (card_h + card_gap),
                    card_w,
                    card_h,
                );
            }
        }

        Self {
            root_rect,
            header_rect,
            preset_rects,
            sweep_rects,
            reset_latch_btn_rect,
            clear_meter_btn_rect,
            radar_panel_rect,
            readout_panel_rect,
            readout_card_rects,
            latch_banner_rect,
            history_panel_rect,
            footer_rect,
        }
    }
}

impl LoudnessRadarCanvasState {
    #[must_use]
    pub fn default_idle(theme_id: DawThemeId) -> Self {
        let preset = LoudnessTargetPreset::Broadcast;
        let slices = vec![
            LoudnessRadarRingSlice {
                short_term_lufs: LOUDNESS_MIN_LUFS,
                momentary_lufs: LOUDNESS_MIN_LUFS,
                exceeded_target: false,
            };
            RADAR_RING_SLICE_COUNT
        ];
        Self {
            theme_id,
            target_preset: preset,
            sweep_speed: RadarSweepSpeed::OneMinute,
            readout: LoudnessReadoutSnapshot {
                momentary_lufs: -70.0,
                short_term_lufs: -70.0,
                integrated_lufs: -70.0,
                loudness_range_lu: 0.0,
                true_peak_dbtp: -70.0,
                phase_correlation: 1.0,
                true_peak_latched: false,
                loudness_over_latched: false,
                target_lufs: preset.target_lufs(),
                true_peak_ceiling_dbtp: preset.true_peak_ceiling_dbtp(),
                comfort_band_half_lu: preset.comfort_band_half_lu(),
            },
            radar_slices: slices,
            sweep_head_index: 0,
            history: Vec::new(),
            reset_latch_count: 0,
            clear_meter_count: 0,
            status_notice: COPY_STATUS_IDLE,
        }
    }

    #[must_use]
    pub fn broadcast_compliant_showcase(theme_id: DawThemeId) -> Self {
        build_showcase_state(
            theme_id,
            LoudnessTargetPreset::Broadcast,
            RadarSweepSpeed::OneMinute,
            -23.2,
            5.8,
            -1.4,
            0.84,
            false,
            COPY_STATUS_COMPLIANT,
        )
    }

    #[must_use]
    pub fn streaming_dynamic_showcase(theme_id: DawThemeId) -> Self {
        build_showcase_state(
            theme_id,
            LoudnessTargetPreset::Streaming,
            RadarSweepSpeed::TwoMinutes,
            -14.3,
            6.9,
            -1.1,
            0.68,
            false,
            COPY_STATUS_COMPLIANT,
        )
    }

    #[must_use]
    pub fn overload_alert_showcase(theme_id: DawThemeId) -> Self {
        build_showcase_state(
            theme_id,
            LoudnessTargetPreset::Streaming,
            RadarSweepSpeed::OneMinute,
            -11.2,
            4.2,
            0.4,
            -0.18,
            true,
            COPY_STATUS_OVERLOAD,
        )
    }
}

#[expect(clippy::too_many_arguments)]
fn build_showcase_state(
    theme_id: DawThemeId,
    preset: LoudnessTargetPreset,
    sweep_speed: RadarSweepSpeed,
    integrated_lufs: f32,
    loudness_range_lu: f32,
    true_peak_dbtp: f32,
    phase_correlation: f32,
    force_overload: bool,
    status_notice: &'static str,
) -> LoudnessRadarCanvasState {
    let target = preset.target_lufs();
    let ceiling = preset.true_peak_ceiling_dbtp();
    let band = preset.comfort_band_half_lu();

    let mut radar_slices = Vec::with_capacity(RADAR_RING_SLICE_COUNT);
    for idx in 0..RADAR_RING_SLICE_COUNT {
        let t = idx as f32 / RADAR_RING_SLICE_COUNT as f32;
        let wave_a = (t * core::f32::consts::TAU * 2.0).sin();
        let wave_b = (t * core::f32::consts::TAU * 5.0 + 0.7).cos();
        let base_s = integrated_lufs + wave_a * 2.6 + wave_b * 1.1;
        let spike = if force_overload && (idx % 13 == 4 || idx % 13 == 5) {
            4.4
        } else if idx % 17 == 9 {
            2.1
        } else {
            0.0
        };
        let short_term = (base_s + spike).clamp(LOUDNESS_MIN_LUFS, LOUDNESS_MAX_LUFS);
        let momentary = (short_term + wave_b * 1.8).clamp(LOUDNESS_MIN_LUFS, LOUDNESS_MAX_LUFS);
        let exceeded = short_term > target + band * 0.85 || momentary > target + band;
        radar_slices.push(LoudnessRadarRingSlice {
            short_term_lufs: short_term,
            momentary_lufs: momentary,
            exceeded_target: exceeded,
        });
    }

    let mut history = Vec::with_capacity(HISTORY_MAX_SAMPLES);
    for idx in 0..HISTORY_MAX_SAMPLES {
        let t = idx as f32 / HISTORY_MAX_SAMPLES as f32;
        let slow = (t * core::f32::consts::TAU * 1.5).sin() * 2.4;
        let fast = (t * core::f32::consts::TAU * 6.0 + 0.4).cos() * 2.2;
        let over_spike = if force_overload && (idx == 18 || idx == 39 || idx == 58) {
            3.8
        } else if !force_overload && idx == 44 {
            1.6
        } else {
            0.0
        };
        let s = (integrated_lufs + slow + over_spike * 0.65)
            .clamp(LOUDNESS_MIN_LUFS, LOUDNESS_MAX_LUFS);
        let m = (s + fast + over_spike * 0.45).clamp(LOUDNESS_MIN_LUFS, LOUDNESS_MAX_LUFS);
        let i = (integrated_lufs + (t - 0.5) * 0.9).clamp(LOUDNESS_MIN_LUFS, LOUDNESS_MAX_LUFS);
        let peak_hit = force_overload && (idx == 18 || idx == 39 || idx == 58);
        let tp = if peak_hit {
            ceiling + 1.2
        } else {
            (true_peak_dbtp - 1.2 + fast.abs() * 0.35).min(ceiling - 0.2)
        };
        history.push(LoudnessHistorySample {
            momentary_lufs: m,
            short_term_lufs: s,
            integrated_lufs: i,
            true_peak_dbtp: tp,
            true_peak_exceeded: peak_hit,
        });
    }

    let last_m = history.last().map_or(integrated_lufs, |s| s.momentary_lufs);
    let last_s = history
        .last()
        .map_or(integrated_lufs, |s| s.short_term_lufs);

    LoudnessRadarCanvasState {
        theme_id,
        target_preset: preset,
        sweep_speed,
        readout: LoudnessReadoutSnapshot {
            momentary_lufs: last_m,
            short_term_lufs: last_s,
            integrated_lufs,
            loudness_range_lu,
            true_peak_dbtp,
            phase_correlation,
            true_peak_latched: force_overload || true_peak_dbtp > ceiling,
            loudness_over_latched: force_overload || integrated_lufs > target + 1.0,
            target_lufs: target,
            true_peak_ceiling_dbtp: ceiling,
            comfort_band_half_lu: band,
        },
        radar_slices,
        sweep_head_index: 42,
        history,
        reset_latch_count: 0,
        clear_meter_count: 0,
        status_notice,
    }
}

pub fn apply_radar_action(
    state: &mut LoudnessRadarCanvasState,
    action: &LoudnessRadarCanvasAction,
) {
    match action {
        LoudnessRadarCanvasAction::SelectTargetPreset(preset) => {
            state.target_preset = *preset;
            state.readout.target_lufs = preset.target_lufs();
            state.readout.true_peak_ceiling_dbtp = preset.true_peak_ceiling_dbtp();
            state.readout.comfort_band_half_lu = preset.comfort_band_half_lu();
            state.readout.true_peak_latched =
                state.readout.true_peak_dbtp > state.readout.true_peak_ceiling_dbtp;
            state.readout.loudness_over_latched =
                state.readout.integrated_lufs > state.readout.target_lufs + 1.0;
            for slice in &mut state.radar_slices {
                slice.exceeded_target = slice.short_term_lufs
                    > state.readout.target_lufs + state.readout.comfort_band_half_lu * 0.85
                    || slice.momentary_lufs
                        > state.readout.target_lufs + state.readout.comfort_band_half_lu;
            }
            state.status_notice =
                if state.readout.true_peak_latched || state.readout.loudness_over_latched {
                    COPY_STATUS_OVERLOAD
                } else {
                    COPY_STATUS_COMPLIANT
                };
        }
        LoudnessRadarCanvasAction::SelectSweepSpeed(speed) => {
            state.sweep_speed = *speed;
        }
        LoudnessRadarCanvasAction::ResetPeakLatch => {
            state.readout.true_peak_latched = false;
            state.readout.loudness_over_latched = false;
            state.reset_latch_count = state.reset_latch_count.saturating_add(1);
            state.status_notice = COPY_STATUS_LATCH_CLEARED;
        }
        LoudnessRadarCanvasAction::ResetMeasurement => {
            state.readout.momentary_lufs = -70.0;
            state.readout.short_term_lufs = -70.0;
            state.readout.integrated_lufs = -70.0;
            state.readout.loudness_range_lu = 0.0;
            state.readout.true_peak_dbtp = -70.0;
            state.readout.phase_correlation = 1.0;
            state.readout.true_peak_latched = false;
            state.readout.loudness_over_latched = false;
            for slice in &mut state.radar_slices {
                slice.short_term_lufs = LOUDNESS_MIN_LUFS;
                slice.momentary_lufs = LOUDNESS_MIN_LUFS;
                slice.exceeded_target = false;
            }
            state.sweep_head_index = 0;
            state.history.clear();
            state.clear_meter_count = state.clear_meter_count.saturating_add(1);
            state.status_notice = COPY_STATUS_METER_CLEARED;
        }
        LoudnessRadarCanvasAction::PushSample {
            momentary_lufs,
            short_term_lufs,
            integrated_lufs,
            loudness_range_lu,
            true_peak_dbtp,
            phase_correlation,
        } => {
            let m = sanitize_lufs(*momentary_lufs);
            let s = sanitize_lufs(*short_term_lufs);
            let i = sanitize_lufs(*integrated_lufs);
            let lra = if loudness_range_lu.is_finite() {
                loudness_range_lu.clamp(0.0, 30.0)
            } else {
                0.0
            };
            let tp = if true_peak_dbtp.is_finite() {
                true_peak_dbtp.clamp(-70.0, 6.0)
            } else {
                -70.0
            };
            let ph = if phase_correlation.is_finite() {
                phase_correlation.clamp(-1.0, 1.0)
            } else {
                0.0
            };

            let tp_over = tp > state.readout.true_peak_ceiling_dbtp;
            let loud_over = s > state.readout.target_lufs + state.readout.comfort_band_half_lu
                || i > state.readout.target_lufs + 1.0;

            state.readout.momentary_lufs = m;
            state.readout.short_term_lufs = s;
            state.readout.integrated_lufs = i;
            state.readout.loudness_range_lu = lra;
            state.readout.true_peak_dbtp = tp;
            state.readout.phase_correlation = ph;
            if tp_over {
                state.readout.true_peak_latched = true;
            }
            if loud_over {
                state.readout.loudness_over_latched = true;
            }

            if !state.radar_slices.is_empty() {
                let next_idx = (state.sweep_head_index + 1) % state.radar_slices.len();
                state.sweep_head_index = next_idx;
                state.radar_slices[next_idx] = LoudnessRadarRingSlice {
                    short_term_lufs: s.clamp(LOUDNESS_MIN_LUFS, LOUDNESS_MAX_LUFS),
                    momentary_lufs: m.clamp(LOUDNESS_MIN_LUFS, LOUDNESS_MAX_LUFS),
                    exceeded_target: loud_over || tp_over,
                };
            }

            if state.history.len() >= HISTORY_MAX_SAMPLES {
                state.history.remove(0);
            }
            state.history.push(LoudnessHistorySample {
                momentary_lufs: m.clamp(LOUDNESS_MIN_LUFS, LOUDNESS_MAX_LUFS),
                short_term_lufs: s.clamp(LOUDNESS_MIN_LUFS, LOUDNESS_MAX_LUFS),
                integrated_lufs: i.clamp(LOUDNESS_MIN_LUFS, LOUDNESS_MAX_LUFS),
                true_peak_dbtp: tp,
                true_peak_exceeded: tp_over,
            });

            state.status_notice =
                if state.readout.true_peak_latched || state.readout.loudness_over_latched {
                    COPY_STATUS_OVERLOAD
                } else {
                    COPY_STATUS_COMPLIANT
                };
        }
    }
}

#[must_use]
fn sanitize_lufs(v: f32) -> f32 {
    if v.is_finite() {
        v.clamp(-70.0, 0.0)
    } else {
        -70.0
    }
}

#[must_use]
pub fn normalize_lufs(value: f32) -> f32 {
    let clamped = if value.is_finite() {
        value.clamp(LOUDNESS_MIN_LUFS, LOUDNESS_MAX_LUFS)
    } else {
        LOUDNESS_MIN_LUFS
    };
    (clamped - LOUDNESS_MIN_LUFS) / (LOUDNESS_MAX_LUFS - LOUDNESS_MIN_LUFS)
}

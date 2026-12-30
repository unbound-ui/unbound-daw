use unbound_ui::math::Rect;

pub const FOH_WAY_COUNT: usize = 4;
pub const FOH_RESPONSE_POINT_COUNT: usize = 48;
pub const FOH_PRESET_COUNT: usize = 4;
pub const FOH_PROCESSOR_MAX_PRIMITIVES: usize = 950;
pub const LINEARRAY_W4_MAX_PRIMITIVES: usize = 1150;
pub const LINEARRAY_COMBINED_MAX_PRIMITIVES: usize = 2100;
pub const FOH_COMBINED_HARD_CEILING: usize = 2400;

pub const FOH_MIN_FREQ_HZ: f32 = 20.0;
pub const FOH_MAX_FREQ_HZ: f32 = 20_000.0;
pub const FOH_MIN_DB: f32 = -24.0;
pub const FOH_MAX_DB: f32 = 12.0;
pub const FOH_MIN_DELAY_MS: f32 = 0.0;
pub const FOH_MAX_DELAY_MS: f32 = 250.0;
pub const FOH_MIN_AIR_SHELF_DB: f32 = -6.0;
pub const FOH_MAX_AIR_SHELF_DB: f32 = 9.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FohWayStripVm {
    pub way_index: u8,
    pub hpf_hz: f32,
    pub lpf_hz: f32,
    pub gain_db: f32,
    pub delay_ms: f32,
    pub polarity_inverted: bool,
    pub muted: bool,
    pub output_peak_dbfs: f32,
    pub thermal_gr_db: f32,
    pub peak_gr_db: f32,
    pub limiter_engaged: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FohProcessorViewState {
    pub selected_way: u8,
    pub master_mute: bool,
    pub air_absorption_shelf_db: f32,
    pub active_preset_index: u8,
    pub response_curve_db: [f32; FOH_RESPONSE_POINT_COUNT],
    pub ways: [FohWayStripVm; FOH_WAY_COUNT],
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FohProcessorAction {
    SelectWay { way_index: u8 },
    ToggleWayMute { way_index: u8 },
    ToggleWayPolarity { way_index: u8 },
    AdjustWayDelayMs { way_index: u8, delay_ms: f32 },
    AdjustWayGainDb { way_index: u8, gain_db: f32 },
    ToggleMasterMute,
    ApplyCalibrationPreset { preset_index: u8 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FohProcessorRenderReport {
    pub primitive_count: usize,
    pub within_budget: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FohProcessorPreset {
    pub preset_index: u8,
    pub air_absorption_shelf_db: f32,
    pub ways: [FohWayStripVm; FOH_WAY_COUNT],
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FohProcessorLayoutMetrics {
    pub root_rect: Rect,
    pub header_rect: Rect,
    pub master_mute_rect: Rect,
    pub preset_bar_rect: Rect,
    pub preset_rects: [Rect; FOH_PRESET_COUNT],
    pub plot_panel_rect: Rect,
    pub plot_area_rect: Rect,
    pub strips_rect: Rect,
    pub strip_rects: [Rect; FOH_WAY_COUNT],
    pub footer_rect: Rect,
}

impl FohProcessorLayoutMetrics {
    #[must_use]
    pub fn compute(bounds: Rect) -> Self {
        let w = bounds.size.x.max(480.0);
        let h = bounds.size.y.max(420.0);
        let root_rect = Rect::new(bounds.origin.x, bounds.origin.y, w, h);
        let pad = 12.0;
        let gap = 8.0;
        let inner_x = root_rect.origin.x + pad;
        let inner_w = (w - pad * 2.0).max(200.0);

        let header_h = 44.0;
        let preset_h = 34.0;
        let footer_h = 32.0;
        let fixed_h = header_h + preset_h + footer_h + pad * 2.0 + gap * 3.0;
        let body_h = (h - fixed_h).max(220.0);
        let plot_h = (body_h * 0.48).round().clamp(110.0, body_h - 110.0);
        let strips_h = (body_h - plot_h - gap).max(100.0);

        let header_rect = Rect::new(inner_x, root_rect.origin.y + pad, inner_w, header_h);
        let master_w = 108.0;
        let master_h = 28.0;
        let master_mute_rect = Rect::new(
            header_rect.origin.x + header_rect.size.x - master_w - 10.0,
            header_rect.origin.y + (header_h - master_h) * 0.5,
            master_w,
            master_h,
        );

        let preset_y = header_rect.origin.y + header_h + gap;
        let preset_bar_rect = Rect::new(inner_x, preset_y, inner_w, preset_h);
        let label_reserve = 106.0;
        let preset_gap = 6.0;
        let preset_area_w = (inner_w - label_reserve - 16.0).max(120.0);
        let pill_w = ((preset_area_w - preset_gap * 3.0) / 4.0).max(28.0);
        let pill_h = 24.0;
        let pill_y = preset_bar_rect.origin.y + (preset_h - pill_h) * 0.5;
        let preset_start_x = preset_bar_rect.origin.x + label_reserve;
        let preset_rects = [
            Rect::new(preset_start_x, pill_y, pill_w, pill_h),
            Rect::new(
                preset_start_x + (pill_w + preset_gap),
                pill_y,
                pill_w,
                pill_h,
            ),
            Rect::new(
                preset_start_x + (pill_w + preset_gap) * 2.0,
                pill_y,
                pill_w,
                pill_h,
            ),
            Rect::new(
                preset_start_x + (pill_w + preset_gap) * 3.0,
                pill_y,
                pill_w,
                pill_h,
            ),
        ];

        let plot_y = preset_bar_rect.origin.y + preset_h + gap;
        let plot_panel_rect = Rect::new(inner_x, plot_y, inner_w, plot_h);
        let plot_area_rect = Rect::new(
            plot_panel_rect.origin.x + 54.0,
            plot_panel_rect.origin.y + 34.0,
            (plot_panel_rect.size.x - 74.0).max(80.0),
            (plot_panel_rect.size.y - 62.0).max(48.0),
        );

        let strips_y = plot_panel_rect.origin.y + plot_h + gap;
        let strips_rect = Rect::new(inner_x, strips_y, inner_w, strips_h);
        let strip_gap = 8.0;
        let strip_w = ((inner_w - strip_gap * 3.0) / 4.0).max(60.0);
        let strip_rects = [
            Rect::new(inner_x, strips_y, strip_w, strips_h),
            Rect::new(inner_x + (strip_w + strip_gap), strips_y, strip_w, strips_h),
            Rect::new(
                inner_x + (strip_w + strip_gap) * 2.0,
                strips_y,
                strip_w,
                strips_h,
            ),
            Rect::new(
                inner_x + (strip_w + strip_gap) * 3.0,
                strips_y,
                strip_w,
                strips_h,
            ),
        ];

        let footer_y = strips_rect.origin.y + strips_h + gap;
        let footer_rect = Rect::new(inner_x, footer_y, inner_w, footer_h);

        Self {
            root_rect,
            header_rect,
            master_mute_rect,
            preset_bar_rect,
            preset_rects,
            plot_panel_rect,
            plot_area_rect,
            strips_rect,
            strip_rects,
            footer_rect,
        }
    }
}

#[must_use]
pub const fn builtin_presets() -> [FohProcessorPreset; FOH_PRESET_COUNT] {
    [
        FohProcessorPreset {
            preset_index: 0,
            air_absorption_shelf_db: 2.5,
            ways: [
                FohWayStripVm {
                    way_index: 0,
                    hpf_hz: 32.0,
                    lpf_hz: 80.0,
                    gain_db: 2.0,
                    delay_ms: 0.0,
                    polarity_inverted: false,
                    muted: false,
                    output_peak_dbfs: -4.2,
                    thermal_gr_db: -1.6,
                    peak_gr_db: -2.4,
                    limiter_engaged: true,
                },
                FohWayStripVm {
                    way_index: 1,
                    hpf_hz: 80.0,
                    lpf_hz: 500.0,
                    gain_db: 0.0,
                    delay_ms: 4.5,
                    polarity_inverted: false,
                    muted: false,
                    output_peak_dbfs: -6.5,
                    thermal_gr_db: -0.8,
                    peak_gr_db: -1.0,
                    limiter_engaged: true,
                },
                FohWayStripVm {
                    way_index: 2,
                    hpf_hz: 500.0,
                    lpf_hz: 2500.0,
                    gain_db: 0.5,
                    delay_ms: 5.1,
                    polarity_inverted: false,
                    muted: false,
                    output_peak_dbfs: -7.8,
                    thermal_gr_db: -0.2,
                    peak_gr_db: -0.4,
                    limiter_engaged: false,
                },
                FohWayStripVm {
                    way_index: 3,
                    hpf_hz: 2500.0,
                    lpf_hz: 18_500.0,
                    gain_db: 1.5,
                    delay_ms: 5.4,
                    polarity_inverted: false,
                    muted: false,
                    output_peak_dbfs: -9.1,
                    thermal_gr_db: 0.0,
                    peak_gr_db: -0.2,
                    limiter_engaged: false,
                },
            ],
        },
        FohProcessorPreset {
            preset_index: 1,
            air_absorption_shelf_db: 0.8,
            ways: [
                FohWayStripVm {
                    way_index: 0,
                    hpf_hz: 36.0,
                    lpf_hz: 80.0,
                    gain_db: 0.0,
                    delay_ms: 0.0,
                    polarity_inverted: false,
                    muted: false,
                    output_peak_dbfs: -8.5,
                    thermal_gr_db: -0.3,
                    peak_gr_db: -0.5,
                    limiter_engaged: false,
                },
                FohWayStripVm {
                    way_index: 1,
                    hpf_hz: 80.0,
                    lpf_hz: 500.0,
                    gain_db: 0.0,
                    delay_ms: 2.2,
                    polarity_inverted: false,
                    muted: false,
                    output_peak_dbfs: -9.0,
                    thermal_gr_db: 0.0,
                    peak_gr_db: 0.0,
                    limiter_engaged: false,
                },
                FohWayStripVm {
                    way_index: 2,
                    hpf_hz: 500.0,
                    lpf_hz: 2500.0,
                    gain_db: 0.0,
                    delay_ms: 2.6,
                    polarity_inverted: false,
                    muted: false,
                    output_peak_dbfs: -9.4,
                    thermal_gr_db: 0.0,
                    peak_gr_db: 0.0,
                    limiter_engaged: false,
                },
                FohWayStripVm {
                    way_index: 3,
                    hpf_hz: 2500.0,
                    lpf_hz: 19_000.0,
                    gain_db: 0.5,
                    delay_ms: 2.8,
                    polarity_inverted: false,
                    muted: false,
                    output_peak_dbfs: -11.2,
                    thermal_gr_db: 0.0,
                    peak_gr_db: 0.0,
                    limiter_engaged: false,
                },
            ],
        },
        FohProcessorPreset {
            preset_index: 2,
            air_absorption_shelf_db: 4.0,
            ways: [
                FohWayStripVm {
                    way_index: 0,
                    hpf_hz: 38.0,
                    lpf_hz: 90.0,
                    gain_db: 3.0,
                    delay_ms: 0.0,
                    polarity_inverted: false,
                    muted: false,
                    output_peak_dbfs: -3.1,
                    thermal_gr_db: -2.5,
                    peak_gr_db: -3.8,
                    limiter_engaged: true,
                },
                FohWayStripVm {
                    way_index: 1,
                    hpf_hz: 90.0,
                    lpf_hz: 520.0,
                    gain_db: 1.0,
                    delay_ms: 6.8,
                    polarity_inverted: false,
                    muted: false,
                    output_peak_dbfs: -5.4,
                    thermal_gr_db: -1.1,
                    peak_gr_db: -1.6,
                    limiter_engaged: true,
                },
                FohWayStripVm {
                    way_index: 2,
                    hpf_hz: 520.0,
                    lpf_hz: 2600.0,
                    gain_db: 1.2,
                    delay_ms: 7.4,
                    polarity_inverted: false,
                    muted: false,
                    output_peak_dbfs: -6.2,
                    thermal_gr_db: -0.6,
                    peak_gr_db: -0.9,
                    limiter_engaged: true,
                },
                FohWayStripVm {
                    way_index: 3,
                    hpf_hz: 2600.0,
                    lpf_hz: 18_000.0,
                    gain_db: 2.0,
                    delay_ms: 7.9,
                    polarity_inverted: false,
                    muted: false,
                    output_peak_dbfs: -7.5,
                    thermal_gr_db: -0.3,
                    peak_gr_db: -0.5,
                    limiter_engaged: false,
                },
            ],
        },
        FohProcessorPreset {
            preset_index: 3,
            air_absorption_shelf_db: 0.0,
            ways: [
                FohWayStripVm {
                    way_index: 0,
                    hpf_hz: 28.0,
                    lpf_hz: 85.0,
                    gain_db: 4.0,
                    delay_ms: 0.0,
                    polarity_inverted: false,
                    muted: false,
                    output_peak_dbfs: -2.4,
                    thermal_gr_db: -3.2,
                    peak_gr_db: -4.1,
                    limiter_engaged: true,
                },
                FohWayStripVm {
                    way_index: 1,
                    hpf_hz: 85.0,
                    lpf_hz: 480.0,
                    gain_db: 0.5,
                    delay_ms: 1.4,
                    polarity_inverted: true,
                    muted: false,
                    output_peak_dbfs: -5.9,
                    thermal_gr_db: -0.7,
                    peak_gr_db: -1.2,
                    limiter_engaged: true,
                },
                FohWayStripVm {
                    way_index: 2,
                    hpf_hz: 480.0,
                    lpf_hz: 2400.0,
                    gain_db: -0.5,
                    delay_ms: 1.8,
                    polarity_inverted: false,
                    muted: false,
                    output_peak_dbfs: -8.2,
                    thermal_gr_db: 0.0,
                    peak_gr_db: -0.3,
                    limiter_engaged: false,
                },
                FohWayStripVm {
                    way_index: 3,
                    hpf_hz: 2400.0,
                    lpf_hz: 19_500.0,
                    gain_db: 0.0,
                    delay_ms: 2.0,
                    polarity_inverted: false,
                    muted: false,
                    output_peak_dbfs: -9.8,
                    thermal_gr_db: 0.0,
                    peak_gr_db: 0.0,
                    limiter_engaged: false,
                },
            ],
        },
    ]
}

#[must_use]
pub fn freq_at_curve_bin(index: usize) -> f32 {
    let denom = (FOH_RESPONSE_POINT_COUNT.saturating_sub(1)).max(1) as f32;
    let t = (index as f32 / denom).clamp(0.0, 1.0);
    let min_ln = FOH_MIN_FREQ_HZ.ln();
    let max_ln = FOH_MAX_FREQ_HZ.ln();
    (min_ln + t * (max_ln - min_ln)).exp()
}

#[must_use]
pub fn evaluate_way_lr4_magnitude_linear(way: &FohWayStripVm, freq_hz: f32) -> f32 {
    if way.muted {
        return 0.0;
    }
    let f = if freq_hz.is_finite() {
        freq_hz.clamp(FOH_MIN_FREQ_HZ, FOH_MAX_FREQ_HZ)
    } else {
        1000.0
    };
    let hpf = if way.hpf_hz.is_finite() {
        way.hpf_hz.clamp(FOH_MIN_FREQ_HZ, FOH_MAX_FREQ_HZ)
    } else {
        FOH_MIN_FREQ_HZ
    };
    let lpf = if way.lpf_hz.is_finite() {
        way.lpf_hz.clamp(hpf + 1.0, FOH_MAX_FREQ_HZ)
    } else {
        FOH_MAX_FREQ_HZ
    };
    let hp_ratio = hpf / f;
    let hp_mag = 1.0 / (1.0 + hp_ratio.powi(4));
    let lp_ratio = f / lpf;
    let lp_mag = 1.0 / (1.0 + lp_ratio.powi(4));
    let gain_db = if way.gain_db.is_finite() {
        way.gain_db.clamp(FOH_MIN_DB, FOH_MAX_DB)
    } else {
        0.0
    };
    let gain_lin = 10.0_f32.powf(gain_db / 20.0);
    (hp_mag * lp_mag * gain_lin).clamp(0.0, 8.0)
}

#[must_use]
pub fn evaluate_way_lr4_magnitude_db(way: &FohWayStripVm, freq_hz: f32) -> f32 {
    let lin = evaluate_way_lr4_magnitude_linear(way, freq_hz);
    if lin <= 1e-4 {
        FOH_MIN_DB
    } else {
        (20.0 * lin.log10()).clamp(FOH_MIN_DB, FOH_MAX_DB)
    }
}

pub fn recompute_response_curve(state: &mut FohProcessorViewState) {
    let shelf = if state.air_absorption_shelf_db.is_finite() {
        state
            .air_absorption_shelf_db
            .clamp(FOH_MIN_AIR_SHELF_DB, FOH_MAX_AIR_SHELF_DB)
    } else {
        0.0
    };
    state.air_absorption_shelf_db = shelf;

    for (idx, slot) in state.response_curve_db.iter_mut().enumerate() {
        if state.master_mute {
            *slot = FOH_MIN_DB;
            continue;
        }
        let freq_hz = freq_at_curve_bin(idx);
        let mut sum_lin = 0.0_f32;
        for way in &state.ways {
            sum_lin += evaluate_way_lr4_magnitude_linear(way, freq_hz);
        }
        let shelf_factor = 1.0 / (1.0 + (2000.0 / freq_hz.max(1.0)).powi(2));
        let shelf_db = shelf * shelf_factor;
        let db = if sum_lin <= 1e-4 {
            FOH_MIN_DB
        } else {
            20.0 * sum_lin.log10() + shelf_db
        };
        *slot = if db.is_finite() {
            db.clamp(FOH_MIN_DB, FOH_MAX_DB)
        } else {
            FOH_MIN_DB
        };
    }
}

impl Default for FohProcessorViewState {
    fn default() -> Self {
        Self::with_preset(0)
    }
}

impl FohProcessorViewState {
    #[must_use]
    pub fn with_preset(preset_index: u8) -> Self {
        let presets = builtin_presets();
        let idx = (preset_index as usize).min(FOH_PRESET_COUNT - 1);
        let preset = presets[idx];
        let mut state = Self {
            selected_way: 0,
            master_mute: false,
            air_absorption_shelf_db: preset.air_absorption_shelf_db,
            active_preset_index: preset.preset_index,
            response_curve_db: [0.0; FOH_RESPONSE_POINT_COUNT],
            ways: preset.ways,
        };
        recompute_response_curve(&mut state);
        state
    }

    #[must_use]
    pub fn engaged_limiter_count(&self) -> usize {
        self.ways.iter().filter(|w| w.limiter_engaged).count()
    }
}

pub fn apply_foh_processor_action(
    state: &mut FohProcessorViewState,
    action: FohProcessorAction,
) -> bool {
    match action {
        FohProcessorAction::SelectWay { way_index } => {
            let clamped = way_index.min((FOH_WAY_COUNT - 1) as u8);
            if state.selected_way == clamped {
                false
            } else {
                state.selected_way = clamped;
                true
            }
        }
        FohProcessorAction::ToggleWayMute { way_index } => {
            let idx = (way_index as usize).min(FOH_WAY_COUNT - 1);
            state.ways[idx].muted = !state.ways[idx].muted;
            recompute_response_curve(state);
            true
        }
        FohProcessorAction::ToggleWayPolarity { way_index } => {
            let idx = (way_index as usize).min(FOH_WAY_COUNT - 1);
            state.ways[idx].polarity_inverted = !state.ways[idx].polarity_inverted;
            true
        }
        FohProcessorAction::AdjustWayDelayMs {
            way_index,
            delay_ms,
        } => {
            let idx = (way_index as usize).min(FOH_WAY_COUNT - 1);
            let sanitized = if delay_ms.is_finite() {
                delay_ms.clamp(FOH_MIN_DELAY_MS, FOH_MAX_DELAY_MS)
            } else {
                state.ways[idx].delay_ms
            };
            if (state.ways[idx].delay_ms - sanitized).abs() < 1e-4 {
                false
            } else {
                state.ways[idx].delay_ms = sanitized;
                true
            }
        }
        FohProcessorAction::AdjustWayGainDb { way_index, gain_db } => {
            let idx = (way_index as usize).min(FOH_WAY_COUNT - 1);
            let sanitized = if gain_db.is_finite() {
                gain_db.clamp(FOH_MIN_DB, FOH_MAX_DB)
            } else {
                state.ways[idx].gain_db
            };
            if (state.ways[idx].gain_db - sanitized).abs() < 1e-4 {
                false
            } else {
                state.ways[idx].gain_db = sanitized;
                recompute_response_curve(state);
                true
            }
        }
        FohProcessorAction::ToggleMasterMute => {
            state.master_mute = !state.master_mute;
            recompute_response_curve(state);
            true
        }
        FohProcessorAction::ApplyCalibrationPreset { preset_index } => {
            let presets = builtin_presets();
            let idx = (preset_index as usize).min(FOH_PRESET_COUNT - 1);
            let preset = presets[idx];
            state.active_preset_index = preset.preset_index;
            state.air_absorption_shelf_db = preset.air_absorption_shelf_db;
            state.ways = preset.ways;
            state.master_mute = false;
            recompute_response_curve(state);
            true
        }
    }
}

#[must_use]
pub const fn compute_fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    let mut idx = 0;
    while idx < bytes.len() {
        hash ^= bytes[idx] as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3_u64);
        idx += 1;
    }
    hash
}

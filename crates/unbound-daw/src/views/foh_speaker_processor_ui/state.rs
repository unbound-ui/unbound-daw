use unbound_ui::math::Rect;

pub const FOH_PROCESSOR_MAX_PRIMITIVES: usize = 950;
pub const LINEARRAY_COMBINED_MAX_PRIMITIVES: usize = 2100;
pub const FOH_WAY_COUNT: usize = 4;
pub const FOH_RESPONSE_POINTS: usize = 48;
pub const FOH_PRESET_COUNT: usize = 4;
pub const FOH_MIN_FREQ_HZ: f32 = 20.0;
pub const FOH_MAX_FREQ_HZ: f32 = 20_000.0;
pub const FOH_MIN_GAIN_DB: f32 = -24.0;
pub const FOH_MAX_GAIN_DB: f32 = 12.0;
pub const FOH_MIN_DELAY_MS: f32 = 0.0;
pub const FOH_MAX_DELAY_MS: f32 = 250.0;
pub const FOH_PLOT_MIN_DB: f32 = -30.0;
pub const FOH_PLOT_MAX_DB: f32 = 12.0;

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
    pub response_curve_db: [f32; 48],
    pub ways: [FohWayStripVm; 4],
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
pub struct FohWayStripLayout {
    pub card_rect: Rect,
    pub gain_track_rect: Rect,
    pub delay_track_rect: Rect,
    pub polarity_btn_rect: Rect,
    pub mute_btn_rect: Rect,
    pub peak_meter_rect: Rect,
    pub thermal_gr_rect: Rect,
    pub peak_gr_rect: Rect,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FohProcessorLayoutMetrics {
    pub root_rect: Rect,
    pub header_rect: Rect,
    pub master_mute_rect: Rect,
    pub air_shelf_rect: Rect,
    pub preset_rects: [Rect; FOH_PRESET_COUNT],
    pub plot_panel_rect: Rect,
    pub plot_rect: Rect,
    pub strips_panel_rect: Rect,
    pub way_strips: [FohWayStripLayout; FOH_WAY_COUNT],
}

impl FohProcessorLayoutMetrics {
    #[must_use]
    pub fn from_bounds(bounds: Rect) -> Self {
        let pad = 10.0f32;
        let gap = 8.0f32;
        let inner_x = bounds.origin.x + pad;
        let inner_w = (bounds.size.x - pad * 2.0).max(480.0);
        let total_h = bounds.size.y.max(360.0);

        let header_h = 56.0f32;
        let header_rect = Rect::new(inner_x, bounds.origin.y + pad, inner_w, header_h);

        let master_w = 112.0f32;
        let master_h = 28.0f32;
        let master_mute_rect = Rect::new(
            header_rect.origin.x + header_rect.size.x - master_w - 10.0,
            header_rect.origin.y + (header_h - master_h) * 0.5,
            master_w,
            master_h,
        );

        let air_w = 152.0f32;
        let air_shelf_rect = Rect::new(
            master_mute_rect.origin.x - gap - air_w,
            master_mute_rect.origin.y,
            air_w,
            master_h,
        );

        let preset_w = 104.0f32;
        let preset_gap = 6.0f32;
        let presets_total_w =
            preset_w * (FOH_PRESET_COUNT as f32) + preset_gap * ((FOH_PRESET_COUNT - 1) as f32);
        let presets_start_x =
            (air_shelf_rect.origin.x - 14.0 - presets_total_w).max(header_rect.origin.x + 250.0);
        let preset_rects = [
            Rect::new(
                presets_start_x,
                master_mute_rect.origin.y,
                preset_w,
                master_h,
            ),
            Rect::new(
                presets_start_x + (preset_w + preset_gap),
                master_mute_rect.origin.y,
                preset_w,
                master_h,
            ),
            Rect::new(
                presets_start_x + (preset_w + preset_gap) * 2.0,
                master_mute_rect.origin.y,
                preset_w,
                master_h,
            ),
            Rect::new(
                presets_start_x + (preset_w + preset_gap) * 3.0,
                master_mute_rect.origin.y,
                preset_w,
                master_h,
            ),
        ];

        let remaining_h = (total_h - pad * 2.0 - header_h - gap).max(260.0);
        let plot_panel_h = (remaining_h * 0.48).clamp(140.0, 290.0);
        let plot_panel_rect = Rect::new(
            inner_x,
            header_rect.origin.y + header_h + gap,
            inner_w,
            plot_panel_h,
        );
        let plot_rect = Rect::new(
            plot_panel_rect.origin.x + 48.0,
            plot_panel_rect.origin.y + 38.0,
            (plot_panel_rect.size.x - 66.0).max(240.0),
            (plot_panel_rect.size.y - 68.0).max(76.0),
        );

        let strips_y = plot_panel_rect.origin.y + plot_panel_h + gap;
        let strips_h = (bounds.origin.y + bounds.size.y - pad - strips_y).max(160.0);
        let strips_panel_rect = Rect::new(inner_x, strips_y, inner_w, strips_h);

        let strip_pad = 10.0f32;
        let strip_gap = 8.0f32;
        let strip_w = ((strips_panel_rect.size.x
            - strip_pad * 2.0
            - strip_gap * ((FOH_WAY_COUNT - 1) as f32))
            / (FOH_WAY_COUNT as f32))
            .max(96.0);
        let card_h = (strips_panel_rect.size.y - strip_pad * 2.0).max(140.0);

        let build_strip = |idx: usize| -> FohWayStripLayout {
            let cx = strips_panel_rect.origin.x + strip_pad + (idx as f32) * (strip_w + strip_gap);
            let cy = strips_panel_rect.origin.y + strip_pad;
            let card_rect = Rect::new(cx, cy, strip_w, card_h);
            let inner_pad = 10.0f32;
            let content_x = cx + inner_pad;
            let content_w = (strip_w - inner_pad * 2.0).max(60.0);

            let gain_track_rect = Rect::new(content_x, cy + 58.0, content_w, 12.0);
            let delay_track_rect = Rect::new(content_x, cy + 94.0, content_w, 12.0);

            let btn_gap = 6.0f32;
            let btn_w = ((content_w - btn_gap) * 0.5).max(32.0);
            let btn_y = cy + 120.0;
            let polarity_btn_rect = Rect::new(content_x, btn_y, btn_w, 24.0);
            let mute_btn_rect = Rect::new(content_x + btn_w + btn_gap, btn_y, btn_w, 24.0);

            let meters_y = cy + 168.0;
            let meter_h = 8.0f32;
            let peak_meter_rect = Rect::new(content_x, meters_y, content_w, meter_h);
            let thermal_gr_rect = Rect::new(content_x, meters_y + 26.0, content_w, meter_h);
            let peak_gr_rect = Rect::new(content_x, meters_y + 52.0, content_w, meter_h);

            FohWayStripLayout {
                card_rect,
                gain_track_rect,
                delay_track_rect,
                polarity_btn_rect,
                mute_btn_rect,
                peak_meter_rect,
                thermal_gr_rect,
                peak_gr_rect,
            }
        };

        let way_strips = [
            build_strip(0),
            build_strip(1),
            build_strip(2),
            build_strip(3),
        ];

        Self {
            root_rect: bounds,
            header_rect,
            master_mute_rect,
            air_shelf_rect,
            preset_rects,
            plot_panel_rect,
            plot_rect,
            strips_panel_rect,
            way_strips,
        }
    }
}

#[must_use]
pub const fn compute_fnv1a_64(bytes: &[u8]) -> u64 {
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
pub fn response_bin_freq_hz(index: usize) -> f32 {
    let clamped = index.min(FOH_RESPONSE_POINTS - 1) as f32;
    let t = clamped / ((FOH_RESPONSE_POINTS - 1) as f32);
    let min_ln = FOH_MIN_FREQ_HZ.ln();
    let max_ln = FOH_MAX_FREQ_HZ.ln();
    (min_ln + t * (max_ln - min_ln)).exp()
}

#[must_use]
pub fn lr4_highpass_power(freq_hz: f32, cutoff_hz: f32) -> f32 {
    if cutoff_hz <= FOH_MIN_FREQ_HZ * 1.01 {
        return 1.0;
    }
    let f = freq_hz.max(1.0);
    let fc = cutoff_hz.max(1.0);
    let ratio = fc / f;
    let r4 = ratio * ratio * ratio * ratio;
    let mag2 = 1.0 / (1.0 + r4);
    mag2 * mag2
}

#[must_use]
pub fn lr4_lowpass_power(freq_hz: f32, cutoff_hz: f32) -> f32 {
    if cutoff_hz >= FOH_MAX_FREQ_HZ * 0.99 {
        return 1.0;
    }
    let f = freq_hz.max(1.0);
    let fc = cutoff_hz.max(1.0);
    let ratio = f / fc;
    let r4 = ratio * ratio * ratio * ratio;
    let mag2 = 1.0 / (1.0 + r4);
    mag2 * mag2
}

#[must_use]
pub fn evaluate_way_magnitude_db(way: &FohWayStripVm, freq_hz: f32) -> f32 {
    let hpf_p = lr4_highpass_power(freq_hz, way.hpf_hz);
    let lpf_p = lr4_lowpass_power(freq_hz, way.lpf_hz);
    let linear_mag = (hpf_p * lpf_p).max(1e-6).sqrt();
    let filter_db = 20.0 * linear_mag.log10();
    let safe_gain = if way.gain_db.is_finite() {
        way.gain_db.clamp(FOH_MIN_GAIN_DB, FOH_MAX_GAIN_DB)
    } else {
        0.0
    };
    (filter_db + safe_gain).clamp(-60.0, 18.0)
}

#[must_use]
pub fn evaluate_air_shelf_db(freq_hz: f32, shelf_db: f32) -> f32 {
    let safe_shelf = if shelf_db.is_finite() {
        shelf_db.clamp(-6.0, 12.0)
    } else {
        0.0
    };
    let knee_hz = 2500.0f32;
    let ratio = (freq_hz / knee_hz).max(0.01);
    let weight = (ratio * ratio) / (1.0 + ratio * ratio);
    safe_shelf * weight
}

#[must_use]
pub fn recompute_composite_response_db(
    ways: &[FohWayStripVm; 4],
    air_absorption_shelf_db: f32,
) -> [f32; 48] {
    let mut curve = [0.0f32; FOH_RESPONSE_POINTS];
    let mut i = 0;
    while i < FOH_RESPONSE_POINTS {
        let freq = response_bin_freq_hz(i);
        let mut amp_sum = 0.0f32;
        for way in ways {
            if way.muted {
                continue;
            }
            let hpf_mag = lr4_highpass_power(freq, way.hpf_hz).max(0.0).sqrt();
            let lpf_mag = lr4_lowpass_power(freq, way.lpf_hz).max(0.0).sqrt();
            let safe_gain = if way.gain_db.is_finite() {
                way.gain_db.clamp(FOH_MIN_GAIN_DB, FOH_MAX_GAIN_DB)
            } else {
                0.0
            };
            let gain_lin = 10.0f32.powf(safe_gain / 20.0);
            let sign = if way.polarity_inverted { -1.0 } else { 1.0 };
            amp_sum += sign * hpf_mag * lpf_mag * gain_lin;
        }
        let mag = amp_sum.abs().max(1e-4);
        let shelf = evaluate_air_shelf_db(freq, air_absorption_shelf_db);
        curve[i] = (20.0 * mag.log10() + shelf).clamp(FOH_PLOT_MIN_DB, FOH_PLOT_MAX_DB);
        i += 1;
    }
    curve
}

#[must_use]
pub fn preset_config(preset_index: u8) -> (f32, [FohWayStripVm; 4]) {
    match preset_index % (FOH_PRESET_COUNT as u8) {
        0 => (
            3.5,
            [
                FohWayStripVm {
                    way_index: 0,
                    hpf_hz: 28.0,
                    lpf_hz: 80.0,
                    gain_db: 2.0,
                    delay_ms: 4.5,
                    polarity_inverted: false,
                    muted: false,
                    output_peak_dbfs: -2.4,
                    thermal_gr_db: -1.8,
                    peak_gr_db: -2.5,
                    limiter_engaged: true,
                },
                FohWayStripVm {
                    way_index: 1,
                    hpf_hz: 80.0,
                    lpf_hz: 500.0,
                    gain_db: 0.0,
                    delay_ms: 1.25,
                    polarity_inverted: false,
                    muted: false,
                    output_peak_dbfs: -4.2,
                    thermal_gr_db: -0.6,
                    peak_gr_db: -1.2,
                    limiter_engaged: false,
                },
                FohWayStripVm {
                    way_index: 2,
                    hpf_hz: 500.0,
                    lpf_hz: 2500.0,
                    gain_db: 0.5,
                    delay_ms: 0.65,
                    polarity_inverted: false,
                    muted: false,
                    output_peak_dbfs: -3.6,
                    thermal_gr_db: -1.1,
                    peak_gr_db: -1.9,
                    limiter_engaged: true,
                },
                FohWayStripVm {
                    way_index: 3,
                    hpf_hz: 2500.0,
                    lpf_hz: 20_000.0,
                    gain_db: 1.5,
                    delay_ms: 0.0,
                    polarity_inverted: false,
                    muted: false,
                    output_peak_dbfs: -5.1,
                    thermal_gr_db: -0.3,
                    peak_gr_db: -0.8,
                    limiter_engaged: false,
                },
            ],
        ),
        1 => (
            1.5,
            [
                FohWayStripVm {
                    way_index: 0,
                    hpf_hz: 32.0,
                    lpf_hz: 80.0,
                    gain_db: 0.0,
                    delay_ms: 2.8,
                    polarity_inverted: false,
                    muted: false,
                    output_peak_dbfs: -6.0,
                    thermal_gr_db: -0.2,
                    peak_gr_db: -0.4,
                    limiter_engaged: false,
                },
                FohWayStripVm {
                    way_index: 1,
                    hpf_hz: 80.0,
                    lpf_hz: 500.0,
                    gain_db: 0.0,
                    delay_ms: 0.9,
                    polarity_inverted: false,
                    muted: false,
                    output_peak_dbfs: -5.4,
                    thermal_gr_db: -0.1,
                    peak_gr_db: -0.3,
                    limiter_engaged: false,
                },
                FohWayStripVm {
                    way_index: 2,
                    hpf_hz: 500.0,
                    lpf_hz: 2500.0,
                    gain_db: 0.0,
                    delay_ms: 0.4,
                    polarity_inverted: false,
                    muted: false,
                    output_peak_dbfs: -4.8,
                    thermal_gr_db: -0.3,
                    peak_gr_db: -0.6,
                    limiter_engaged: false,
                },
                FohWayStripVm {
                    way_index: 3,
                    hpf_hz: 2500.0,
                    lpf_hz: 20_000.0,
                    gain_db: 0.0,
                    delay_ms: 0.0,
                    polarity_inverted: false,
                    muted: false,
                    output_peak_dbfs: -6.8,
                    thermal_gr_db: 0.0,
                    peak_gr_db: -0.2,
                    limiter_engaged: false,
                },
            ],
        ),
        2 => (
            4.5,
            [
                FohWayStripVm {
                    way_index: 0,
                    hpf_hz: 36.0,
                    lpf_hz: 90.0,
                    gain_db: 1.5,
                    delay_ms: 6.2,
                    polarity_inverted: false,
                    muted: false,
                    output_peak_dbfs: -3.2,
                    thermal_gr_db: -1.4,
                    peak_gr_db: -2.1,
                    limiter_engaged: true,
                },
                FohWayStripVm {
                    way_index: 1,
                    hpf_hz: 90.0,
                    lpf_hz: 550.0,
                    gain_db: 0.5,
                    delay_ms: 2.1,
                    polarity_inverted: false,
                    muted: false,
                    output_peak_dbfs: -3.8,
                    thermal_gr_db: -0.9,
                    peak_gr_db: -1.5,
                    limiter_engaged: false,
                },
                FohWayStripVm {
                    way_index: 2,
                    hpf_hz: 550.0,
                    lpf_hz: 2800.0,
                    gain_db: 1.0,
                    delay_ms: 0.85,
                    polarity_inverted: false,
                    muted: false,
                    output_peak_dbfs: -3.1,
                    thermal_gr_db: -1.2,
                    peak_gr_db: -2.0,
                    limiter_engaged: true,
                },
                FohWayStripVm {
                    way_index: 3,
                    hpf_hz: 2800.0,
                    lpf_hz: 20_000.0,
                    gain_db: 2.0,
                    delay_ms: 0.0,
                    polarity_inverted: false,
                    muted: false,
                    output_peak_dbfs: -4.4,
                    thermal_gr_db: -0.5,
                    peak_gr_db: -1.0,
                    limiter_engaged: false,
                },
            ],
        ),
        _ => (
            0.5,
            [
                FohWayStripVm {
                    way_index: 0,
                    hpf_hz: 26.0,
                    lpf_hz: 100.0,
                    gain_db: 3.5,
                    delay_ms: 1.8,
                    polarity_inverted: false,
                    muted: false,
                    output_peak_dbfs: -1.1,
                    thermal_gr_db: -2.8,
                    peak_gr_db: -4.2,
                    limiter_engaged: true,
                },
                FohWayStripVm {
                    way_index: 1,
                    hpf_hz: 100.0,
                    lpf_hz: 600.0,
                    gain_db: 1.0,
                    delay_ms: 0.5,
                    polarity_inverted: false,
                    muted: false,
                    output_peak_dbfs: -2.8,
                    thermal_gr_db: -1.5,
                    peak_gr_db: -2.3,
                    limiter_engaged: true,
                },
                FohWayStripVm {
                    way_index: 2,
                    hpf_hz: 600.0,
                    lpf_hz: 3000.0,
                    gain_db: 0.5,
                    delay_ms: 0.2,
                    polarity_inverted: false,
                    muted: false,
                    output_peak_dbfs: -3.9,
                    thermal_gr_db: -0.7,
                    peak_gr_db: -1.4,
                    limiter_engaged: false,
                },
                FohWayStripVm {
                    way_index: 3,
                    hpf_hz: 3000.0,
                    lpf_hz: 20_000.0,
                    gain_db: 1.0,
                    delay_ms: 0.0,
                    polarity_inverted: false,
                    muted: false,
                    output_peak_dbfs: -4.6,
                    thermal_gr_db: -0.4,
                    peak_gr_db: -0.9,
                    limiter_engaged: false,
                },
            ],
        ),
    }
}

impl Default for FohProcessorViewState {
    fn default() -> Self {
        let (air_absorption_shelf_db, ways) = preset_config(0);
        let response_curve_db = recompute_composite_response_db(&ways, air_absorption_shelf_db);
        Self {
            selected_way: 0,
            master_mute: false,
            air_absorption_shelf_db,
            active_preset_index: 0,
            response_curve_db,
            ways,
        }
    }
}

impl FohProcessorViewState {
    #[must_use]
    pub fn full_load_fixture() -> Self {
        let mut state = Self::default();
        for way in &mut state.ways {
            way.limiter_engaged = true;
            way.thermal_gr_db = -3.4;
            way.peak_gr_db = -5.2;
            way.output_peak_dbfs = -1.2;
        }
        state.selected_way = 1;
        state.recompute_response_curve();
        state
    }

    pub fn recompute_response_curve(&mut self) {
        self.response_curve_db =
            recompute_composite_response_db(&self.ways, self.air_absorption_shelf_db);
    }

    pub fn apply_action(&mut self, action: FohProcessorAction) {
        match action {
            FohProcessorAction::SelectWay { way_index } => {
                if (way_index as usize) < FOH_WAY_COUNT {
                    self.selected_way = way_index;
                }
            }
            FohProcessorAction::ToggleWayMute { way_index } => {
                let idx = way_index as usize;
                if idx < FOH_WAY_COUNT {
                    self.ways[idx].muted = !self.ways[idx].muted;
                    self.recompute_response_curve();
                }
            }
            FohProcessorAction::ToggleWayPolarity { way_index } => {
                let idx = way_index as usize;
                if idx < FOH_WAY_COUNT {
                    self.ways[idx].polarity_inverted = !self.ways[idx].polarity_inverted;
                    self.recompute_response_curve();
                }
            }
            FohProcessorAction::AdjustWayDelayMs {
                way_index,
                delay_ms,
            } => {
                let idx = way_index as usize;
                if idx < FOH_WAY_COUNT && delay_ms.is_finite() {
                    self.ways[idx].delay_ms = delay_ms.clamp(FOH_MIN_DELAY_MS, FOH_MAX_DELAY_MS);
                }
            }
            FohProcessorAction::AdjustWayGainDb { way_index, gain_db } => {
                let idx = way_index as usize;
                if idx < FOH_WAY_COUNT && gain_db.is_finite() {
                    self.ways[idx].gain_db = gain_db.clamp(FOH_MIN_GAIN_DB, FOH_MAX_GAIN_DB);
                    self.recompute_response_curve();
                }
            }
            FohProcessorAction::ToggleMasterMute => {
                self.master_mute = !self.master_mute;
            }
            FohProcessorAction::ApplyCalibrationPreset { preset_index } => {
                let clamped = preset_index % (FOH_PRESET_COUNT as u8);
                let (shelf, ways) = preset_config(clamped);
                self.active_preset_index = clamped;
                self.air_absorption_shelf_db = shelf;
                self.ways = ways;
                self.recompute_response_curve();
            }
        }
    }
}

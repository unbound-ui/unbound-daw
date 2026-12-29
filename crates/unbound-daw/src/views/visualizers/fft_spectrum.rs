use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::ThemeKind;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::tracks::is_dark_theme;
use crate::views::visualizers::copy::{
    COPY_SLOPE_FLAT, COPY_SLOPE_MODERN, COPY_SLOPE_PINK, COPY_SMOOTHING_BALANCED,
    COPY_SMOOTHING_FAST, COPY_SMOOTHING_SLOW, format_hover_readout,
};
use crate::views::visualizers::telemetry_feed::{
    SPECTRUM_BIN_COUNT, SPECTRUM_FLOOR_DB, SPECTRUM_MAX_HZ, SPECTRUM_MIN_HZ, SpectrumBandBins,
    bin_index_to_freq_hz, sanitize_db,
};

pub const SPECTRUM_GRID_FREQS_HZ: [f32; 10] = [
    30.0, 60.0, 125.0, 250.0, 500.0, 1_000.0, 2_000.0, 4_000.0, 8_000.0, 16_000.0,
];
pub const SPECTRUM_GRID_LABELS: [&str; 10] = [
    "30", "60", "125", "250", "500", "1k", "2k", "4k", "8k", "16k",
];
pub const SPECTRUM_DB_TICKS: [f32; 6] = [0.0, -12.0, -24.0, -48.0, -72.0, -90.0];
pub const SPECTRUM_PEAK_HOLD_SECS: f32 = 1.4;
pub const SPECTRUM_PEAK_FALLOFF_DB_PER_SEC: f32 = 18.0;
pub const MAX_SPECTRUM_DRAW_COMMANDS: usize = 96;

const TILT_ANCHOR_HZ: f32 = 1_000.0;
const PAD_LEFT: f32 = 34.0;
const PAD_RIGHT: f32 = 10.0;
const PAD_TOP: f32 = 10.0;
const PAD_BOTTOM: f32 = 20.0;
const NOTE_NAMES: [&str; 12] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SpectrumTiltSlope {
    Flat,
    #[default]
    PinkNoise3Db,
    ModernMix4_5Db,
}

impl SpectrumTiltSlope {
    pub const ALL: [Self; 3] = [Self::Flat, Self::PinkNoise3Db, Self::ModernMix4_5Db];

    pub fn db_per_octave(self) -> f32 {
        match self {
            Self::Flat => 0.0,
            Self::PinkNoise3Db => 3.0,
            Self::ModernMix4_5Db => 4.5,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Flat => COPY_SLOPE_FLAT,
            Self::PinkNoise3Db => COPY_SLOPE_PINK,
            Self::ModernMix4_5Db => COPY_SLOPE_MODERN,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SpectrumSmoothingPreset {
    Fast,
    #[default]
    Balanced,
    Slow,
}

impl SpectrumSmoothingPreset {
    pub const ALL: [Self; 3] = [Self::Fast, Self::Balanced, Self::Slow];

    pub fn time_constant_ms(self) -> f32 {
        match self {
            Self::Fast => 45.0,
            Self::Balanced => 120.0,
            Self::Slow => 280.0,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Fast => COPY_SMOOTHING_FAST,
            Self::Balanced => COPY_SMOOTHING_BALANCED,
            Self::Slow => COPY_SMOOTHING_SLOW,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpectrumHoverCursor {
    pub norm_x: f32,
    pub norm_y: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpectrumHoverReadout {
    pub freq_hz: f32,
    pub level_db: f32,
    pub note_name: String,
    pub formatted: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FftSpectrumState {
    pub slope: SpectrumTiltSlope,
    pub smoothing: SpectrumSmoothingPreset,
    pub smoothed_db: [f32; SPECTRUM_BIN_COUNT],
    pub peak_hold_db: [f32; SPECTRUM_BIN_COUNT],
    pub peak_hold_timers: [f32; SPECTRUM_BIN_COUNT],
    pub hover: Option<SpectrumHoverCursor>,
}

impl Default for FftSpectrumState {
    fn default() -> Self {
        Self {
            slope: SpectrumTiltSlope::default(),
            smoothing: SpectrumSmoothingPreset::default(),
            smoothed_db: [SPECTRUM_FLOOR_DB; SPECTRUM_BIN_COUNT],
            peak_hold_db: [SPECTRUM_FLOOR_DB; SPECTRUM_BIN_COUNT],
            peak_hold_timers: [0.0; SPECTRUM_BIN_COUNT],
            hover: None,
        }
    }
}

impl FftSpectrumState {
    pub fn ingest(&mut self, bins: &SpectrumBandBins, dt_secs: f32) {
        let dt = if dt_secs.is_finite() && dt_secs > 0.0 {
            dt_secs.min(0.5)
        } else {
            1.0 / 60.0
        };
        let tau = (self.smoothing.time_constant_ms() * 0.001).max(0.005);
        let alpha = 1.0 - (-dt / tau).exp();
        let clean = bins.sanitized();

        for i in 0..SPECTRUM_BIN_COUNT {
            let incoming = clean.magnitudes_db[i];
            let prev = sanitize_db(self.smoothed_db[i], SPECTRUM_FLOOR_DB, 6.0);
            let next = if incoming > prev {
                prev + (incoming - prev) * alpha.max(0.35)
            } else {
                prev + (incoming - prev) * alpha
            };
            let clamped = next.clamp(SPECTRUM_FLOOR_DB, 6.0);
            self.smoothed_db[i] = clamped;

            if clamped >= self.peak_hold_db[i] || !self.peak_hold_db[i].is_finite() {
                self.peak_hold_db[i] = clamped;
                self.peak_hold_timers[i] = SPECTRUM_PEAK_HOLD_SECS;
            } else if self.peak_hold_timers[i] > 0.0 {
                let rem = self.peak_hold_timers[i] - dt;
                if rem >= 0.0 {
                    self.peak_hold_timers[i] = rem;
                } else {
                    self.peak_hold_timers[i] = 0.0;
                    self.peak_hold_db[i] = (self.peak_hold_db[i]
                        - SPECTRUM_PEAK_FALLOFF_DB_PER_SEC * (-rem))
                        .max(clamped)
                        .max(SPECTRUM_FLOOR_DB);
                }
            } else {
                self.peak_hold_db[i] = (self.peak_hold_db[i]
                    - SPECTRUM_PEAK_FALLOFF_DB_PER_SEC * dt)
                    .max(clamped)
                    .max(SPECTRUM_FLOOR_DB);
            }
        }
    }

    pub fn reset_peak_hold(&mut self) {
        self.peak_hold_db = self.smoothed_db;
        self.peak_hold_timers = [0.0; SPECTRUM_BIN_COUNT];
    }

    pub fn set_hover(&mut self, cursor: Option<SpectrumHoverCursor>) {
        self.hover = cursor.map(|c| SpectrumHoverCursor {
            norm_x: if c.norm_x.is_finite() {
                c.norm_x.clamp(0.0, 1.0)
            } else {
                0.5
            },
            norm_y: if c.norm_y.is_finite() {
                c.norm_y.clamp(0.0, 1.0)
            } else {
                0.5
            },
        });
    }

    pub fn displayed_db_at_bin(&self, bin_index: usize) -> f32 {
        let idx = bin_index.min(SPECTRUM_BIN_COUNT - 1);
        let freq = bin_index_to_freq_hz(idx);
        apply_tilt_slope_db(self.smoothed_db[idx], freq, self.slope)
    }

    pub fn displayed_peak_db_at_bin(&self, bin_index: usize) -> f32 {
        let idx = bin_index.min(SPECTRUM_BIN_COUNT - 1);
        let freq = bin_index_to_freq_hz(idx);
        apply_tilt_slope_db(self.peak_hold_db[idx], freq, self.slope)
    }

    pub fn hover_readout(&self) -> Option<SpectrumHoverReadout> {
        let cursor = self.hover?;
        let freq_hz = norm_x_to_freq_hz(cursor.norm_x);
        let level_db = norm_y_to_db(cursor.norm_y);
        let note_name = freq_to_nearest_note_name(freq_hz);
        let formatted = format_hover_readout(freq_hz, &note_name, level_db);
        Some(SpectrumHoverReadout {
            freq_hz,
            level_db,
            note_name,
            formatted,
        })
    }
}

pub fn freq_hz_to_norm_x(freq_hz: f32) -> f32 {
    if !freq_hz.is_finite() || freq_hz <= SPECTRUM_MIN_HZ {
        return 0.0;
    }
    if freq_hz >= SPECTRUM_MAX_HZ {
        return 1.0;
    }
    let min_log = SPECTRUM_MIN_HZ.log2();
    let max_log = SPECTRUM_MAX_HZ.log2();
    ((freq_hz.log2() - min_log) / (max_log - min_log)).clamp(0.0, 1.0)
}

pub fn norm_x_to_freq_hz(norm_x: f32) -> f32 {
    let t = if norm_x.is_finite() {
        norm_x.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let ratio = SPECTRUM_MAX_HZ / SPECTRUM_MIN_HZ;
    SPECTRUM_MIN_HZ * ratio.powf(t)
}

pub fn db_to_norm_y(db: f32) -> f32 {
    if !db.is_finite() {
        return 1.0;
    }
    let clamped = db.clamp(SPECTRUM_FLOOR_DB, 0.0);
    (-clamped / -SPECTRUM_FLOOR_DB).clamp(0.0, 1.0)
}

pub fn norm_y_to_db(norm_y: f32) -> f32 {
    let t = if norm_y.is_finite() {
        norm_y.clamp(0.0, 1.0)
    } else {
        1.0
    };
    t * SPECTRUM_FLOOR_DB
}

pub fn apply_tilt_slope_db(raw_db: f32, freq_hz: f32, slope: SpectrumTiltSlope) -> f32 {
    if !raw_db.is_finite() || raw_db <= SPECTRUM_FLOOR_DB + 0.01 {
        return SPECTRUM_FLOOR_DB;
    }
    let safe_freq = if freq_hz.is_finite() && freq_hz > 0.0 {
        freq_hz.clamp(SPECTRUM_MIN_HZ, SPECTRUM_MAX_HZ)
    } else {
        TILT_ANCHOR_HZ
    };
    let octaves_from_1k = (safe_freq / TILT_ANCHOR_HZ).log2();
    let tilted = raw_db + slope.db_per_octave() * octaves_from_1k;
    tilted.clamp(SPECTRUM_FLOOR_DB, 0.0)
}

pub fn freq_to_nearest_note_name(freq_hz: f32) -> String {
    if !freq_hz.is_finite() || freq_hz <= 0.0 {
        return "--".to_string();
    }
    let midi_float = 69.0 + 12.0 * (freq_hz / 440.0).log2();
    let midi = midi_float.round().clamp(0.0, 127.0) as i32;
    let note_idx = midi.rem_euclid(12) as usize;
    let octave = midi.div_euclid(12) - 1;
    format!("{}{}", NOTE_NAMES[note_idx], octave)
}

pub fn build_fft_spectrum_draw_commands(
    state: &FftSpectrumState,
    canvas_w: f32,
    canvas_h: f32,
    theme: ThemeKind,
) -> Vec<Draw2dCommand> {
    let w = if canvas_w.is_finite() {
        canvas_w.max(120.0)
    } else {
        320.0
    };
    let h = if canvas_h.is_finite() {
        canvas_h.max(96.0)
    } else {
        180.0
    };
    let is_dark = is_dark_theme(theme);

    let bg = if is_dark {
        Draw2dColor::Rgba([16, 20, 30, 255])
    } else {
        Draw2dColor::Rgba([244, 247, 251, 255])
    };
    let border = if is_dark {
        Draw2dColor::Rgba([50, 60, 82, 255])
    } else {
        Draw2dColor::Rgba([203, 213, 225, 255])
    };
    let grid_color = if is_dark {
        Draw2dColor::Rgba([38, 46, 66, 255])
    } else {
        Draw2dColor::Rgba([218, 226, 236, 255])
    };
    let label_color = if is_dark {
        Draw2dColor::Rgba([148, 163, 184, 255])
    } else {
        Draw2dColor::Rgba([71, 85, 105, 255])
    };
    let curve_color = if is_dark {
        Draw2dColor::Rgba([56, 189, 248, 255])
    } else {
        Draw2dColor::Rgba([2, 132, 199, 255])
    };
    let peak_color = if is_dark {
        Draw2dColor::Rgba([251, 191, 36, 235])
    } else {
        Draw2dColor::Rgba([217, 119, 6, 235])
    };
    let fill_color = if is_dark {
        Draw2dColor::Rgba([56, 189, 248, 42])
    } else {
        Draw2dColor::Rgba([2, 132, 199, 34])
    };
    let crosshair_color = if is_dark {
        Draw2dColor::Rgba([226, 232, 240, 180])
    } else {
        Draw2dColor::Rgba([30, 41, 59, 180])
    };

    let plot_x = PAD_LEFT;
    let plot_y = PAD_TOP;
    let plot_w = (w - PAD_LEFT - PAD_RIGHT).max(40.0);
    let plot_h = (h - PAD_TOP - PAD_BOTTOM).max(40.0);

    let mut cmds = Vec::with_capacity(64);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, w, h),
        radii: [6.0; 4],
        fill: bg,
        stroke: border,
        stroke_width: 1.0,
        opacity: 1.0,
    });

    for &db in &SPECTRUM_DB_TICKS {
        let y = plot_y + db_to_norm_y(db) * plot_h;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(plot_x, y),
            end: Vec2::new(plot_x + plot_w, y),
            color: grid_color,
            width: if db.abs() < 0.1 { 1.2 } else { 0.8 },
            opacity: 0.85,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(2.0, (y - 6.0).clamp(1.0, h - 12.0), PAD_LEFT - 4.0, 12.0),
            format!("{:.0}", db),
            9.0,
            label_color,
        ));
    }

    for (&freq, &label) in SPECTRUM_GRID_FREQS_HZ
        .iter()
        .zip(SPECTRUM_GRID_LABELS.iter())
    {
        let x = plot_x + freq_hz_to_norm_x(freq) * plot_w;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(x, plot_y),
            end: Vec2::new(x, plot_y + plot_h),
            color: grid_color,
            width: if (freq - 1_000.0).abs() < 1.0 {
                1.2
            } else {
                0.8
            },
            opacity: 0.78,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new((x - 12.0).clamp(plot_x, w - 24.0), h - 16.0, 26.0, 13.0),
            label,
            9.0,
            label_color,
        ));
    }

    let mut spectrum_pts = Vec::with_capacity(SPECTRUM_BIN_COUNT);
    let mut peak_pts = Vec::with_capacity(SPECTRUM_BIN_COUNT);
    for i in 0..SPECTRUM_BIN_COUNT {
        let freq = bin_index_to_freq_hz(i);
        let x = plot_x + freq_hz_to_norm_x(freq) * plot_w;
        let y = plot_y + db_to_norm_y(state.displayed_db_at_bin(i)) * plot_h;
        let py = plot_y + db_to_norm_y(state.displayed_peak_db_at_bin(i)) * plot_h;
        spectrum_pts.push(Vec2::new(x, y));
        peak_pts.push(Vec2::new(x, py));
    }

    let bar_stride = 4;
    let bar_w = (plot_w / (SPECTRUM_BIN_COUNT / bar_stride) as f32 - 2.0).max(2.0);
    for idx in (0..SPECTRUM_BIN_COUNT).step_by(bar_stride) {
        let pt = spectrum_pts[idx];
        let bar_h = ((plot_y + plot_h) - pt.y).max(0.0);
        if bar_h > 0.5 && cmds.len() + 10 < MAX_SPECTRUM_DRAW_COMMANDS {
            cmds.push(Draw2dCommand::Rect {
                rect: Rect::new(
                    pt.x,
                    pt.y,
                    bar_w.min(plot_x + plot_w - pt.x).max(1.0),
                    bar_h,
                ),
                fill: fill_color,
                stroke: Draw2dColor::Rgba([0, 0, 0, 0]),
                stroke_width: 0.0,
                opacity: 0.72,
            });
        }
    }

    cmds.push(Draw2dCommand::Polyline {
        points: peak_pts,
        color: peak_color,
        width: 1.3,
        closed: false,
        opacity: 0.88,
    });
    cmds.push(Draw2dCommand::Polyline {
        points: spectrum_pts,
        color: curve_color,
        width: 2.0,
        closed: false,
        opacity: 0.98,
    });

    if let Some(cursor) = state.hover {
        let cx = plot_x + cursor.norm_x * plot_w;
        let cy = plot_y + cursor.norm_y * plot_h;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(cx, plot_y),
            end: Vec2::new(cx, plot_y + plot_h),
            color: crosshair_color,
            width: 1.0,
            opacity: 0.85,
        });
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(plot_x, cy),
            end: Vec2::new(plot_x + plot_w, cy),
            color: crosshair_color,
            width: 1.0,
            opacity: 0.85,
        });
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(cx, cy),
            radius: 3.5,
            fill: curve_color,
            stroke: crosshair_color,
            stroke_width: 1.2,
            opacity: 1.0,
        });
        if let Some(readout) = state.hover_readout() {
            let box_w = 136.0_f32.min(plot_w);
            let box_x = (cx + 8.0).min(plot_x + plot_w - box_w).max(plot_x);
            let box_y = (cy - 22.0).max(plot_y + 2.0);
            cmds.push(Draw2dCommand::RoundedRect {
                rect: Rect::new(box_x, box_y, box_w, 18.0),
                radii: [4.0; 4],
                fill: bg,
                stroke: curve_color,
                stroke_width: 1.0,
                opacity: 0.94,
            });
            cmds.push(Draw2dCommand::text(
                Rect::new(box_x + 4.0, box_y + 2.0, box_w - 8.0, 14.0),
                readout.formatted,
                9.5,
                label_color,
            ));
        }
    }

    cmds.truncate(MAX_SPECTRUM_DRAW_COMMANDS);
    cmds
}

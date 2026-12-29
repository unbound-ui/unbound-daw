use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::visualizers::copy::{
    COPY_SLOPE_FLAT, COPY_SLOPE_PINK, COPY_SLOPE_STUDIO, COPY_SMOOTH_FAST, COPY_SMOOTH_MEDIUM,
    COPY_SMOOTH_SLOW, format_grid_freq_label, format_hover_readout,
};
use crate::views::visualizers::telemetry_feed::{
    MAX_SPECTRUM_FREQ_HZ, MIN_SPECTRUM_FREQ_HZ, RealtimeAcousticFrame, SPECTRUM_BIN_COUNT,
    SPECTRUM_FLOOR_DB, spectrum_bin_frequency_hz,
};

pub const SPECTRUM_GRID_FREQS_HZ: [f32; 10] = [
    30.0, 60.0, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16_000.0,
];
pub const SPECTRUM_GRID_DB: [f32; 6] = [-90.0, -72.0, -54.0, -36.0, -18.0, 0.0];
pub const SPECTRUM_MAX_DB: f32 = 0.0;
pub const SPECTRUM_SLOPE_PIVOT_HZ: f32 = 1000.0;

const NOTE_NAMES: [&str; 12] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SpectrumSlope {
    Flat0,
    #[default]
    Pink3,
    Studio45,
}

impl SpectrumSlope {
    pub const fn db_per_octave(self) -> f32 {
        match self {
            Self::Flat0 => 0.0,
            Self::Pink3 => 3.0,
            Self::Studio45 => 4.5,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Flat0 => COPY_SLOPE_FLAT,
            Self::Pink3 => COPY_SLOPE_PINK,
            Self::Studio45 => COPY_SLOPE_STUDIO,
        }
    }

    pub const fn next(self) -> Self {
        match self {
            Self::Flat0 => Self::Pink3,
            Self::Pink3 => Self::Studio45,
            Self::Studio45 => Self::Flat0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SpectrumSmoothing {
    Fast,
    #[default]
    Medium,
    Slow,
}

impl SpectrumSmoothing {
    pub const fn time_constant_secs(self) -> f32 {
        match self {
            Self::Fast => 0.055,
            Self::Medium => 0.140,
            Self::Slow => 0.320,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Fast => COPY_SMOOTH_FAST,
            Self::Medium => COPY_SMOOTH_MEDIUM,
            Self::Slow => COPY_SMOOTH_SLOW,
        }
    }

    pub const fn next(self) -> Self {
        match self {
            Self::Fast => Self::Medium,
            Self::Medium => Self::Slow,
            Self::Slow => Self::Fast,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpectrumHoverReadout {
    pub freq_hz: f32,
    pub level_db: f32,
    pub note_name: String,
    pub cents_offset: i32,
    pub norm_x: f32,
    pub norm_y: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FftSpectrumState {
    pub smoothed_db: [f32; SPECTRUM_BIN_COUNT],
    pub peak_hold_db: [f32; SPECTRUM_BIN_COUNT],
    pub slope: SpectrumSlope,
    pub smoothing: SpectrumSmoothing,
    pub peak_hold_enabled: bool,
    pub hover_norm: Option<Vec2>,
}

impl Default for FftSpectrumState {
    fn default() -> Self {
        Self {
            smoothed_db: [SPECTRUM_FLOOR_DB; SPECTRUM_BIN_COUNT],
            peak_hold_db: [SPECTRUM_FLOOR_DB; SPECTRUM_BIN_COUNT],
            slope: SpectrumSlope::Pink3,
            smoothing: SpectrumSmoothing::Medium,
            peak_hold_enabled: true,
            hover_norm: None,
        }
    }
}

impl FftSpectrumState {
    pub fn ingest_frame(&mut self, frame: &RealtimeAcousticFrame, dt_secs: f32) {
        let dt = if dt_secs.is_finite() && dt_secs > 0.0 {
            dt_secs
        } else {
            1.0 / 60.0
        };
        let tau = self.smoothing.time_constant_secs();
        let alpha = 1.0 - (-dt / tau).exp();

        for i in 0..SPECTRUM_BIN_COUNT {
            let raw = frame.spectrum_db[i];
            let freq = spectrum_bin_frequency_hz(i);
            let tilted = apply_slope_db(raw, freq, self.slope);
            let prev = if self.smoothed_db[i].is_finite() {
                self.smoothed_db[i]
            } else {
                SPECTRUM_FLOOR_DB
            };
            let next = if tilted > prev {
                prev + (tilted - prev) * alpha.max(0.45)
            } else {
                prev + (tilted - prev) * alpha
            };
            let clamped = next.clamp(SPECTRUM_FLOOR_DB, SPECTRUM_MAX_DB);
            self.smoothed_db[i] = clamped;

            if self.peak_hold_enabled {
                if !self.peak_hold_db[i].is_finite() || clamped >= self.peak_hold_db[i] {
                    self.peak_hold_db[i] = clamped;
                }
            } else {
                self.peak_hold_db[i] = clamped;
            }
        }
    }

    pub fn reset_peak_hold(&mut self) {
        self.peak_hold_db = self.smoothed_db;
    }

    pub fn set_hover_from_canvas(&mut self, local_pos: Option<Vec2>, canvas_size: Vec2) {
        let Some(pos) = local_pos else {
            self.hover_norm = None;
            return;
        };
        if !pos.x.is_finite() || !pos.y.is_finite() {
            self.hover_norm = None;
            return;
        }
        let plot = plot_rect(canvas_size);
        if plot.width <= 1.0 || plot.height <= 1.0 {
            self.hover_norm = None;
            return;
        }
        let nx = ((pos.x - plot.x) / plot.width).clamp(0.0, 1.0);
        let ny = ((pos.y - plot.y) / plot.height).clamp(0.0, 1.0);
        self.hover_norm = Some(Vec2::new(nx, ny));
    }

    pub fn hover_readout(&self) -> Option<SpectrumHoverReadout> {
        let norm = self.hover_norm?;
        let nx = norm.x.clamp(0.0, 1.0);
        let ny = norm.y.clamp(0.0, 1.0);
        let freq_hz = norm_x_to_freq_hz(nx);
        let level_db = self.sample_db_at_norm_x(nx);
        let (note_name, cents_offset) = frequency_to_nearest_note(freq_hz);
        Some(SpectrumHoverReadout {
            freq_hz,
            level_db,
            note_name,
            cents_offset,
            norm_x: nx,
            norm_y: ny,
        })
    }

    pub fn sample_db_at_norm_x(&self, norm_x: f32) -> f32 {
        let clamped = norm_x.clamp(0.0, 1.0);
        let exact = clamped * ((SPECTRUM_BIN_COUNT - 1) as f32);
        let i0 = exact.floor() as usize;
        let i1 = (i0 + 1).min(SPECTRUM_BIN_COUNT - 1);
        let frac = exact - (i0 as f32);
        let v0 = self.smoothed_db[i0];
        let v1 = self.smoothed_db[i1];
        (v0 * (1.0 - frac) + v1 * frac).clamp(SPECTRUM_FLOOR_DB, SPECTRUM_MAX_DB)
    }
}

pub fn freq_hz_to_norm_x(freq_hz: f32) -> f32 {
    if !freq_hz.is_finite() || freq_hz <= MIN_SPECTRUM_FREQ_HZ {
        return 0.0;
    }
    let min_log = MIN_SPECTRUM_FREQ_HZ.log10();
    let max_log = MAX_SPECTRUM_FREQ_HZ.log10();
    let val = freq_hz
        .clamp(MIN_SPECTRUM_FREQ_HZ, MAX_SPECTRUM_FREQ_HZ)
        .log10();
    ((val - min_log) / (max_log - min_log)).clamp(0.0, 1.0)
}

pub fn norm_x_to_freq_hz(norm_x: f32) -> f32 {
    let clamped = if norm_x.is_finite() {
        norm_x.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let ratio = MAX_SPECTRUM_FREQ_HZ / MIN_SPECTRUM_FREQ_HZ;
    MIN_SPECTRUM_FREQ_HZ * ratio.powf(clamped)
}

pub fn db_to_norm_y(db: f32) -> f32 {
    if !db.is_finite() || db <= SPECTRUM_FLOOR_DB {
        return 1.0;
    }
    let clamped = db.clamp(SPECTRUM_FLOOR_DB, SPECTRUM_MAX_DB);
    let norm_up = (clamped - SPECTRUM_FLOOR_DB) / (SPECTRUM_MAX_DB - SPECTRUM_FLOOR_DB);
    (1.0 - norm_up).clamp(0.0, 1.0)
}

pub fn apply_slope_db(raw_db: f32, freq_hz: f32, slope: SpectrumSlope) -> f32 {
    if !raw_db.is_finite() || raw_db <= SPECTRUM_FLOOR_DB {
        return SPECTRUM_FLOOR_DB;
    }
    let f = if freq_hz.is_finite() {
        freq_hz.clamp(MIN_SPECTRUM_FREQ_HZ, MAX_SPECTRUM_FREQ_HZ)
    } else {
        SPECTRUM_SLOPE_PIVOT_HZ
    };
    let octaves = (f / SPECTRUM_SLOPE_PIVOT_HZ).log2();
    (raw_db + octaves * slope.db_per_octave()).clamp(SPECTRUM_FLOOR_DB, SPECTRUM_MAX_DB)
}

pub fn frequency_to_nearest_note(freq_hz: f32) -> (String, i32) {
    if !freq_hz.is_finite() || freq_hz <= 1.0 {
        return ("--".to_string(), 0);
    }
    let midi_float = 69.0 + 12.0 * (freq_hz / 440.0).log2();
    if !midi_float.is_finite() {
        return ("--".to_string(), 0);
    }
    let midi_nearest = midi_float.round() as i32;
    let cents = ((midi_float - (midi_nearest as f32)) * 100.0).round() as i32;
    let pitch_class = midi_nearest.rem_euclid(12) as usize;
    let octave = midi_nearest.div_euclid(12) - 1;
    (format!("{}{octave}", NOTE_NAMES[pitch_class]), cents)
}

fn plot_rect(canvas_size: Vec2) -> Rect {
    let w = canvas_size.x.max(120.0);
    let h = canvas_size.y.max(80.0);
    let left = 34.0;
    let right = 10.0;
    let top = 10.0;
    let bottom = 20.0;
    Rect::new(
        left,
        top,
        (w - left - right).max(40.0),
        (h - top - bottom).max(40.0),
    )
}

pub fn build_fft_spectrum_draw_commands(
    state: &FftSpectrumState,
    canvas_size: Vec2,
    dark: bool,
) -> Vec<Draw2dCommand> {
    let w = canvas_size.x.max(120.0);
    let h = canvas_size.y.max(80.0);
    let plot = plot_rect(Vec2::new(w, h));

    let bg = if dark {
        Draw2dColor::Rgba([16, 20, 30, 255])
    } else {
        Draw2dColor::Rgba([244, 247, 252, 255])
    };
    let grid = if dark {
        Draw2dColor::Rgba([42, 50, 68, 255])
    } else {
        Draw2dColor::Rgba([206, 214, 226, 255])
    };
    let bar_fill = if dark {
        Draw2dColor::Rgba([56, 189, 248, 96])
    } else {
        Draw2dColor::Rgba([14, 116, 144, 84])
    };
    let curve_stroke = if dark {
        Draw2dColor::Rgba([56, 189, 248, 255])
    } else {
        Draw2dColor::Rgba([2, 132, 199, 255])
    };
    let peak_stroke = if dark {
        Draw2dColor::Rgba([251, 191, 36, 230])
    } else {
        Draw2dColor::Rgba([217, 119, 6, 235])
    };
    let crosshair_color = if dark {
        Draw2dColor::Rgba([248, 250, 252, 185])
    } else {
        Draw2dColor::Rgba([15, 23, 42, 185])
    };
    let label_color = Draw2dColor::Token(Token::ON_SURFACE);

    let mut cmds = Vec::with_capacity(230);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, w, h),
        radii: [6.0; 4],
        fill: bg,
        stroke: grid,
        stroke_width: 1.0,
        opacity: 1.0,
    });

    for db in SPECTRUM_GRID_DB {
        let y = plot.y + plot.height * db_to_norm_y(db);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(plot.x, y),
            end: Vec2::new(plot.x + plot.width, y),
            color: grid,
            width: 1.0,
            opacity: 0.72,
        });
        cmds.push(
            Draw2dCommand::text(
                Rect::new(2.0, (y - 6.0).max(1.0), 30.0, 12.0),
                format!("{db:.0}"),
                9.0,
                label_color,
            )
            .with_opacity(0.75),
        );
    }

    for freq in SPECTRUM_GRID_FREQS_HZ {
        let nx = freq_hz_to_norm_x(freq);
        let x = plot.x + plot.width * nx;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(x, plot.y),
            end: Vec2::new(x, plot.y + plot.height),
            color: grid,
            width: 1.0,
            opacity: 0.65,
        });
        let label_x = (x - 12.0).clamp(plot.x, w - 28.0);
        cmds.push(
            Draw2dCommand::text(
                Rect::new(label_x, plot.y + plot.height + 3.0, 26.0, 12.0),
                format_grid_freq_label(freq),
                8.5,
                label_color,
            )
            .with_opacity(0.75),
        );
    }

    let step_w = (plot.width / (SPECTRUM_BIN_COUNT as f32)).max(1.5);
    let mut prev_pt: Option<Vec2> = None;
    let mut prev_peak_pt: Option<Vec2> = None;

    for i in 0..SPECTRUM_BIN_COUNT {
        let nx = (i as f32) / ((SPECTRUM_BIN_COUNT - 1) as f32);
        let x = plot.x + plot.width * nx;
        let y = plot.y + plot.height * db_to_norm_y(state.smoothed_db[i]);
        let bar_h = (plot.y + plot.height - y).max(0.0);
        if bar_h > 1.0 && i % 2 == 0 {
            let bar_w = (step_w * 1.75).min(plot.x + plot.width - x);
            cmds.push(Draw2dCommand::Rect {
                rect: Rect::new(x, y, bar_w, bar_h),
                fill: bar_fill,
                stroke: Draw2dColor::Token(Token::NONE),
                stroke_width: 0.0,
                opacity: 0.55,
            });
        }
        let curr_pt = Vec2::new(x, y);
        if let Some(p) = prev_pt {
            cmds.push(Draw2dCommand::Line {
                start: p,
                end: curr_pt,
                color: curve_stroke,
                width: 1.8,
                opacity: 0.96,
            });
        }
        prev_pt = Some(curr_pt);

        if state.peak_hold_enabled {
            let py = plot.y + plot.height * db_to_norm_y(state.peak_hold_db[i]);
            let peak_pt = Vec2::new(x, py);
            if let Some(pp) = prev_peak_pt {
                cmds.push(Draw2dCommand::Line {
                    start: pp,
                    end: peak_pt,
                    color: peak_stroke,
                    width: 1.2,
                    opacity: 0.85,
                });
            }
            prev_peak_pt = Some(peak_pt);
        }
    }

    if let Some(readout) = state.hover_readout() {
        let cx = plot.x + plot.width * readout.norm_x;
        let cy = plot.y + plot.height * db_to_norm_y(readout.level_db);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(cx, plot.y),
            end: Vec2::new(cx, plot.y + plot.height),
            color: crosshair_color,
            width: 1.0,
            opacity: 0.78,
        });
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(plot.x, cy),
            end: Vec2::new(plot.x + plot.width, cy),
            color: crosshair_color,
            width: 1.0,
            opacity: 0.78,
        });
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(cx - 3.0, cy - 3.0, 6.0, 6.0),
            fill: peak_stroke,
            stroke: crosshair_color,
            stroke_width: 1.0,
            opacity: 1.0,
        });
        let pill_w = 136.0_f32.min(plot.width - 8.0);
        let pill_x = (cx + 8.0)
            .min(plot.x + plot.width - pill_w - 4.0)
            .max(plot.x + 4.0);
        let pill_y = (cy - 22.0).max(plot.y + 4.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(pill_x, pill_y, pill_w, 18.0),
            radii: [4.0; 4],
            fill: if dark {
                Draw2dColor::Rgba([15, 23, 42, 235])
            } else {
                Draw2dColor::Rgba([255, 255, 255, 240])
            },
            stroke: curve_stroke,
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(pill_x + 4.0, pill_y + 2.0, pill_w - 8.0, 14.0),
            format_hover_readout(&readout.note_name, readout.freq_hz, readout.level_db),
            9.5,
            label_color,
        ));
    }

    cmds
}

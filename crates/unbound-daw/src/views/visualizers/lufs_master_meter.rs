use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::visualizers::copy::{
    COPY_TARGET_BROADCAST, COPY_TARGET_RELEASE, COPY_TARGET_STREAMING,
};
use crate::views::visualizers::telemetry_feed::{
    LUFS_SILENCE_FLOOR, RealtimeAcousticFrame, SPECTRUM_FLOOR_DB, TRUE_PEAK_CLIP_THRESHOLD_DBTP,
};

pub const LUFS_METER_MIN: f32 = -60.0;
pub const LUFS_METER_MAX: f32 = 0.0;
pub const LUFS_SCALE_TICKS: [f32; 6] = [-60.0, -36.0, -23.0, -14.0, -9.0, 0.0];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LoudnessTargetPreset {
    #[default]
    Streaming14,
    Broadcast23,
    Release9,
}

impl LoudnessTargetPreset {
    pub const fn target_lufs(self) -> f32 {
        match self {
            Self::Streaming14 => -14.0,
            Self::Broadcast23 => -23.0,
            Self::Release9 => -9.0,
        }
    }

    pub const fn true_peak_limit_dbtp(self) -> f32 {
        match self {
            Self::Streaming14 => -1.0,
            Self::Broadcast23 => -1.0,
            Self::Release9 => -0.5,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Streaming14 => COPY_TARGET_STREAMING,
            Self::Broadcast23 => COPY_TARGET_BROADCAST,
            Self::Release9 => COPY_TARGET_RELEASE,
        }
    }

    pub const fn next(self) -> Self {
        match self {
            Self::Streaming14 => Self::Broadcast23,
            Self::Broadcast23 => Self::Release9,
            Self::Release9 => Self::Streaming14,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LufsMasterMeterState {
    pub momentary_lufs: f32,
    pub short_term_lufs: f32,
    pub integrated_lufs: f32,
    pub loudness_range_lu: f32,
    pub true_peak_left_dbtp: f32,
    pub true_peak_right_dbtp: f32,
    pub max_true_peak_left_dbtp: f32,
    pub max_true_peak_right_dbtp: f32,
    pub clip_latched_left: bool,
    pub clip_latched_right: bool,
    pub target_preset: LoudnessTargetPreset,
}

impl Default for LufsMasterMeterState {
    fn default() -> Self {
        Self {
            momentary_lufs: LUFS_SILENCE_FLOOR,
            short_term_lufs: LUFS_SILENCE_FLOOR,
            integrated_lufs: LUFS_SILENCE_FLOOR,
            loudness_range_lu: 0.0,
            true_peak_left_dbtp: SPECTRUM_FLOOR_DB,
            true_peak_right_dbtp: SPECTRUM_FLOOR_DB,
            max_true_peak_left_dbtp: SPECTRUM_FLOOR_DB,
            max_true_peak_right_dbtp: SPECTRUM_FLOOR_DB,
            clip_latched_left: false,
            clip_latched_right: false,
            target_preset: LoudnessTargetPreset::Streaming14,
        }
    }
}

impl LufsMasterMeterState {
    pub fn ingest_frame(&mut self, frame: &RealtimeAcousticFrame) {
        self.momentary_lufs = clamp_lufs(frame.momentary_lufs);
        self.short_term_lufs = clamp_lufs(frame.short_term_lufs);
        self.integrated_lufs = clamp_lufs(frame.integrated_lufs);
        self.loudness_range_lu = if frame.loudness_range_lu.is_finite() {
            frame.loudness_range_lu.clamp(0.0, 60.0)
        } else {
            0.0
        };

        let tp_l = clamp_tp(frame.true_peak_left_dbtp);
        let tp_r = clamp_tp(frame.true_peak_right_dbtp);
        self.true_peak_left_dbtp = tp_l;
        self.true_peak_right_dbtp = tp_r;
        if tp_l > self.max_true_peak_left_dbtp {
            self.max_true_peak_left_dbtp = tp_l;
        }
        if tp_r > self.max_true_peak_right_dbtp {
            self.max_true_peak_right_dbtp = tp_r;
        }

        let limit = self
            .target_preset
            .true_peak_limit_dbtp()
            .max(TRUE_PEAK_CLIP_THRESHOLD_DBTP);
        if frame.clip_left || tp_l >= limit {
            self.clip_latched_left = true;
        }
        if frame.clip_right || tp_r >= limit {
            self.clip_latched_right = true;
        }
    }

    pub fn reset_integrated_and_clips(&mut self) {
        self.integrated_lufs = LUFS_SILENCE_FLOOR;
        self.loudness_range_lu = 0.0;
        self.max_true_peak_left_dbtp = SPECTRUM_FLOOR_DB;
        self.max_true_peak_right_dbtp = SPECTRUM_FLOOR_DB;
        self.clip_latched_left = false;
        self.clip_latched_right = false;
    }

    pub fn is_any_clip_latched(&self) -> bool {
        self.clip_latched_left || self.clip_latched_right
    }

    pub fn delta_from_target_lu(&self) -> Option<f32> {
        if !self.integrated_lufs.is_finite() || self.integrated_lufs <= LUFS_SILENCE_FLOOR {
            return None;
        }
        Some(self.integrated_lufs - self.target_preset.target_lufs())
    }
}

pub fn lufs_to_norm(lufs: f32) -> f32 {
    if !lufs.is_finite() || lufs <= LUFS_METER_MIN {
        return 0.0;
    }
    let clamped = lufs.clamp(LUFS_METER_MIN, LUFS_METER_MAX);
    ((clamped - LUFS_METER_MIN) / (LUFS_METER_MAX - LUFS_METER_MIN)).clamp(0.0, 1.0)
}

fn clamp_lufs(v: f32) -> f32 {
    if v.is_finite() {
        v.clamp(LUFS_SILENCE_FLOOR, 6.0)
    } else {
        LUFS_SILENCE_FLOOR
    }
}

fn clamp_tp(v: f32) -> f32 {
    if v.is_finite() {
        v.clamp(SPECTRUM_FLOOR_DB, 12.0)
    } else {
        SPECTRUM_FLOOR_DB
    }
}

pub fn build_lufs_meter_draw_commands(
    state: &LufsMasterMeterState,
    canvas_size: Vec2,
    dark: bool,
) -> Vec<Draw2dCommand> {
    let w = canvas_size.x.max(180.0);
    let h = canvas_size.y.max(140.0);

    let bg = if dark {
        Draw2dColor::Rgba([16, 20, 30, 255])
    } else {
        Draw2dColor::Rgba([244, 247, 252, 255])
    };
    let grid = if dark {
        Draw2dColor::Rgba([46, 56, 76, 255])
    } else {
        Draw2dColor::Rgba([204, 214, 226, 255])
    };
    let target_line_color = if dark {
        Draw2dColor::Rgba([251, 191, 36, 245])
    } else {
        Draw2dColor::Rgba([217, 119, 6, 245])
    };
    let label_color = Draw2dColor::Token(Token::ON_SURFACE);

    let mut cmds = Vec::with_capacity(96);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, w, h),
        radii: [6.0; 4],
        fill: bg,
        stroke: grid,
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let scale_w = 34.0;
    let top_y = 20.0;
    let bottom_y = h - 20.0;
    let bar_h = (bottom_y - top_y).max(60.0);
    let bars_area_w = (w - scale_w - 20.0).max(110.0);
    let bar_count = 5_usize;
    let gap = 8.0;
    let bar_w =
        ((bars_area_w - gap * ((bar_count - 1) as f32)) / (bar_count as f32)).clamp(14.0, 34.0);
    let start_x = scale_w + 8.0;

    for tick in LUFS_SCALE_TICKS {
        let norm = lufs_to_norm(tick);
        let y = bottom_y - norm * bar_h;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(start_x - 4.0, y),
            end: Vec2::new(w - 8.0, y),
            color: grid,
            width: 1.0,
            opacity: 0.62,
        });
        cmds.push(
            Draw2dCommand::text(
                Rect::new(2.0, (y - 6.0).max(2.0), 30.0, 12.0),
                format!("{tick:.0}"),
                8.5,
                label_color,
            )
            .with_opacity(0.75),
        );
    }

    let bars = [
        (
            "M",
            state.momentary_lufs,
            Draw2dColor::Rgba([56, 189, 248, 235]),
            false,
        ),
        (
            "S",
            state.short_term_lufs,
            Draw2dColor::Rgba([45, 212, 191, 235]),
            false,
        ),
        (
            "I",
            state.integrated_lufs,
            Draw2dColor::Rgba([129, 140, 248, 235]),
            false,
        ),
        (
            "L",
            state.true_peak_left_dbtp,
            if state.clip_latched_left {
                Draw2dColor::Token(Token::ERROR)
            } else {
                Draw2dColor::Token(Token::SUCCESS)
            },
            state.clip_latched_left,
        ),
        (
            "R",
            state.true_peak_right_dbtp,
            if state.clip_latched_right {
                Draw2dColor::Token(Token::ERROR)
            } else {
                Draw2dColor::Token(Token::SUCCESS)
            },
            state.clip_latched_right,
        ),
    ];

    for (idx, (tag, value_db, color, clip_latched)) in bars.into_iter().enumerate() {
        let x = start_x + (idx as f32) * (bar_w + gap);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(x, top_y, bar_w, bar_h),
            radii: [3.0; 4],
            fill: Draw2dColor::Token(Token::SURFACE),
            stroke: grid,
            stroke_width: 1.0,
            opacity: 1.0,
        });

        let norm = lufs_to_norm(value_db);
        if norm > 0.005 {
            let fill_h = (norm * bar_h).max(2.0);
            let fill_y = bottom_y - fill_h;
            cmds.push(Draw2dCommand::Rect {
                rect: Rect::new(x + 2.0, fill_y, (bar_w - 4.0).max(4.0), fill_h),
                fill: color,
                stroke: Draw2dColor::Token(Token::NONE),
                stroke_width: 0.0,
                opacity: 0.92,
            });
        }

        if idx >= 3 {
            cmds.push(Draw2dCommand::RoundedRect {
                rect: Rect::new(x, 6.0, bar_w, 9.0),
                radii: [2.0; 4],
                fill: if clip_latched {
                    Draw2dColor::Token(Token::ERROR)
                } else {
                    Draw2dColor::Token(Token::SURFACE)
                },
                stroke: grid,
                stroke_width: 1.0,
                opacity: 1.0,
            });
        }

        cmds.push(
            Draw2dCommand::text(
                Rect::new(x, bottom_y + 3.0, bar_w, 12.0),
                tag.to_string(),
                9.0,
                label_color,
            )
            .with_opacity(0.85),
        );
    }

    let target_lufs = state.target_preset.target_lufs();
    let target_y = bottom_y - lufs_to_norm(target_lufs) * bar_h;
    let lufs_bars_right = start_x + 3.0 * bar_w + 2.0 * gap;
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(start_x - 3.0, target_y),
        end: Vec2::new(lufs_bars_right + 3.0, target_y),
        color: target_line_color,
        width: 2.0,
        opacity: 0.95,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            (lufs_bars_right + 4.0).min(w - 42.0),
            (target_y - 7.0).max(2.0),
            38.0,
            12.0,
        ),
        format!("{target_lufs:.0}"),
        9.0,
        target_line_color,
    ));

    cmds
}

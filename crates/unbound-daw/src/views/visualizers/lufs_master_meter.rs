use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::ThemeKind;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::visualizers::copy::{
    COPY_CLIP_LATCHED, COPY_CLIP_SAFE, COPY_CLIP_WARN, COPY_TARGET_BROADCAST, COPY_TARGET_RELEASE,
    COPY_TARGET_STREAMING,
};
use crate::views::visualizers::telemetry_feed::{
    LOUDNESS_FLOOR_LUFS, LoudnessSnapshot, SPECTRUM_FLOOR_DB, sanitize_db,
};

pub const LOUDNESS_METER_MIN_LUFS: f32 = -60.0;
pub const LOUDNESS_METER_MAX_LUFS: f32 = 0.0;
pub const TRUE_PEAK_WARNING_DBTP: f32 = -1.0;
pub const TRUE_PEAK_CLIP_DBTP: f32 = 0.0;
pub const MAX_LOUDNESS_DRAW_COMMANDS: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LoudnessTargetPreset {
    #[default]
    StreamingMinus14,
    BroadcastMinus23,
    ReleaseMinus9,
}

impl LoudnessTargetPreset {
    pub const ALL: [Self; 3] = [
        Self::StreamingMinus14,
        Self::BroadcastMinus23,
        Self::ReleaseMinus9,
    ];

    pub fn target_lufs(self) -> f32 {
        match self {
            Self::StreamingMinus14 => -14.0,
            Self::BroadcastMinus23 => -23.0,
            Self::ReleaseMinus9 => -9.0,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::StreamingMinus14 => COPY_TARGET_STREAMING,
            Self::BroadcastMinus23 => COPY_TARGET_BROADCAST,
            Self::ReleaseMinus9 => COPY_TARGET_RELEASE,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TruePeakAlarmState {
    Safe,
    NearCeiling,
    ClipLatched,
}

impl TruePeakAlarmState {
    pub fn label(self) -> &'static str {
        match self {
            Self::Safe => COPY_CLIP_SAFE,
            Self::NearCeiling => COPY_CLIP_WARN,
            Self::ClipLatched => COPY_CLIP_LATCHED,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LufsMasterMeterState {
    pub target: LoudnessTargetPreset,
    pub momentary_lufs: f32,
    pub short_term_lufs: f32,
    pub integrated_lufs: f32,
    pub loudness_range_lu: f32,
    pub true_peak_l_dbtp: f32,
    pub true_peak_r_dbtp: f32,
    pub peak_hold_l_dbtp: f32,
    pub peak_hold_r_dbtp: f32,
    pub clip_latched_l: bool,
    pub clip_latched_r: bool,
    pub integrated_reset_count: u64,
}

impl Default for LufsMasterMeterState {
    fn default() -> Self {
        Self {
            target: LoudnessTargetPreset::default(),
            momentary_lufs: LOUDNESS_FLOOR_LUFS,
            short_term_lufs: LOUDNESS_FLOOR_LUFS,
            integrated_lufs: LOUDNESS_FLOOR_LUFS,
            loudness_range_lu: 0.0,
            true_peak_l_dbtp: SPECTRUM_FLOOR_DB,
            true_peak_r_dbtp: SPECTRUM_FLOOR_DB,
            peak_hold_l_dbtp: SPECTRUM_FLOOR_DB,
            peak_hold_r_dbtp: SPECTRUM_FLOOR_DB,
            clip_latched_l: false,
            clip_latched_r: false,
            integrated_reset_count: 0,
        }
    }
}

impl LufsMasterMeterState {
    pub fn ingest(&mut self, snapshot: &LoudnessSnapshot) {
        let clean = snapshot.sanitized();
        self.momentary_lufs = clean.momentary_lufs;
        self.short_term_lufs = clean.short_term_lufs;
        self.integrated_lufs = clean.integrated_lufs;
        self.loudness_range_lu = clean.loudness_range_lu;
        self.true_peak_l_dbtp = clean.true_peak_l_dbtp;
        self.true_peak_r_dbtp = clean.true_peak_r_dbtp;

        self.peak_hold_l_dbtp = sanitize_db(
            self.peak_hold_l_dbtp.max(clean.true_peak_l_dbtp),
            SPECTRUM_FLOOR_DB,
            12.0,
        );
        self.peak_hold_r_dbtp = sanitize_db(
            self.peak_hold_r_dbtp.max(clean.true_peak_r_dbtp),
            SPECTRUM_FLOOR_DB,
            12.0,
        );
        if clean.true_peak_l_dbtp >= TRUE_PEAK_CLIP_DBTP {
            self.clip_latched_l = true;
        }
        if clean.true_peak_r_dbtp >= TRUE_PEAK_CLIP_DBTP {
            self.clip_latched_r = true;
        }
    }

    pub fn reset_integrated_and_clip(&mut self) {
        self.integrated_lufs = LOUDNESS_FLOOR_LUFS;
        self.loudness_range_lu = 0.0;
        self.peak_hold_l_dbtp = self.true_peak_l_dbtp.min(TRUE_PEAK_CLIP_DBTP - 0.1);
        self.peak_hold_r_dbtp = self.true_peak_r_dbtp.min(TRUE_PEAK_CLIP_DBTP - 0.1);
        self.clip_latched_l = false;
        self.clip_latched_r = false;
        self.integrated_reset_count = self.integrated_reset_count.saturating_add(1);
    }

    pub fn alarm_state(&self) -> TruePeakAlarmState {
        if self.clip_latched_l || self.clip_latched_r {
            TruePeakAlarmState::ClipLatched
        } else if self.peak_hold_l_dbtp >= TRUE_PEAK_WARNING_DBTP
            || self.peak_hold_r_dbtp >= TRUE_PEAK_WARNING_DBTP
        {
            TruePeakAlarmState::NearCeiling
        } else {
            TruePeakAlarmState::Safe
        }
    }

    pub fn delta_to_target_lufs(&self) -> f32 {
        if !self.integrated_lufs.is_finite() || self.integrated_lufs <= LOUDNESS_FLOOR_LUFS + 0.1 {
            return 0.0;
        }
        self.integrated_lufs - self.target.target_lufs()
    }
}

pub fn loudness_to_norm(val: f32) -> f32 {
    if !val.is_finite() {
        return 0.0;
    }
    let clamped = val.clamp(LOUDNESS_METER_MIN_LUFS, LOUDNESS_METER_MAX_LUFS);
    ((clamped - LOUDNESS_METER_MIN_LUFS) / (LOUDNESS_METER_MAX_LUFS - LOUDNESS_METER_MIN_LUFS))
        .clamp(0.0, 1.0)
}

use crate::views::render_hidpi_snap::{
    BaselineAligner, HiDpiScaleContext, PixelSnapper, TextAnchorKind,
};
use unbound_ui::theme::Token;

pub fn build_lufs_meter_draw_commands(
    state: &LufsMasterMeterState,
    canvas_w: f32,
    canvas_h: f32,
    theme: ThemeKind,
) -> Vec<Draw2dCommand> {
    build_lufs_meter_draw_commands_scaled(
        state,
        canvas_w,
        canvas_h,
        theme,
        1.0,
        MAX_LOUDNESS_DRAW_COMMANDS,
    )
}

pub fn build_lufs_meter_draw_commands_scaled(
    state: &LufsMasterMeterState,
    canvas_w: f32,
    canvas_h: f32,
    _theme: ThemeKind,
    scale_factor: f32,
    primitive_budget: usize,
) -> Vec<Draw2dCommand> {
    let w = if canvas_w.is_finite() {
        canvas_w.max(120.0)
    } else {
        220.0
    };
    let h = if canvas_h.is_finite() {
        canvas_h.max(120.0)
    } else {
        220.0
    };
    let scale_ctx = HiDpiScaleContext::from_raw_sanitized(scale_factor);
    let snapper = PixelSnapper::new(scale_ctx);
    let aligner = BaselineAligner::new(scale_ctx);
    let budget = primitive_budget.clamp(24, MAX_LOUDNESS_DRAW_COMMANDS);

    let bg = Draw2dColor::Token(Token::SURFACE_SUNKEN);
    let border = Draw2dColor::Token(Token::OUTLINE);
    let track_bg = Draw2dColor::Token(Token::SURFACE);
    let label_color = Draw2dColor::Token(Token::ON_SURFACE_MUTED);
    let target_color = Draw2dColor::Token(Token::WARNING);
    let safe_color = Draw2dColor::Token(Token::SUCCESS);
    let mid_color = Draw2dColor::Token(Token::PRIMARY);
    let clip_color = Draw2dColor::Token(Token::ERROR);

    let pad_left = 30.0_f32;
    let pad_right = 10.0_f32;
    let pad_top = 12.0_f32;
    let pad_bottom = 22.0_f32;
    let plot_h = (h - pad_top - pad_bottom).max(48.0);
    let plot_w = (w - pad_left - pad_right).max(60.0);

    let mut cmds = Vec::with_capacity(budget);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, w, h),
        radii: [6.0; 4],
        fill: bg,
        stroke: border,
        stroke_width: 1.0,
        opacity: 1.0,
    });

    for tick in [0.0_f32, -9.0, -14.0, -23.0, -36.0, -60.0] {
        let norm = loudness_to_norm(tick);
        let y = pad_top + (1.0 - norm) * plot_h;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(pad_left, y),
            end: Vec2::new(w - pad_right, y),
            color: border,
            width: 1.0,
            opacity: 0.65,
        });
        let aligned = aligner.align_text_box(
            Vec2::new(2.0, (y - 6.0).clamp(1.0, h - 14.0)),
            pad_left - 4.0,
            12.0,
            8.5,
            TextAnchorKind::MeterScale,
        );
        cmds.push(Draw2dCommand::text(
            aligned.bounds,
            format!("{:.0}", tick),
            aligned.font_size,
            label_color,
        ));
    }

    let columns: [(&str, f32, Draw2dColor, bool); 5] = [
        ("M", state.momentary_lufs, safe_color, false),
        ("S", state.short_term_lufs, mid_color, false),
        ("I", state.integrated_lufs, target_color, false),
        (
            "L",
            state.true_peak_l_dbtp,
            if state.clip_latched_l {
                clip_color
            } else {
                safe_color
            },
            state.clip_latched_l,
        ),
        (
            "R",
            state.true_peak_r_dbtp,
            if state.clip_latched_r {
                clip_color
            } else {
                safe_color
            },
            state.clip_latched_r,
        ),
    ];

    let gap = 6.0_f32;
    let col_w = ((plot_w - gap * 4.0) / 5.0).max(8.0);
    for (idx, (tag, value, color, clipped)) in columns.iter().enumerate() {
        let x = pad_left + idx as f32 * (col_w + gap);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(x, pad_top, col_w, plot_h),
            radii: [3.0; 4],
            fill: track_bg,
            stroke: border,
            stroke_width: 1.0,
            opacity: 1.0,
        });

        let norm = loudness_to_norm(*value);
        let fill_h = (norm * plot_h).max(0.0);
        if fill_h > 0.5 {
            cmds.push(Draw2dCommand::RoundedRect {
                rect: Rect::new(
                    x + 1.0,
                    pad_top + plot_h - fill_h,
                    (col_w - 2.0).max(2.0),
                    fill_h,
                ),
                radii: [2.0; 4],
                fill: *color,
                stroke: Draw2dColor::Token(Token::NONE),
                stroke_width: 0.0,
                opacity: 0.94,
            });
        }

        if *clipped {
            cmds.push(Draw2dCommand::Rect {
                rect: Rect::new(x, pad_top, col_w, 5.0),
                fill: clip_color,
                stroke: Draw2dColor::Token(Token::NONE),
                stroke_width: 0.0,
                opacity: 1.0,
            });
        }

        let aligned = aligner.align_text_box(
            Vec2::new(x, h - 18.0),
            col_w,
            13.0,
            9.0,
            TextAnchorKind::MeterScale,
        );
        cmds.push(Draw2dCommand::text(
            aligned.bounds,
            *tag,
            aligned.font_size,
            label_color,
        ));
    }

    let target_y = pad_top + (1.0 - loudness_to_norm(state.target.target_lufs())) * plot_h;
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(pad_left - 2.0, target_y),
        end: Vec2::new(w - pad_right + 2.0, target_y),
        color: target_color,
        width: 2.0,
        opacity: 0.95,
    });

    cmds.truncate(budget);
    snapper.snap_draw_commands(&cmds)
}

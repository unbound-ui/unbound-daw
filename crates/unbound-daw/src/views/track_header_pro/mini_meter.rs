use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::bridge::EngineSnapshot;
use crate::views::meters::{
    METER_FLOOR_DBFS, METER_RED_THRESHOLD_DBFS, METER_YELLOW_THRESHOLD_DBFS, StereoMeterHoldState,
    TrackMeterReading, dbfs_segment_token, dbfs_to_meter_norm, linear_to_dbfs,
};

const MUTED_BAR_DARK_RGBA: [u8; 4] = [110, 118, 130, 255];
const MUTED_BAR_LIGHT_RGBA: [u8; 4] = [148, 156, 168, 255];
const MUTED_CLIP_DARK_RGBA: [u8; 4] = [132, 92, 96, 255];
const MUTED_CLIP_LIGHT_RGBA: [u8; 4] = [172, 128, 132, 255];

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct MiniMeterInput {
    pub left_peak_linear: f32,
    pub right_peak_linear: f32,
    pub clipped: bool,
    pub muted: bool,
    pub hold: Option<StereoMeterHoldState>,
}

impl MiniMeterInput {
    pub const fn from_telemetry(
        reading: TrackMeterReading,
        muted: bool,
        hold: Option<StereoMeterHoldState>,
    ) -> Self {
        Self {
            left_peak_linear: reading.peak_l,
            right_peak_linear: reading.peak_r,
            clipped: reading.clipped,
            muted,
            hold,
        }
    }

    pub fn from_engine_snapshot(
        snapshot: &EngineSnapshot,
        muted: bool,
        hold: Option<StereoMeterHoldState>,
    ) -> Self {
        let left_peak = snapshot.meters.left_peak;
        let right_peak = snapshot.meters.right_peak;
        let clipped = linear_to_dbfs(left_peak) >= 0.0 || linear_to_dbfs(right_peak) >= 0.0;
        Self {
            left_peak_linear: left_peak,
            right_peak_linear: right_peak,
            clipped,
            muted,
            hold,
        }
    }

    pub fn sample(&self) -> MiniMeterSample {
        let left_dbfs = linear_to_dbfs(self.left_peak_linear);
        let right_dbfs = linear_to_dbfs(self.right_peak_linear);
        let left_norm = dbfs_to_meter_norm(left_dbfs);
        let right_norm = dbfs_to_meter_norm(right_dbfs);
        let left_hold_norm = self
            .hold
            .filter(|h| h.left.is_active())
            .map(|h| dbfs_to_meter_norm(h.left.hold_dbfs));
        let right_hold_norm = self
            .hold
            .filter(|h| h.right.is_active())
            .map(|h| dbfs_to_meter_norm(h.right.hold_dbfs));
        let left_clipped =
            left_dbfs >= 0.0 || self.clipped || self.hold.is_some_and(|h| h.left.clipped);
        let right_clipped =
            right_dbfs >= 0.0 || self.clipped || self.hold.is_some_and(|h| h.right.clipped);

        MiniMeterSample {
            left_dbfs,
            right_dbfs,
            left_norm,
            right_norm,
            left_hold_norm,
            right_hold_norm,
            left_clipped,
            right_clipped,
            muted: self.muted,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MiniMeterSample {
    pub left_dbfs: f32,
    pub right_dbfs: f32,
    pub left_norm: f32,
    pub right_norm: f32,
    pub left_hold_norm: Option<f32>,
    pub right_hold_norm: Option<f32>,
    pub left_clipped: bool,
    pub right_clipped: bool,
    pub muted: bool,
}

impl MiniMeterSample {
    pub const fn any_clipped(&self) -> bool {
        self.left_clipped || self.right_clipped
    }

    pub fn is_silent(&self) -> bool {
        (!self.left_dbfs.is_finite() || self.left_dbfs <= METER_FLOOR_DBFS)
            && (!self.right_dbfs.is_finite() || self.right_dbfs <= METER_FLOOR_DBFS)
    }
}

pub fn build_mini_meter_commands(
    input: &MiniMeterInput,
    width_px: f32,
    height_px: f32,
    dark: bool,
) -> Vec<Draw2dCommand> {
    let w = width_px.max(12.0);
    let h = height_px.max(24.0);
    let sample = input.sample();
    let mut cmds = Vec::with_capacity(20);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, w, h),
        radii: [3.0; 4],
        fill: Draw2dColor::Token(Token::SURFACE_SUNKEN),
        stroke: Draw2dColor::Token(Token::OUTLINE),
        stroke_width: 0.75,
        opacity: 1.0,
    });

    let pad = 2.0;
    let gap = 2.0;
    let clip_h = 4.0;
    let bar_top = pad + clip_h + 2.0;
    let bar_h = (h - bar_top - pad).max(12.0);
    let ch_w = ((w - pad * 2.0 - gap) * 0.5).max(3.0);
    let left_x = pad;
    let right_x = pad + ch_w + gap;

    let yellow_norm = dbfs_to_meter_norm(METER_YELLOW_THRESHOLD_DBFS);
    let red_norm = dbfs_to_meter_norm(METER_RED_THRESHOLD_DBFS);
    let muted_bar_color = Draw2dColor::Rgba(if dark {
        MUTED_BAR_DARK_RGBA
    } else {
        MUTED_BAR_LIGHT_RGBA
    });
    let muted_clip_color = Draw2dColor::Rgba(if dark {
        MUTED_CLIP_DARK_RGBA
    } else {
        MUTED_CLIP_LIGHT_RGBA
    });

    let channels = [
        (
            left_x,
            sample.left_norm,
            sample.left_hold_norm,
            sample.left_clipped,
            input.hold.map(|h| h.left.hold_dbfs),
        ),
        (
            right_x,
            sample.right_norm,
            sample.right_hold_norm,
            sample.right_clipped,
            input.hold.map(|h| h.right.hold_dbfs),
        ),
    ];

    for (x, norm, hold_norm, clipped, hold_db) in channels {
        let clip_fill = if clipped {
            if sample.muted {
                muted_clip_color
            } else {
                Draw2dColor::Token(Token::ERROR)
            }
        } else {
            Draw2dColor::Token(Token::SURFACE)
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(x, pad, ch_w, clip_h),
            radii: [1.0; 4],
            fill: clip_fill,
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: if clipped { 1.0 } else { 0.7 },
        });

        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(x, bar_top, ch_w, bar_h),
            fill: Draw2dColor::Token(Token::SURFACE),
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: 0.85,
        });

        let segments = [
            (0.0_f32, yellow_norm, Token::SUCCESS),
            (yellow_norm, red_norm, Token::WARNING),
            (red_norm, 1.0_f32, Token::ERROR),
        ];

        for (seg_lo, seg_hi, tone) in segments {
            let active_hi = norm.min(seg_hi);
            if active_hi > seg_lo + 0.002 {
                let y_top = bar_top + bar_h * (1.0 - active_hi);
                let y_bot = bar_top + bar_h * (1.0 - seg_lo);
                let seg_h = (y_bot - y_top).max(1.0);
                cmds.push(Draw2dCommand::Rect {
                    rect: Rect::new(x, y_top, ch_w, seg_h),
                    fill: if sample.muted {
                        muted_bar_color
                    } else {
                        Draw2dColor::Token(tone)
                    },
                    stroke: Draw2dColor::Token(Token::NONE),
                    stroke_width: 0.0,
                    opacity: if sample.muted { 0.45 } else { 0.94 },
                });
            }
        }

        if let Some(h_norm) = hold_norm {
            let hold_y = (bar_top + bar_h * (1.0 - h_norm)).clamp(bar_top, bar_top + bar_h - 1.0);
            let hold_color = if sample.muted {
                muted_bar_color
            } else {
                Draw2dColor::Token(dbfs_segment_token(hold_db.unwrap_or(METER_FLOOR_DBFS)))
            };
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(x, hold_y),
                end: Vec2::new(x + ch_w, hold_y),
                color: hold_color,
                width: 1.5,
                opacity: if sample.muted { 0.55 } else { 1.0 },
            });
        }
    }

    cmds
}

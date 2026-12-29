use std::f32::consts::FRAC_1_SQRT_2;

use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::visualizers::copy::{
    COPY_PHASE_ANTI_WARNING, COPY_PHASE_IN_PHASE, COPY_PHASE_WIDE, format_correlation,
};
use crate::views::visualizers::telemetry_feed::{RealtimeAcousticFrame, SCOPE_SAMPLE_COUNT};

pub const GONIOMETER_TRAIL_FRAMES: usize = 3;
pub const GONIOMETER_POINTS_PER_FRAME: usize = 48;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhaseCorrelationZone {
    InPhase,
    Wide,
    AntiPhaseWarning,
}

impl PhaseCorrelationZone {
    pub const fn label(self) -> &'static str {
        match self {
            Self::InPhase => COPY_PHASE_IN_PHASE,
            Self::Wide => COPY_PHASE_WIDE,
            Self::AntiPhaseWarning => COPY_PHASE_ANTI_WARNING,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct GoniometerState {
    pub trail_points: [[Vec2; GONIOMETER_POINTS_PER_FRAME]; GONIOMETER_TRAIL_FRAMES],
    pub trail_head: usize,
    pub trail_len: usize,
    pub smoothed_correlation: f32,
    pub persistence_enabled: bool,
}

impl Default for GoniometerState {
    fn default() -> Self {
        Self {
            trail_points: [[Vec2::ZERO; GONIOMETER_POINTS_PER_FRAME]; GONIOMETER_TRAIL_FRAMES],
            trail_head: 0,
            trail_len: 0,
            smoothed_correlation: 0.0,
            persistence_enabled: true,
        }
    }
}

impl GoniometerState {
    pub fn ingest_frame(&mut self, frame: &RealtimeAcousticFrame, dt_secs: f32) {
        let mut pts = [Vec2::ZERO; GONIOMETER_POINTS_PER_FRAME];
        for (i, slot) in pts.iter_mut().enumerate() {
            let src = (i * SCOPE_SAMPLE_COUNT) / GONIOMETER_POINTS_PER_FRAME;
            let idx = src.min(SCOPE_SAMPLE_COUNT - 1);
            *slot = stereo_to_ms_point(frame.scope_left[idx], frame.scope_right[idx]);
        }
        self.trail_head = (self.trail_head + 1) % GONIOMETER_TRAIL_FRAMES;
        self.trail_points[self.trail_head] = pts;
        self.trail_len = (self.trail_len + 1).min(GONIOMETER_TRAIL_FRAMES);

        let dt = if dt_secs.is_finite() && dt_secs > 0.0 {
            dt_secs
        } else {
            1.0 / 60.0
        };
        let alpha = 1.0 - (-dt / 0.12).exp();
        let target = if frame.phase_correlation.is_finite() {
            frame.phase_correlation.clamp(-1.0, 1.0)
        } else {
            0.0
        };
        let prev = if self.smoothed_correlation.is_finite() {
            self.smoothed_correlation
        } else {
            0.0
        };
        self.smoothed_correlation = (prev + (target - prev) * alpha).clamp(-1.0, 1.0);
    }

    pub fn correlation_zone(&self) -> PhaseCorrelationZone {
        let c = if self.smoothed_correlation.is_finite() {
            self.smoothed_correlation
        } else {
            0.0
        };
        if c < 0.0 {
            PhaseCorrelationZone::AntiPhaseWarning
        } else if c < 0.35 {
            PhaseCorrelationZone::Wide
        } else {
            PhaseCorrelationZone::InPhase
        }
    }

    pub fn reset(&mut self) {
        self.trail_points = [[Vec2::ZERO; GONIOMETER_POINTS_PER_FRAME]; GONIOMETER_TRAIL_FRAMES];
        self.trail_head = 0;
        self.trail_len = 0;
        self.smoothed_correlation = 0.0;
    }
}

pub fn stereo_to_ms_point(left: f32, right: f32) -> Vec2 {
    let l = if left.is_finite() {
        left.clamp(-1.0, 1.0)
    } else {
        0.0
    };
    let r = if right.is_finite() {
        right.clamp(-1.0, 1.0)
    } else {
        0.0
    };
    let side_x = ((r - l) * FRAC_1_SQRT_2).clamp(-1.0, 1.0);
    let mid_y = ((l + r) * FRAC_1_SQRT_2).clamp(-1.0, 1.0);
    Vec2::new(side_x, mid_y)
}

pub fn build_goniometer_draw_commands(
    state: &GoniometerState,
    canvas_size: Vec2,
    dark: bool,
) -> Vec<Draw2dCommand> {
    let w = canvas_size.x.max(140.0);
    let h = canvas_size.y.max(140.0);

    let bg = if dark {
        Draw2dColor::Rgba([16, 20, 30, 255])
    } else {
        Draw2dColor::Rgba([244, 247, 252, 255])
    };
    let grid = if dark {
        Draw2dColor::Rgba([48, 58, 78, 255])
    } else {
        Draw2dColor::Rgba([202, 212, 226, 255])
    };
    let trace_color = if dark {
        Draw2dColor::Rgba([45, 212, 191, 255])
    } else {
        Draw2dColor::Rgba([13, 148, 136, 255])
    };
    let label_color = Draw2dColor::Token(Token::ON_SURFACE);

    let mut cmds = Vec::with_capacity(190);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, w, h),
        radii: [6.0; 4],
        fill: bg,
        stroke: grid,
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let corr_area_h = 34.0;
    let scope_h = (h - corr_area_h - 14.0).max(76.0);
    let scope_w = (w - 16.0).max(76.0);
    let radius = (scope_w.min(scope_h) * 0.44).max(28.0);
    let cx = w * 0.5;
    let cy = 8.0 + scope_h * 0.5;

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(cx - radius, cy - radius, radius * 2.0, radius * 2.0),
        radii: [radius; 4],
        fill: Draw2dColor::Token(Token::NONE),
        stroke: grid,
        stroke_width: 1.0,
        opacity: 0.78,
    });

    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(cx, cy - radius),
        end: Vec2::new(cx, cy + radius),
        color: grid,
        width: 1.0,
        opacity: 0.85,
    });
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(cx - radius, cy),
        end: Vec2::new(cx + radius, cy),
        color: grid,
        width: 1.0,
        opacity: 0.85,
    });

    let diag = radius * FRAC_1_SQRT_2;
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(cx - diag, cy - diag),
        end: Vec2::new(cx + diag, cy + diag),
        color: grid,
        width: 1.0,
        opacity: 0.65,
    });
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(cx + diag, cy - diag),
        end: Vec2::new(cx - diag, cy + diag),
        color: grid,
        width: 1.0,
        opacity: 0.65,
    });

    cmds.push(
        Draw2dCommand::text(
            Rect::new(cx - 10.0, (cy - radius - 11.0).max(2.0), 22.0, 12.0),
            "+M".to_string(),
            9.0,
            label_color,
        )
        .with_opacity(0.8),
    );
    cmds.push(
        Draw2dCommand::text(
            Rect::new((cx - diag - 12.0).max(4.0), (cy - diag - 6.0).max(2.0), 14.0, 12.0),
            "L".to_string(),
            9.0,
            label_color,
        )
        .with_opacity(0.8),
    );
    cmds.push(
        Draw2dCommand::text(
            Rect::new((cx + diag + 2.0).min(w - 16.0), (cy - diag - 6.0).max(2.0), 14.0, 12.0),
            "R".to_string(),
            9.0,
            label_color,
        )
        .with_opacity(0.8),
    );
    cmds.push(
        Draw2dCommand::text(
            Rect::new((cx + radius + 3.0).min(w - 16.0), cy - 6.0, 14.0, 12.0),
            "S".to_string(),
            9.0,
            label_color,
        )
        .with_opacity(0.8),
    );

    let frames_to_draw = if state.persistence_enabled {
        state.trail_len.min(GONIOMETER_TRAIL_FRAMES)
    } else {
        state.trail_len.min(1)
    };

    for age in (0..frames_to_draw).rev() {
        let idx = (state.trail_head + GONIOMETER_TRAIL_FRAMES - age) % GONIOMETER_TRAIL_FRAMES;
        let pts = &state.trail_points[idx];
        let opacity = match age {
            0 => 0.92_f32,
            1 => 0.42_f32,
            _ => 0.20_f32,
        };
        let width = if age == 0 { 1.5 } else { 1.0 };
        let mut prev_screen: Option<Vec2> = None;
        for pt in pts {
            let sx = cx + pt.x * radius;
            let sy = cy - pt.y * radius;
            let curr = Vec2::new(sx, sy);
            if let Some(p) = prev_screen {
                cmds.push(Draw2dCommand::Line {
                    start: p,
                    end: curr,
                    color: trace_color,
                    width,
                    opacity,
                });
            }
            prev_screen = Some(curr);
        }
    }

    let bar_x = 12.0;
    let bar_w = (w - 24.0).max(80.0);
    let bar_y = h - 24.0;
    let bar_h = 10.0;
    let mid_x = bar_x + bar_w * 0.5;

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(bar_x, bar_y, bar_w, bar_h),
        radii: [4.0; 4],
        fill: Draw2dColor::Token(Token::SURFACE),
        stroke: grid,
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let corr = state.smoothed_correlation.clamp(-1.0, 1.0);
    let fill_color = match state.correlation_zone() {
        PhaseCorrelationZone::InPhase => {
            if dark {
                Draw2dColor::Rgba([34, 211, 238, 235])
            } else {
                Draw2dColor::Rgba([16, 185, 129, 235])
            }
        }
        PhaseCorrelationZone::Wide => {
            if dark {
                Draw2dColor::Rgba([250, 204, 21, 230])
            } else {
                Draw2dColor::Rgba([217, 119, 6, 230])
            }
        }
        PhaseCorrelationZone::AntiPhaseWarning => {
            if dark {
                Draw2dColor::Rgba([248, 113, 113, 245])
            } else {
                Draw2dColor::Rgba([220, 38, 38, 245])
            }
        }
    };

    let cursor_x = mid_x + corr * (bar_w * 0.5);
    let seg_x = mid_x.min(cursor_x);
    let seg_w = (cursor_x - mid_x).abs().max(2.0);
    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(seg_x, bar_y + 1.5, seg_w, bar_h - 3.0),
        fill: fill_color,
        stroke: Draw2dColor::Token(Token::NONE),
        stroke_width: 0.0,
        opacity: 0.92,
    });

    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(mid_x, bar_y - 2.0),
        end: Vec2::new(mid_x, bar_y + bar_h + 2.0),
        color: label_color,
        width: 1.2,
        opacity: 0.85,
    });

    cmds.push(
        Draw2dCommand::text(
            Rect::new(bar_x, bar_y + bar_h + 1.0, 24.0, 12.0),
            "-1".to_string(),
            8.5,
            label_color,
        )
        .with_opacity(0.72),
    );
    cmds.push(
        Draw2dCommand::text(
            Rect::new(mid_x - 20.0, bar_y + bar_h + 1.0, 40.0, 12.0),
            format_correlation(corr),
            8.5,
            label_color,
        )
        .with_opacity(0.9),
    );
    cmds.push(
        Draw2dCommand::text(
            Rect::new(bar_x + bar_w - 18.0, bar_y + bar_h + 1.0, 20.0, 12.0),
            "+1".to_string(),
            8.5,
            label_color,
        )
        .with_opacity(0.72),
    );

    cmds
}

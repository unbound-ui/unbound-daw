use unbound_daw_core::timebase::PPQ;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::piano_roll_expr::state::PianoRollExprState;
use crate::views::piano_roll_expr::types::{
    EXPR_MAX_LANE_HEIGHT_PX, EXPR_MIN_LANE_HEIGHT_PX, ExpressionLaneKind, ExpressionNodeDisplay,
    ScaleGuideConfig,
};
use crate::views::tracks::is_dark_theme;
use crate::views::viewmodel::{
    DEFAULT_PIANO_KEY_WIDTH_PX, MAX_FRAME_PRIMITIVES_BUDGET, PianoRollViewState,
};

pub fn expr_lane_accent_color(lane: ExpressionLaneKind, is_dark: bool) -> Draw2dColor {
    match (lane, is_dark) {
        (ExpressionLaneKind::Velocity, true) => Draw2dColor::Rgba([56, 189, 248, 235]),
        (ExpressionLaneKind::Velocity, false) => Draw2dColor::Rgba([2, 132, 199, 235]),
        (ExpressionLaneKind::ModWheel, true) => Draw2dColor::Rgba([167, 139, 250, 235]),
        (ExpressionLaneKind::ModWheel, false) => Draw2dColor::Rgba([109, 40, 217, 235]),
        (ExpressionLaneKind::Expression, true) => Draw2dColor::Rgba([52, 211, 153, 235]),
        (ExpressionLaneKind::Expression, false) => Draw2dColor::Rgba([5, 150, 105, 235]),
        (ExpressionLaneKind::PitchBend, true) => Draw2dColor::Rgba([251, 191, 36, 235]),
        (ExpressionLaneKind::PitchBend, false) => Draw2dColor::Rgba([217, 119, 6, 235]),
    }
}

pub fn expr_lane_selected_color(is_dark: bool) -> Draw2dColor {
    if is_dark {
        Draw2dColor::Rgba([248, 250, 252, 255])
    } else {
        Draw2dColor::Rgba([15, 23, 42, 255])
    }
}

pub fn expr_scale_highlight_color(is_dark: bool, is_tonic: bool) -> Draw2dColor {
    match (is_dark, is_tonic) {
        (true, true) => Draw2dColor::Rgba([56, 189, 248, 44]),
        (true, false) => Draw2dColor::Rgba([56, 189, 248, 18]),
        (false, true) => Draw2dColor::Rgba([2, 132, 199, 34]),
        (false, false) => Draw2dColor::Rgba([2, 132, 199, 14]),
    }
}

pub fn build_scale_highlight_commands(
    view_state: &PianoRollViewState,
    scale: ScaleGuideConfig,
    grid_x: f32,
    grid_w: f32,
    grid_h: f32,
    is_dark: bool,
) -> Vec<Draw2dCommand> {
    if !scale.highlight_enabled || grid_w <= 1.0 || grid_h <= 1.0 {
        return Vec::new();
    }
    let (low_pitch, high_pitch) = view_state.visible_pitch_range(grid_h);
    let row_h = view_state.row_height_px.max(6.0);
    let mut cmds = Vec::with_capacity(64);

    for pitch in (low_pitch..=high_pitch).rev() {
        if cmds.len() >= 128 {
            break;
        }
        if !scale.kind.is_pitch_in_scale(scale.root_pitch_class, pitch) {
            continue;
        }
        let y = view_state.pitch_to_y(pitch);
        if y + row_h < 0.0 || y > grid_h {
            continue;
        }
        let clipped_y = y.max(0.0);
        let clipped_h = (y + row_h).min(grid_h) - clipped_y;
        if clipped_h <= 0.5 {
            continue;
        }
        let is_tonic = (pitch % 12) == (scale.root_pitch_class % 12);
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(grid_x, clipped_y, (grid_w - 1.0).max(1.0), clipped_h),
            fill: expr_scale_highlight_color(is_dark, is_tonic),
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: 1.0,
        });
    }
    cmds
}

pub fn norm_to_lane_y(norm: f32, top_y: f32, usable_h: f32) -> f32 {
    let clamped = if norm.is_finite() {
        norm.clamp(0.0, 1.0)
    } else {
        0.5
    };
    top_y + usable_h * (1.0 - clamped)
}

pub fn y_to_lane_value(lane: ExpressionLaneKind, y: f32, height: f32) -> i32 {
    let h = height.clamp(EXPR_MIN_LANE_HEIGHT_PX, EXPR_MAX_LANE_HEIGHT_PX);
    let pad = 8.0_f32;
    let usable_h = (h - pad * 2.0).max(12.0);
    let norm = 1.0 - ((y - pad) / usable_h).clamp(0.0, 1.0);
    lane.denormalize(norm)
}

pub fn hit_test_expression_node(
    nodes: &[ExpressionNodeDisplay],
    view_state: &PianoRollViewState,
    canvas_width: f32,
    canvas_height: f32,
    pos: Vec2,
    radius_px: f32,
) -> Option<u64> {
    let w = canvas_width.max(120.0);
    let h = canvas_height.clamp(EXPR_MIN_LANE_HEIGHT_PX, EXPR_MAX_LANE_HEIGHT_PX);
    let key_w = DEFAULT_PIANO_KEY_WIDTH_PX.min(w * 0.25);
    let pad = 8.0_f32;
    let usable_h = (h - pad * 2.0).max(12.0);
    let r2 = radius_px.max(4.0).powi(2);

    let mut best: Option<(f32, u64)> = None;
    for node in nodes {
        let nx = key_w + view_state.tick_to_x(node.tick);
        let ny = norm_to_lane_y(node.normalized, pad, usable_h);
        let dx = pos.x - nx;
        let dy = pos.y - ny;
        let dist2 = dx * dx + dy * dy;
        if dist2 <= r2 && best.is_none_or(|(best_d2, _)| dist2 < best_d2) {
            best = Some((dist2, node.id_raw));
        }
    }
    best.map(|(_, id)| id)
}

#[allow(clippy::too_many_arguments)]
pub fn build_expression_lane_draw_commands(
    state: &PianoRollExprState,
    nodes: &[ExpressionNodeDisplay],
    view_state: &PianoRollViewState,
    playhead_tick: u64,
    clip_start_tick: u64,
    time_sig_numerator: u8,
    canvas_width: f32,
    canvas_height: f32,
) -> Vec<Draw2dCommand> {
    let w = if canvas_width.is_finite() {
        canvas_width.max(160.0)
    } else {
        640.0
    };
    let h = if canvas_height.is_finite() {
        canvas_height.clamp(EXPR_MIN_LANE_HEIGHT_PX, EXPR_MAX_LANE_HEIGHT_PX)
    } else {
        112.0
    };
    let is_dark = is_dark_theme(state.theme);
    let key_w = DEFAULT_PIANO_KEY_WIDTH_PX.min(w * 0.25);
    let grid_x = key_w;
    let grid_w = (w - key_w).max(40.0);
    let pad = 8.0_f32;
    let usable_h = (h - pad * 2.0).max(12.0);
    let bottom_y = pad + usable_h;
    let center_y = pad + usable_h * 0.5;
    let accent = expr_lane_accent_color(state.active_lane, is_dark);
    let selected_stroke = expr_lane_selected_color(is_dark);

    let mut cmds = Vec::with_capacity(192);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, w, h),
        radii: [4.0; 4],
        fill: Draw2dColor::Token(Token::SURFACE_SUNKEN),
        stroke: Draw2dColor::Token(Token::OUTLINE),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(1.0, 1.0, (key_w - 2.0).max(8.0), (h - 2.0).max(8.0)),
        fill: Draw2dColor::Token(Token::SURFACE_RAISED),
        stroke: Draw2dColor::Token(Token::DIVIDER),
        stroke_width: 0.5,
        opacity: 1.0,
    });

    for ratio in [0.25_f32, 0.5_f32, 0.75_f32] {
        let gy = norm_to_lane_y(ratio, pad, usable_h);
        let is_zero_line = state.active_lane.is_bipolar() && (ratio - 0.5).abs() < 0.01;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(grid_x, gy),
            end: Vec2::new(w - 1.0, gy),
            color: if is_zero_line {
                Draw2dColor::Token(Token::OUTLINE_STRONG)
            } else {
                Draw2dColor::Token(Token::GRID)
            },
            width: if is_zero_line { 1.2 } else { 0.6 },
            opacity: if is_zero_line { 0.85 } else { 0.35 },
        });
    }

    let (vis_start, vis_end) = view_state.visible_tick_range(grid_w);
    let q_step = view_state.quantize_grid.ticks().max(1);
    let bar_ticks = PPQ.saturating_mul(u64::from(time_sig_numerator.max(1)));
    let mut tick = (vis_start / q_step) * q_step;
    while tick <= vis_end && cmds.len() < MAX_FRAME_PRIMITIVES_BUDGET - 128 {
        let x = grid_x + view_state.tick_to_x(tick);
        if x >= grid_x && x <= w {
            let is_bar = tick.is_multiple_of(bar_ticks);
            let is_beat = tick.is_multiple_of(PPQ);
            if is_bar || is_beat {
                cmds.push(Draw2dCommand::Line {
                    start: Vec2::new(x, 1.0),
                    end: Vec2::new(x, h - 1.0),
                    color: Draw2dColor::Token(Token::GRID),
                    width: if is_bar { 1.0 } else { 0.6 },
                    opacity: if is_bar { 0.65 } else { 0.32 },
                });
            }
        }
        tick = tick.saturating_add(q_step);
    }

    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(grid_x, 1.0),
        end: Vec2::new(grid_x, h - 1.0),
        color: Draw2dColor::Token(Token::OUTLINE_STRONG),
        width: 1.0,
        opacity: 0.9,
    });

    let mut prev_pt: Option<Vec2> = None;
    for node in nodes {
        if cmds.len() >= MAX_FRAME_PRIMITIVES_BUDGET - 48 {
            break;
        }
        let nx = grid_x + view_state.tick_to_x(node.tick);
        if nx < grid_x - 8.0 || nx > w + 8.0 {
            prev_pt = Some(Vec2::new(
                nx.clamp(grid_x, w),
                norm_to_lane_y(node.normalized, pad, usable_h),
            ));
            continue;
        }
        let ny = norm_to_lane_y(node.normalized, pad, usable_h);
        let clamped_x = nx.clamp(grid_x + 2.0, w - 2.0);

        if state.active_lane == ExpressionLaneKind::Velocity {
            let stem_h = (bottom_y - ny).max(3.0);
            cmds.push(Draw2dCommand::Rect {
                rect: Rect::new(clamped_x - 2.5, ny, 5.0, stem_h),
                fill: accent,
                stroke: if node.selected {
                    selected_stroke
                } else {
                    Draw2dColor::Token(Token::NONE)
                },
                stroke_width: if node.selected { 1.5 } else { 0.0 },
                opacity: if node.selected { 1.0 } else { 0.85 },
            });
        } else {
            let cur_pt = Vec2::new(clamped_x, ny);
            if let Some(prev) = prev_pt {
                cmds.push(Draw2dCommand::Line {
                    start: prev,
                    end: cur_pt,
                    color: accent,
                    width: 2.0,
                    opacity: 0.92,
                });
            }
            let base_y = if state.active_lane.is_bipolar() {
                center_y
            } else {
                bottom_y
            };
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(clamped_x, base_y),
                end: cur_pt,
                color: accent,
                width: 1.2,
                opacity: 0.42,
            });
            let handle_r = if node.selected { 4.5 } else { 3.5 };
            cmds.push(Draw2dCommand::RoundedRect {
                rect: Rect::new(
                    clamped_x - handle_r,
                    ny - handle_r,
                    handle_r * 2.0,
                    handle_r * 2.0,
                ),
                radii: [handle_r; 4],
                fill: if node.selected {
                    selected_stroke
                } else {
                    accent
                },
                stroke: accent,
                stroke_width: 1.2,
                opacity: 1.0,
            });
            prev_pt = Some(cur_pt);
        }
    }

    if let Some(marquee) = state.marquee {
        let mx0 = (grid_x + view_state.tick_to_x(marquee.start_tick.min(marquee.end_tick)))
            .clamp(grid_x, w);
        let mx1 = (grid_x + view_state.tick_to_x(marquee.start_tick.max(marquee.end_tick)))
            .clamp(grid_x, w);
        let my0 = norm_to_lane_y(marquee.max_norm, pad, usable_h);
        let my1 = norm_to_lane_y(marquee.min_norm, pad, usable_h);
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(mx0, my0, (mx1 - mx0).max(2.0), (my1 - my0).max(2.0)),
            fill: Draw2dColor::Token(Token::SELECTION),
            stroke: accent,
            stroke_width: 1.0,
            opacity: 0.28,
        });
    }

    if let Some(draft) = state.ramp_draft {
        let rx0 = (grid_x + view_state.tick_to_x(draft.start_tick)).clamp(grid_x, w);
        let rx1 = (grid_x + view_state.tick_to_x(draft.end_tick)).clamp(grid_x, w);
        let ry0 = norm_to_lane_y(
            state.active_lane.normalize(draft.start_value),
            pad,
            usable_h,
        );
        let ry1 = norm_to_lane_y(state.active_lane.normalize(draft.end_value), pad, usable_h);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(rx0, ry0),
            end: Vec2::new(rx1, ry1),
            color: selected_stroke,
            width: 1.8,
            opacity: 0.9,
        });
    }

    let local_playhead = playhead_tick.saturating_sub(clip_start_tick);
    if local_playhead >= vis_start && local_playhead <= vis_end {
        let px = (grid_x + view_state.tick_to_x(local_playhead)).clamp(grid_x, w - 1.0);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(px, 1.0),
            end: Vec2::new(px, h - 1.0),
            color: Draw2dColor::Token(Token::WARNING),
            width: 2.0,
            opacity: 1.0,
        });
    }

    cmds
}

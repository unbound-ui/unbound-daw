use unbound_daw_core::automation_pro::{ProAutomationPoint, ValueBounds, evaluate_pro_curve};
use unbound_daw_core::timebase::PPQ;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::automation_pro::state::AutomationProWorkbenchState;
use crate::views::tracks::is_dark_theme;
use crate::views::viewmodel::MAX_FRAME_PRIMITIVES_BUDGET;

const CURVE_SUBDIVISIONS: usize = 10;

fn lane_stroke_color(color_index: u8, active: bool, dark: bool) -> Draw2dColor {
    let alpha = if active { 255 } else { 185 };
    match (color_index % 3, dark) {
        (0, true) => Draw2dColor::Rgba([250, 184, 56, alpha]),
        (1, true) => Draw2dColor::Rgba([88, 196, 224, alpha]),
        (_, true) => Draw2dColor::Rgba([164, 132, 246, alpha]),
        (0, false) => Draw2dColor::Rgba([194, 87, 10, alpha]),
        (1, false) => Draw2dColor::Rgba([22, 114, 168, alpha]),
        (_, false) => Draw2dColor::Rgba([108, 62, 196, alpha]),
    }
}

fn tick_to_x(tick: u64, vis_start: u64, vis_end: u64, canvas_w: f32) -> f32 {
    let span = vis_end.saturating_sub(vis_start).max(1) as f64;
    let rel = tick.saturating_sub(vis_start) as f64 / span;
    (rel as f32).clamp(0.0, 1.0) * canvas_w
}

fn value_to_y(value: f64, bounds: ValueBounds, top: f32, height: f32) -> f32 {
    let pad = 6.0_f32.min(height * 0.15);
    let inner_h = (height - pad * 2.0).max(8.0);
    let norm = bounds.normalize(value) as f32;
    top + pad + (1.0 - norm) * inner_h
}

struct CurveDrawContext {
    bounds: ValueBounds,
    vis_start: u64,
    vis_end: u64,
    canvas_w: f32,
    lane_top: f32,
    lane_h: f32,
    color: Draw2dColor,
    width: f32,
    opacity: f32,
}

fn push_curve_polyline(
    cmds: &mut Vec<Draw2dCommand>,
    points: &[ProAutomationPoint],
    ctx: &CurveDrawContext,
) {
    if points.is_empty() || cmds.len() >= MAX_FRAME_PRIMITIVES_BUDGET - 32 {
        return;
    }

    let mut sampled: Vec<Vec2> = Vec::with_capacity(points.len() * 4);
    for pair in points.windows(2) {
        let a = &pair[0];
        let b = &pair[1];
        let dt = b.tick.get().saturating_sub(a.tick.get());
        for step in 0..CURVE_SUBDIVISIONS {
            let progress = step as f64 / CURVE_SUBDIVISIONS as f64;
            let tick = a.tick.get() + (dt as f64 * progress).round() as u64;
            let val = evaluate_pro_curve(a.value, b.value, progress, a.curve);
            sampled.push(Vec2::new(
                tick_to_x(tick, ctx.vis_start, ctx.vis_end, ctx.canvas_w),
                value_to_y(val, ctx.bounds, ctx.lane_top, ctx.lane_h),
            ));
        }
    }
    if let Some(last) = points.last() {
        sampled.push(Vec2::new(
            tick_to_x(last.tick.get(), ctx.vis_start, ctx.vis_end, ctx.canvas_w),
            value_to_y(last.value, ctx.bounds, ctx.lane_top, ctx.lane_h),
        ));
    }

    for seg in sampled.windows(2) {
        if cmds.len() >= MAX_FRAME_PRIMITIVES_BUDGET - 16 {
            break;
        }
        cmds.push(Draw2dCommand::Line {
            start: seg[0],
            end: seg[1],
            color: ctx.color,
            width: ctx.width,
            opacity: ctx.opacity,
        });
    }
}

pub fn build_automation_pro_canvas_commands(
    state: &AutomationProWorkbenchState,
    canvas_w: f32,
    canvas_h: f32,
) -> Vec<Draw2dCommand> {
    let w = canvas_w.max(120.0);
    let h = canvas_h.max(80.0);
    let dark = is_dark_theme(state.theme);

    let bg = if dark {
        Draw2dColor::Rgba([18, 22, 30, 255])
    } else {
        Draw2dColor::Rgba([244, 246, 250, 255])
    };
    let grid_bar = if dark {
        Draw2dColor::Rgba([62, 72, 92, 220])
    } else {
        Draw2dColor::Rgba([186, 194, 210, 220])
    };
    let grid_beat = if dark {
        Draw2dColor::Rgba([38, 44, 58, 180])
    } else {
        Draw2dColor::Rgba([218, 224, 234, 180])
    };
    let lane_divider = if dark {
        Draw2dColor::Rgba([52, 60, 76, 255])
    } else {
        Draw2dColor::Rgba([202, 210, 222, 255])
    };
    let selection_fill = if dark {
        Draw2dColor::Rgba([88, 148, 240, 48])
    } else {
        Draw2dColor::Rgba([42, 108, 220, 38])
    };
    let selection_border = if dark {
        Draw2dColor::Rgba([112, 174, 255, 220])
    } else {
        Draw2dColor::Rgba([32, 92, 198, 220])
    };

    let mut cmds = Vec::with_capacity(256);
    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(0.0, 0.0, w, h),
        fill: bg,
        stroke: lane_divider,
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let vis_start = state.visible_start_tick;
    let vis_end = state.visible_end_tick.max(vis_start + PPQ);
    let ticks_per_bar = state.time_signature.ticks_per_bar().max(PPQ);
    let ticks_per_beat = state.time_signature.ticks_per_beat().max(1);

    let mut tick = vis_start - (vis_start % ticks_per_beat);
    while tick <= vis_end && cmds.len() < MAX_FRAME_PRIMITIVES_BUDGET - 64 {
        let x = tick_to_x(tick, vis_start, vis_end, w);
        let is_bar = tick.is_multiple_of(ticks_per_bar);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(x, 0.0),
            end: Vec2::new(x, h),
            color: if is_bar { grid_bar } else { grid_beat },
            width: if is_bar { 1.4 } else { 0.8 },
            opacity: 1.0,
        });
        tick = tick.saturating_add(ticks_per_beat);
    }

    let sel_x0 = tick_to_x(state.selection_range.start().get(), vis_start, vis_end, w);
    let sel_x1 = tick_to_x(state.selection_range.end().get(), vis_start, vis_end, w);
    if sel_x1 > sel_x0 + 1.0 {
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(sel_x0, 0.0, sel_x1 - sel_x0, h),
            fill: selection_fill,
            stroke: selection_border,
            stroke_width: 0.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(sel_x0, 0.0),
            end: Vec2::new(sel_x0, h),
            color: selection_border,
            width: 1.5,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(sel_x1, 0.0),
            end: Vec2::new(sel_x1, h),
            color: selection_border,
            width: 1.5,
            opacity: 1.0,
        });
    }

    let lanes = state.sublanes.visible_subtracks();
    let lane_count = lanes.len().max(1);
    let lane_h = h / lane_count as f32;

    for (idx, lane) in lanes.iter().enumerate() {
        let lane_top = idx as f32 * lane_h;
        if idx > 0 {
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(0.0, lane_top),
                end: Vec2::new(w, lane_top),
                color: lane_divider,
                width: 1.0,
                opacity: 1.0,
            });
        }

        let is_active = state.sublanes.active_lane_id == Some(lane.lane_id);
        let stroke = lane_stroke_color(lane.color_index, is_active, dark);

        if is_active && let Some(preview) = &state.transform_preview {
            let ghost_ctx = CurveDrawContext {
                bounds: lane.bounds,
                vis_start,
                vis_end,
                canvas_w: w,
                lane_top,
                lane_h,
                color: stroke,
                width: 1.2,
                opacity: 0.35,
            };
            push_curve_polyline(&mut cmds, &preview.original, &ghost_ctx);
            let active_ctx = CurveDrawContext {
                color: selection_border,
                width: 2.4,
                opacity: 1.0,
                ..ghost_ctx
            };
            push_curve_polyline(&mut cmds, &preview.transformed, &active_ctx);
        } else {
            let draw_ctx = CurveDrawContext {
                bounds: lane.bounds,
                vis_start,
                vis_end,
                canvas_w: w,
                lane_top,
                lane_h,
                color: stroke,
                width: if is_active { 2.2 } else { 1.5 },
                opacity: 1.0,
            };
            push_curve_polyline(&mut cmds, &lane.points, &draw_ctx);
        }

        for pt in lane.points.iter().take(64) {
            if cmds.len() >= MAX_FRAME_PRIMITIVES_BUDGET - 8 {
                break;
            }
            let px = tick_to_x(pt.tick.get(), vis_start, vis_end, w);
            let py = value_to_y(pt.value, lane.bounds, lane_top, lane_h);
            let r = if is_active { 3.5 } else { 2.5 };
            cmds.push(Draw2dCommand::Rect {
                rect: Rect::new(px - r, py - r, r * 2.0, r * 2.0),
                fill: stroke,
                stroke,
                stroke_width: 0.0,
                opacity: 1.0,
            });
        }
    }

    cmds
}

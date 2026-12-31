use unbound_daw_core::automation::{AutomationCurve, AutomationLane};
use unbound_daw_core::id::AutomationPointId;
use unbound_daw_core::model::{Project, Track};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::render_culling_lod::{
    AutomationDecimationConfig, AutomationDecimator, AutomationPointInput, ViewportBounds,
};
use crate::views::studio_theme::{DawThemeId, StudioThemeTokens};
use crate::views::timeline::TIMELINE_RULER_HEIGHT_PX;
use crate::views::viewmodel::{
    MAX_FRAME_PRIMITIVES_BUDGET, TimelineViewState, automation_target_track_id,
    automation_value_to_y, evaluate_automation_segment, format_automation_value,
    format_tension_label,
};

pub const AUTOMATION_NODE_RADIUS_PX: f32 = 4.0;
pub const AUTOMATION_NODE_SELECTED_RADIUS_PX: f32 = 5.5;
pub const AUTOMATION_INACTIVE_NODE_RADIUS_PX: f32 = 2.5;
pub const AUTOMATION_TENSION_HANDLE_RADIUS_PX: f32 = 4.5;
pub const AUTOMATION_TENSION_HANDLE_HOVER_RADIUS_PX: f32 = 5.5;
pub const AUTOMATION_TENSION_MIN_SEG_WIDTH_PX: f32 = 28.0;
const EXP_CURVE_SUBDIVISIONS: usize = 8;
const INACTIVE_DASH_PX: f32 = 6.0;
const INACTIVE_GAP_PX: f32 = 4.0;

#[derive(Debug, Clone, Copy)]
pub(crate) struct ResolvedAutoPoint {
    pub id: AutomationPointId,
    pub tick: u64,
    pub value: f64,
    pub curve: AutomationCurve,
    pub is_dragged: bool,
}

fn tokens_for_dark_flag(is_dark: bool) -> &'static StudioThemeTokens {
    StudioThemeTokens::for_theme(if is_dark {
        DawThemeId::Dark
    } else {
        DawThemeId::Light
    })
}

pub fn automation_curve_draw_color_for_tokens(
    is_selected: bool,
    tokens: &StudioThemeTokens,
) -> Draw2dColor {
    if is_selected {
        tokens.waveform.envelope_line.to_draw2d()
    } else {
        tokens.accent.soft.with_alpha(176).to_draw2d()
    }
}

pub fn automation_curve_draw_color_for_theme(
    is_selected: bool,
    theme_id: DawThemeId,
) -> Draw2dColor {
    automation_curve_draw_color_for_tokens(is_selected, StudioThemeTokens::for_theme(theme_id))
}

pub fn automation_curve_draw_color(is_selected: bool, is_dark: bool) -> Draw2dColor {
    automation_curve_draw_color_for_tokens(is_selected, tokens_for_dark_flag(is_dark))
}

pub fn compute_capsule_width_px(label: &str) -> f32 {
    let mut width = 12.0_f32;
    for ch in label.chars() {
        width += if ch.is_ascii() { 6.2 } else { 10.5 };
    }
    width.clamp(48.0, 132.0)
}

pub fn clamp_capsule_rect(
    anchor: Vec2,
    size: Vec2,
    canvas_w: f32,
    canvas_h: f32,
    ruler_h: f32,
) -> Rect {
    let margin = 4.0;
    let w = size.x.min((canvas_w - margin * 2.0).max(24.0));
    let h = size.y.min((canvas_h - ruler_h - margin * 2.0).max(14.0));
    let x = if anchor.x + 8.0 + w + margin <= canvas_w {
        anchor.x + 8.0
    } else {
        (anchor.x - 8.0 - w).clamp(margin, (canvas_w - w - margin).max(margin))
    };
    let min_y = ruler_h + 2.0;
    let max_y = (canvas_h - h - margin).max(min_y);
    let y = if anchor.y - h - 6.0 >= min_y {
        anchor.y - h - 6.0
    } else {
        (anchor.y + 8.0).clamp(min_y, max_y)
    };
    Rect::new(x, y, w, h)
}

pub fn push_dashed_polyline(
    cmds: &mut Vec<Draw2dCommand>,
    points: &[Vec2],
    dash_px: f32,
    gap_px: f32,
    color: Draw2dColor,
    width: f32,
    opacity: f32,
) {
    if points.len() < 2 || dash_px <= 0.5 {
        return;
    }
    let cycle = dash_px + gap_px.max(1.0);
    for pair in points.windows(2) {
        let a = pair[0];
        let b = pair[1];
        let dx = b.x - a.x;
        let dy = b.y - a.y;
        let seg_len = (dx * dx + dy * dy).sqrt();
        if seg_len < 0.5 {
            continue;
        }
        let ux = dx / seg_len;
        let uy = dy / seg_len;
        let mut cursor = 0.0_f32;
        while cursor < seg_len && cmds.len() < MAX_FRAME_PRIMITIVES_BUDGET - 20 {
            let dash_end = (cursor + dash_px).min(seg_len);
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(a.x + ux * cursor, a.y + uy * cursor),
                end: Vec2::new(a.x + ux * dash_end, a.y + uy * dash_end),
                color,
                width,
                opacity,
            });
            cursor += cycle;
        }
    }
}

pub(crate) fn sorted_lane_points(
    lane: &AutomationLane,
    view_state: &TimelineViewState,
) -> Vec<ResolvedAutoPoint> {
    let mut pts: Vec<ResolvedAutoPoint> = lane
        .points
        .values()
        .map(|p| {
            let (tick, value, is_dragged) = match view_state.automation.active_drag {
                Some(drag) if drag.lane_id == lane.id && drag.point_id == p.id => {
                    (drag.preview_tick, drag.preview_value, true)
                }
                _ => (p.tick.get(), p.value.get(), false),
            };
            let curve = match view_state.automation.active_tension_drag {
                Some(td) if td.lane_id == lane.id && td.left_point_id == p.id => td.preview_curve(),
                _ => p.curve,
            };
            ResolvedAutoPoint {
                id: p.id,
                tick,
                value,
                curve,
                is_dragged,
            }
        })
        .collect();
    pts.sort_by_key(|p| (p.tick, p.id.get()));
    pts
}

pub fn build_lane_curve_points(
    lane: &AutomationLane,
    view_state: &TimelineViewState,
    lane_top_y: f32,
    lane_height: f32,
    vis_start: u64,
    vis_end: u64,
    canvas_w: f32,
) -> Vec<Vec2> {
    let pts = sorted_lane_points(lane, view_state);
    build_lane_curve_points_from_sorted(
        lane,
        &pts,
        view_state,
        lane_top_y,
        lane_height,
        vis_start,
        vis_end,
        canvas_w,
    )
}

#[allow(clippy::too_many_arguments)]
fn build_lane_curve_points_from_sorted(
    lane: &AutomationLane,
    pts: &[ResolvedAutoPoint],
    view_state: &TimelineViewState,
    lane_top_y: f32,
    lane_height: f32,
    vis_start: u64,
    vis_end: u64,
    canvas_w: f32,
) -> Vec<Vec2> {
    if pts.is_empty() {
        return Vec::new();
    }

    let first_visible = pts
        .iter()
        .position(|p| p.tick >= vis_start)
        .unwrap_or(pts.len().saturating_sub(1));
    let start_idx = first_visible.saturating_sub(1);

    let last_visible = pts.iter().rposition(|p| p.tick <= vis_end).unwrap_or(0);
    let end_idx = (last_visible + 1).min(pts.len() - 1);

    if start_idx > end_idx {
        return Vec::new();
    }

    let slice = &pts[start_idx..=end_idx];
    let mut polyline = Vec::with_capacity(slice.len() * 4);

    if slice.len() == 1 {
        let y = automation_value_to_y(slice[0].value, &lane.target, lane_top_y, lane_height);
        polyline.push(Vec2::new(5.0, y));
        polyline.push(Vec2::new((canvas_w - 2.0).max(6.0), y));
        return polyline;
    }

    for pair in slice.windows(2) {
        let a = pair[0];
        let b = pair[1];
        let ax = view_state.tick_to_x(a.tick).clamp(1.0, canvas_w - 1.0);
        let ay = automation_value_to_y(a.value, &lane.target, lane_top_y, lane_height);
        let bx = view_state.tick_to_x(b.tick).clamp(1.0, canvas_w - 1.0);
        let by = automation_value_to_y(b.value, &lane.target, lane_top_y, lane_height);

        if polyline.is_empty() {
            polyline.push(Vec2::new(ax, ay));
        }

        match a.curve {
            AutomationCurve::Step => {
                polyline.push(Vec2::new(bx, ay));
                polyline.push(Vec2::new(bx, by));
            }
            AutomationCurve::Linear => {
                polyline.push(Vec2::new(bx, by));
            }
            AutomationCurve::Exponential { .. } => {
                for step in 1..=EXP_CURVE_SUBDIVISIONS {
                    let frac = step as f64 / EXP_CURVE_SUBDIVISIONS as f64;
                    let sample_tick =
                        a.tick + ((b.tick.saturating_sub(a.tick)) as f64 * frac).round() as u64;
                    let sample_val = evaluate_automation_segment(
                        a.tick,
                        a.value,
                        b.tick,
                        b.value,
                        a.curve,
                        sample_tick,
                    );
                    let sx = view_state.tick_to_x(sample_tick).clamp(1.0, canvas_w - 1.0);
                    let sy =
                        automation_value_to_y(sample_val, &lane.target, lane_top_y, lane_height);
                    polyline.push(Vec2::new(sx, sy));
                }
            }
        }
    }

    polyline
}

#[allow(clippy::too_many_arguments)]
pub fn push_automation_overlays(
    cmds: &mut Vec<Draw2dCommand>,
    project: &Project,
    tracks: &[&Track],
    visible_tracks: std::ops::Range<usize>,
    view_state: &TimelineViewState,
    vis_start: u64,
    vis_end: u64,
    canvas_w: f32,
    canvas_h: f32,
) {
    push_automation_overlays_with_theme(
        cmds,
        project,
        tracks,
        visible_tracks,
        view_state,
        vis_start,
        vis_end,
        canvas_w,
        canvas_h,
        true,
    );
}

#[allow(clippy::too_many_arguments)]
pub fn push_automation_overlays_with_theme(
    cmds: &mut Vec<Draw2dCommand>,
    project: &Project,
    tracks: &[&Track],
    visible_tracks: std::ops::Range<usize>,
    view_state: &TimelineViewState,
    vis_start: u64,
    vis_end: u64,
    canvas_w: f32,
    canvas_h: f32,
    is_dark: bool,
) {
    push_automation_overlays_for_tokens(
        cmds,
        project,
        tracks,
        visible_tracks,
        view_state,
        vis_start,
        vis_end,
        canvas_w,
        canvas_h,
        tokens_for_dark_flag(is_dark),
        MAX_FRAME_PRIMITIVES_BUDGET,
    );
}

#[allow(clippy::too_many_arguments)]
pub fn push_automation_overlays_for_theme(
    cmds: &mut Vec<Draw2dCommand>,
    project: &Project,
    tracks: &[&Track],
    visible_tracks: std::ops::Range<usize>,
    view_state: &TimelineViewState,
    vis_start: u64,
    vis_end: u64,
    canvas_w: f32,
    canvas_h: f32,
    theme_id: DawThemeId,
    max_cmds: usize,
) {
    push_automation_overlays_for_tokens(
        cmds,
        project,
        tracks,
        visible_tracks,
        view_state,
        vis_start,
        vis_end,
        canvas_w,
        canvas_h,
        StudioThemeTokens::for_theme(theme_id),
        max_cmds,
    );
}

#[allow(clippy::too_many_arguments)]
pub fn push_automation_overlays_for_tokens(
    cmds: &mut Vec<Draw2dCommand>,
    project: &Project,
    tracks: &[&Track],
    visible_tracks: std::ops::Range<usize>,
    view_state: &TimelineViewState,
    vis_start: u64,
    vis_end: u64,
    canvas_w: f32,
    canvas_h: f32,
    tokens: &StudioThemeTokens,
    max_cmds: usize,
) {
    let budget_cap = max_cmds.min(MAX_FRAME_PRIMITIVES_BUDGET);
    let lane_limit = budget_cap.saturating_sub(24);
    let node_limit = budget_cap.saturating_sub(12);
    for lane in project.automation_lanes.values() {
        if cmds.len() >= lane_limit {
            break;
        }
        if !lane.enabled {
            continue;
        }
        let Some(track_id) = automation_target_track_id(&lane.target) else {
            continue;
        };
        let Some(track_idx) = tracks.iter().position(|t| t.id == track_id) else {
            continue;
        };
        if !visible_tracks.contains(&track_idx) {
            continue;
        }

        let lane_y = TIMELINE_RULER_HEIGHT_PX
            + (track_idx as f32 * view_state.track_height_px - view_state.scroll_y_px);
        let lane_h = view_state.track_height_px;
        if lane_y + lane_h < TIMELINE_RULER_HEIGHT_PX || lane_y > canvas_h {
            continue;
        }

        let is_selected_lane = view_state.automation.selected_lane_id == Some(lane.id);
        let curve_color = automation_curve_draw_color_for_tokens(is_selected_lane, tokens);

        let sorted = sorted_lane_points(lane, view_state);
        let use_decimator = sorted.len() > 64;
        if use_decimator {
            let (min_val, max_val) = crate::views::viewmodel::automation_target_range(&lane.target);
            let span = (max_val - min_val).max(1e-5);
            let inputs: Vec<AutomationPointInput> = sorted
                .iter()
                .map(|pt| AutomationPointInput {
                    tick: pt.tick,
                    value: (((pt.value - min_val) / span).clamp(0.0, 1.0)) as f32,
                })
                .collect();
            let viewport = ViewportBounds::new(
                vis_start,
                canvas_w,
                canvas_h,
                0.0,
                view_state.pixels_per_tick,
            );
            let dec_cfg = AutomationDecimationConfig {
                lane_top_y: lane_y,
                lane_height_px: lane_h,
                dashed: !is_selected_lane,
                dash_length_px: INACTIVE_DASH_PX,
                gap_length_px: INACTIVE_GAP_PX,
                stroke_width: if is_selected_lane { 2.0 } else { 1.25 },
                stroke_token: if is_selected_lane {
                    Token::PRIMARY
                } else {
                    Token::ACCENT
                },
                ..AutomationDecimationConfig::default()
            };
            let result = AutomationDecimator::decimate_sorted(&inputs, &viewport, &dec_cfg);
            cmds.extend(result.commands);
        } else {
            let curve_pts = build_lane_curve_points_from_sorted(
                lane, &sorted, view_state, lane_y, lane_h, vis_start, vis_end, canvas_w,
            );
            if curve_pts.len() >= 2 {
                if is_selected_lane {
                    cmds.push(Draw2dCommand::Polyline {
                        points: curve_pts,
                        color: curve_color,
                        width: 2.0,
                        closed: false,
                        opacity: 0.96,
                    });
                } else {
                    push_dashed_polyline(
                        cmds,
                        &curve_pts,
                        INACTIVE_DASH_PX,
                        INACTIVE_GAP_PX,
                        curve_color,
                        1.25,
                        0.55,
                    );
                }
            }
        }

        if is_selected_lane && !use_decimator {
            push_tension_handles(
                cmds,
                lane,
                &sorted,
                view_state,
                lane_y,
                lane_h,
                vis_start,
                vis_end,
                canvas_w,
                canvas_h,
                curve_color,
                tokens,
                budget_cap,
            );
        }

        let max_node_markers = if use_decimator { 48usize } else { usize::MAX };
        let mut emitted_nodes = 0usize;
        for pt in sorted {
            if cmds.len() >= node_limit || emitted_nodes >= max_node_markers {
                break;
            }
            if pt.tick < vis_start || pt.tick > vis_end {
                continue;
            }
            emitted_nodes += 1;
            let px = view_state.tick_to_x(pt.tick).clamp(4.0, canvas_w - 4.0);
            let py = automation_value_to_y(pt.value, &lane.target, lane_y, lane_h);
            let is_selected_pt =
                is_selected_lane && view_state.automation.selected_point_id == Some(pt.id);
            let is_hovered_pt = view_state.automation.hovered_point == Some((lane.id, pt.id));
            let radius = if !is_selected_lane {
                AUTOMATION_INACTIVE_NODE_RADIUS_PX
            } else if is_selected_pt || pt.is_dragged || is_hovered_pt {
                AUTOMATION_NODE_SELECTED_RADIUS_PX
            } else {
                AUTOMATION_NODE_RADIUS_PX
            };
            cmds.push(Draw2dCommand::Circle {
                center: Vec2::new(px, py),
                radius,
                fill: if pt.is_dragged {
                    curve_color
                } else {
                    tokens.surface.overlay.to_draw2d()
                },
                stroke: curve_color,
                stroke_width: if is_selected_lane { 1.5 } else { 1.0 },
                opacity: if is_selected_lane { 1.0 } else { 0.65 },
            });

            if (pt.is_dragged || is_selected_pt || is_hovered_pt) && cmds.len() + 2 <= budget_cap {
                let label = format_automation_value(&lane.target, pt.value);
                push_value_capsule(cmds, Vec2::new(px, py), &label, canvas_w, canvas_h, tokens);
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn push_tension_handles(
    cmds: &mut Vec<Draw2dCommand>,
    lane: &AutomationLane,
    sorted: &[ResolvedAutoPoint],
    view_state: &TimelineViewState,
    lane_y: f32,
    lane_h: f32,
    vis_start: u64,
    vis_end: u64,
    canvas_w: f32,
    canvas_h: f32,
    curve_color: Draw2dColor,
    tokens: &StudioThemeTokens,
    budget_cap: usize,
) {
    let limit = budget_cap.saturating_sub(16);
    for pair in sorted.windows(2) {
        if cmds.len() >= limit {
            break;
        }
        let a = pair[0];
        let b = pair[1];
        if matches!(a.curve, AutomationCurve::Step) || b.tick <= a.tick {
            continue;
        }
        let mid_tick = a.tick + (b.tick - a.tick) / 2;
        if mid_tick < vis_start || mid_tick > vis_end {
            continue;
        }
        let ax = view_state.tick_to_x(a.tick);
        let bx = view_state.tick_to_x(b.tick);
        if (bx - ax).abs() < AUTOMATION_TENSION_MIN_SEG_WIDTH_PX {
            continue;
        }
        let mx = ((ax + bx) * 0.5).clamp(6.0, canvas_w - 6.0);
        let mid_val =
            evaluate_automation_segment(a.tick, a.value, b.tick, b.value, a.curve, mid_tick);
        let my = automation_value_to_y(mid_val, &lane.target, lane_y, lane_h);

        let is_dragged = view_state
            .automation
            .active_tension_drag
            .is_some_and(|td| td.lane_id == lane.id && td.left_point_id == a.id);
        let is_hovered = view_state.automation.hovered_tension_segment == Some((lane.id, a.id));
        let r = if is_dragged || is_hovered {
            AUTOMATION_TENSION_HANDLE_HOVER_RADIUS_PX
        } else {
            AUTOMATION_TENSION_HANDLE_RADIUS_PX
        };

        let diamond = vec![
            Vec2::new(mx, my - r),
            Vec2::new(mx + r, my),
            Vec2::new(mx, my + r),
            Vec2::new(mx - r, my),
        ];
        cmds.push(Draw2dCommand::Polyline {
            points: diamond,
            color: curve_color,
            width: if is_dragged || is_hovered { 1.8 } else { 1.3 },
            closed: true,
            opacity: 0.96,
        });
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(mx, my),
            radius: (r * 0.45).max(1.5),
            fill: if is_dragged {
                curve_color
            } else {
                tokens.surface.overlay.to_draw2d()
            },
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: 0.95,
        });

        if (is_dragged || is_hovered) && cmds.len() + 2 <= budget_cap {
            let tension = match a.curve {
                AutomationCurve::Exponential { tension } => tension.get(),
                AutomationCurve::Linear | AutomationCurve::Step => 0.0,
            };
            let label = format_tension_label(tension);
            push_value_capsule(cmds, Vec2::new(mx, my), &label, canvas_w, canvas_h, tokens);
        }
    }
}

fn push_value_capsule(
    cmds: &mut Vec<Draw2dCommand>,
    anchor: Vec2,
    label: &str,
    canvas_w: f32,
    canvas_h: f32,
    tokens: &StudioThemeTokens,
) {
    let cap_w = compute_capsule_width_px(label);
    let cap_h = 16.0;
    let rect = clamp_capsule_rect(
        anchor,
        Vec2::new(cap_w, cap_h),
        canvas_w,
        canvas_h,
        TIMELINE_RULER_HEIGHT_PX,
    );
    let (fill, stroke, text_col) = (
        tokens.surface.overlay.with_alpha(244).to_draw2d(),
        tokens.border.strong.to_draw2d(),
        tokens.text.primary.to_draw2d(),
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [4.0; 4],
        fill,
        stroke,
        stroke_width: 0.9,
        opacity: 0.96,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 4.0,
            rect.origin.y + 1.0,
            (rect.width() - 8.0).max(16.0),
            14.0,
        ),
        label.to_string(),
        10.0,
        text_col,
    ));
}

use unbound_daw_core::automation::{AutomationCurve, AutomationLane};
use unbound_daw_core::id::AutomationPointId;
use unbound_daw_core::model::{Project, Track};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::timeline::TIMELINE_RULER_HEIGHT_PX;
use crate::views::viewmodel::{
    MAX_FRAME_PRIMITIVES_BUDGET, TimelineViewState, automation_target_track_id,
    automation_value_to_y, evaluate_automation_segment, format_automation_value,
};

pub const AUTOMATION_NODE_RADIUS_PX: f32 = 4.0;
pub const AUTOMATION_NODE_SELECTED_RADIUS_PX: f32 = 5.5;
const EXP_CURVE_SUBDIVISIONS: usize = 8;

#[derive(Debug, Clone, Copy)]
pub(crate) struct ResolvedAutoPoint {
    pub id: AutomationPointId,
    pub tick: u64,
    pub value: f64,
    pub curve: AutomationCurve,
    pub is_dragged: bool,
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
            ResolvedAutoPoint {
                id: p.id,
                tick,
                value,
                curve: p.curve,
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
    for lane in project.automation_lanes.values() {
        if cmds.len() >= MAX_FRAME_PRIMITIVES_BUDGET - 24 {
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
        let curve_color = if is_selected_lane {
            Draw2dColor::Token(Token::WARNING)
        } else {
            Draw2dColor::Token(Token::ACCENT)
        };

        let curve_pts = build_lane_curve_points(
            lane, view_state, lane_y, lane_h, vis_start, vis_end, canvas_w,
        );
        if curve_pts.len() >= 2 {
            cmds.push(Draw2dCommand::Polyline {
                points: curve_pts,
                color: curve_color,
                width: if is_selected_lane { 2.0 } else { 1.5 },
                closed: false,
                opacity: 0.92,
            });
        }

        let sorted = sorted_lane_points(lane, view_state);
        for pt in sorted {
            if cmds.len() >= MAX_FRAME_PRIMITIVES_BUDGET - 12 {
                break;
            }
            if pt.tick < vis_start || pt.tick > vis_end {
                continue;
            }
            let px = view_state.tick_to_x(pt.tick).clamp(4.0, canvas_w - 4.0);
            let py = automation_value_to_y(pt.value, &lane.target, lane_y, lane_h);
            let is_selected_pt =
                is_selected_lane && view_state.automation.selected_point_id == Some(pt.id);
            let radius = if is_selected_pt || pt.is_dragged {
                AUTOMATION_NODE_SELECTED_RADIUS_PX
            } else {
                AUTOMATION_NODE_RADIUS_PX
            };
            cmds.push(Draw2dCommand::Circle {
                center: Vec2::new(px, py),
                radius,
                fill: if pt.is_dragged {
                    Draw2dColor::Token(Token::WARNING)
                } else {
                    Draw2dColor::Token(Token::ON_PRIMARY)
                },
                stroke: curve_color,
                stroke_width: 1.5,
                opacity: 1.0,
            });

            if pt.is_dragged || is_selected_pt {
                let label = format_automation_value(&lane.target, pt.value);
                let tx = (px + 8.0).min((canvas_w - 64.0).max(4.0));
                let ty = (py - 16.0).max(TIMELINE_RULER_HEIGHT_PX + 2.0);
                cmds.push(Draw2dCommand::RoundedRect {
                    rect: Rect::new(tx - 2.0, ty - 1.0, 60.0, 15.0),
                    radii: [3.0; 4],
                    fill: Draw2dColor::Token(Token::SURFACE_RAISED),
                    stroke: Draw2dColor::Token(Token::OUTLINE_STRONG),
                    stroke_width: 0.75,
                    opacity: 0.94,
                });
                cmds.push(Draw2dCommand::text(
                    Rect::new(tx + 2.0, ty, 56.0, 14.0),
                    label,
                    10.0,
                    Draw2dColor::Token(Token::ON_SURFACE),
                ));
            }
        }
    }
}

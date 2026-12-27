use unbound_daw_core::automation::AutomationCurve;
use unbound_daw_core::id::{AudioClipId, AutomationLaneId, AutomationPointId, ClipId, TrackId};
use unbound_daw_core::model::Project;

use crate::views::timeline::automation::{AUTOMATION_TENSION_MIN_SEG_WIDTH_PX, sorted_lane_points};
use crate::views::timeline::{
    CLIP_RESIZE_HANDLE_PX, LOOP_BRACE_HANDLE_PX, TIMELINE_LOOP_LANE_HEIGHT_PX,
    TIMELINE_RULER_HEIGHT_PX,
};
use crate::views::viewmodel::{
    ClipDragMode, LoopBraceDragMode, TimelineViewState, automation_target_track_id,
    automation_value_to_y, evaluate_automation_segment, y_to_automation_value,
};

pub const AUTOMATION_HIT_RADIUS_PX: f32 = 8.0;
pub const AUTOMATION_TENSION_HIT_RADIUS_PX: f32 = 9.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AutomationHit {
    Point {
        lane_id: AutomationLaneId,
        point_id: AutomationPointId,
    },
    TensionHandle {
        lane_id: AutomationLaneId,
        left_point_id: AutomationPointId,
        right_point_id: AutomationPointId,
        current_tension: f64,
    },
    Segment {
        lane_id: AutomationLaneId,
        tick: u64,
        value: f64,
    },
}

pub fn hit_test_loop_brace(
    project: &Project,
    view_state: &TimelineViewState,
    pointer_x: f32,
    pointer_y: f32,
) -> Option<LoopBraceDragMode> {
    if !(0.0..=TIMELINE_LOOP_LANE_HEIGHT_PX).contains(&pointer_y) {
        return None;
    }
    let (ls, le) = view_state
        .loop_drag_preview
        .map(|p| (p.start_tick, p.end_tick))
        .or_else(|| {
            project
                .loop_region
                .map(|r| (r.start().get(), r.end().get()))
        })?;
    let x0 = view_state.tick_to_x(ls);
    let x1 = view_state.tick_to_x(le);
    if pointer_x < x0 - 2.0 || pointer_x > x1 + 2.0 {
        return None;
    }
    if (x1 - x0) >= LOOP_BRACE_HANDLE_PX * 3.0 {
        if pointer_x - x0 <= LOOP_BRACE_HANDLE_PX {
            Some(LoopBraceDragMode::ResizeLeft)
        } else if x1 - pointer_x <= LOOP_BRACE_HANDLE_PX {
            Some(LoopBraceDragMode::ResizeRight)
        } else {
            Some(LoopBraceDragMode::Move)
        }
    } else {
        Some(LoopBraceDragMode::Move)
    }
}

pub fn hit_test_timeline_clip(
    project: &Project,
    view_state: &TimelineViewState,
    pointer_x: f32,
    pointer_y: f32,
) -> Option<(TrackId, ClipId, ClipDragMode)> {
    if pointer_y < TIMELINE_RULER_HEIGHT_PX {
        return None;
    }
    let track_idx = ((pointer_y - TIMELINE_RULER_HEIGHT_PX + view_state.scroll_y_px)
        / view_state.track_height_px)
        .floor();
    if track_idx < 0.0 {
        return None;
    }
    let track = project.tracks.values().nth(track_idx as usize)?;
    for clip in track.clips.values() {
        let x0 = view_state.tick_to_x(clip.start.get());
        let x1 = view_state.tick_to_x(clip.start.get().saturating_add(clip.duration.get()));
        if pointer_x >= x0 && pointer_x <= x1 {
            let mode = if (x1 - x0) >= CLIP_RESIZE_HANDLE_PX * 3.0 {
                if pointer_x - x0 <= CLIP_RESIZE_HANDLE_PX {
                    ClipDragMode::ResizeLeft
                } else if x1 - pointer_x <= CLIP_RESIZE_HANDLE_PX {
                    ClipDragMode::ResizeRight
                } else {
                    ClipDragMode::Move
                }
            } else {
                ClipDragMode::Move
            };
            return Some((track.id, clip.id, mode));
        }
    }
    None
}

pub fn hit_test_timeline_audio_clip(
    project: &Project,
    view_state: &TimelineViewState,
    pointer_x: f32,
    pointer_y: f32,
) -> Option<(TrackId, AudioClipId, ClipDragMode)> {
    if pointer_y < TIMELINE_RULER_HEIGHT_PX {
        return None;
    }
    let track_idx = ((pointer_y - TIMELINE_RULER_HEIGHT_PX + view_state.scroll_y_px)
        / view_state.track_height_px)
        .floor();
    if track_idx < 0.0 {
        return None;
    }
    let track = project.tracks.values().nth(track_idx as usize)?;
    for clip in track.audio_clips.values() {
        let x0 = view_state.tick_to_x(clip.start.get());
        let x1 = view_state.tick_to_x(clip.start.get().saturating_add(clip.duration.get()));
        if pointer_x >= x0 && pointer_x <= x1 {
            let mode = if (x1 - x0) >= CLIP_RESIZE_HANDLE_PX * 3.0 {
                if pointer_x - x0 <= CLIP_RESIZE_HANDLE_PX {
                    ClipDragMode::ResizeLeft
                } else if x1 - pointer_x <= CLIP_RESIZE_HANDLE_PX {
                    ClipDragMode::ResizeRight
                } else {
                    ClipDragMode::Move
                }
            } else {
                ClipDragMode::Move
            };
            return Some((track.id, clip.id, mode));
        }
    }
    None
}

pub fn hit_test_automation_point(
    project: &Project,
    view_state: &TimelineViewState,
    pointer_x: f32,
    pointer_y: f32,
) -> Option<(AutomationLaneId, AutomationPointId)> {
    if !view_state.automation.visible || pointer_y < TIMELINE_RULER_HEIGHT_PX {
        return None;
    }
    let track_idx = ((pointer_y - TIMELINE_RULER_HEIGHT_PX + view_state.scroll_y_px)
        / view_state.track_height_px)
        .floor();
    if track_idx < 0.0 {
        return None;
    }
    let track = project.tracks.values().nth(track_idx as usize)?;
    let lane_y = TIMELINE_RULER_HEIGHT_PX
        + (track_idx * view_state.track_height_px - view_state.scroll_y_px);
    let lane_h = view_state.track_height_px;
    let max_dist_sq = AUTOMATION_HIT_RADIUS_PX * AUTOMATION_HIT_RADIUS_PX;

    let mut best: Option<(f32, AutomationLaneId, AutomationPointId)> = None;
    for lane in project.automation_lanes.values() {
        if !lane.enabled || automation_target_track_id(&lane.target) != Some(track.id) {
            continue;
        }
        for pt in sorted_lane_points(lane, view_state) {
            let px = view_state.tick_to_x(pt.tick);
            let py = automation_value_to_y(pt.value, &lane.target, lane_y, lane_h);
            let dx = pointer_x - px;
            let dy = pointer_y - py;
            let dist_sq = dx * dx + dy * dy;
            if dist_sq <= max_dist_sq && best.is_none_or(|(d, _, _)| dist_sq < d) {
                best = Some((dist_sq, lane.id, pt.id));
            }
        }
    }
    best.map(|(_, lid, pid)| (lid, pid))
}

pub fn hit_test_automation_tension_handle(
    project: &Project,
    view_state: &TimelineViewState,
    pointer_x: f32,
    pointer_y: f32,
) -> Option<AutomationHit> {
    if !view_state.automation.visible || pointer_y < TIMELINE_RULER_HEIGHT_PX {
        return None;
    }
    let selected_lane_id = view_state.automation.selected_lane_id?;
    let lane = project.automation_lanes.get(&selected_lane_id)?;
    if !lane.enabled {
        return None;
    }
    let track_idx = ((pointer_y - TIMELINE_RULER_HEIGHT_PX + view_state.scroll_y_px)
        / view_state.track_height_px)
        .floor();
    if track_idx < 0.0 {
        return None;
    }
    let track = project.tracks.values().nth(track_idx as usize)?;
    if automation_target_track_id(&lane.target) != Some(track.id) {
        return None;
    }
    let lane_y = TIMELINE_RULER_HEIGHT_PX
        + (track_idx * view_state.track_height_px - view_state.scroll_y_px);
    let lane_h = view_state.track_height_px;
    let max_dist_sq = AUTOMATION_TENSION_HIT_RADIUS_PX * AUTOMATION_TENSION_HIT_RADIUS_PX;

    let sorted = sorted_lane_points(lane, view_state);
    let mut best: Option<(f32, AutomationHit)> = None;
    for pair in sorted.windows(2) {
        let a = pair[0];
        let b = pair[1];
        if matches!(a.curve, AutomationCurve::Step) || b.tick <= a.tick {
            continue;
        }
        let ax = view_state.tick_to_x(a.tick);
        let bx = view_state.tick_to_x(b.tick);
        if (bx - ax).abs() < AUTOMATION_TENSION_MIN_SEG_WIDTH_PX {
            continue;
        }
        let mx = (ax + bx) * 0.5;
        let mid_tick = a.tick + (b.tick - a.tick) / 2;
        let mid_val =
            evaluate_automation_segment(a.tick, a.value, b.tick, b.value, a.curve, mid_tick);
        let my = automation_value_to_y(mid_val, &lane.target, lane_y, lane_h);
        let dx = pointer_x - mx;
        let dy = pointer_y - my;
        let dist_sq = dx * dx + dy * dy;
        if dist_sq <= max_dist_sq && best.is_none_or(|(d, _)| dist_sq < d) {
            let current_tension = match a.curve {
                AutomationCurve::Exponential { tension } => tension.get(),
                AutomationCurve::Linear | AutomationCurve::Step => 0.0,
            };
            best = Some((
                dist_sq,
                AutomationHit::TensionHandle {
                    lane_id: lane.id,
                    left_point_id: a.id,
                    right_point_id: b.id,
                    current_tension,
                },
            ));
        }
    }
    best.map(|(_, hit)| hit)
}

pub fn hit_test_automation_segment(
    project: &Project,
    view_state: &TimelineViewState,
    pointer_x: f32,
    pointer_y: f32,
) -> Option<AutomationHit> {
    if let Some((lane_id, point_id)) =
        hit_test_automation_point(project, view_state, pointer_x, pointer_y)
    {
        return Some(AutomationHit::Point { lane_id, point_id });
    }
    if !view_state.automation.visible || pointer_y < TIMELINE_RULER_HEIGHT_PX {
        return None;
    }
    let track_idx = ((pointer_y - TIMELINE_RULER_HEIGHT_PX + view_state.scroll_y_px)
        / view_state.track_height_px)
        .floor();
    if track_idx < 0.0 {
        return None;
    }
    let track = project.tracks.values().nth(track_idx as usize)?;
    let lane_y = TIMELINE_RULER_HEIGHT_PX
        + (track_idx * view_state.track_height_px - view_state.scroll_y_px);
    let lane_h = view_state.track_height_px;
    let raw_tick = view_state.x_to_tick(pointer_x);
    let snapped_tick = view_state.snap_tick(raw_tick);

    for lane in project.automation_lanes.values() {
        if !lane.enabled || automation_target_track_id(&lane.target) != Some(track.id) {
            continue;
        }
        let pts = sorted_lane_points(lane, view_state);
        if pts.is_empty() {
            let val = y_to_automation_value(pointer_y, &lane.target, lane_y, lane_h);
            return Some(AutomationHit::Segment {
                lane_id: lane.id,
                tick: snapped_tick,
                value: val,
            });
        }
        let curve_val = if pts.len() == 1 || raw_tick <= pts[0].tick {
            pts[0].value
        } else if raw_tick >= pts[pts.len() - 1].tick {
            pts[pts.len() - 1].value
        } else {
            let mut eval = pts[0].value;
            for pair in pts.windows(2) {
                if raw_tick >= pair[0].tick && raw_tick <= pair[1].tick {
                    eval = evaluate_automation_segment(
                        pair[0].tick,
                        pair[0].value,
                        pair[1].tick,
                        pair[1].value,
                        pair[0].curve,
                        raw_tick,
                    );
                    break;
                }
            }
            eval
        };
        let curve_y = automation_value_to_y(curve_val, &lane.target, lane_y, lane_h);
        if (pointer_y - curve_y).abs() <= AUTOMATION_HIT_RADIUS_PX {
            let val = y_to_automation_value(pointer_y, &lane.target, lane_y, lane_h);
            return Some(AutomationHit::Segment {
                lane_id: lane.id,
                tick: snapped_tick,
                value: val,
            });
        }
    }
    None
}

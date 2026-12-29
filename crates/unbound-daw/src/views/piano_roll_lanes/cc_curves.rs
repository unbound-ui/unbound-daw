use std::collections::{BTreeMap, BTreeSet};

use unbound_daw_core::automation::{
    AutomationCurve, AutomationLane, AutomationPoint, AutomationTarget, MAX_AUTOMATION_TENSION,
    MIN_AUTOMATION_TENSION,
};
use unbound_daw_core::bus::{BusError, Command, CommitOutcome, TransactionBus};
use unbound_daw_core::id::{AutomationLaneId, AutomationPointId, ClipId, TrackId};
use unbound_daw_core::model::{MidiClip, Project};
use unbound_daw_core::patch::{FiniteF64, NodeRegistry};
use unbound_daw_core::timebase::{PPQ, Tick};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::piano_roll_lanes::copy::{
    COPY_SUSTAIN_PRESSED, COPY_SUSTAIN_RELEASED, format_pitch_semitone_tick,
};
use crate::views::piano_roll_lanes::lane_stack::{
    channel_accent_color, channel_fill_color, channel_selected_color, pitch_bend_negative_color,
    sustain_pressed_band_color,
};
use crate::views::piano_roll_lanes::state::{
    ActiveTensionDrag, ExprLaneChannel, LANE_MAX_HEIGHT_PX, LANE_MIN_HEIGHT_PX, LaneMarqueeDraft,
    PITCH_BEND_DEFAULT, SUSTAIN_PEDAL_THRESHOLD,
};
use crate::views::piano_roll_lanes::velocity_ramp::{dispatch_lane_commands, next_tx_id};
use crate::views::viewmodel::{MAX_FRAME_PRIMITIVES_BUDGET, PianoRollViewState};

const FIELD_LANE_CLIP_ID: &str = "pr_lanes_clip_id";
const FIELD_LANE_CHANNEL_TAG: &str = "pr_lanes_channel";
const CC_PAD_PX: f32 = 8.0;
const CURVE_SEGMENT_STEPS: usize = 12;
const TENSION_HANDLE_MIN_SEG_PX: f32 = 22.0;
const AREA_FILL_MAX_STRIPS: usize = 48;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CcCurvePointDisplay {
    pub point_id: AutomationPointId,
    pub tick: u64,
    pub value: i32,
    pub normalized: f32,
    pub tension: f32,
    pub selected: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CcHitTarget {
    Node(AutomationPointId),
    TensionHandle {
        left_point_id: AutomationPointId,
        right_point_id: AutomationPointId,
    },
}

fn active_clip(project: &Project, track_id: TrackId, clip_id: ClipId) -> Option<&MidiClip> {
    project.tracks.get(&track_id)?.clips.get(&clip_id)
}

fn lane_matches_channel(
    lane: &AutomationLane,
    track_id: TrackId,
    clip_id: ClipId,
    channel: ExprLaneChannel,
) -> bool {
    let Some(tag) = channel.storage_tag() else {
        return false;
    };
    lane.target == (AutomationTarget::TrackPan { track_id })
        && lane
            .extra_fields
            .get(FIELD_LANE_CLIP_ID)
            .and_then(serde_json::Value::as_u64)
            == Some(clip_id.get())
        && lane
            .extra_fields
            .get(FIELD_LANE_CHANNEL_TAG)
            .and_then(serde_json::Value::as_str)
            == Some(tag)
}

pub fn find_channel_lane(
    project: &Project,
    track_id: TrackId,
    clip_id: ClipId,
    channel: ExprLaneChannel,
) -> Option<&AutomationLane> {
    project
        .automation_lanes
        .values()
        .find(|lane| lane_matches_channel(lane, track_id, clip_id, channel))
}

fn ensure_channel_lane_id(
    project: &Project,
    track_id: TrackId,
    clip_id: ClipId,
    channel: ExprLaneChannel,
    commands: &mut Vec<Command>,
    alloc_offset: &mut u64,
) -> Option<AutomationLaneId> {
    if let Some(existing) = find_channel_lane(project, track_id, clip_id, channel) {
        return Some(existing.id);
    }
    let tag = channel.storage_tag()?;
    let lane_id = AutomationLaneId::new(next_tx_id(project, *alloc_offset));
    *alloc_offset += 1;
    let mut extra_fields = BTreeMap::new();
    extra_fields.insert(
        FIELD_LANE_CLIP_ID.to_string(),
        serde_json::Value::from(clip_id.get()),
    );
    extra_fields.insert(
        FIELD_LANE_CHANNEL_TAG.to_string(),
        serde_json::Value::from(tag),
    );
    commands.push(Command::UpsertAutomationLane {
        lane: AutomationLane {
            id: lane_id,
            target: AutomationTarget::TrackPan { track_id },
            enabled: false,
            points: BTreeMap::new(),
            extra_fields,
        },
    });
    Some(lane_id)
}

fn curve_from_tension(tension: f32) -> AutomationCurve {
    let clamped = if tension.is_finite() {
        f64::from(tension).clamp(MIN_AUTOMATION_TENSION, MAX_AUTOMATION_TENSION)
    } else {
        0.0
    };
    if clamped.abs() < 0.005 {
        AutomationCurve::Linear
    } else {
        let finite = FiniteF64::new(clamped).unwrap_or(FiniteF64::ZERO);
        AutomationCurve::Exponential { tension: finite }
    }
}

fn tension_of_curve(curve: AutomationCurve) -> f32 {
    match curve {
        AutomationCurve::Exponential { tension } => (tension.get() as f32)
            .clamp(MIN_AUTOMATION_TENSION as f32, MAX_AUTOMATION_TENSION as f32),
        AutomationCurve::Linear | AutomationCurve::Step => 0.0,
    }
}

fn make_cc_point(
    id: AutomationPointId,
    tick: u64,
    channel: ExprLaneChannel,
    value: i32,
    tension: f32,
) -> AutomationPoint {
    let finite = FiniteF64::new(channel.value_to_bus_f64(value)).unwrap_or(FiniteF64::ZERO);
    AutomationPoint {
        id,
        tick: Tick::new(tick),
        value: finite,
        curve: curve_from_tension(tension),
        extra_fields: BTreeMap::new(),
    }
}

pub fn cc_norm_to_y(norm: f32, top_y: f32, usable_h: f32) -> f32 {
    let clamped = if norm.is_finite() {
        norm.clamp(0.0, 1.0)
    } else {
        0.5
    };
    top_y + usable_h * (1.0 - clamped)
}

pub fn y_to_cc_value(channel: ExprLaneChannel, y: f32, canvas_height: f32) -> i32 {
    let h = canvas_height.clamp(LANE_MIN_HEIGHT_PX, LANE_MAX_HEIGHT_PX);
    let usable_h = (h - CC_PAD_PX * 2.0).max(12.0);
    let norm = 1.0 - ((y - CC_PAD_PX) / usable_h).clamp(0.0, 1.0);
    channel.denormalize(norm)
}

pub fn evaluate_tension_segment(v0: f32, v1: f32, tension: f32, u: f32) -> f32 {
    let t = if u.is_finite() {
        u.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let k = if tension.is_finite() {
        tension.clamp(-1.0, 1.0)
    } else {
        0.0
    };
    let shaped = if k.abs() < 1e-4 {
        t
    } else if k > 0.0 {
        let exp = 1.0 + k * 3.0;
        1.0 - (1.0 - t).powf(exp)
    } else {
        let exp = 1.0 + (-k) * 3.0;
        t.powf(exp)
    };
    v0 + (v1 - v0) * shaped
}

pub fn tension_from_drag_y(
    v0_norm: f32,
    v1_norm: f32,
    mid_y: f32,
    top_y: f32,
    usable_h: f32,
) -> f32 {
    let target_norm = 1.0 - ((mid_y - top_y) / usable_h.max(1.0)).clamp(0.0, 1.0);
    let delta = v1_norm - v0_norm;
    if delta.abs() < 0.02 {
        let linear_mid = (v0_norm + v1_norm) * 0.5;
        return ((target_norm - linear_mid) * 2.0).clamp(-1.0, 1.0);
    }
    let frac = ((target_norm - v0_norm) / delta).clamp(0.06, 0.94);
    let raw = if frac >= 0.5 {
        let exp = (1.0 - frac).log2().abs();
        (exp - 1.0) / 3.0
    } else {
        let exp = frac.log2().abs();
        -((exp - 1.0) / 3.0)
    };
    raw.clamp(-1.0, 1.0)
}

fn perpendicular_distance_sq(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let dx = b.x - a.x;
    let dy = b.y - a.y;
    let len_sq = dx * dx + dy * dy;
    if len_sq <= f32::EPSILON {
        let px = p.x - a.x;
        let py = p.y - a.y;
        return px * px + py * py;
    }
    let t = (((p.x - a.x) * dx + (p.y - a.y) * dy) / len_sq).clamp(0.0, 1.0);
    let proj_x = a.x + t * dx;
    let proj_y = a.y + t * dy;
    let ex = p.x - proj_x;
    let ey = p.y - proj_y;
    ex * ex + ey * ey
}

fn rdp_recursive(pts: &[Vec2], start: usize, end: usize, eps_sq: f32, keep: &mut [bool]) {
    if end <= start + 1 {
        return;
    }
    let a = pts[start];
    let b = pts[end];
    let mut max_dist_sq = -1.0_f32;
    let mut max_idx = start;
    for (idx, &p) in pts.iter().enumerate().take(end).skip(start + 1) {
        let d2 = perpendicular_distance_sq(p, a, b);
        if d2 > max_dist_sq {
            max_dist_sq = d2;
            max_idx = idx;
        }
    }
    if max_dist_sq > eps_sq && max_idx > start && max_idx < end {
        keep[max_idx] = true;
        rdp_recursive(pts, start, max_idx, eps_sq, keep);
        rdp_recursive(pts, max_idx, end, eps_sq, keep);
    }
}

pub fn simplify_freehand_points(
    samples: &[(u64, i32)],
    channel: ExprLaneChannel,
    epsilon_norm: f32,
) -> Vec<(u64, i32)> {
    if samples.is_empty() {
        return Vec::new();
    }
    let mut dedup: BTreeMap<u64, i32> = BTreeMap::new();
    for &(tick, val) in samples {
        dedup.insert(tick, val.clamp(channel.min_value(), channel.max_value()));
    }
    let ordered: Vec<(u64, i32)> = dedup.into_iter().collect();
    if ordered.len() <= 2 {
        return ordered;
    }
    let first_tick = ordered[0].0;
    let last_tick = ordered[ordered.len() - 1].0;
    let span = last_tick.saturating_sub(first_tick).max(1) as f32;
    let norm_pts: Vec<Vec2> = ordered
        .iter()
        .map(|&(t, v)| {
            Vec2::new(
                t.saturating_sub(first_tick) as f32 / span,
                channel.normalize(v),
            )
        })
        .collect();
    let eps = if epsilon_norm.is_finite() {
        epsilon_norm.clamp(0.001, 0.25)
    } else {
        0.015
    };
    let mut keep = vec![false; ordered.len()];
    keep[0] = true;
    keep[ordered.len() - 1] = true;
    rdp_recursive(&norm_pts, 0, ordered.len() - 1, eps * eps, &mut keep);
    ordered
        .into_iter()
        .enumerate()
        .filter_map(|(i, item)| if keep[i] { Some(item) } else { None })
        .collect()
}

pub fn collect_cc_curve_points(
    project: &Project,
    track_id: TrackId,
    clip: Option<&MidiClip>,
    channel: ExprLaneChannel,
    selected_points: &BTreeSet<AutomationPointId>,
    active_tension_drag: Option<ActiveTensionDrag>,
) -> Vec<CcCurvePointDisplay> {
    let Some(clip) = clip else {
        return Vec::new();
    };
    if channel == ExprLaneChannel::Velocity {
        return Vec::new();
    }
    let Some(lane) = find_channel_lane(project, track_id, clip.id, channel) else {
        return Vec::new();
    };
    let mut pts: Vec<CcCurvePointDisplay> = lane
        .points
        .values()
        .map(|pt| {
            let value = channel.bus_f64_to_value(pt.value.get());
            let mut tension = tension_of_curve(pt.curve);
            if let Some(drag) = active_tension_drag
                && drag.channel == channel
                && drag.left_point_id == pt.id
            {
                tension = drag.tension.clamp(-1.0, 1.0);
            }
            CcCurvePointDisplay {
                point_id: pt.id,
                tick: pt.tick.get(),
                value,
                normalized: channel.normalize(value),
                tension,
                selected: selected_points.contains(&pt.id),
            }
        })
        .collect();
    pts.sort_by_key(|p| (p.tick, p.point_id.get()));
    pts
}

pub fn sample_cc_curve_polyline(
    points: &[CcCurvePointDisplay],
    view_state: &PianoRollViewState,
    canvas_width: f32,
    canvas_height: f32,
) -> Vec<Vec2> {
    if points.is_empty() {
        return Vec::new();
    }
    let w = canvas_width.max(120.0);
    let h = canvas_height.clamp(LANE_MIN_HEIGHT_PX, LANE_MAX_HEIGHT_PX);
    let usable_h = (h - CC_PAD_PX * 2.0).max(12.0);

    if points.len() == 1 {
        let p = points[0];
        let x = view_state.tick_to_x(p.tick).clamp(1.0, w - 1.0);
        let y = cc_norm_to_y(p.normalized, CC_PAD_PX, usable_h);
        return vec![Vec2::new(x, y)];
    }

    let mut out = Vec::with_capacity(points.len() * CURVE_SEGMENT_STEPS);
    for (seg_idx, pair) in points.windows(2).enumerate() {
        let a = pair[0];
        let b = pair[1];
        let ax = view_state.tick_to_x(a.tick);
        let bx = view_state.tick_to_x(b.tick);
        if bx < -16.0 && ax < -16.0 {
            continue;
        }
        if ax > w + 16.0 && bx > w + 16.0 {
            break;
        }
        let steps = if a.tension.abs() < 0.005 {
            1
        } else {
            CURVE_SEGMENT_STEPS
        };
        let start_step = usize::from(seg_idx > 0 && !out.is_empty());
        for s in start_step..=steps {
            let u = s as f32 / steps as f32;
            let x = (ax + (bx - ax) * u).clamp(1.0, w - 1.0);
            let norm = evaluate_tension_segment(a.normalized, b.normalized, a.tension, u);
            let y = cc_norm_to_y(norm, CC_PAD_PX, usable_h);
            out.push(Vec2::new(x, y));
        }
    }
    out
}

pub fn hit_test_cc_curve(
    points: &[CcCurvePointDisplay],
    view_state: &PianoRollViewState,
    canvas_width: f32,
    canvas_height: f32,
    pos: Vec2,
    node_radius_px: f32,
    handle_radius_px: f32,
) -> Option<CcHitTarget> {
    let w = canvas_width.max(120.0);
    let h = canvas_height.clamp(LANE_MIN_HEIGHT_PX, LANE_MAX_HEIGHT_PX);
    let usable_h = (h - CC_PAD_PX * 2.0).max(12.0);
    let nr2 = node_radius_px.max(5.0).powi(2);

    let mut best_node: Option<(f32, AutomationPointId)> = None;
    for pt in points {
        let px = view_state.tick_to_x(pt.tick).clamp(1.0, w - 1.0);
        let py = cc_norm_to_y(pt.normalized, CC_PAD_PX, usable_h);
        let dx = pos.x - px;
        let dy = pos.y - py;
        let d2 = dx * dx + dy * dy;
        if d2 <= nr2 && best_node.is_none_or(|(best_d2, _)| d2 < best_d2) {
            best_node = Some((d2, pt.point_id));
        }
    }
    if let Some((_, id)) = best_node {
        return Some(CcHitTarget::Node(id));
    }

    let hr2 = handle_radius_px.max(6.0).powi(2);
    let mut best_handle: Option<(f32, AutomationPointId, AutomationPointId)> = None;
    for pair in points.windows(2) {
        let a = pair[0];
        let b = pair[1];
        let ax = view_state.tick_to_x(a.tick);
        let bx = view_state.tick_to_x(b.tick);
        if (bx - ax).abs() < TENSION_HANDLE_MIN_SEG_PX {
            continue;
        }
        let mx = ((ax + bx) * 0.5).clamp(4.0, w - 4.0);
        let mid_norm = evaluate_tension_segment(a.normalized, b.normalized, a.tension, 0.5);
        let my = cc_norm_to_y(mid_norm, CC_PAD_PX, usable_h);
        let dx = pos.x - mx;
        let dy = pos.y - my;
        let d2 = dx * dx + dy * dy;
        if d2 <= hr2 && best_handle.is_none_or(|(best_d2, _, _)| d2 < best_d2) {
            best_handle = Some((d2, a.point_id, b.point_id));
        }
    }
    best_handle.map(|(_, left, right)| CcHitTarget::TensionHandle {
        left_point_id: left,
        right_point_id: right,
    })
}

#[allow(clippy::too_many_arguments)]
pub fn build_cc_curve_draw_commands(
    channel: ExprLaneChannel,
    points: &[CcCurvePointDisplay],
    marquee: Option<LaneMarqueeDraft>,
    active_tension_drag: Option<ActiveTensionDrag>,
    pitch_bend_range_semitones: u8,
    view_state: &PianoRollViewState,
    playhead_tick: u64,
    clip_start_tick: u64,
    time_sig_numerator: u8,
    canvas_width: f32,
    canvas_height: f32,
    is_dark: bool,
) -> Vec<Draw2dCommand> {
    let w = if canvas_width.is_finite() {
        canvas_width.max(120.0)
    } else {
        640.0
    };
    let h = if canvas_height.is_finite() {
        canvas_height.clamp(LANE_MIN_HEIGHT_PX, LANE_MAX_HEIGHT_PX)
    } else {
        104.0
    };
    let usable_h = (h - CC_PAD_PX * 2.0).max(12.0);
    let bottom_y = CC_PAD_PX + usable_h;
    let center_y = CC_PAD_PX + usable_h * 0.5;
    let accent = channel_accent_color(channel, is_dark);
    let pos_fill = channel_fill_color(channel, is_dark);
    let neg_fill = pitch_bend_negative_color(is_dark);
    let selected_color = channel_selected_color(is_dark);

    let mut cmds = Vec::with_capacity(224);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, w, h),
        radii: [4.0; 4],
        fill: Draw2dColor::Token(Token::SURFACE_SUNKEN),
        stroke: Draw2dColor::Token(Token::OUTLINE),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    if channel == ExprLaneChannel::SustainCc64 {
        let thresh_norm = channel.normalize(SUSTAIN_PEDAL_THRESHOLD);
        let thresh_y = cc_norm_to_y(thresh_norm, CC_PAD_PX, usable_h);
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(
                1.0,
                CC_PAD_PX,
                (w - 2.0).max(8.0),
                (thresh_y - CC_PAD_PX).max(2.0),
            ),
            fill: sustain_pressed_band_color(is_dark),
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: 0.16,
        });
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(1.0, thresh_y),
            end: Vec2::new(w - 1.0, thresh_y),
            color: accent,
            width: 1.1,
            opacity: 0.72,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(4.0, CC_PAD_PX + 1.0, 36.0, 12.0),
            COPY_SUSTAIN_PRESSED,
            9.0,
            Draw2dColor::Token(Token::ON_SURFACE),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(4.0, (bottom_y - 12.0).max(CC_PAD_PX), 36.0, 12.0),
            COPY_SUSTAIN_RELEASED,
            9.0,
            Draw2dColor::Token(Token::ON_SURFACE),
        ));
    } else if channel == ExprLaneChannel::PitchBend {
        let range = i32::from(pitch_bend_range_semitones.clamp(1, 24));
        for (ratio, semitones) in [(1.0_f32, range), (0.5_f32, 0), (0.0_f32, -range)] {
            let gy = cc_norm_to_y(ratio, CC_PAD_PX, usable_h);
            let is_zero = semitones == 0;
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(1.0, gy),
                end: Vec2::new(w - 1.0, gy),
                color: if is_zero {
                    Draw2dColor::Token(Token::OUTLINE_STRONG)
                } else {
                    Draw2dColor::Token(Token::GRID)
                },
                width: if is_zero { 1.3 } else { 0.6 },
                opacity: if is_zero { 0.9 } else { 0.38 },
            });
            cmds.push(Draw2dCommand::text(
                Rect::new(4.0, (gy - 6.0).clamp(2.0, h - 13.0), 28.0, 12.0),
                format_pitch_semitone_tick(semitones),
                9.0,
                Draw2dColor::Token(Token::ON_SURFACE),
            ));
        }
    } else {
        for ratio in [0.25_f32, 0.5_f32, 0.75_f32] {
            let gy = cc_norm_to_y(ratio, CC_PAD_PX, usable_h);
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(1.0, gy),
                end: Vec2::new(w - 1.0, gy),
                color: Draw2dColor::Token(Token::GRID),
                width: 0.6,
                opacity: 0.35,
            });
        }
    }

    let (vis_start, vis_end) = view_state.visible_tick_range(w);
    let q_step = view_state.quantize_grid.ticks().max(1);
    let bar_ticks = PPQ.saturating_mul(u64::from(time_sig_numerator.max(1)));
    let mut tick = (vis_start / q_step) * q_step;
    while tick <= vis_end && cmds.len() < MAX_FRAME_PRIMITIVES_BUDGET - 150 {
        let x = view_state.tick_to_x(tick);
        if x >= 1.0 && x <= w - 1.0 {
            let is_bar = tick.is_multiple_of(bar_ticks);
            let is_beat = tick.is_multiple_of(PPQ);
            if is_bar || is_beat {
                cmds.push(Draw2dCommand::Line {
                    start: Vec2::new(x, 1.0),
                    end: Vec2::new(x, h - 1.0),
                    color: Draw2dColor::Token(Token::GRID),
                    width: if is_bar { 1.0 } else { 0.6 },
                    opacity: if is_bar { 0.58 } else { 0.28 },
                });
            }
        }
        tick = tick.saturating_add(q_step);
    }

    let polyline = sample_cc_curve_polyline(points, view_state, w, h);
    if polyline.len() >= 2 {
        let base_y = if channel.is_bipolar() {
            center_y
        } else {
            bottom_y
        };
        let stride = (polyline.len() / AREA_FILL_MAX_STRIPS).max(1);
        for seg in polyline.chunks(stride) {
            if cmds.len() >= MAX_FRAME_PRIMITIVES_BUDGET - 72 {
                break;
            }
            if seg.len() < 2 {
                continue;
            }
            let x0 = seg[0].x;
            let x1 = seg[seg.len() - 1].x;
            let avg_y = (seg[0].y + seg[seg.len() - 1].y) * 0.5;
            let strip_w = (x1 - x0).max(1.5);
            let (top, height, fill_col, opacity) = if channel == ExprLaneChannel::PitchBend {
                if avg_y <= base_y {
                    (avg_y, (base_y - avg_y).max(1.0), pos_fill, 0.28)
                } else {
                    (base_y, (avg_y - base_y).max(1.0), neg_fill, 0.28)
                }
            } else if channel == ExprLaneChannel::SustainCc64 {
                let thresh_y = cc_norm_to_y(
                    channel.normalize(SUSTAIN_PEDAL_THRESHOLD),
                    CC_PAD_PX,
                    usable_h,
                );
                let pressed = avg_y <= thresh_y;
                (
                    avg_y,
                    (base_y - avg_y).max(1.0),
                    if pressed {
                        sustain_pressed_band_color(is_dark)
                    } else {
                        pos_fill
                    },
                    if pressed { 0.4 } else { 0.18 },
                )
            } else {
                (avg_y, (base_y - avg_y).max(1.0), pos_fill, 0.24)
            };
            cmds.push(Draw2dCommand::Rect {
                rect: Rect::new(x0, top, strip_w, height),
                fill: fill_col,
                stroke: Draw2dColor::Token(Token::NONE),
                stroke_width: 0.0,
                opacity,
            });
        }

        cmds.push(Draw2dCommand::Polyline {
            points: polyline,
            color: accent,
            width: 2.0,
            closed: false,
            opacity: 0.96,
        });
    }

    for pair in points.windows(2) {
        if cmds.len() >= MAX_FRAME_PRIMITIVES_BUDGET - 40 {
            break;
        }
        let a = pair[0];
        let b = pair[1];
        let ax = view_state.tick_to_x(a.tick);
        let bx = view_state.tick_to_x(b.tick);
        if (bx - ax).abs() < TENSION_HANDLE_MIN_SEG_PX || bx < 0.0 || ax > w {
            continue;
        }
        let mx = ((ax + bx) * 0.5).clamp(4.0, w - 4.0);
        let mid_norm = evaluate_tension_segment(a.normalized, b.normalized, a.tension, 0.5);
        let my = cc_norm_to_y(mid_norm, CC_PAD_PX, usable_h);
        let is_dragged = active_tension_drag
            .is_some_and(|td| td.channel == channel && td.left_point_id == a.point_id);
        let r = if is_dragged { 4.8 } else { 3.5 };
        cmds.push(Draw2dCommand::Polyline {
            points: vec![
                Vec2::new(mx, my - r),
                Vec2::new(mx + r, my),
                Vec2::new(mx, my + r),
                Vec2::new(mx - r, my),
            ],
            color: if is_dragged { selected_color } else { accent },
            width: if is_dragged { 1.6 } else { 1.2 },
            closed: true,
            opacity: 0.94,
        });
    }

    for pt in points {
        if cmds.len() >= MAX_FRAME_PRIMITIVES_BUDGET - 16 {
            break;
        }
        let px = view_state.tick_to_x(pt.tick);
        if px < -6.0 || px > w + 6.0 {
            continue;
        }
        let cx = px.clamp(3.0, w - 3.0);
        let cy = cc_norm_to_y(pt.normalized, CC_PAD_PX, usable_h);
        let r = if pt.selected { 4.5 } else { 3.5 };
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(cx, cy),
            radius: r,
            fill: if pt.selected { selected_color } else { accent },
            stroke: accent,
            stroke_width: 1.3,
            opacity: 1.0,
        });
    }

    if let Some(m) = marquee
        && m.channel == channel
    {
        let mx0 = view_state
            .tick_to_x(m.start_tick.min(m.end_tick))
            .clamp(1.0, w - 1.0);
        let mx1 = view_state
            .tick_to_x(m.start_tick.max(m.end_tick))
            .clamp(1.0, w - 1.0);
        let my0 = cc_norm_to_y(m.max_norm, CC_PAD_PX, usable_h);
        let my1 = cc_norm_to_y(m.min_norm, CC_PAD_PX, usable_h);
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(mx0, my0, (mx1 - mx0).max(2.0), (my1 - my0).max(2.0)),
            fill: Draw2dColor::Token(Token::SELECTION),
            stroke: accent,
            stroke_width: 1.0,
            opacity: 0.28,
        });
    }

    let local_playhead = playhead_tick.saturating_sub(clip_start_tick);
    if local_playhead >= vis_start && local_playhead <= vis_end {
        let px = view_state.tick_to_x(local_playhead).clamp(1.0, w - 1.0);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(px, 1.0),
            end: Vec2::new(px, h - 1.0),
            color: Draw2dColor::Token(Token::WARNING),
            width: 1.8,
            opacity: 1.0,
        });
    }

    cmds
}

#[allow(clippy::too_many_arguments)]
pub fn commit_cc_point(
    bus: &mut TransactionBus,
    registry: &dyn NodeRegistry,
    track_id: TrackId,
    clip_id: ClipId,
    channel: ExprLaneChannel,
    tick: u64,
    value: i32,
    tension: f32,
) -> Result<Option<CommitOutcome>, BusError> {
    if channel == ExprLaneChannel::Velocity {
        return Ok(None);
    }
    let project = bus.snapshot();
    let Some(clip) = active_clip(&project, track_id, clip_id) else {
        return Ok(None);
    };
    let clamped_tick = tick.min(clip.duration.get());
    let clamped_val = value.clamp(channel.min_value(), channel.max_value());

    let mut commands = Vec::new();
    let mut alloc_offset = 10_u64;
    let Some(lane_id) = ensure_channel_lane_id(
        &project,
        track_id,
        clip_id,
        channel,
        &mut commands,
        &mut alloc_offset,
    ) else {
        return Ok(None);
    };
    let point_id = find_channel_lane(&project, track_id, clip_id, channel)
        .and_then(|l| {
            l.points
                .values()
                .find(|p| p.tick.get() == clamped_tick)
                .map(|p| p.id)
        })
        .unwrap_or_else(|| AutomationPointId::new(next_tx_id(&project, alloc_offset)));
    commands.push(Command::UpsertAutomationPoint {
        lane_id,
        point: make_cc_point(point_id, clamped_tick, channel, clamped_val, tension),
    });
    dispatch_lane_commands(bus, registry, "绘制表达曲线节点", commands)
}

#[allow(clippy::too_many_arguments)]
pub fn commit_freehand_cc_stroke(
    bus: &mut TransactionBus,
    registry: &dyn NodeRegistry,
    track_id: TrackId,
    clip_id: ClipId,
    channel: ExprLaneChannel,
    samples: &[(u64, i32)],
    epsilon_norm: f32,
) -> Result<Option<CommitOutcome>, BusError> {
    if channel == ExprLaneChannel::Velocity || samples.is_empty() {
        return Ok(None);
    }
    let project = bus.snapshot();
    let Some(clip) = active_clip(&project, track_id, clip_id) else {
        return Ok(None);
    };
    let clip_dur = clip.duration.get();
    let clamped_samples: Vec<(u64, i32)> = samples
        .iter()
        .map(|&(t, v)| {
            (
                t.min(clip_dur),
                v.clamp(channel.min_value(), channel.max_value()),
            )
        })
        .collect();
    let simplified = simplify_freehand_points(&clamped_samples, channel, epsilon_norm);
    if simplified.is_empty() {
        return Ok(None);
    }
    let lo_t = simplified[0].0;
    let hi_t = simplified[simplified.len() - 1].0;

    let mut commands = Vec::new();
    let mut alloc_offset = 10_u64;
    let existing = find_channel_lane(&project, track_id, clip_id, channel);
    let Some(lane_id) = ensure_channel_lane_id(
        &project,
        track_id,
        clip_id,
        channel,
        &mut commands,
        &mut alloc_offset,
    ) else {
        return Ok(None);
    };

    if let Some(lane) = existing {
        for (&pt_id, pt) in &lane.points {
            let t = pt.tick.get();
            if t >= lo_t && t <= hi_t {
                commands.push(Command::RemoveAutomationPoint {
                    lane_id,
                    point_id: pt_id,
                });
            }
        }
    }

    for (t, v) in simplified {
        let pt_id = AutomationPointId::new(next_tx_id(&project, alloc_offset));
        alloc_offset += 1;
        commands.push(Command::UpsertAutomationPoint {
            lane_id,
            point: make_cc_point(pt_id, t, channel, v, 0.0),
        });
    }

    dispatch_lane_commands(bus, registry, "连续绘制平滑表达曲线", commands)
}

#[allow(clippy::too_many_arguments)]
pub fn commit_segment_tension(
    bus: &mut TransactionBus,
    registry: &dyn NodeRegistry,
    track_id: TrackId,
    clip_id: ClipId,
    channel: ExprLaneChannel,
    left_point_id: AutomationPointId,
    tension: f32,
) -> Result<Option<CommitOutcome>, BusError> {
    if channel == ExprLaneChannel::Velocity {
        return Ok(None);
    }
    let project = bus.snapshot();
    let Some(lane) = find_channel_lane(&project, track_id, clip_id, channel) else {
        return Ok(None);
    };
    let Some(existing_pt) = lane.points.get(&left_point_id) else {
        return Ok(None);
    };
    let next_curve = curve_from_tension(tension);
    if existing_pt.curve == next_curve {
        return Ok(None);
    }
    let mut updated = existing_pt.clone();
    updated.curve = next_curve;
    dispatch_lane_commands(
        bus,
        registry,
        "调整表达曲线张力",
        vec![Command::UpsertAutomationPoint {
            lane_id: lane.id,
            point: updated,
        }],
    )
}

pub fn commit_erase_cc_points_in_range(
    bus: &mut TransactionBus,
    registry: &dyn NodeRegistry,
    track_id: TrackId,
    clip_id: ClipId,
    channel: ExprLaneChannel,
    start_tick: u64,
    end_tick: u64,
) -> Result<Option<CommitOutcome>, BusError> {
    if channel == ExprLaneChannel::Velocity {
        return Ok(None);
    }
    let project = bus.snapshot();
    let Some(lane) = find_channel_lane(&project, track_id, clip_id, channel) else {
        return Ok(None);
    };
    let lo_t = start_tick.min(end_tick);
    let hi_t = start_tick.max(end_tick);
    let commands: Vec<Command> = lane
        .points
        .values()
        .filter(|pt| {
            let t = pt.tick.get();
            t >= lo_t && t <= hi_t
        })
        .map(|pt| Command::RemoveAutomationPoint {
            lane_id: lane.id,
            point_id: pt.id,
        })
        .collect();
    dispatch_lane_commands(bus, registry, "擦除表达曲线节点", commands)
}

#[allow(clippy::too_many_arguments)]
pub fn commit_scale_cc_values(
    bus: &mut TransactionBus,
    registry: &dyn NodeRegistry,
    track_id: TrackId,
    clip_id: ClipId,
    channel: ExprLaneChannel,
    selected_points: &BTreeSet<AutomationPointId>,
    factor: f32,
) -> Result<Option<CommitOutcome>, BusError> {
    if channel == ExprLaneChannel::Velocity || !factor.is_finite() || factor <= 0.0 {
        return Ok(None);
    }
    let project = bus.snapshot();
    let Some(lane) = find_channel_lane(&project, track_id, clip_id, channel) else {
        return Ok(None);
    };
    let mut commands = Vec::new();
    for (&pt_id, pt) in &lane.points {
        if !selected_points.is_empty() && !selected_points.contains(&pt_id) {
            continue;
        }
        let cur = channel.bus_f64_to_value(pt.value.get());
        let scaled = ((cur as f32) * factor)
            .round()
            .clamp(channel.min_value() as f32, channel.max_value() as f32)
            as i32;
        if scaled != cur {
            let tension = tension_of_curve(pt.curve);
            commands.push(Command::UpsertAutomationPoint {
                lane_id: lane.id,
                point: make_cc_point(pt_id, pt.tick.get(), channel, scaled, tension),
            });
        }
    }
    dispatch_lane_commands(bus, registry, "缩放表达曲线数值", commands)
}

pub fn commit_zero_pitch_bend(
    bus: &mut TransactionBus,
    registry: &dyn NodeRegistry,
    track_id: TrackId,
    clip_id: ClipId,
) -> Result<Option<CommitOutcome>, BusError> {
    let project = bus.snapshot();
    let Some(clip) = active_clip(&project, track_id, clip_id) else {
        return Ok(None);
    };
    let mut commands = Vec::new();
    let mut alloc_offset = 10_u64;
    let existing = find_channel_lane(&project, track_id, clip_id, ExprLaneChannel::PitchBend);
    let Some(lane_id) = ensure_channel_lane_id(
        &project,
        track_id,
        clip_id,
        ExprLaneChannel::PitchBend,
        &mut commands,
        &mut alloc_offset,
    ) else {
        return Ok(None);
    };

    if let Some(lane) = existing {
        for &pt_id in lane.points.keys() {
            commands.push(Command::RemoveAutomationPoint {
                lane_id,
                point_id: pt_id,
            });
        }
    }
    let p0 = AutomationPointId::new(next_tx_id(&project, alloc_offset));
    alloc_offset += 1;
    commands.push(Command::UpsertAutomationPoint {
        lane_id,
        point: make_cc_point(p0, 0, ExprLaneChannel::PitchBend, PITCH_BEND_DEFAULT, 0.0),
    });
    if clip.duration.get() > 0 {
        let p1 = AutomationPointId::new(next_tx_id(&project, alloc_offset));
        commands.push(Command::UpsertAutomationPoint {
            lane_id,
            point: make_cc_point(
                p1,
                clip.duration.get(),
                ExprLaneChannel::PitchBend,
                PITCH_BEND_DEFAULT,
                0.0,
            ),
        });
    }
    dispatch_lane_commands(bus, registry, "弯音一键归零", commands)
}

pub fn commit_reset_cc_lane(
    bus: &mut TransactionBus,
    registry: &dyn NodeRegistry,
    track_id: TrackId,
    clip_id: ClipId,
    channel: ExprLaneChannel,
    selected_points: &BTreeSet<AutomationPointId>,
) -> Result<Option<CommitOutcome>, BusError> {
    if channel == ExprLaneChannel::Velocity {
        return Ok(None);
    }
    let project = bus.snapshot();
    let Some(lane) = find_channel_lane(&project, track_id, clip_id, channel) else {
        return Ok(None);
    };
    let commands: Vec<Command> = lane
        .points
        .keys()
        .filter(|pt_id| selected_points.is_empty() || selected_points.contains(pt_id))
        .map(|&point_id| Command::RemoveAutomationPoint {
            lane_id: lane.id,
            point_id,
        })
        .collect();
    dispatch_lane_commands(bus, registry, "重置表达通道", commands)
}

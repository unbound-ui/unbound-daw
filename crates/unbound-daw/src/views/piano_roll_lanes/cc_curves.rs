use std::collections::{BTreeMap, BTreeSet};

use unbound_daw_core::automation::{
    AutomationCurve, AutomationLane, AutomationPoint, AutomationTarget, MAX_AUTOMATION_TENSION,
    MIN_AUTOMATION_TENSION,
};
use unbound_daw_core::bus::{Actor, BusError, Command, CommitOutcome, Transaction, TransactionBus};
use unbound_daw_core::id::{AutomationLaneId, AutomationPointId, ClipId, TrackId, TransactionId};
use unbound_daw_core::model::{MidiClip, Project};
use unbound_daw_core::patch::{FiniteF64, NodeRegistry, NonEmptyString};
use unbound_daw_core::timebase::{PPQ, Tick};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::piano_roll_lanes::copy::{
    COPY_PITCH_BEND_CENTER_LABEL, COPY_SUSTAIN_ZONE_DOWN, COPY_SUSTAIN_ZONE_UP,
    format_pitch_bend_semitones,
};
use crate::views::piano_roll_lanes::state::{
    CcCurvePointDisplay, ExprLaneKind, LANE_MAX_HEIGHT_PX, LANE_MIN_HEIGHT_PX,
    LANE_PITCH_BEND_CENTER, LANE_SUSTAIN_THRESHOLD, MarqueeSelectionRect,
};
use crate::views::viewmodel::PianoRollViewState;

const FIELD_EXPR_CLIP_ID: &str = "midi_expr_clip_id";
const FIELD_EXPR_LANE_TAG: &str = "midi_expr_lane";
const CC_PAD_PX: f32 = 8.0;
const SEGMENT_TENSION_GAIN: f32 = 3.0;
const DEFAULT_SEGMENT_SAMPLES: usize = 12;

fn next_id_raw(project: &Project, offset: u64) -> u64 {
    project.id_allocator.peek_next().saturating_add(offset)
}

fn lane_matches(
    lane: &AutomationLane,
    track_id: TrackId,
    clip_id: ClipId,
    kind: ExprLaneKind,
) -> bool {
    let Some(tag) = kind.storage_tag() else {
        return false;
    };
    lane.target == (AutomationTarget::TrackPan { track_id })
        && lane
            .extra_fields
            .get(FIELD_EXPR_CLIP_ID)
            .and_then(serde_json::Value::as_u64)
            == Some(clip_id.get())
        && lane
            .extra_fields
            .get(FIELD_EXPR_LANE_TAG)
            .and_then(serde_json::Value::as_str)
            == Some(tag)
}

pub fn find_cc_lane(
    project: &Project,
    track_id: TrackId,
    clip_id: ClipId,
    kind: ExprLaneKind,
) -> Option<&AutomationLane> {
    project
        .automation_lanes
        .values()
        .find(|lane| lane_matches(lane, track_id, clip_id, kind))
}

fn extract_tension(curve: AutomationCurve) -> f32 {
    match curve {
        AutomationCurve::Exponential { tension } => (tension.get() as f32).clamp(-1.0, 1.0),
        AutomationCurve::Linear | AutomationCurve::Step => 0.0,
    }
}

fn build_curve_from_tension(tension: f32) -> AutomationCurve {
    let clamped = if tension.is_finite() {
        f64::from(tension).clamp(MIN_AUTOMATION_TENSION, MAX_AUTOMATION_TENSION)
    } else {
        0.0
    };
    if clamped.abs() < 1e-4 {
        AutomationCurve::Linear
    } else if let Ok(finite) = FiniteF64::new(clamped) {
        AutomationCurve::Exponential { tension: finite }
    } else {
        AutomationCurve::Linear
    }
}

pub fn collect_cc_points(
    project: &Project,
    track_id: TrackId,
    clip: Option<&MidiClip>,
    kind: ExprLaneKind,
    selected_points: &BTreeSet<AutomationPointId>,
    hovered_id: Option<u64>,
) -> Vec<CcCurvePointDisplay> {
    let Some(clip) = clip else {
        return Vec::new();
    };
    let Some(lane) = find_cc_lane(project, track_id, clip.id, kind) else {
        return Vec::new();
    };
    let mut points: Vec<CcCurvePointDisplay> = lane
        .points
        .values()
        .map(|pt| {
            let value = kind.bus_f64_to_value(pt.value.get());
            CcCurvePointDisplay {
                id_raw: pt.id.get(),
                tick: pt.tick.get(),
                value,
                normalized: kind.normalize(value),
                tension: extract_tension(pt.curve),
                selected: selected_points.contains(&pt.id),
                hovered: hovered_id == Some(pt.id.get()),
            }
        })
        .collect();
    points.sort_by_key(|p| (p.tick, p.id_raw));
    points
}

pub fn norm_to_cc_y(norm: f32, top_y: f32, usable_h: f32) -> f32 {
    let clamped = if norm.is_finite() {
        norm.clamp(0.0, 1.0)
    } else {
        0.5
    };
    top_y + usable_h * (1.0 - clamped)
}

pub fn y_to_cc_value(kind: ExprLaneKind, y: f32, lane_height: f32) -> i32 {
    let h = lane_height.clamp(LANE_MIN_HEIGHT_PX, LANE_MAX_HEIGHT_PX);
    let usable_h = (h - CC_PAD_PX * 2.0).max(12.0);
    let norm = 1.0 - ((y - CC_PAD_PX) / usable_h).clamp(0.0, 1.0);
    kind.denormalize(norm)
}

pub fn evaluate_segment_norm(n0: f32, n1: f32, t: f32, tension: f32) -> f32 {
    let ct = if t.is_finite() {
        t.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let k = if tension.is_finite() {
        tension.clamp(-1.0, 1.0) * SEGMENT_TENSION_GAIN
    } else {
        0.0
    };
    let shaped = if k.abs() < 1e-4 {
        ct
    } else {
        let denom = k.exp() - 1.0;
        if denom.abs() < 1e-6 || !denom.is_finite() {
            ct
        } else {
            ((k * ct).exp() - 1.0) / denom
        }
    };
    (n0 + (n1 - n0) * shaped).clamp(0.0, 1.0)
}

pub fn segment_midpoint_handle_pos(
    p0: &CcCurvePointDisplay,
    p1: &CcCurvePointDisplay,
    view_state: &PianoRollViewState,
    top_y: f32,
    usable_h: f32,
) -> Vec2 {
    let mid_tick = p0.tick.saturating_add(p1.tick.saturating_sub(p0.tick) / 2);
    let mid_norm = evaluate_segment_norm(p0.normalized, p1.normalized, 0.5, p0.tension);
    Vec2::new(
        view_state.tick_to_x(mid_tick),
        norm_to_cc_y(mid_norm, top_y, usable_h),
    )
}

pub fn sample_cc_curve_polyline(
    points: &[CcCurvePointDisplay],
    view_state: &PianoRollViewState,
    canvas_width: f32,
    top_y: f32,
    usable_h: f32,
    stepped: bool,
    samples_per_segment: usize,
) -> Vec<Vec2> {
    if points.is_empty() {
        return Vec::new();
    }
    let steps = samples_per_segment.clamp(2, 24);
    let mut poly = Vec::with_capacity(points.len() * (steps + 1));
    for (idx, p0) in points.iter().enumerate() {
        let x0 = view_state.tick_to_x(p0.tick).clamp(-16.0, canvas_width + 16.0);
        let y0 = norm_to_cc_y(p0.normalized, top_y, usable_h);
        if idx == 0 {
            poly.push(Vec2::new(x0, y0));
        }
        if let Some(p1) = points.get(idx + 1) {
            let x1 = view_state.tick_to_x(p1.tick).clamp(-16.0, canvas_width + 16.0);
            let y1 = norm_to_cc_y(p1.normalized, top_y, usable_h);
            if stepped {
                poly.push(Vec2::new(x1, y0));
                poly.push(Vec2::new(x1, y1));
            } else if p0.tension.abs() < 1e-4 {
                poly.push(Vec2::new(x1, y1));
            } else {
                for s in 1..=steps {
                    let ratio = s as f32 / steps as f32;
                    let sx = x0 + (x1 - x0) * ratio;
                    let sn = evaluate_segment_norm(p0.normalized, p1.normalized, ratio, p0.tension);
                    let sy = norm_to_cc_y(sn, top_y, usable_h);
                    poly.push(Vec2::new(sx, sy));
                }
            }
        }
    }
    poly
}

pub fn simplify_freehand_points(
    raw: &[(u64, i32)],
    tick_epsilon: f64,
    value_epsilon: f64,
) -> Vec<(u64, i32)> {
    if raw.len() <= 2 {
        return raw.to_vec();
    }
    let mut sorted = raw.to_vec();
    sorted.sort_by_key(|&(t, _)| t);
    let mut deduped: Vec<(u64, i32)> = Vec::with_capacity(sorted.len());
    for (t, v) in sorted {
        if let Some(last) = deduped.last_mut()
            && last.0 == t
        {
            last.1 = v;
        } else {
            deduped.push((t, v));
        }
    }
    if deduped.len() <= 2 {
        return deduped;
    }
    let t_eps = if tick_epsilon.is_finite() {
        tick_epsilon.max(1.0)
    } else {
        24.0
    };
    let v_eps = if value_epsilon.is_finite() {
        value_epsilon.max(0.5)
    } else {
        2.0
    };
    let mut keep = vec![false; deduped.len()];
    keep[0] = true;
    keep[deduped.len() - 1] = true;
    dp_recurse(&deduped, 0, deduped.len() - 1, t_eps, v_eps, &mut keep);
    deduped
        .into_iter()
        .enumerate()
        .filter_map(|(idx, pt)| if keep[idx] { Some(pt) } else { None })
        .collect()
}

fn dp_recurse(
    pts: &[(u64, i32)],
    start: usize,
    end: usize,
    tick_eps: f64,
    val_eps: f64,
    keep: &mut [bool],
) {
    if end <= start + 1 {
        return;
    }
    let (t0, v0) = pts[start];
    let (t1, v1) = pts[end];
    let x0 = (t0 as f64) / tick_eps;
    let y0 = f64::from(v0) / val_eps;
    let x1 = (t1 as f64) / tick_eps;
    let y1 = f64::from(v1) / val_eps;
    let dx = x1 - x0;
    let dy = y1 - y0;
    let seg_len = dx.hypot(dy);

    let mut max_dist = 0.0_f64;
    let mut max_idx = start;
    for (idx, &(t, v)) in pts.iter().enumerate().take(end).skip(start + 1) {
        let px = (t as f64) / tick_eps;
        let py = f64::from(v) / val_eps;
        let dist = if seg_len < 1e-9 {
            (px - x0).hypot(py - y0)
        } else {
            ((dy * px - dx * py + x1 * y0 - y1 * x0).abs()) / seg_len
        };
        if dist > max_dist {
            max_dist = dist;
            max_idx = idx;
        }
    }
    if max_dist > 1.0 && max_idx > start && max_idx < end {
        keep[max_idx] = true;
        dp_recurse(pts, start, max_idx, tick_eps, val_eps, keep);
        dp_recurse(pts, max_idx, end, tick_eps, val_eps, keep);
    }
}

pub fn hit_test_cc_node(
    points: &[CcCurvePointDisplay],
    view_state: &PianoRollViewState,
    lane_height: f32,
    pos: Vec2,
    radius_px: f32,
) -> Option<u64> {
    let h = lane_height.clamp(LANE_MIN_HEIGHT_PX, LANE_MAX_HEIGHT_PX);
    let usable_h = (h - CC_PAD_PX * 2.0).max(12.0);
    let r2 = radius_px.max(4.5).powi(2);

    let mut best: Option<(f32, u64)> = None;
    for pt in points {
        let nx = view_state.tick_to_x(pt.tick);
        let ny = norm_to_cc_y(pt.normalized, CC_PAD_PX, usable_h);
        let dx = pos.x - nx;
        let dy = pos.y - ny;
        let d2 = dx * dx + dy * dy;
        if d2 <= r2 && best.is_none_or(|(best_d2, _)| d2 < best_d2) {
            best = Some((d2, pt.id_raw));
        }
    }
    best.map(|(_, id)| id)
}

pub fn hit_test_segment_tension_handle(
    points: &[CcCurvePointDisplay],
    view_state: &PianoRollViewState,
    lane_height: f32,
    pos: Vec2,
    radius_px: f32,
) -> Option<usize> {
    if points.len() < 2 {
        return None;
    }
    let h = lane_height.clamp(LANE_MIN_HEIGHT_PX, LANE_MAX_HEIGHT_PX);
    let usable_h = (h - CC_PAD_PX * 2.0).max(12.0);
    let r2 = radius_px.max(5.0).powi(2);

    let mut best: Option<(f32, usize)> = None;
    for idx in 0..(points.len() - 1) {
        let handle = segment_midpoint_handle_pos(
            &points[idx],
            &points[idx + 1],
            view_state,
            CC_PAD_PX,
            usable_h,
        );
        let dx = pos.x - handle.x;
        let dy = pos.y - handle.y;
        let d2 = dx * dx + dy * dy;
        if d2 <= r2 && best.is_none_or(|(best_d2, _)| d2 < best_d2) {
            best = Some((d2, idx));
        }
    }
    best.map(|(_, idx)| idx)
}

pub fn cc_lane_accent_color(kind: ExprLaneKind, is_dark: bool) -> Draw2dColor {
    match (kind, is_dark) {
        (ExprLaneKind::Velocity, true) => Draw2dColor::Rgba([56, 189, 248, 240]),
        (ExprLaneKind::Velocity, false) => Draw2dColor::Rgba([2, 132, 199, 240]),
        (ExprLaneKind::PitchBend, true) => Draw2dColor::Rgba([251, 191, 36, 240]),
        (ExprLaneKind::PitchBend, false) => Draw2dColor::Rgba([217, 119, 6, 240]),
        (ExprLaneKind::ModWheelCc1, true) => Draw2dColor::Rgba([167, 139, 250, 240]),
        (ExprLaneKind::ModWheelCc1, false) => Draw2dColor::Rgba([109, 40, 217, 240]),
        (ExprLaneKind::SustainCc64, true) => Draw2dColor::Rgba([52, 211, 153, 240]),
        (ExprLaneKind::SustainCc64, false) => Draw2dColor::Rgba([5, 150, 105, 240]),
    }
}

fn pitch_bend_negative_color(is_dark: bool) -> Draw2dColor {
    if is_dark {
        Draw2dColor::Rgba([248, 113, 113, 235])
    } else {
        Draw2dColor::Rgba([220, 38, 38, 225])
    }
}

#[allow(clippy::too_many_arguments)]
pub fn build_cc_lane_draw_commands(
    kind: ExprLaneKind,
    points: &[CcCurvePointDisplay],
    view_state: &PianoRollViewState,
    sustain_smooth_curve: bool,
    pitch_bend_range_semitones: f32,
    hovered_tension_segment: Option<usize>,
    marquee: Option<MarqueeSelectionRect>,
    playhead_tick: u64,
    clip_start_tick: u64,
    time_sig_numerator: u8,
    canvas_width: f32,
    lane_height: f32,
    is_dark: bool,
    max_primitives: usize,
) -> Vec<Draw2dCommand> {
    let w = if canvas_width.is_finite() {
        canvas_width.max(120.0)
    } else {
        640.0
    };
    let h = if lane_height.is_finite() {
        lane_height.clamp(LANE_MIN_HEIGHT_PX, LANE_MAX_HEIGHT_PX)
    } else {
        108.0
    };
    let budget = max_primitives.max(32);
    let usable_h = (h - CC_PAD_PX * 2.0).max(12.0);
    let bottom_y = CC_PAD_PX + usable_h;
    let center_y = CC_PAD_PX + usable_h * 0.5;
    let accent = cc_lane_accent_color(kind, is_dark);
    let pb_neg = pitch_bend_negative_color(is_dark);
    let selected_stroke = if is_dark {
        Draw2dColor::Rgba([248, 250, 252, 255])
    } else {
        Draw2dColor::Rgba([15, 23, 42, 255])
    };

    let mut cmds = Vec::with_capacity(budget.min(256));
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, w, h),
        radii: [4.0; 4],
        fill: Draw2dColor::Token(Token::SURFACE_SUNKEN),
        stroke: Draw2dColor::Token(Token::OUTLINE),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    if kind == ExprLaneKind::SustainCc64 {
        let thresh_norm = kind.normalize(LANE_SUSTAIN_THRESHOLD);
        let thresh_y = norm_to_cc_y(thresh_norm, CC_PAD_PX, usable_h);
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(1.0, 1.0, (w - 2.0).max(1.0), (thresh_y - 1.0).max(2.0)),
            fill: accent,
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: if is_dark { 0.12 } else { 0.09 },
        });
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(2.0, thresh_y),
            end: Vec2::new(w - 2.0, thresh_y),
            color: accent,
            width: 1.1,
            opacity: 0.72,
        });
        cmds.push(
            Draw2dCommand::text(
                Rect::new(6.0, (CC_PAD_PX - 2.0).max(2.0), 68.0, 12.0),
                COPY_SUSTAIN_ZONE_DOWN,
                9.0,
                accent,
            )
            .with_opacity(0.85),
        );
        cmds.push(
            Draw2dCommand::text(
                Rect::new(6.0, (bottom_y - 13.0).max(thresh_y + 2.0), 68.0, 12.0),
                COPY_SUSTAIN_ZONE_UP,
                9.0,
                Draw2dColor::Token(Token::ON_SURFACE),
            )
            .with_opacity(0.55),
        );
    } else if kind == ExprLaneKind::PitchBend {
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(2.0, center_y),
            end: Vec2::new(w - 2.0, center_y),
            color: Draw2dColor::Token(Token::OUTLINE_STRONG),
            width: 1.3,
            opacity: 0.88,
        });
        let range = pitch_bend_range_semitones.abs().clamp(1.0, 24.0);
        cmds.push(
            Draw2dCommand::text(
                Rect::new(4.0, CC_PAD_PX - 2.0, 58.0, 12.0),
                format_pitch_bend_semitones(range),
                9.0,
                accent,
            )
            .with_opacity(0.85),
        );
        cmds.push(
            Draw2dCommand::text(
                Rect::new(4.0, (center_y - 6.0).max(2.0), 46.0, 12.0),
                COPY_PITCH_BEND_CENTER_LABEL,
                9.0,
                Draw2dColor::Token(Token::ON_SURFACE),
            )
            .with_opacity(0.75),
        );
        cmds.push(
            Draw2dCommand::text(
                Rect::new(4.0, (bottom_y - 12.0).max(center_y + 2.0), 58.0, 12.0),
                format_pitch_bend_semitones(-range),
                9.0,
                pb_neg,
            )
            .with_opacity(0.85),
        );
    } else {
        for ratio in [0.25_f32, 0.5_f32, 0.75_f32] {
            let gy = norm_to_cc_y(ratio, CC_PAD_PX, usable_h);
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(2.0, gy),
                end: Vec2::new(w - 2.0, gy),
                color: Draw2dColor::Token(Token::GRID),
                width: 0.6,
                opacity: 0.34,
            });
        }
    }

    let (vis_start, vis_end) = view_state.visible_tick_range(w);
    let q_step = view_state.quantize_grid.ticks().max(1);
    let bar_ticks = PPQ.saturating_mul(u64::from(time_sig_numerator.max(1)));
    let mut tick = (vis_start / q_step) * q_step;
    while tick <= vis_end && cmds.len() + 64 < budget {
        let x = view_state.tick_to_x(tick);
        if x >= 0.0 && x <= w {
            let is_bar = tick.is_multiple_of(bar_ticks);
            let is_beat = tick.is_multiple_of(PPQ);
            if is_bar || is_beat {
                cmds.push(Draw2dCommand::Line {
                    start: Vec2::new(x, 1.0),
                    end: Vec2::new(x, h - 1.0),
                    color: Draw2dColor::Token(Token::GRID),
                    width: if is_bar { 1.0 } else { 0.6 },
                    opacity: if is_bar { 0.55 } else { 0.28 },
                });
            }
        }
        tick = tick.saturating_add(q_step);
    }

    let stepped = kind == ExprLaneKind::SustainCc64 && !sustain_smooth_curve;
    let polyline = sample_cc_curve_polyline(
        points,
        view_state,
        w,
        CC_PAD_PX,
        usable_h,
        stepped,
        DEFAULT_SEGMENT_SAMPLES,
    );

    if polyline.len() >= 2 {
        let base_y = if kind.is_bipolar() { center_y } else { bottom_y };
        let stride = (polyline.len() / 28).max(1);
        let mut idx = 0usize;
        while idx + 1 < polyline.len() && cmds.len() + 36 < budget {
            let p0 = polyline[idx];
            let p1 = polyline[(idx + stride).min(polyline.len() - 1)];
            let x_lo = p0.x.min(p1.x).clamp(1.0, w - 1.0);
            let x_hi = p0.x.max(p1.x).clamp(1.0, w - 1.0);
            let avg_y = (p0.y + p1.y) * 0.5;
            let band_w = (x_hi - x_lo).max(1.0);
            let (rect_y, rect_h, fill_color) = if kind.is_bipolar() {
                if avg_y <= base_y {
                    (avg_y, (base_y - avg_y).max(1.0), accent)
                } else {
                    (base_y, (avg_y - base_y).max(1.0), pb_neg)
                }
            } else {
                (avg_y, (base_y - avg_y).max(1.0), accent)
            };
            cmds.push(Draw2dCommand::Rect {
                rect: Rect::new(x_lo, rect_y, band_w, rect_h),
                fill: fill_color,
                stroke: Draw2dColor::Token(Token::NONE),
                stroke_width: 0.0,
                opacity: if is_dark { 0.22 } else { 0.18 },
            });
            idx += stride;
        }
        if cmds.len() + 12 < budget {
            cmds.push(Draw2dCommand::Polyline {
                points: polyline,
                color: accent,
                width: 2.2,
                closed: false,
                opacity: 0.96,
            });
        }
    }

    if !stepped && points.len() >= 2 {
        for idx in 0..(points.len() - 1) {
            if cmds.len() + 18 >= budget {
                break;
            }
            let handle = segment_midpoint_handle_pos(
                &points[idx],
                &points[idx + 1],
                view_state,
                CC_PAD_PX,
                usable_h,
            );
            if handle.x < 4.0 || handle.x > w - 4.0 {
                continue;
            }
            let active = hovered_tension_segment == Some(idx) || points[idx].tension.abs() >= 0.05;
            let r = if active { 3.6 } else { 2.8 };
            let diamond = vec![
                Vec2::new(handle.x, handle.y - r),
                Vec2::new(handle.x + r, handle.y),
                Vec2::new(handle.x, handle.y + r),
                Vec2::new(handle.x - r, handle.y),
            ];
            cmds.push(Draw2dCommand::Polyline {
                points: diamond,
                color: if active { selected_stroke } else { accent },
                width: 1.4,
                closed: true,
                opacity: if active { 0.95 } else { 0.65 },
            });
        }
    }

    for pt in points {
        if cmds.len() + 8 >= budget {
            break;
        }
        let nx = view_state.tick_to_x(pt.tick);
        if nx < -6.0 || nx > w + 6.0 {
            continue;
        }
        let ny = norm_to_cc_y(pt.normalized, CC_PAD_PX, usable_h);
        let node_color = if kind.is_bipolar() && pt.value < LANE_PITCH_BEND_CENTER {
            pb_neg
        } else {
            accent
        };
        let r = if pt.selected || pt.hovered { 4.8 } else { 3.8 };
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(nx.clamp(3.0, w - 3.0), ny),
            radius: r,
            fill: if pt.selected {
                selected_stroke
            } else {
                node_color
            },
            stroke: node_color,
            stroke_width: 1.4,
            opacity: 1.0,
        });
    }

    if let Some(sel) = marquee
        && sel.lane == kind
        && cmds.len() + 2 < budget
    {
        let mx0 = view_state
            .tick_to_x(sel.start_tick.min(sel.end_tick))
            .clamp(0.0, w);
        let mx1 = view_state
            .tick_to_x(sel.start_tick.max(sel.end_tick))
            .clamp(0.0, w);
        let my0 = norm_to_cc_y(sel.max_norm, CC_PAD_PX, usable_h);
        let my1 = norm_to_cc_y(sel.min_norm, CC_PAD_PX, usable_h);
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(mx0, my0, (mx1 - mx0).max(2.0), (my1 - my0).max(2.0)),
            fill: Draw2dColor::Token(Token::SELECTION),
            stroke: accent,
            stroke_width: 1.0,
            opacity: 0.28,
        });
    }

    let local_playhead = playhead_tick.saturating_sub(clip_start_tick);
    if local_playhead >= vis_start && local_playhead <= vis_end && cmds.len() < budget {
        let px = view_state.tick_to_x(local_playhead).clamp(1.0, w - 1.0);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(px, 1.0),
            end: Vec2::new(px, h - 1.0),
            color: Draw2dColor::Token(Token::WARNING),
            width: 1.8,
            opacity: 0.95,
        });
    }

    cmds
}

fn dispatch_cc_commands(
    bus: &mut TransactionBus,
    registry: &dyn NodeRegistry,
    label: &str,
    commands: Vec<Command>,
) -> Result<Option<CommitOutcome>, BusError> {
    if commands.is_empty() {
        return Ok(None);
    }
    let snapshot = bus.snapshot();
    let tx_id = TransactionId::new(next_id_raw(&snapshot, 1));
    let Ok(tx_label) = NonEmptyString::new(label) else {
        return Ok(None);
    };
    bus.dispatch(
        Transaction {
            id: tx_id,
            actor: Actor::Human,
            label: tx_label,
            commands,
        },
        registry,
    )
    .map(Some)
}

fn ensure_cc_lane_id(
    project: &Project,
    track_id: TrackId,
    clip_id: ClipId,
    kind: ExprLaneKind,
    commands: &mut Vec<Command>,
    alloc_offset: &mut u64,
) -> Option<AutomationLaneId> {
    if let Some(existing) = find_cc_lane(project, track_id, clip_id, kind) {
        return Some(existing.id);
    }
    let tag = kind.storage_tag()?;
    let lane_id = AutomationLaneId::new(next_id_raw(project, *alloc_offset));
    *alloc_offset += 1;
    let mut extra_fields = BTreeMap::new();
    extra_fields.insert(
        FIELD_EXPR_CLIP_ID.to_string(),
        serde_json::Value::from(clip_id.get()),
    );
    extra_fields.insert(
        FIELD_EXPR_LANE_TAG.to_string(),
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

fn make_cc_point(
    id: AutomationPointId,
    tick: u64,
    kind: ExprLaneKind,
    value: i32,
    tension: f32,
) -> AutomationPoint {
    let finite = FiniteF64::new(kind.value_to_bus_f64(value)).unwrap_or(FiniteF64::ZERO);
    AutomationPoint {
        id,
        tick: Tick::new(tick),
        value: finite,
        curve: build_curve_from_tension(tension),
        extra_fields: BTreeMap::new(),
    }
}

#[allow(clippy::too_many_arguments)]
pub fn commit_cc_point_upsert(
    bus: &mut TransactionBus,
    registry: &dyn NodeRegistry,
    track_id: TrackId,
    clip_id: ClipId,
    kind: ExprLaneKind,
    tick: u64,
    value: i32,
    tension: f32,
) -> Result<Option<CommitOutcome>, BusError> {
    if kind == ExprLaneKind::Velocity {
        return Ok(None);
    }
    let project = bus.snapshot();
    let Some(clip) = project.tracks.get(&track_id).and_then(|t| t.clips.get(&clip_id)) else {
        return Ok(None);
    };
    let clamped_tick = tick.min(clip.duration.get());
    let clamped_val = value.clamp(kind.min_value(), kind.max_value());
    let mut commands = Vec::new();
    let mut alloc_offset = 10_u64;
    let Some(lane_id) = ensure_cc_lane_id(
        &project,
        track_id,
        clip_id,
        kind,
        &mut commands,
        &mut alloc_offset,
    ) else {
        return Ok(None);
    };
    let point_id = find_cc_lane(&project, track_id, clip_id, kind)
        .and_then(|l| {
            l.points
                .values()
                .find(|p| p.tick.get() == clamped_tick)
                .map(|p| p.id)
        })
        .unwrap_or_else(|| AutomationPointId::new(next_id_raw(&project, alloc_offset)));
    commands.push(Command::UpsertAutomationPoint {
        lane_id,
        point: make_cc_point(point_id, clamped_tick, kind, clamped_val, tension),
    });
    dispatch_cc_commands(bus, registry, "编辑表达曲线节点", commands)
}

#[allow(clippy::too_many_arguments)]
pub fn commit_cc_freehand_stroke(
    bus: &mut TransactionBus,
    registry: &dyn NodeRegistry,
    track_id: TrackId,
    clip_id: ClipId,
    kind: ExprLaneKind,
    raw_stroke: &[(u64, i32)],
    tick_epsilon: f64,
    value_epsilon: f64,
) -> Result<Option<CommitOutcome>, BusError> {
    if kind == ExprLaneKind::Velocity || raw_stroke.is_empty() {
        return Ok(None);
    }
    let project = bus.snapshot();
    let Some(clip) = project.tracks.get(&track_id).and_then(|t| t.clips.get(&clip_id)) else {
        return Ok(None);
    };
    let clip_dur = clip.duration.get();
    let clamped_raw: Vec<(u64, i32)> = raw_stroke
        .iter()
        .map(|&(t, v)| (t.min(clip_dur), v.clamp(kind.min_value(), kind.max_value())))
        .collect();
    let simplified = simplify_freehand_points(&clamped_raw, tick_epsilon, value_epsilon);
    if simplified.is_empty() {
        return Ok(None);
    }
    let lo_t = simplified.first().map_or(0, |&(t, _)| t);
    let hi_t = simplified.last().map_or(lo_t, |&(t, _)| t);

    let mut commands = Vec::new();
    let mut alloc_offset = 10_u64;
    let existing = find_cc_lane(&project, track_id, clip_id, kind);
    let Some(lane_id) = ensure_cc_lane_id(
        &project,
        track_id,
        clip_id,
        kind,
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
        let pt_id = AutomationPointId::new(next_id_raw(&project, alloc_offset));
        alloc_offset += 1;
        commands.push(Command::UpsertAutomationPoint {
            lane_id,
            point: make_cc_point(pt_id, t, kind, v, 0.0),
        });
    }
    dispatch_cc_commands(bus, registry, "画笔绘制平滑表达曲线", commands)
}

#[allow(clippy::too_many_arguments)]
pub fn commit_cc_segment_tension(
    bus: &mut TransactionBus,
    registry: &dyn NodeRegistry,
    track_id: TrackId,
    clip_id: ClipId,
    kind: ExprLaneKind,
    point_id: AutomationPointId,
    tension: f32,
) -> Result<Option<CommitOutcome>, BusError> {
    if kind == ExprLaneKind::Velocity {
        return Ok(None);
    }
    let project = bus.snapshot();
    let Some(lane) = find_cc_lane(&project, track_id, clip_id, kind) else {
        return Ok(None);
    };
    let Some(existing_pt) = lane.points.get(&point_id) else {
        return Ok(None);
    };
    let mut updated = existing_pt.clone();
    updated.curve = build_curve_from_tension(tension);
    dispatch_cc_commands(
        bus,
        registry,
        "调节表达曲线张力",
        vec![Command::UpsertAutomationPoint {
            lane_id: lane.id,
            point: updated,
        }],
    )
}

#[allow(clippy::too_many_arguments)]
pub fn commit_cc_erase_in_range(
    bus: &mut TransactionBus,
    registry: &dyn NodeRegistry,
    track_id: TrackId,
    clip_id: ClipId,
    kind: ExprLaneKind,
    start_tick: u64,
    end_tick: u64,
) -> Result<Option<CommitOutcome>, BusError> {
    if kind == ExprLaneKind::Velocity {
        return Ok(None);
    }
    let project = bus.snapshot();
    let Some(lane) = find_cc_lane(&project, track_id, clip_id, kind) else {
        return Ok(None);
    };
    let lo_t = start_tick.min(end_tick);
    let hi_t = start_tick.max(end_tick);
    let commands: Vec<Command> = lane
        .points
        .iter()
        .filter_map(|(&pt_id, pt)| {
            let t = pt.tick.get();
            if t >= lo_t && t <= hi_t {
                Some(Command::RemoveAutomationPoint {
                    lane_id: lane.id,
                    point_id: pt_id,
                })
            } else {
                None
            }
        })
        .collect();
    dispatch_cc_commands(bus, registry, "擦除表达曲线节点", commands)
}

#[allow(clippy::too_many_arguments)]
pub fn commit_cc_scale_selected(
    bus: &mut TransactionBus,
    registry: &dyn NodeRegistry,
    track_id: TrackId,
    clip_id: ClipId,
    kind: ExprLaneKind,
    selected_points: &BTreeSet<AutomationPointId>,
    factor: f32,
) -> Result<Option<CommitOutcome>, BusError> {
    if kind == ExprLaneKind::Velocity || !factor.is_finite() || factor <= 0.0 {
        return Ok(None);
    }
    let project = bus.snapshot();
    let Some(lane) = find_cc_lane(&project, track_id, clip_id, kind) else {
        return Ok(None);
    };
    let mut commands = Vec::new();
    for (&pt_id, pt) in &lane.points {
        if !selected_points.is_empty() && !selected_points.contains(&pt_id) {
            continue;
        }
        let cur = kind.bus_f64_to_value(pt.value.get());
        let scaled = ((cur as f32) * factor)
            .round()
            .clamp(kind.min_value() as f32, kind.max_value() as f32) as i32;
        if scaled != cur {
            let tension = extract_tension(pt.curve);
            commands.push(Command::UpsertAutomationPoint {
                lane_id: lane.id,
                point: make_cc_point(pt_id, pt.tick.get(), kind, scaled, tension),
            });
        }
    }
    dispatch_cc_commands(bus, registry, "缩放表达曲线数值", commands)
}

pub fn commit_pitch_bend_reset_zero(
    bus: &mut TransactionBus,
    registry: &dyn NodeRegistry,
    track_id: TrackId,
    clip_id: ClipId,
    selected_points: &BTreeSet<AutomationPointId>,
) -> Result<Option<CommitOutcome>, BusError> {
    let project = bus.snapshot();
    let Some(lane) = find_cc_lane(&project, track_id, clip_id, ExprLaneKind::PitchBend) else {
        return Ok(None);
    };
    let mut commands = Vec::new();
    for (&pt_id, pt) in &lane.points {
        if !selected_points.is_empty() && !selected_points.contains(&pt_id) {
            continue;
        }
        let cur = ExprLaneKind::PitchBend.bus_f64_to_value(pt.value.get());
        if cur != LANE_PITCH_BEND_CENTER {
            commands.push(Command::UpsertAutomationPoint {
                lane_id: lane.id,
                point: make_cc_point(
                    pt_id,
                    pt.tick.get(),
                    ExprLaneKind::PitchBend,
                    LANE_PITCH_BEND_CENTER,
                    0.0,
                ),
            });
        }
    }
    dispatch_cc_commands(bus, registry, "弯音一键归零", commands)
}

pub fn commit_cc_reset_lane(
    bus: &mut TransactionBus,
    registry: &dyn NodeRegistry,
    track_id: TrackId,
    clip_id: ClipId,
    kind: ExprLaneKind,
    selected_points: &BTreeSet<AutomationPointId>,
) -> Result<Option<CommitOutcome>, BusError> {
    if kind == ExprLaneKind::Velocity {
        return Ok(None);
    }
    let project = bus.snapshot();
    let Some(lane) = find_cc_lane(&project, track_id, clip_id, kind) else {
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
    dispatch_cc_commands(bus, registry, "重置表达曲线通道", commands)
}

use std::collections::{BTreeMap, BTreeSet};

use unbound_daw_core::automation::{
    AutomationCurve, AutomationLane, AutomationPoint, AutomationTarget,
};
use unbound_daw_core::bus::{Actor, BusError, Command, CommitOutcome, Transaction, TransactionBus};
use unbound_daw_core::id::{
    AutomationLaneId, AutomationPointId, ClipId, NoteId, TrackId, TransactionId,
};
use unbound_daw_core::model::{MidiClip, MidiVelocity, Project};
use unbound_daw_core::patch::{FiniteF64, NodeRegistry, NonEmptyString};
use unbound_daw_core::timebase::Tick;

use crate::views::piano_roll_expr::types::{
    ExpressionLaneKind, ExpressionNodeDisplay, VELOCITY_MAX, VELOCITY_MIN,
};

const FIELD_EXPR_CLIP_ID: &str = "midi_expr_clip_id";
const FIELD_EXPR_LANE_TAG: &str = "midi_expr_lane";

pub(crate) fn next_id_raw(project: &Project, offset: u64) -> u64 {
    project.id_allocator.peek_next().saturating_add(offset)
}

pub(crate) fn dispatch_commands(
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
    let Ok(label) = NonEmptyString::new(label).or_else(|_| NonEmptyString::new("表达编辑"))
    else {
        return Ok(None);
    };
    bus.dispatch(
        Transaction {
            id: tx_id,
            actor: Actor::Human,
            label,
            commands,
        },
        registry,
    )
    .map(Some)
}

fn active_clip(project: &Project, track_id: TrackId, clip_id: ClipId) -> Option<&MidiClip> {
    project.tracks.get(&track_id)?.clips.get(&clip_id)
}

fn lane_matches(
    lane: &AutomationLane,
    track_id: TrackId,
    clip_id: ClipId,
    kind: ExpressionLaneKind,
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

pub fn find_expression_lane(
    project: &Project,
    track_id: TrackId,
    clip_id: ClipId,
    kind: ExpressionLaneKind,
) -> Option<&AutomationLane> {
    project
        .automation_lanes
        .values()
        .find(|lane| lane_matches(lane, track_id, clip_id, kind))
}

fn ensure_expr_lane_id(
    project: &Project,
    track_id: TrackId,
    clip_id: ClipId,
    kind: ExpressionLaneKind,
    commands: &mut Vec<Command>,
    alloc_offset: &mut u64,
) -> Option<AutomationLaneId> {
    if let Some(existing) = find_expression_lane(project, track_id, clip_id, kind) {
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

fn make_automation_point(
    id: AutomationPointId,
    tick: u64,
    kind: ExpressionLaneKind,
    value: i32,
) -> AutomationPoint {
    let finite = FiniteF64::new(kind.value_to_bus_f64(value)).unwrap_or(FiniteF64::ZERO);
    AutomationPoint {
        id,
        tick: Tick::new(tick),
        value: finite,
        curve: AutomationCurve::Linear,
        extra_fields: BTreeMap::new(),
    }
}

pub fn collect_expression_nodes(
    project: &Project,
    track_id: TrackId,
    clip: Option<&MidiClip>,
    kind: ExpressionLaneKind,
    selected_notes: &BTreeSet<NoteId>,
    selected_points: &BTreeSet<AutomationPointId>,
) -> Vec<ExpressionNodeDisplay> {
    let Some(clip) = clip else {
        return Vec::new();
    };
    let mut nodes: Vec<ExpressionNodeDisplay> = match kind {
        ExpressionLaneKind::Velocity => clip
            .notes
            .values()
            .map(|note| {
                let val = i32::from(note.velocity.get());
                ExpressionNodeDisplay {
                    id_raw: note.id.get(),
                    tick: note.start_offset.get(),
                    value: val,
                    normalized: kind.normalize(val),
                    selected: selected_notes.contains(&note.id),
                }
            })
            .collect(),
        ExpressionLaneKind::ModWheel
        | ExpressionLaneKind::Expression
        | ExpressionLaneKind::PitchBend => {
            let Some(lane) = find_expression_lane(project, track_id, clip.id, kind) else {
                return Vec::new();
            };
            lane.points
                .values()
                .map(|pt| {
                    let val = kind.bus_f64_to_value(pt.value.get());
                    ExpressionNodeDisplay {
                        id_raw: pt.id.get(),
                        tick: pt.tick.get(),
                        value: val,
                        normalized: kind.normalize(val),
                        selected: selected_points.contains(&pt.id),
                    }
                })
                .collect()
        }
    };
    nodes.sort_by_key(|n| (n.tick, n.id_raw));
    nodes
}

pub fn commit_draw_expression_point(
    bus: &mut TransactionBus,
    registry: &dyn NodeRegistry,
    track_id: TrackId,
    clip_id: ClipId,
    kind: ExpressionLaneKind,
    tick: u64,
    raw_value: i32,
) -> Result<Option<CommitOutcome>, BusError> {
    let project = bus.snapshot();
    let Some(clip) = active_clip(&project, track_id, clip_id) else {
        return Ok(None);
    };
    let clamped_val = raw_value.clamp(kind.min_value(), kind.max_value());
    let clamped_tick = tick.min(clip.duration.get());

    if kind == ExpressionLaneKind::Velocity {
        let Some(note) = clip
            .notes
            .values()
            .min_by_key(|n| n.start_offset.get().abs_diff(clamped_tick))
        else {
            return Ok(None);
        };
        let next_vel = clamped_val.clamp(VELOCITY_MIN, VELOCITY_MAX) as u8;
        if note.velocity.get() == next_vel {
            return Ok(None);
        }
        let mut updated = note.clone();
        updated.velocity = MidiVelocity::new(next_vel)?;
        return dispatch_commands(
            bus,
            registry,
            "绘制音符力度",
            vec![Command::UpdateMidiNote {
                track_id,
                clip_id,
                note: updated,
            }],
        );
    }

    let mut commands = Vec::new();
    let mut alloc_offset = 10_u64;
    let Some(lane_id) = ensure_expr_lane_id(
        &project,
        track_id,
        clip_id,
        kind,
        &mut commands,
        &mut alloc_offset,
    ) else {
        return Ok(None);
    };
    let point_id = find_expression_lane(&project, track_id, clip_id, kind)
        .and_then(|l| {
            l.points
                .values()
                .find(|p| p.tick.get() == clamped_tick)
                .map(|p| p.id)
        })
        .unwrap_or_else(|| AutomationPointId::new(next_id_raw(&project, alloc_offset)));
    commands.push(Command::UpsertAutomationPoint {
        lane_id,
        point: make_automation_point(point_id, clamped_tick, kind, clamped_val),
    });
    dispatch_commands(bus, registry, "绘制表达节点", commands)
}

#[allow(clippy::too_many_arguments)]
pub fn commit_scale_expression_values(
    bus: &mut TransactionBus,
    registry: &dyn NodeRegistry,
    track_id: TrackId,
    clip_id: ClipId,
    kind: ExpressionLaneKind,
    selected_notes: &BTreeSet<NoteId>,
    selected_points: &BTreeSet<AutomationPointId>,
    factor: f32,
) -> Result<Option<CommitOutcome>, BusError> {
    if !factor.is_finite() || factor <= 0.0 {
        return Ok(None);
    }
    let project = bus.snapshot();
    let Some(clip) = active_clip(&project, track_id, clip_id) else {
        return Ok(None);
    };

    if kind == ExpressionLaneKind::Velocity {
        let mut commands = Vec::new();
        for (&note_id, note) in &clip.notes {
            if !selected_notes.is_empty() && !selected_notes.contains(&note_id) {
                continue;
            }
            let scaled = (f32::from(note.velocity.get()) * factor)
                .round()
                .clamp(VELOCITY_MIN as f32, VELOCITY_MAX as f32) as u8;
            if scaled != note.velocity.get() {
                let mut updated = note.clone();
                updated.velocity = MidiVelocity::new(scaled)?;
                commands.push(Command::UpdateMidiNote {
                    track_id,
                    clip_id,
                    note: updated,
                });
            }
        }
        return dispatch_commands(bus, registry, "批量缩放力度", commands);
    }

    let Some(lane) = find_expression_lane(&project, track_id, clip_id, kind) else {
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
            commands.push(Command::UpsertAutomationPoint {
                lane_id: lane.id,
                point: make_automation_point(pt_id, pt.tick.get(), kind, scaled),
            });
        }
    }
    dispatch_commands(bus, registry, "批量缩放表达曲线", commands)
}

#[allow(clippy::too_many_arguments)]
pub fn commit_linear_ramp(
    bus: &mut TransactionBus,
    registry: &dyn NodeRegistry,
    track_id: TrackId,
    clip_id: ClipId,
    kind: ExpressionLaneKind,
    selected_notes: &BTreeSet<NoteId>,
    selected_points: &BTreeSet<AutomationPointId>,
    start_tick: u64,
    end_tick: u64,
    start_value: i32,
    end_value: i32,
) -> Result<Option<CommitOutcome>, BusError> {
    let project = bus.snapshot();
    let Some(clip) = active_clip(&project, track_id, clip_id) else {
        return Ok(None);
    };
    let lo_t = start_tick.min(end_tick).min(clip.duration.get());
    let hi_t = start_tick.max(end_tick).min(clip.duration.get());
    let v0 = start_value.clamp(kind.min_value(), kind.max_value());
    let v1 = end_value.clamp(kind.min_value(), kind.max_value());
    let interp = |t: u64| -> i32 {
        let ratio = if hi_t == lo_t {
            1.0_f32
        } else {
            (t.saturating_sub(lo_t)) as f32 / (hi_t - lo_t) as f32
        };
        (v0 as f32 + (v1 - v0) as f32 * ratio)
            .round()
            .clamp(kind.min_value() as f32, kind.max_value() as f32) as i32
    };

    if kind == ExpressionLaneKind::Velocity {
        let mut commands = Vec::new();
        for (&note_id, note) in &clip.notes {
            let t = note.start_offset.get();
            if (!selected_notes.is_empty() && !selected_notes.contains(&note_id))
                || t < lo_t
                || t > hi_t
            {
                continue;
            }
            let vel = interp(t).clamp(VELOCITY_MIN, VELOCITY_MAX) as u8;
            if vel != note.velocity.get() {
                let mut updated = note.clone();
                updated.velocity = MidiVelocity::new(vel)?;
                commands.push(Command::UpdateMidiNote {
                    track_id,
                    clip_id,
                    note: updated,
                });
            }
        }
        return dispatch_commands(bus, registry, "线性斜坡拉直力度", commands);
    }

    let mut commands = Vec::new();
    let mut alloc_offset = 10_u64;
    let existing_lane = find_expression_lane(&project, track_id, clip_id, kind);
    let Some(lane_id) = ensure_expr_lane_id(
        &project,
        track_id,
        clip_id,
        kind,
        &mut commands,
        &mut alloc_offset,
    ) else {
        return Ok(None);
    };

    let mut touched = 0usize;
    if let Some(lane) = existing_lane {
        for (&pt_id, pt) in &lane.points {
            let t = pt.tick.get();
            if (!selected_points.is_empty() && !selected_points.contains(&pt_id))
                || t < lo_t
                || t > hi_t
            {
                continue;
            }
            touched += 1;
            let target_val = interp(t);
            if target_val != kind.bus_f64_to_value(pt.value.get()) {
                commands.push(Command::UpsertAutomationPoint {
                    lane_id,
                    point: make_automation_point(pt_id, t, kind, target_val),
                });
            }
        }
    }
    if touched < 2 {
        let p0 = AutomationPointId::new(next_id_raw(&project, alloc_offset));
        alloc_offset += 1;
        commands.push(Command::UpsertAutomationPoint {
            lane_id,
            point: make_automation_point(p0, lo_t, kind, v0),
        });
        if hi_t > lo_t {
            let p1 = AutomationPointId::new(next_id_raw(&project, alloc_offset));
            commands.push(Command::UpsertAutomationPoint {
                lane_id,
                point: make_automation_point(p1, hi_t, kind, v1),
            });
        }
    }
    dispatch_commands(bus, registry, "线性斜坡拉直表达", commands)
}

pub fn commit_reset_expression_lane(
    bus: &mut TransactionBus,
    registry: &dyn NodeRegistry,
    track_id: TrackId,
    clip_id: ClipId,
    kind: ExpressionLaneKind,
    selected_notes: &BTreeSet<NoteId>,
    selected_points: &BTreeSet<AutomationPointId>,
) -> Result<Option<CommitOutcome>, BusError> {
    let project = bus.snapshot();
    let Some(clip) = active_clip(&project, track_id, clip_id) else {
        return Ok(None);
    };

    if kind == ExpressionLaneKind::Velocity {
        let default_vel = kind.default_value() as u8;
        let mut commands = Vec::new();
        for (&note_id, note) in &clip.notes {
            if (!selected_notes.is_empty() && !selected_notes.contains(&note_id))
                || note.velocity.get() == default_vel
            {
                continue;
            }
            let mut updated = note.clone();
            updated.velocity = MidiVelocity::new(default_vel)?;
            commands.push(Command::UpdateMidiNote {
                track_id,
                clip_id,
                note: updated,
            });
        }
        return dispatch_commands(bus, registry, "重置力度泳道", commands);
    }

    let Some(lane) = find_expression_lane(&project, track_id, clip_id, kind) else {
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
    dispatch_commands(bus, registry, "重置表达泳道", commands)
}

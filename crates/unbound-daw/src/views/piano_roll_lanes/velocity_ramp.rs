use std::collections::BTreeSet;

use unbound_daw_core::bus::{Actor, BusError, Command, CommitOutcome, Transaction, TransactionBus};
use unbound_daw_core::id::{ClipId, NoteId, TrackId, TransactionId};
use unbound_daw_core::model::{MidiClip, MidiVelocity, Project};
use unbound_daw_core::patch::{NodeRegistry, NonEmptyString};
use unbound_daw_core::timebase::PPQ;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::piano_roll_lanes::copy::format_ramp_readout;
use crate::views::piano_roll_lanes::lane_stack::{
    channel_accent_color, channel_ghost_color, channel_selected_color,
};
use crate::views::piano_roll_lanes::state::{
    ExprLaneChannel, LANE_MAX_HEIGHT_PX, LANE_MIN_HEIGHT_PX, LaneMarqueeDraft, VELOCITY_DEFAULT,
    VELOCITY_MAX, VELOCITY_MIN, VelocityRampDraft,
};
use crate::views::viewmodel::{MAX_FRAME_PRIMITIVES_BUDGET, PianoRollViewState};

const VELOCITY_PAD_PX: f32 = 8.0;
const RAMP_SAMPLE_STEPS: usize = 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VelocityStemDisplay {
    pub note_id: NoteId,
    pub tick: u64,
    pub velocity: u8,
    pub selected: bool,
    pub ghost_velocity: Option<u8>,
}

pub(crate) fn next_tx_id(project: &Project, offset: u64) -> u64 {
    project.id_allocator.peek_next().saturating_add(offset)
}

pub(crate) fn dispatch_lane_commands(
    bus: &mut TransactionBus,
    registry: &dyn NodeRegistry,
    label: &str,
    commands: Vec<Command>,
) -> Result<Option<CommitOutcome>, BusError> {
    if commands.is_empty() {
        return Ok(None);
    }
    let snapshot = bus.snapshot();
    let tx_id = TransactionId::new(next_tx_id(&snapshot, 1));
    let Ok(label) = NonEmptyString::new(label).or_else(|_| NonEmptyString::new("多通道表达编辑"))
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

pub fn evaluate_velocity_ramp(draft: VelocityRampDraft, tick: u64) -> u8 {
    let lo_t = draft.start_tick.min(draft.end_tick);
    let hi_t = draft.start_tick.max(draft.end_tick);
    let (v_start, v_end) = if draft.start_tick <= draft.end_tick {
        (draft.start_velocity, draft.end_velocity)
    } else {
        (draft.end_velocity, draft.start_velocity)
    };
    let ratio = if hi_t == lo_t {
        1.0_f32
    } else {
        let clamped = tick.clamp(lo_t, hi_t);
        (clamped - lo_t) as f32 / (hi_t - lo_t) as f32
    };
    let curved = draft.curvature.evaluate(ratio);
    let raw = f32::from(v_start) + (f32::from(v_end) - f32::from(v_start)) * curved;
    raw.round().clamp(VELOCITY_MIN as f32, VELOCITY_MAX as f32) as u8
}

pub fn velocity_to_y(velocity: u8, top_y: f32, usable_h: f32) -> f32 {
    let norm = ExprLaneChannel::Velocity.normalize(i32::from(velocity));
    top_y + usable_h * (1.0 - norm)
}

pub fn y_to_velocity(y: f32, canvas_height: f32) -> u8 {
    let h = canvas_height.clamp(LANE_MIN_HEIGHT_PX, LANE_MAX_HEIGHT_PX);
    let usable_h = (h - VELOCITY_PAD_PX * 2.0).max(12.0);
    let norm = 1.0 - ((y - VELOCITY_PAD_PX) / usable_h).clamp(0.0, 1.0);
    ExprLaneChannel::Velocity
        .denormalize(norm)
        .clamp(VELOCITY_MIN, VELOCITY_MAX) as u8
}

pub fn collect_velocity_stems(
    clip: Option<&MidiClip>,
    selected_notes: &BTreeSet<NoteId>,
    draft: Option<VelocityRampDraft>,
) -> Vec<VelocityStemDisplay> {
    let Some(clip) = clip else {
        return Vec::new();
    };
    let range = draft.map(|d| (d.start_tick.min(d.end_tick), d.start_tick.max(d.end_tick)));
    let mut stems: Vec<VelocityStemDisplay> = clip
        .notes
        .values()
        .map(|note| {
            let tick = note.start_offset.get();
            let selected = selected_notes.contains(&note.id);
            let ghost_velocity = draft.and_then(|d| {
                let (lo_t, hi_t) = range?;
                let in_selection = selected_notes.is_empty() || selected;
                if in_selection && tick >= lo_t && tick <= hi_t {
                    Some(evaluate_velocity_ramp(d, tick))
                } else {
                    None
                }
            });
            VelocityStemDisplay {
                note_id: note.id,
                tick,
                velocity: note.velocity.get(),
                selected,
                ghost_velocity,
            }
        })
        .collect();
    stems.sort_by_key(|s| (s.tick, s.note_id.get()));
    stems
}

pub fn hit_test_velocity_stem(
    stems: &[VelocityStemDisplay],
    view_state: &PianoRollViewState,
    canvas_height: f32,
    pos: Vec2,
    radius_px: f32,
) -> Option<NoteId> {
    let h = canvas_height.clamp(LANE_MIN_HEIGHT_PX, LANE_MAX_HEIGHT_PX);
    let usable_h = (h - VELOCITY_PAD_PX * 2.0).max(12.0);
    let r2 = radius_px.max(5.0).powi(2);

    let mut best: Option<(f32, NoteId)> = None;
    for stem in stems {
        let sx = view_state.tick_to_x(stem.tick);
        let sy = velocity_to_y(stem.velocity, VELOCITY_PAD_PX, usable_h);
        let dx = pos.x - sx;
        let dy = pos.y - sy;
        let dist2 = dx * dx + dy * dy;
        if dist2 <= r2 && best.is_none_or(|(best_d2, _)| dist2 < best_d2) {
            best = Some((dist2, stem.note_id));
        }
    }
    best.map(|(_, id)| id)
}

#[allow(clippy::too_many_arguments)]
pub fn build_velocity_ramp_draw_commands(
    stems: &[VelocityStemDisplay],
    draft: Option<VelocityRampDraft>,
    marquee: Option<LaneMarqueeDraft>,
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
    let usable_h = (h - VELOCITY_PAD_PX * 2.0).max(12.0);
    let bottom_y = VELOCITY_PAD_PX + usable_h;
    let accent = channel_accent_color(ExprLaneChannel::Velocity, is_dark);
    let ghost_color = channel_ghost_color(ExprLaneChannel::Velocity, is_dark);
    let selected_color = channel_selected_color(is_dark);

    let mut cmds = Vec::with_capacity(192);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, w, h),
        radii: [4.0; 4],
        fill: Draw2dColor::Token(Token::SURFACE_SUNKEN),
        stroke: Draw2dColor::Token(Token::OUTLINE),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    for ratio in [0.25_f32, 0.5_f32, 0.75_f32] {
        let gy = VELOCITY_PAD_PX + usable_h * (1.0 - ratio);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(1.0, gy),
            end: Vec2::new(w - 1.0, gy),
            color: Draw2dColor::Token(Token::GRID),
            width: 0.6,
            opacity: 0.35,
        });
    }

    let (vis_start, vis_end) = view_state.visible_tick_range(w);
    let q_step = view_state.quantize_grid.ticks().max(1);
    let bar_ticks = PPQ.saturating_mul(u64::from(time_sig_numerator.max(1)));
    let mut tick = (vis_start / q_step) * q_step;
    while tick <= vis_end && cmds.len() < MAX_FRAME_PRIMITIVES_BUDGET - 140 {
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
                    opacity: if is_bar { 0.6 } else { 0.28 },
                });
            }
        }
        tick = tick.saturating_add(q_step);
    }

    let mut affected_count = 0usize;
    for stem in stems {
        if cmds.len() >= MAX_FRAME_PRIMITIVES_BUDGET - 48 {
            break;
        }
        let sx = view_state.tick_to_x(stem.tick);
        if sx < -8.0 || sx > w + 8.0 {
            if stem.ghost_velocity.is_some() {
                affected_count += 1;
            }
            continue;
        }
        let cx = sx.clamp(3.0, w - 3.0);
        let sy = velocity_to_y(stem.velocity, VELOCITY_PAD_PX, usable_h);
        let stem_h = (bottom_y - sy).max(2.0);

        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(cx - 2.0, sy, 4.0, stem_h),
            fill: accent,
            stroke: if stem.selected {
                selected_color
            } else {
                Draw2dColor::Token(Token::NONE)
            },
            stroke_width: if stem.selected { 1.2 } else { 0.0 },
            opacity: if stem.ghost_velocity.is_some() {
                0.42
            } else if stem.selected {
                0.96
            } else {
                0.82
            },
        });

        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(cx, sy),
            radius: if stem.selected { 4.0 } else { 3.0 },
            fill: if stem.selected {
                selected_color
            } else {
                accent
            },
            stroke: accent,
            stroke_width: 1.0,
            opacity: if stem.ghost_velocity.is_some() {
                0.5
            } else {
                1.0
            },
        });

        if let Some(ghost_vel) = stem.ghost_velocity {
            affected_count += 1;
            let gy = velocity_to_y(ghost_vel, VELOCITY_PAD_PX, usable_h);
            let ghost_h = (bottom_y - gy).max(2.0);
            cmds.push(Draw2dCommand::Rect {
                rect: Rect::new(cx - 2.5, gy, 5.0, ghost_h),
                fill: ghost_color,
                stroke: selected_color,
                stroke_width: 0.9,
                opacity: 0.72,
            });
            cmds.push(Draw2dCommand::Circle {
                center: Vec2::new(cx, gy),
                radius: 3.5,
                fill: selected_color,
                stroke: accent,
                stroke_width: 1.2,
                opacity: 0.95,
            });
        }
    }

    if let Some(ramp) = draft {
        let lo_t = ramp.start_tick.min(ramp.end_tick);
        let hi_t = ramp.start_tick.max(ramp.end_tick);
        let mut pts = Vec::with_capacity(RAMP_SAMPLE_STEPS + 1);
        for step in 0..=RAMP_SAMPLE_STEPS {
            let u = step as f32 / RAMP_SAMPLE_STEPS as f32;
            let sample_t = lo_t + ((hi_t - lo_t) as f32 * u).round() as u64;
            let sample_v = evaluate_velocity_ramp(ramp, sample_t);
            let px = view_state.tick_to_x(sample_t).clamp(2.0, w - 2.0);
            let py = velocity_to_y(sample_v, VELOCITY_PAD_PX, usable_h);
            pts.push(Vec2::new(px, py));
        }
        if pts.len() >= 2 {
            cmds.push(Draw2dCommand::Polyline {
                points: pts.clone(),
                color: selected_color,
                width: 2.0,
                closed: false,
                opacity: 0.94,
            });
            if let (Some(&first), Some(&last)) = (pts.first(), pts.last()) {
                cmds.push(Draw2dCommand::Circle {
                    center: first,
                    radius: 4.5,
                    fill: accent,
                    stroke: selected_color,
                    stroke_width: 1.5,
                    opacity: 1.0,
                });
                cmds.push(Draw2dCommand::Circle {
                    center: last,
                    radius: 4.5,
                    fill: accent,
                    stroke: selected_color,
                    stroke_width: 1.5,
                    opacity: 1.0,
                });
                let readout =
                    format_ramp_readout(ramp.start_velocity, ramp.end_velocity, affected_count);
                let badge_w = 132.0_f32.min((w - 12.0).max(60.0));
                let bx = ((first.x + last.x) * 0.5 - badge_w * 0.5)
                    .clamp(4.0, (w - badge_w - 4.0).max(4.0));
                let by = 4.0_f32;
                cmds.push(Draw2dCommand::RoundedRect {
                    rect: Rect::new(bx, by, badge_w, 18.0),
                    radii: [4.0; 4],
                    fill: Draw2dColor::Token(Token::SURFACE_RAISED),
                    stroke: accent,
                    stroke_width: 1.0,
                    opacity: 0.95,
                });
                cmds.push(Draw2dCommand::text(
                    Rect::new(bx + 6.0, by + 3.0, (badge_w - 12.0).max(20.0), 12.0),
                    readout,
                    10.0,
                    Draw2dColor::Token(Token::ON_SURFACE),
                ));
            }
        }
    }

    if let Some(m) = marquee
        && m.channel == ExprLaneChannel::Velocity
    {
        let mx0 = view_state
            .tick_to_x(m.start_tick.min(m.end_tick))
            .clamp(1.0, w - 1.0);
        let mx1 = view_state
            .tick_to_x(m.start_tick.max(m.end_tick))
            .clamp(1.0, w - 1.0);
        let my0 = VELOCITY_PAD_PX + usable_h * (1.0 - m.max_norm.clamp(0.0, 1.0));
        let my1 = VELOCITY_PAD_PX + usable_h * (1.0 - m.min_norm.clamp(0.0, 1.0));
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

pub fn commit_velocity_ramp(
    bus: &mut TransactionBus,
    registry: &dyn NodeRegistry,
    track_id: TrackId,
    clip_id: ClipId,
    selected_notes: &BTreeSet<NoteId>,
    draft: VelocityRampDraft,
) -> Result<Option<CommitOutcome>, BusError> {
    let project = bus.snapshot();
    let Some(clip) = active_clip(&project, track_id, clip_id) else {
        return Ok(None);
    };
    let lo_t = draft.start_tick.min(draft.end_tick);
    let hi_t = draft.start_tick.max(draft.end_tick);

    let mut commands = Vec::new();
    for (&note_id, note) in &clip.notes {
        let t = note.start_offset.get();
        if (!selected_notes.is_empty() && !selected_notes.contains(&note_id))
            || t < lo_t
            || t > hi_t
        {
            continue;
        }
        let next_vel = evaluate_velocity_ramp(draft, t);
        if next_vel != note.velocity.get() {
            let mut updated = note.clone();
            updated.velocity = MidiVelocity::new(next_vel)?;
            commands.push(Command::UpdateMidiNote {
                track_id,
                clip_id,
                note: updated,
            });
        }
    }
    dispatch_lane_commands(bus, registry, "力度斜坡绘制", commands)
}

pub fn commit_draw_velocity_point(
    bus: &mut TransactionBus,
    registry: &dyn NodeRegistry,
    track_id: TrackId,
    clip_id: ClipId,
    tick: u64,
    velocity: u8,
) -> Result<Option<CommitOutcome>, BusError> {
    let project = bus.snapshot();
    let Some(clip) = active_clip(&project, track_id, clip_id) else {
        return Ok(None);
    };
    let Some(note) = clip
        .notes
        .values()
        .min_by_key(|n| n.start_offset.get().abs_diff(tick))
    else {
        return Ok(None);
    };
    let clamped = velocity.clamp(VELOCITY_MIN as u8, VELOCITY_MAX as u8);
    if note.velocity.get() == clamped {
        return Ok(None);
    }
    let mut updated = note.clone();
    updated.velocity = MidiVelocity::new(clamped)?;
    dispatch_lane_commands(
        bus,
        registry,
        "调整音符力度",
        vec![Command::UpdateMidiNote {
            track_id,
            clip_id,
            note: updated,
        }],
    )
}

pub fn commit_scale_velocities(
    bus: &mut TransactionBus,
    registry: &dyn NodeRegistry,
    track_id: TrackId,
    clip_id: ClipId,
    selected_notes: &BTreeSet<NoteId>,
    factor: f32,
) -> Result<Option<CommitOutcome>, BusError> {
    if !factor.is_finite() || factor <= 0.0 {
        return Ok(None);
    }
    let project = bus.snapshot();
    let Some(clip) = active_clip(&project, track_id, clip_id) else {
        return Ok(None);
    };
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
    dispatch_lane_commands(bus, registry, "缩放音符力度", commands)
}

pub fn commit_reset_velocities(
    bus: &mut TransactionBus,
    registry: &dyn NodeRegistry,
    track_id: TrackId,
    clip_id: ClipId,
    selected_notes: &BTreeSet<NoteId>,
) -> Result<Option<CommitOutcome>, BusError> {
    let project = bus.snapshot();
    let Some(clip) = active_clip(&project, track_id, clip_id) else {
        return Ok(None);
    };
    let default_vel = VELOCITY_DEFAULT as u8;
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
    dispatch_lane_commands(bus, registry, "重置力度通道", commands)
}

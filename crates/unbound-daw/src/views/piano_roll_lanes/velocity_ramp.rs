use std::collections::BTreeSet;

use unbound_daw_core::bus::{Actor, BusError, Command, CommitOutcome, Transaction, TransactionBus};
use unbound_daw_core::id::{ClipId, NoteId, TrackId, TransactionId};
use unbound_daw_core::model::{MidiClip, MidiVelocity, Project};
use unbound_daw_core::patch::{NodeRegistry, NonEmptyString};
use unbound_daw_core::timebase::PPQ;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::piano_roll_lanes::state::{
    ExprLaneKind, LANE_MAX_HEIGHT_PX, LANE_MIN_HEIGHT_PX, LANE_VELOCITY_DEFAULT, LANE_VELOCITY_MAX,
    LANE_VELOCITY_MIN, MarqueeSelectionRect, RampCurveShape, VelocityRampDraft,
    VelocityStemDisplay,
};
use crate::views::viewmodel::PianoRollViewState;

const RAMP_TENSION_GAIN: f32 = 3.0;
const LANE_PAD_PX: f32 = 8.0;
const RAMP_GUIDE_SAMPLES: usize = 24;

pub fn evaluate_ramp_ratio(t: f32, curve: RampCurveShape) -> f32 {
    let clamped_t = if t.is_finite() {
        t.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let tension = curve.tension();
    if tension.abs() < 1e-4 {
        return clamped_t;
    }
    let k = tension * RAMP_TENSION_GAIN;
    let denom = k.exp() - 1.0;
    if denom.abs() < 1e-6 || !denom.is_finite() {
        return clamped_t;
    }
    (((k * clamped_t).exp() - 1.0) / denom).clamp(0.0, 1.0)
}

pub fn interpolate_ramp_velocity(tick: u64, draft: &VelocityRampDraft) -> u8 {
    let v_start = draft
        .start_velocity
        .clamp(LANE_VELOCITY_MIN, LANE_VELOCITY_MAX);
    let v_end = draft
        .end_velocity
        .clamp(LANE_VELOCITY_MIN, LANE_VELOCITY_MAX);
    if draft.start_tick == draft.end_tick {
        return v_end as u8;
    }
    let (lo_t, hi_t, lo_v, hi_v) = if draft.start_tick <= draft.end_tick {
        (draft.start_tick, draft.end_tick, v_start, v_end)
    } else {
        (draft.end_tick, draft.start_tick, v_end, v_start)
    };
    let clamped_tick = tick.clamp(lo_t, hi_t);
    let raw_t = (clamped_tick.saturating_sub(lo_t)) as f32 / (hi_t - lo_t) as f32;
    let curved_t = evaluate_ramp_ratio(raw_t, draft.curve);
    let value = lo_v as f32 + (hi_v - lo_v) as f32 * curved_t;
    value
        .round()
        .clamp(LANE_VELOCITY_MIN as f32, LANE_VELOCITY_MAX as f32) as u8
}

pub fn velocity_to_y(velocity: u8, top_y: f32, usable_h: f32) -> f32 {
    let norm = ExprLaneKind::Velocity.normalize(i32::from(velocity));
    top_y + usable_h * (1.0 - norm)
}

pub fn y_to_velocity(y: f32, lane_height: f32) -> u8 {
    let h = lane_height.clamp(LANE_MIN_HEIGHT_PX, LANE_MAX_HEIGHT_PX);
    let usable_h = (h - LANE_PAD_PX * 2.0).max(12.0);
    let norm = 1.0 - ((y - LANE_PAD_PX) / usable_h).clamp(0.0, 1.0);
    ExprLaneKind::Velocity
        .denormalize(norm)
        .clamp(LANE_VELOCITY_MIN, LANE_VELOCITY_MAX) as u8
}

pub fn collect_velocity_stems(
    clip: Option<&MidiClip>,
    selected_notes: &BTreeSet<NoteId>,
    hovered_note_id: Option<u64>,
    ramp_draft: Option<&VelocityRampDraft>,
) -> Vec<VelocityStemDisplay> {
    let Some(clip) = clip else {
        return Vec::new();
    };
    let mut stems: Vec<VelocityStemDisplay> = clip
        .notes
        .values()
        .map(|note| {
            let tick = note.start_offset.get();
            let selected = selected_notes.contains(&note.id);
            let ghost_velocity = ramp_draft.and_then(|draft| {
                if !draft.active {
                    return None;
                }
                let lo_t = draft.start_tick.min(draft.end_tick);
                let hi_t = draft.start_tick.max(draft.end_tick);
                let in_selection = selected_notes.is_empty() || selected;
                if in_selection && tick >= lo_t && tick <= hi_t {
                    Some(interpolate_ramp_velocity(tick, draft))
                } else {
                    None
                }
            });
            VelocityStemDisplay {
                note_id: note.id,
                tick,
                pitch: note.pitch.get(),
                velocity: note.velocity.get(),
                ghost_velocity,
                selected,
                hovered: hovered_note_id == Some(note.id.get()),
            }
        })
        .collect();
    stems.sort_by_key(|s| (s.tick, s.note_id.get()));
    stems
}

pub fn hit_test_velocity_stem(
    stems: &[VelocityStemDisplay],
    view_state: &PianoRollViewState,
    canvas_width: f32,
    lane_height: f32,
    pos: Vec2,
    handle_radius_px: f32,
) -> Option<NoteId> {
    let w = canvas_width.max(120.0);
    let h = lane_height.clamp(LANE_MIN_HEIGHT_PX, LANE_MAX_HEIGHT_PX);
    let usable_h = (h - LANE_PAD_PX * 2.0).max(12.0);
    let bottom_y = LANE_PAD_PX + usable_h;
    let r = handle_radius_px.max(5.0);
    let r2 = r * r;

    let mut best_dot: Option<(f32, NoteId)> = None;
    for stem in stems {
        let sx = view_state.tick_to_x(stem.tick);
        if sx < -r || sx > w + r {
            continue;
        }
        let sy = velocity_to_y(stem.velocity, LANE_PAD_PX, usable_h);
        let dx = pos.x - sx;
        let dy = pos.y - sy;
        let d2 = dx * dx + dy * dy;
        if d2 <= r2 && best_dot.is_none_or(|(best_d2, _)| d2 < best_d2) {
            best_dot = Some((d2, stem.note_id));
        }
    }
    if let Some((_, id)) = best_dot {
        return Some(id);
    }

    let mut best_bar: Option<(f32, NoteId)> = None;
    for stem in stems {
        let sx = view_state.tick_to_x(stem.tick);
        let sy = velocity_to_y(stem.velocity, LANE_PAD_PX, usable_h);
        let dx = (pos.x - sx).abs();
        if dx <= 4.5
            && pos.y >= sy - 2.0
            && pos.y <= bottom_y + 2.0
            && best_bar.is_none_or(|(best_dx, _)| dx < best_dx)
        {
            best_bar = Some((dx, stem.note_id));
        }
    }
    best_bar.map(|(_, id)| id)
}

fn velocity_stem_color(velocity: u8, is_dark: bool) -> Draw2dColor {
    let ratio = f32::from(velocity) / 127.0;
    if is_dark {
        if ratio >= 0.78 {
            Draw2dColor::Rgba([244, 114, 182, 240])
        } else if ratio >= 0.45 {
            Draw2dColor::Rgba([56, 189, 248, 240])
        } else {
            Draw2dColor::Rgba([96, 165, 250, 210])
        }
    } else if ratio >= 0.78 {
        Draw2dColor::Rgba([190, 24, 93, 235])
    } else if ratio >= 0.45 {
        Draw2dColor::Rgba([2, 132, 199, 235])
    } else {
        Draw2dColor::Rgba([37, 99, 235, 210])
    }
}

#[allow(clippy::too_many_arguments)]
pub fn build_velocity_lane_draw_commands(
    stems: &[VelocityStemDisplay],
    view_state: &PianoRollViewState,
    ramp_draft: Option<&VelocityRampDraft>,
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
    let usable_h = (h - LANE_PAD_PX * 2.0).max(12.0);
    let bottom_y = LANE_PAD_PX + usable_h;
    let selected_stroke = if is_dark {
        Draw2dColor::Rgba([248, 250, 252, 255])
    } else {
        Draw2dColor::Rgba([15, 23, 42, 255])
    };
    let ghost_color = if is_dark {
        Draw2dColor::Rgba([250, 204, 21, 215])
    } else {
        Draw2dColor::Rgba([217, 119, 6, 220])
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

    for (vel_ref, label) in [(96_u8, "96"), (64_u8, "64"), (32_u8, "32")] {
        if cmds.len() + 2 >= budget {
            break;
        }
        let gy = velocity_to_y(vel_ref, LANE_PAD_PX, usable_h);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(2.0, gy),
            end: Vec2::new(w - 2.0, gy),
            color: Draw2dColor::Token(Token::GRID),
            width: 0.6,
            opacity: 0.32,
        });
        cmds.push(
            Draw2dCommand::text(
                Rect::new(4.0, (gy - 6.0).max(2.0), 22.0, 12.0),
                label,
                9.0,
                Draw2dColor::Token(Token::ON_SURFACE),
            )
            .with_opacity(0.6),
        );
    }

    let (vis_start, vis_end) = view_state.visible_tick_range(w);
    let q_step = view_state.quantize_grid.ticks().max(1);
    let bar_ticks = PPQ.saturating_mul(u64::from(time_sig_numerator.max(1)));
    let mut tick = (vis_start / q_step) * q_step;
    while tick <= vis_end && cmds.len() + 48 < budget {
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

    for stem in stems {
        if cmds.len() + 16 >= budget {
            break;
        }
        let sx = view_state.tick_to_x(stem.tick);
        if sx < -6.0 || sx > w + 6.0 {
            continue;
        }
        let clamped_x = sx.clamp(3.0, w - 3.0);
        let sy = velocity_to_y(stem.velocity, LANE_PAD_PX, usable_h);
        let color = velocity_stem_color(stem.velocity, is_dark);
        let stem_w = if stem.selected || stem.hovered {
            4.0
        } else {
            3.0
        };
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(
                clamped_x - stem_w * 0.5,
                sy,
                stem_w,
                (bottom_y - sy).max(2.0),
            ),
            fill: color,
            stroke: if stem.selected {
                selected_stroke
            } else {
                Draw2dColor::Token(Token::NONE)
            },
            stroke_width: if stem.selected { 1.0 } else { 0.0 },
            opacity: if stem.ghost_velocity.is_some() {
                0.38
            } else if stem.selected {
                1.0
            } else {
                0.86
            },
        });
        let dot_r = if stem.selected || stem.hovered {
            4.5
        } else {
            3.6
        };
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(clamped_x, sy),
            radius: dot_r,
            fill: if stem.selected {
                selected_stroke
            } else {
                color
            },
            stroke: color,
            stroke_width: 1.2,
            opacity: if stem.ghost_velocity.is_some() {
                0.45
            } else {
                1.0
            },
        });

        if let Some(ghost_vel) = stem.ghost_velocity
            && cmds.len() + 10 < budget
        {
            let gy = velocity_to_y(ghost_vel, LANE_PAD_PX, usable_h);
            cmds.push(Draw2dCommand::Rect {
                rect: Rect::new(clamped_x - 2.0, gy, 4.0, (bottom_y - gy).max(2.0)),
                fill: ghost_color,
                stroke: Draw2dColor::Token(Token::NONE),
                stroke_width: 0.0,
                opacity: 0.55,
            });
            cmds.push(Draw2dCommand::Circle {
                center: Vec2::new(clamped_x, gy),
                radius: 4.0,
                fill: ghost_color,
                stroke: selected_stroke,
                stroke_width: 1.0,
                opacity: 0.92,
            });
        }
    }

    if let Some(draft) = ramp_draft
        && draft.active
        && cmds.len() + 6 < budget
    {
        let mut poly = Vec::with_capacity(RAMP_GUIDE_SAMPLES + 1);
        for step in 0..=RAMP_GUIDE_SAMPLES {
            let ratio = step as f32 / RAMP_GUIDE_SAMPLES as f32;
            let tick_f = draft.start_tick as f32
                + (draft.end_tick as f32 - draft.start_tick as f32) * ratio;
            let sample_tick = tick_f.max(0.0).round() as u64;
            let sample_vel = interpolate_ramp_velocity(sample_tick, draft);
            let px = view_state.tick_to_x(sample_tick).clamp(2.0, w - 2.0);
            let py = velocity_to_y(sample_vel, LANE_PAD_PX, usable_h);
            poly.push(Vec2::new(px, py));
        }
        cmds.push(Draw2dCommand::Polyline {
            points: poly,
            color: ghost_color,
            width: 2.2,
            closed: false,
            opacity: 0.96,
        });
        let start_pt = Vec2::new(
            view_state.tick_to_x(draft.start_tick).clamp(2.0, w - 2.0),
            velocity_to_y(
                draft
                    .start_velocity
                    .clamp(LANE_VELOCITY_MIN, LANE_VELOCITY_MAX) as u8,
                LANE_PAD_PX,
                usable_h,
            ),
        );
        let end_pt = Vec2::new(
            view_state.tick_to_x(draft.end_tick).clamp(2.0, w - 2.0),
            velocity_to_y(
                draft
                    .end_velocity
                    .clamp(LANE_VELOCITY_MIN, LANE_VELOCITY_MAX) as u8,
                LANE_PAD_PX,
                usable_h,
            ),
        );
        for anchor in [start_pt, end_pt] {
            cmds.push(Draw2dCommand::Circle {
                center: anchor,
                radius: 4.5,
                fill: selected_stroke,
                stroke: ghost_color,
                stroke_width: 1.6,
                opacity: 1.0,
            });
        }
    }

    if let Some(sel) = marquee
        && sel.lane == ExprLaneKind::Velocity
        && cmds.len() + 2 < budget
    {
        let mx0 = view_state
            .tick_to_x(sel.start_tick.min(sel.end_tick))
            .clamp(0.0, w);
        let mx1 = view_state
            .tick_to_x(sel.start_tick.max(sel.end_tick))
            .clamp(0.0, w);
        let my0 = LANE_PAD_PX + usable_h * (1.0 - sel.max_norm.clamp(0.0, 1.0));
        let my1 = LANE_PAD_PX + usable_h * (1.0 - sel.min_norm.clamp(0.0, 1.0));
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(mx0, my0, (mx1 - mx0).max(2.0), (my1 - my0).max(2.0)),
            fill: Draw2dColor::Token(Token::SELECTION),
            stroke: selected_stroke,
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

fn next_id_raw(project: &Project, offset: u64) -> u64 {
    project.id_allocator.peek_next().saturating_add(offset)
}

fn dispatch_velocity_commands(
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

pub fn commit_velocity_ramp(
    bus: &mut TransactionBus,
    registry: &dyn NodeRegistry,
    track_id: TrackId,
    clip_id: ClipId,
    selected_notes: &BTreeSet<NoteId>,
    draft: &VelocityRampDraft,
) -> Result<Option<CommitOutcome>, BusError> {
    let project = bus.snapshot();
    let Some(clip) = project
        .tracks
        .get(&track_id)
        .and_then(|t| t.clips.get(&clip_id))
    else {
        return Ok(None);
    };
    let lo_t = draft.start_tick.min(draft.end_tick);
    let hi_t = draft.start_tick.max(draft.end_tick);
    let mut commands = Vec::new();
    for (&note_id, note) in &clip.notes {
        let t = note.start_offset.get();
        if (!selected_notes.is_empty() && !selected_notes.contains(&note_id)) || t < lo_t || t > hi_t
        {
            continue;
        }
        let target = interpolate_ramp_velocity(t, draft);
        if target != note.velocity.get() {
            let mut updated = note.clone();
            updated.velocity = MidiVelocity::new(target)?;
            commands.push(Command::UpdateMidiNote {
                track_id,
                clip_id,
                note: updated,
            });
        }
    }
    dispatch_velocity_commands(bus, registry, "批量绘制力度斜坡", commands)
}

pub fn commit_velocity_draw(
    bus: &mut TransactionBus,
    registry: &dyn NodeRegistry,
    track_id: TrackId,
    clip_id: ClipId,
    tick: u64,
    velocity: u8,
) -> Result<Option<CommitOutcome>, BusError> {
    let project = bus.snapshot();
    let Some(clip) = project
        .tracks
        .get(&track_id)
        .and_then(|t| t.clips.get(&clip_id))
    else {
        return Ok(None);
    };
    let Some(note) = clip
        .notes
        .values()
        .min_by_key(|n| n.start_offset.get().abs_diff(tick))
    else {
        return Ok(None);
    };
    let target = velocity.clamp(LANE_VELOCITY_MIN as u8, LANE_VELOCITY_MAX as u8);
    if note.velocity.get() == target {
        return Ok(None);
    }
    let mut updated = note.clone();
    updated.velocity = MidiVelocity::new(target)?;
    dispatch_velocity_commands(
        bus,
        registry,
        "编辑音符力度",
        vec![Command::UpdateMidiNote {
            track_id,
            clip_id,
            note: updated,
        }],
    )
}

pub fn commit_velocity_scale(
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
    let Some(clip) = project
        .tracks
        .get(&track_id)
        .and_then(|t| t.clips.get(&clip_id))
    else {
        return Ok(None);
    };
    let mut commands = Vec::new();
    for (&note_id, note) in &clip.notes {
        if !selected_notes.is_empty() && !selected_notes.contains(&note_id) {
            continue;
        }
        let target = (f32::from(note.velocity.get()) * factor)
            .round()
            .clamp(LANE_VELOCITY_MIN as f32, LANE_VELOCITY_MAX as f32) as u8;
        if target != note.velocity.get() {
            let mut updated = note.clone();
            updated.velocity = MidiVelocity::new(target)?;
            commands.push(Command::UpdateMidiNote {
                track_id,
                clip_id,
                note: updated,
            });
        }
    }
    dispatch_velocity_commands(bus, registry, "缩放选中音符力度", commands)
}

pub fn commit_velocity_reset(
    bus: &mut TransactionBus,
    registry: &dyn NodeRegistry,
    track_id: TrackId,
    clip_id: ClipId,
    selected_notes: &BTreeSet<NoteId>,
) -> Result<Option<CommitOutcome>, BusError> {
    let project = bus.snapshot();
    let Some(clip) = project
        .tracks
        .get(&track_id)
        .and_then(|t| t.clips.get(&clip_id))
    else {
        return Ok(None);
    };
    let target = LANE_VELOCITY_DEFAULT as u8;
    let mut commands = Vec::new();
    for (&note_id, note) in &clip.notes {
        if (!selected_notes.is_empty() && !selected_notes.contains(&note_id))
            || note.velocity.get() == target
        {
            continue;
        }
        let mut updated = note.clone();
        updated.velocity = MidiVelocity::new(target)?;
        commands.push(Command::UpdateMidiNote {
            track_id,
            clip_id,
            note: updated,
        });
    }
    dispatch_velocity_commands(bus, registry, "重置音符力度", commands)
}

use std::collections::BTreeSet;

use unbound_daw_core::bus::{BusError, Command, CommitOutcome, TransactionBus};
use unbound_daw_core::id::{ClipId, NoteId, TrackId};
use unbound_daw_core::model::{MidiNote, MidiPitch, MidiVelocity, ModelError};
use unbound_daw_core::patch::NodeRegistry;
use unbound_daw_core::timebase::{Tick, TickDuration};

use crate::views::piano_roll_expr::ops::dispatch_commands;
use crate::views::piano_roll_expr::types::{
    EXPR_MAX_TIMING_JITTER_TICKS, EXPR_MAX_VELOCITY_JITTER, HumanizeConfig, ScaleGuideConfig,
    VELOCITY_MAX, VELOCITY_MIN,
};

pub fn commit_apply_scale_snap(
    bus: &mut TransactionBus,
    registry: &dyn NodeRegistry,
    track_id: TrackId,
    clip_id: ClipId,
    selected_notes: &BTreeSet<NoteId>,
    scale: ScaleGuideConfig,
) -> Result<Option<CommitOutcome>, BusError> {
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
        let snapped = scale
            .kind
            .snap_pitch(scale.root_pitch_class, note.pitch.get());
        if snapped != note.pitch.get() {
            let mut updated = note.clone();
            updated.pitch = MidiPitch::new(snapped)?;
            commands.push(Command::UpdateMidiNote {
                track_id,
                clip_id,
                note: updated,
            });
        }
    }
    dispatch_commands(bus, registry, "音阶吸附音符", commands)
}

pub fn commit_apply_legato(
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
    let mut targets: Vec<&MidiNote> = clip
        .notes
        .values()
        .filter(|n| selected_notes.is_empty() || selected_notes.contains(&n.id))
        .collect();
    if targets.len() < 2 {
        return Ok(None);
    }
    targets.sort_by_key(|n| (n.start_offset.get(), n.pitch.get(), n.id.get()));

    let clip_dur = clip.duration.get();
    let mut commands = Vec::new();
    for idx in 0..targets.len() {
        let note = targets[idx];
        let start = note.start_offset.get();
        let next_start = targets[idx + 1..]
            .iter()
            .map(|other| other.start_offset.get())
            .find(|&other_start| other_start > start);
        let Some(target_end) = next_start else {
            continue;
        };
        let next_dur = target_end.min(clip_dur).saturating_sub(start).max(1);
        if next_dur != note.duration.get() {
            let mut updated = note.clone();
            updated.duration = TickDuration::new(next_dur).map_err(ModelError::from)?;
            commands.push(Command::UpdateMidiNote {
                track_id,
                clip_id,
                note: updated,
            });
        }
    }
    dispatch_commands(bus, registry, "音符连奏化", commands)
}

fn deterministic_signed_unit(seed: u64, salt: u64) -> f64 {
    let mut x = seed ^ salt.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^= x >> 31;
    let unit = ((x >> 11) as f64) / ((1_u64 << 53) as f64);
    unit * 2.0 - 1.0
}

pub fn commit_apply_humanize(
    bus: &mut TransactionBus,
    registry: &dyn NodeRegistry,
    track_id: TrackId,
    clip_id: ClipId,
    selected_notes: &BTreeSet<NoteId>,
    config: HumanizeConfig,
) -> Result<Option<CommitOutcome>, BusError> {
    if config.timing_strength_pct == 0 && config.velocity_strength_pct == 0 {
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
    let clip_dur = clip.duration.get();
    let max_tick_jitter = (f64::from(config.timing_strength_pct.min(100)) / 100.0)
        * (EXPR_MAX_TIMING_JITTER_TICKS as f64);
    let max_vel_jitter = (f64::from(config.velocity_strength_pct.min(100)) / 100.0)
        * f64::from(EXPR_MAX_VELOCITY_JITTER);

    let mut commands = Vec::new();
    for (&note_id, note) in &clip.notes {
        if !selected_notes.is_empty() && !selected_notes.contains(&note_id) {
            continue;
        }
        let dt = (deterministic_signed_unit(config.seed, note_id.get().wrapping_mul(3) ^ 1)
            * max_tick_jitter)
            .round() as i64;
        let dv = (deterministic_signed_unit(config.seed, note_id.get().wrapping_mul(7) ^ 2)
            * max_vel_jitter)
            .round() as i16;

        let max_start = clip_dur.saturating_sub(note.duration.get());
        let raw_start = if dt < 0 {
            note.start_offset.get().saturating_sub(dt.unsigned_abs())
        } else {
            note.start_offset.get().saturating_add(dt as u64)
        };
        let next_start = raw_start.min(max_start);
        let next_vel = (i16::from(note.velocity.get()) + dv)
            .clamp(VELOCITY_MIN as i16, VELOCITY_MAX as i16) as u8;

        if next_start != note.start_offset.get() || next_vel != note.velocity.get() {
            let mut updated = note.clone();
            updated.start_offset = Tick::new(next_start);
            updated.velocity = MidiVelocity::new(next_vel)?;
            commands.push(Command::UpdateMidiNote {
                track_id,
                clip_id,
                note: updated,
            });
        }
    }
    dispatch_commands(bus, registry, "人性化微时序与力度微调", commands)
}

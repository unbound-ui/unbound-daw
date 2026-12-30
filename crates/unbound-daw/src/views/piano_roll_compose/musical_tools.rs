use std::collections::BTreeSet;

use unbound_daw_core::bus::{Actor, BusError, Command, CommitOutcome, Transaction, TransactionBus};
use unbound_daw_core::id::{ClipId, NoteId, TrackId, TransactionId};
use unbound_daw_core::model::{MidiClip, MidiNote, MidiPitch, MidiVelocity, ModelError, Project};
use unbound_daw_core::patch::{NodeRegistry, NonEmptyString};
use unbound_daw_core::timebase::{Tick, TickDuration};

use crate::views::piano_roll_compose::copy::{
    COPY_TX_INVERT, COPY_TX_LEGATO, COPY_TX_STRUM, COPY_TX_TRANSPOSE,
};
use crate::views::piano_roll_compose::scale_fold::{MIDI_MAX_PITCH, ScaleSpec};

pub const MIN_STRUM_STEP_TICKS: u64 = 5;
pub const MAX_STRUM_STEP_TICKS: u64 = 240;
pub const DEFAULT_STRUM_STEP_TICKS: u64 = 30;
pub const DEFAULT_CHORD_WINDOW_TICKS: u64 = 24;
pub const MIN_VELOCITY_SLOPE_PCT: i8 = -80;
pub const MAX_VELOCITY_SLOPE_PCT: i8 = 80;
pub const MIDI_VELOCITY_MIN: u8 = 1;
pub const MIDI_VELOCITY_MAX: u8 = 127;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LegatoConfig {
    pub gap_ticks: u64,
    pub trim_overlaps: bool,
    pub extend_last_to_clip_end: bool,
}

impl Default for LegatoConfig {
    fn default() -> Self {
        Self {
            gap_ticks: 0,
            trim_overlaps: true,
            extend_last_to_clip_end: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StrumDirection {
    #[default]
    Up,
    Down,
    Alternate,
}

impl StrumDirection {
    pub const fn next(self) -> Self {
        match self {
            Self::Up => Self::Down,
            Self::Down => Self::Alternate,
            Self::Alternate => Self::Up,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StrumConfig {
    pub direction: StrumDirection,
    pub step_ticks: u64,
    pub chord_window_ticks: u64,
    pub velocity_slope_pct: i8,
}

impl Default for StrumConfig {
    fn default() -> Self {
        Self {
            direction: StrumDirection::Up,
            step_ticks: DEFAULT_STRUM_STEP_TICKS,
            chord_window_ticks: DEFAULT_CHORD_WINDOW_TICKS,
            velocity_slope_pct: -12,
        }
    }
}

impl StrumConfig {
    pub fn adjust_step(&mut self, delta: i64) -> bool {
        let raw = if delta < 0 {
            self.step_ticks.saturating_sub(delta.unsigned_abs())
        } else {
            self.step_ticks.saturating_add(delta as u64)
        };
        let clamped = raw.clamp(MIN_STRUM_STEP_TICKS, MAX_STRUM_STEP_TICKS);
        if clamped == self.step_ticks {
            return false;
        }
        self.step_ticks = clamped;
        true
    }

    pub fn adjust_velocity_slope(&mut self, delta: i8) -> bool {
        let next = (i16::from(self.velocity_slope_pct) + i16::from(delta)).clamp(
            i16::from(MIN_VELOCITY_SLOPE_PCT),
            i16::from(MAX_VELOCITY_SLOPE_PCT),
        ) as i8;
        if next == self.velocity_slope_pct {
            return false;
        }
        self.velocity_slope_pct = next;
        true
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransposeMode {
    Semitones(i8),
    Octaves(i8),
    ScaleDegrees { spec: ScaleSpec, degrees: i8 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum InvertPivotMode {
    #[default]
    SelectionCenter,
    FirstNote,
    FixedPitch(u8),
}

impl InvertPivotMode {
    pub const fn cycle(self) -> Self {
        match self {
            Self::SelectionCenter => Self::FirstNote,
            Self::FirstNote => Self::FixedPitch(60),
            Self::FixedPitch(_) => Self::SelectionCenter,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct InvertConfig {
    pub pivot: InvertPivotMode,
    pub snap_to_scale: Option<ScaleSpec>,
}

fn active_clip(project: &Project, track_id: TrackId, clip_id: ClipId) -> Option<&MidiClip> {
    project.tracks.get(&track_id)?.clips.get(&clip_id)
}

fn collect_target_notes<'a>(
    clip: &'a MidiClip,
    selected_notes: &BTreeSet<NoteId>,
) -> Vec<&'a MidiNote> {
    let mut targets: Vec<&MidiNote> = clip
        .notes
        .values()
        .filter(|note| selected_notes.is_empty() || selected_notes.contains(&note.id))
        .collect();
    targets.sort_by_key(|n| (n.start_offset.get(), n.pitch.get(), n.id.get()));
    targets
}

fn dispatch_atomic_note_commands(
    bus: &mut TransactionBus,
    registry: &dyn NodeRegistry,
    label: &str,
    commands: Vec<Command>,
) -> Result<Option<CommitOutcome>, BusError> {
    if commands.is_empty() {
        return Ok(None);
    }
    let snapshot = bus.snapshot();
    let tx_id = TransactionId::new(snapshot.id_allocator.peek_next().saturating_add(1));
    let Ok(label) = NonEmptyString::new(label).or_else(|_| NonEmptyString::new(COPY_TX_LEGATO))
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

pub fn commit_compose_legato(
    bus: &mut TransactionBus,
    registry: &dyn NodeRegistry,
    track_id: TrackId,
    clip_id: ClipId,
    selected_notes: &BTreeSet<NoteId>,
    config: LegatoConfig,
) -> Result<Option<CommitOutcome>, BusError> {
    let project = bus.snapshot();
    let Some(clip) = active_clip(&project, track_id, clip_id) else {
        return Ok(None);
    };
    let targets = collect_target_notes(clip, selected_notes);
    if targets.is_empty() {
        return Ok(None);
    }

    let clip_dur = clip.duration.get();
    let mut commands = Vec::new();
    for (idx, note) in targets.iter().enumerate() {
        let start = note.start_offset.get();
        let next_start = targets[idx + 1..]
            .iter()
            .map(|other| other.start_offset.get())
            .find(|&other_start| other_start > start);

        let target_end = match next_start {
            Some(next) => next.min(clip_dur).saturating_sub(config.gap_ticks),
            None if config.extend_last_to_clip_end => clip_dur.saturating_sub(config.gap_ticks),
            None => continue,
        };

        let current_end = start.saturating_add(note.duration.get());
        if !config.trim_overlaps && current_end >= target_end {
            continue;
        }
        let max_dur = clip_dur.saturating_sub(start).max(1);
        let next_dur = target_end.saturating_sub(start).clamp(1, max_dur);
        if next_dur != note.duration.get() {
            let mut updated = (*note).clone();
            updated.duration = TickDuration::new(next_dur).map_err(ModelError::from)?;
            commands.push(Command::UpdateMidiNote {
                track_id,
                clip_id,
                note: updated,
            });
        }
    }

    dispatch_atomic_note_commands(bus, registry, COPY_TX_LEGATO, commands)
}

pub fn commit_compose_strum(
    bus: &mut TransactionBus,
    registry: &dyn NodeRegistry,
    track_id: TrackId,
    clip_id: ClipId,
    selected_notes: &BTreeSet<NoteId>,
    config: StrumConfig,
) -> Result<Option<CommitOutcome>, BusError> {
    let project = bus.snapshot();
    let Some(clip) = active_clip(&project, track_id, clip_id) else {
        return Ok(None);
    };
    let targets = collect_target_notes(clip, selected_notes);
    if targets.len() < 2 {
        return Ok(None);
    }

    let step = config
        .step_ticks
        .clamp(MIN_STRUM_STEP_TICKS, MAX_STRUM_STEP_TICKS);
    let slope_pct = config
        .velocity_slope_pct
        .clamp(MIN_VELOCITY_SLOPE_PCT, MAX_VELOCITY_SLOPE_PCT);
    let clip_dur = clip.duration.get();

    let mut groups: Vec<Vec<&MidiNote>> = Vec::new();
    for note in targets {
        let start = note.start_offset.get();
        let belongs_to_last = groups.last().is_some_and(|group| {
            let anchor = group[0].start_offset.get();
            start.saturating_sub(anchor) <= config.chord_window_ticks
        });
        if belongs_to_last {
            if let Some(last) = groups.last_mut() {
                last.push(note);
            }
        } else {
            groups.push(vec![note]);
        }
    }

    let mut commands = Vec::new();
    let mut chord_index = 0usize;
    for mut group in groups {
        if group.len() < 2 {
            continue;
        }
        let ascending = match config.direction {
            StrumDirection::Up => true,
            StrumDirection::Down => false,
            StrumDirection::Alternate => chord_index.is_multiple_of(2),
        };
        chord_index += 1;

        if ascending {
            group.sort_by_key(|n| (n.pitch.get(), n.id.get()));
        } else {
            group.sort_by_key(|n| (std::cmp::Reverse(n.pitch.get()), n.id.get()));
        }

        let anchor_start = group
            .iter()
            .map(|n| n.start_offset.get())
            .min()
            .unwrap_or(0);
        let denom = (group.len() - 1) as f32;

        for (order_idx, note) in group.iter().enumerate() {
            let offset = step.saturating_mul(order_idx as u64);
            let max_start = clip_dur.saturating_sub(1);
            let next_start = anchor_start.saturating_add(offset).min(max_start);
            let orig_end = note
                .start_offset
                .get()
                .saturating_add(note.duration.get())
                .min(clip_dur);
            let max_dur = clip_dur.saturating_sub(next_start).max(1);
            let next_dur = if orig_end > next_start {
                orig_end.saturating_sub(next_start).clamp(1, max_dur)
            } else {
                note.duration.get().clamp(1, max_dur)
            };

            let progress = (order_idx as f32) / denom;
            let vel_factor = 1.0 + (f32::from(slope_pct) / 100.0) * progress;
            let next_vel = (f32::from(note.velocity.get()) * vel_factor)
                .round()
                .clamp(f32::from(MIDI_VELOCITY_MIN), f32::from(MIDI_VELOCITY_MAX))
                as u8;

            if next_start != note.start_offset.get()
                || next_dur != note.duration.get()
                || next_vel != note.velocity.get()
            {
                let mut updated = (*note).clone();
                updated.start_offset = Tick::new(next_start);
                updated.duration = TickDuration::new(next_dur).map_err(ModelError::from)?;
                updated.velocity = MidiVelocity::new(next_vel)?;
                commands.push(Command::UpdateMidiNote {
                    track_id,
                    clip_id,
                    note: updated,
                });
            }
        }
    }

    dispatch_atomic_note_commands(bus, registry, COPY_TX_STRUM, commands)
}

pub fn commit_compose_transpose(
    bus: &mut TransactionBus,
    registry: &dyn NodeRegistry,
    track_id: TrackId,
    clip_id: ClipId,
    selected_notes: &BTreeSet<NoteId>,
    mode: TransposeMode,
) -> Result<Option<CommitOutcome>, BusError> {
    let project = bus.snapshot();
    let Some(clip) = active_clip(&project, track_id, clip_id) else {
        return Ok(None);
    };
    let targets = collect_target_notes(clip, selected_notes);
    if targets.is_empty() {
        return Ok(None);
    }

    let mut commands = Vec::new();
    for note in targets {
        let cur = note.pitch.get();
        let next = match mode {
            TransposeMode::Semitones(delta) => {
                (i16::from(cur) + i16::from(delta)).clamp(0, i16::from(MIDI_MAX_PITCH)) as u8
            }
            TransposeMode::Octaves(octaves) => {
                (i16::from(cur) + i16::from(octaves) * 12).clamp(0, i16::from(MIDI_MAX_PITCH)) as u8
            }
            TransposeMode::ScaleDegrees { spec, degrees } => {
                spec.transpose_by_degrees(cur, i16::from(degrees))
            }
        };
        if next != cur {
            let mut updated = note.clone();
            updated.pitch = MidiPitch::new(next)?;
            commands.push(Command::UpdateMidiNote {
                track_id,
                clip_id,
                note: updated,
            });
        }
    }

    dispatch_atomic_note_commands(bus, registry, COPY_TX_TRANSPOSE, commands)
}

pub fn commit_compose_invert(
    bus: &mut TransactionBus,
    registry: &dyn NodeRegistry,
    track_id: TrackId,
    clip_id: ClipId,
    selected_notes: &BTreeSet<NoteId>,
    config: InvertConfig,
) -> Result<Option<CommitOutcome>, BusError> {
    let project = bus.snapshot();
    let Some(clip) = active_clip(&project, track_id, clip_id) else {
        return Ok(None);
    };
    let targets = collect_target_notes(clip, selected_notes);
    if targets.is_empty() {
        return Ok(None);
    }

    let pivot_twice: i16 = match config.pivot {
        InvertPivotMode::SelectionCenter => {
            let min_p = targets
                .iter()
                .map(|n| i16::from(n.pitch.get()))
                .min()
                .unwrap_or(60);
            let max_p = targets
                .iter()
                .map(|n| i16::from(n.pitch.get()))
                .max()
                .unwrap_or(60);
            min_p + max_p
        }
        InvertPivotMode::FirstNote => i16::from(targets[0].pitch.get()) * 2,
        InvertPivotMode::FixedPitch(p) => i16::from(p.min(MIDI_MAX_PITCH)) * 2,
    };

    let mut commands = Vec::new();
    for note in targets {
        let cur = note.pitch.get();
        let mirrored = (pivot_twice - i16::from(cur)).clamp(0, i16::from(MIDI_MAX_PITCH)) as u8;
        let next = match config.snap_to_scale {
            Some(spec) => spec.snap_pitch(mirrored),
            None => mirrored,
        };
        if next != cur {
            let mut updated = note.clone();
            updated.pitch = MidiPitch::new(next)?;
            commands.push(Command::UpdateMidiNote {
                track_id,
                clip_id,
                note: updated,
            });
        }
    }

    dispatch_atomic_note_commands(bus, registry, COPY_TX_INVERT, commands)
}

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::bus::{Actor, Command, Transaction};
use crate::groove_pool::resolve_clip_groove_template;
use crate::id::{ClipId, NoteId, TrackId, TransactionId};
use crate::model::{MidiPitch, MidiVelocity, Project};
use crate::patch::NonEmptyString;
use crate::timebase::{Tick, TickDuration};

use super::scale_lock::{
    ForceScaleDirection, ForceToScaleConfig, MIDI_MAX_PITCH, MIDI_MIN_PITCH, ScaleLockConfig,
    plan_force_to_scale,
};
use super::transforms::{
    ChordInversionDirection, CleanupConfig, HumanizeConfig, LegatoConfig, MIDI_VELOCITY_MAX,
    MIDI_VELOCITY_MIN, NoteTransformPlan, StrumConfig, TimeScaleMode, plan_chord_inversion,
    plan_cleanup, plan_humanize, plan_legato, plan_reverse_horizontal, plan_strum, plan_time_scale,
};

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum MidiComposeProError {
    #[error("track {} not found", .0.get())]
    TrackNotFound(TrackId),
    #[error("midi clip {} not found on track {}", clip_id.get(), track_id.get())]
    ClipNotFound { track_id: TrackId, clip_id: ClipId },
    #[error("track {} is frozen and cannot be edited", .0.get())]
    TrackFrozen(TrackId),
    #[error("no editable clips configured in multi-clip session")]
    NoEditableClips,
    #[error("transaction label cannot be empty")]
    InvalidTransactionLabel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ClipEditRole {
    #[default]
    Editable,
    GhostReference,
    Hidden,
}

impl ClipEditRole {
    pub const ALL: [Self; 3] = [Self::Editable, Self::GhostReference, Self::Hidden];

    pub const fn is_editable(self) -> bool {
        matches!(self, Self::Editable)
    }

    pub const fn is_visible(self) -> bool {
        !matches!(self, Self::Hidden)
    }

    pub const fn next(self) -> Self {
        match self {
            Self::Editable => Self::GhostReference,
            Self::GhostReference => Self::Hidden,
            Self::Hidden => Self::Editable,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ClipKey {
    pub track_id: TrackId,
    pub clip_id: ClipId,
}

impl PartialOrd for ClipKey {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for ClipKey {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.track_id
            .get()
            .cmp(&other.track_id.get())
            .then_with(|| self.clip_id.get().cmp(&other.clip_id.get()))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct JointNoteRef {
    pub track_id: TrackId,
    pub clip_id: ClipId,
    pub note_id: NoteId,
}

impl PartialOrd for JointNoteRef {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for JointNoteRef {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.track_id
            .get()
            .cmp(&other.track_id.get())
            .then_with(|| self.clip_id.get().cmp(&other.clip_id.get()))
            .then_with(|| self.note_id.get().cmp(&other.note_id.get()))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MultiClipSlot {
    pub key: ClipKey,
    pub role: ClipEditRole,
    pub track_color_index: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GlobalMidiNoteView {
    pub note_ref: JointNoteRef,
    pub role: ClipEditRole,
    pub is_primary: bool,
    pub is_selected: bool,
    pub track_color_index: u8,
    pub global_start_tick: u64,
    pub duration_ticks: u64,
    pub pitch: u8,
    pub velocity: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MultiClipSession {
    pub primary: ClipKey,
    pub slots: BTreeMap<ClipKey, MultiClipSlot>,
    pub selection: BTreeSet<JointNoteRef>,
}

impl MultiClipSession {
    pub fn from_project(project: &Project, primary: ClipKey) -> Result<Self, MidiComposeProError> {
        let primary_track = project
            .tracks
            .get(&primary.track_id)
            .ok_or(MidiComposeProError::TrackNotFound(primary.track_id))?;
        if !primary_track.clips.contains_key(&primary.clip_id) {
            return Err(MidiComposeProError::ClipNotFound {
                track_id: primary.track_id,
                clip_id: primary.clip_id,
            });
        }

        let mut slots = BTreeMap::new();
        for (&track_id, track) in &project.tracks {
            for &clip_id in track.clips.keys() {
                let key = ClipKey { track_id, clip_id };
                let role = if key == primary {
                    ClipEditRole::Editable
                } else {
                    ClipEditRole::GhostReference
                };
                slots.insert(
                    key,
                    MultiClipSlot {
                        key,
                        role,
                        track_color_index: track.color_index,
                    },
                );
            }
        }

        Ok(Self {
            primary,
            slots,
            selection: BTreeSet::new(),
        })
    }

    pub fn set_clip_role(&mut self, key: ClipKey, role: ClipEditRole) -> bool {
        if let Some(slot) = self.slots.get_mut(&key) {
            let changed = slot.role != role;
            slot.role = role;
            if !role.is_editable() {
                self.selection
                    .retain(|n| n.track_id != key.track_id || n.clip_id != key.clip_id);
            }
            return changed;
        }
        false
    }

    pub fn set_track_role(&mut self, track_id: TrackId, role: ClipEditRole) -> usize {
        let mut changed = 0usize;
        for (key, slot) in &mut self.slots {
            if key.track_id == track_id && slot.role != role {
                slot.role = role;
                changed += 1;
            }
        }
        if !role.is_editable() {
            self.selection.retain(|n| n.track_id != track_id);
        }
        changed
    }

    pub fn editable_keys(&self) -> Vec<ClipKey> {
        self.slots
            .values()
            .filter(|slot| slot.role.is_editable())
            .map(|slot| slot.key)
            .collect()
    }

    pub fn collect_global_notes(&self, project: &Project) -> Vec<GlobalMidiNoteView> {
        let mut out = Vec::new();
        for (key, slot) in &self.slots {
            if !slot.role.is_visible() {
                continue;
            }
            let Some(track) = project.tracks.get(&key.track_id) else {
                continue;
            };
            let Some(clip) = track.clips.get(&key.clip_id) else {
                continue;
            };
            let clip_start = clip.start.get();
            for (&note_id, note) in &clip.notes {
                let note_ref = JointNoteRef {
                    track_id: key.track_id,
                    clip_id: key.clip_id,
                    note_id,
                };
                out.push(GlobalMidiNoteView {
                    note_ref,
                    role: slot.role,
                    is_primary: *key == self.primary,
                    is_selected: self.selection.contains(&note_ref),
                    track_color_index: track.color_index,
                    global_start_tick: clip_start.saturating_add(note.start_offset.get()),
                    duration_ticks: note.duration.get(),
                    pitch: note.pitch.get(),
                    velocity: note.velocity.get(),
                });
            }
        }
        out.sort_by_key(|n| {
            (
                n.role.is_editable(),
                n.is_primary,
                n.global_start_tick,
                n.pitch,
                n.note_ref,
            )
        });
        out
    }

    pub fn select_in_global_box(
        &mut self,
        project: &Project,
        min_tick: u64,
        max_tick: u64,
        min_pitch: u8,
        max_pitch: u8,
        additive: bool,
    ) -> usize {
        if !additive {
            self.selection.clear();
        }
        let lo_tick = min_tick.min(max_tick);
        let hi_tick = min_tick.max(max_tick);
        let lo_pitch = min_pitch.min(max_pitch);
        let hi_pitch = min_pitch.max(max_pitch);

        for item in self.collect_global_notes(project) {
            if !item.role.is_editable() {
                continue;
            }
            let note_end = item.global_start_tick.saturating_add(item.duration_ticks);
            let time_overlaps = note_end > lo_tick && item.global_start_tick <= hi_tick;
            let pitch_in_box = item.pitch >= lo_pitch && item.pitch <= hi_pitch;
            if time_overlaps && pitch_in_box {
                self.selection.insert(item.note_ref);
            }
        }
        self.selection.len()
    }

    fn selected_ids_for_clip(&self, key: ClipKey) -> BTreeSet<NoteId> {
        self.selection
            .iter()
            .filter(|r| r.track_id == key.track_id && r.clip_id == key.clip_id)
            .map(|r| r.note_id)
            .collect()
    }

    fn validate_editable_targets(
        &self,
        project: &Project,
    ) -> Result<Vec<ClipKey>, MidiComposeProError> {
        let keys = self.editable_keys();
        if keys.is_empty() {
            return Err(MidiComposeProError::NoEditableClips);
        }
        for key in &keys {
            let track = project
                .tracks
                .get(&key.track_id)
                .ok_or(MidiComposeProError::TrackNotFound(key.track_id))?;
            if track.freeze_state.is_frozen() {
                return Err(MidiComposeProError::TrackFrozen(key.track_id));
            }
            if !track.clips.contains_key(&key.clip_id) {
                return Err(MidiComposeProError::ClipNotFound {
                    track_id: key.track_id,
                    clip_id: key.clip_id,
                });
            }
        }
        Ok(keys)
    }

    fn build_transaction(
        tx_id: TransactionId,
        label: &str,
        commands: Vec<Command>,
    ) -> Result<Option<Transaction>, MidiComposeProError> {
        if commands.is_empty() {
            return Ok(None);
        }
        let non_empty =
            NonEmptyString::new(label).map_err(|_| MidiComposeProError::InvalidTransactionLabel)?;
        Ok(Some(Transaction {
            id: tx_id,
            actor: Actor::Human,
            label: non_empty,
            commands,
        }))
    }

    pub fn build_joint_move_transpose_tx(
        &self,
        project: &Project,
        tx_id: TransactionId,
        label: &str,
        delta_ticks: i64,
        delta_semitones: i16,
        scale_lock: Option<ScaleLockConfig>,
    ) -> Result<Option<Transaction>, MidiComposeProError> {
        let keys = self.validate_editable_targets(project)?;
        let has_global_selection = !self.selection.is_empty();
        let mut commands = Vec::new();

        for key in keys {
            let selected = self.selected_ids_for_clip(key);
            if has_global_selection && selected.is_empty() {
                continue;
            }
            let track = &project.tracks[&key.track_id];
            let clip = &track.clips[&key.clip_id];
            let clip_len = clip.duration.get();
            let max_start = clip_len.saturating_sub(1);

            for (note_id, note) in &clip.notes {
                if has_global_selection && !selected.contains(note_id) {
                    continue;
                }
                let raw_start = (note.start_offset.get() as i64).saturating_add(delta_ticks);
                let new_start = raw_start.max(0).min(max_start as i64) as u64;
                let max_dur = clip_len.saturating_sub(new_start).max(1);
                let new_dur = note.duration.get().min(max_dur).max(1);

                let shifted_pitch = if let Some(lock) = scale_lock
                    && lock.mode.enforces_in_scale_input()
                {
                    let raw_pitch = (i32::from(note.pitch.get()) + i32::from(delta_semitones))
                        .clamp(i32::from(MIDI_MIN_PITCH), i32::from(MIDI_MAX_PITCH))
                        as u8;
                    let dir = if delta_semitones > 0 {
                        ForceScaleDirection::Up
                    } else if delta_semitones < 0 {
                        ForceScaleDirection::Down
                    } else {
                        ForceScaleDirection::Nearest
                    };
                    lock.snap_pitch(raw_pitch, dir)
                } else {
                    (i32::from(note.pitch.get()) + i32::from(delta_semitones))
                        .clamp(i32::from(MIDI_MIN_PITCH), i32::from(MIDI_MAX_PITCH))
                        as u8
                };

                let next_start = Tick::new(new_start);
                let next_dur = TickDuration::new(new_dur).unwrap_or(note.duration);
                let next_pitch = MidiPitch::new(shifted_pitch).unwrap_or(note.pitch);

                if next_start != note.start_offset
                    || next_dur != note.duration
                    || next_pitch != note.pitch
                {
                    let mut next_note = note.clone();
                    next_note.start_offset = next_start;
                    next_note.duration = next_dur;
                    next_note.pitch = next_pitch;
                    commands.push(Command::UpdateMidiNote {
                        track_id: key.track_id,
                        clip_id: key.clip_id,
                        note: next_note,
                    });
                }
            }
        }

        Self::build_transaction(tx_id, label, commands)
    }

    pub fn build_joint_scale_velocity_tx(
        &self,
        project: &Project,
        tx_id: TransactionId,
        label: &str,
        scale_factor: f64,
    ) -> Result<Option<Transaction>, MidiComposeProError> {
        let keys = self.validate_editable_targets(project)?;
        let has_global_selection = !self.selection.is_empty();
        let factor = if scale_factor.is_finite() {
            scale_factor.clamp(0.05, 4.0)
        } else {
            1.0
        };
        let mut commands = Vec::new();

        for key in keys {
            let selected = self.selected_ids_for_clip(key);
            if has_global_selection && selected.is_empty() {
                continue;
            }
            let clip = &project.tracks[&key.track_id].clips[&key.clip_id];
            for (note_id, note) in &clip.notes {
                if has_global_selection && !selected.contains(note_id) {
                    continue;
                }
                let raw = (f64::from(note.velocity.get()) * factor).round() as i64;
                let clamped =
                    raw.clamp(i64::from(MIDI_VELOCITY_MIN), i64::from(MIDI_VELOCITY_MAX)) as u8;
                let next_vel = MidiVelocity::new(clamped).unwrap_or(note.velocity);
                if next_vel != note.velocity {
                    let mut next_note = note.clone();
                    next_note.velocity = next_vel;
                    commands.push(Command::UpdateMidiNote {
                        track_id: key.track_id,
                        clip_id: key.clip_id,
                        note: next_note,
                    });
                }
            }
        }

        Self::build_transaction(tx_id, label, commands)
    }

    pub fn build_joint_force_to_scale_tx(
        &self,
        project: &Project,
        tx_id: TransactionId,
        label: &str,
        config: ForceToScaleConfig,
    ) -> Result<Option<Transaction>, MidiComposeProError> {
        let keys = self.validate_editable_targets(project)?;
        let has_global_selection = !self.selection.is_empty();
        let mut commands = Vec::new();

        for key in keys {
            let selected = self.selected_ids_for_clip(key);
            if has_global_selection && selected.is_empty() {
                continue;
            }
            let clip = &project.tracks[&key.track_id].clips[&key.clip_id];
            let plan = plan_force_to_scale(clip, &selected, config);
            for note in plan.updated_notes {
                commands.push(Command::UpdateMidiNote {
                    track_id: key.track_id,
                    clip_id: key.clip_id,
                    note,
                });
            }
        }

        Self::build_transaction(tx_id, label, commands)
    }

    pub fn build_joint_humanize_tx(
        &self,
        project: &Project,
        tx_id: TransactionId,
        label: &str,
        config: HumanizeConfig,
    ) -> Result<Option<Transaction>, MidiComposeProError> {
        let keys = self.validate_editable_targets(project)?;
        let has_global_selection = !self.selection.is_empty();
        let mut commands = Vec::new();

        for key in keys {
            let selected = self.selected_ids_for_clip(key);
            if has_global_selection && selected.is_empty() {
                continue;
            }
            let clip = &project.tracks[&key.track_id].clips[&key.clip_id];
            let groove_template = resolve_clip_groove_template(project, key.clip_id)
                .ok()
                .flatten()
                .map(|(_, template)| template);
            let plan = plan_humanize(clip, &selected, config, groove_template.as_ref());
            push_plan_commands(&mut commands, key, plan);
        }

        Self::build_transaction(tx_id, label, commands)
    }

    pub fn build_joint_strum_tx(
        &self,
        project: &Project,
        tx_id: TransactionId,
        label: &str,
        config: StrumConfig,
    ) -> Result<Option<Transaction>, MidiComposeProError> {
        let keys = self.validate_editable_targets(project)?;
        let has_global_selection = !self.selection.is_empty();
        let mut commands = Vec::new();

        for key in keys {
            let selected = self.selected_ids_for_clip(key);
            if has_global_selection && selected.is_empty() {
                continue;
            }
            let clip = &project.tracks[&key.track_id].clips[&key.clip_id];
            let plan = plan_strum(clip, &selected, config);
            push_plan_commands(&mut commands, key, plan);
        }

        Self::build_transaction(tx_id, label, commands)
    }

    pub fn build_joint_legato_tx(
        &self,
        project: &Project,
        tx_id: TransactionId,
        label: &str,
        config: LegatoConfig,
    ) -> Result<Option<Transaction>, MidiComposeProError> {
        let keys = self.validate_editable_targets(project)?;
        let has_global_selection = !self.selection.is_empty();
        let mut commands = Vec::new();

        for key in keys {
            let selected = self.selected_ids_for_clip(key);
            if has_global_selection && selected.is_empty() {
                continue;
            }
            let clip = &project.tracks[&key.track_id].clips[&key.clip_id];
            let plan = plan_legato(clip, &selected, config);
            push_plan_commands(&mut commands, key, plan);
        }

        Self::build_transaction(tx_id, label, commands)
    }

    pub fn build_joint_cleanup_tx(
        &self,
        project: &Project,
        tx_id: TransactionId,
        label: &str,
        config: CleanupConfig,
    ) -> Result<Option<Transaction>, MidiComposeProError> {
        let keys = self.validate_editable_targets(project)?;
        let has_global_selection = !self.selection.is_empty();
        let mut commands = Vec::new();

        for key in keys {
            let selected = self.selected_ids_for_clip(key);
            if has_global_selection && selected.is_empty() {
                continue;
            }
            let clip = &project.tracks[&key.track_id].clips[&key.clip_id];
            let plan = plan_cleanup(clip, &selected, config);
            push_plan_commands(&mut commands, key, plan);
        }

        Self::build_transaction(tx_id, label, commands)
    }

    pub fn build_joint_time_scale_tx(
        &self,
        project: &Project,
        tx_id: TransactionId,
        label: &str,
        mode: TimeScaleMode,
    ) -> Result<Option<Transaction>, MidiComposeProError> {
        let keys = self.validate_editable_targets(project)?;
        let has_global_selection = !self.selection.is_empty();
        let mut commands = Vec::new();

        for key in keys {
            let selected = self.selected_ids_for_clip(key);
            if has_global_selection && selected.is_empty() {
                continue;
            }
            let clip = &project.tracks[&key.track_id].clips[&key.clip_id];
            let plan = plan_time_scale(clip, &selected, mode);
            push_plan_commands(&mut commands, key, plan);
        }

        Self::build_transaction(tx_id, label, commands)
    }

    pub fn build_joint_reverse_tx(
        &self,
        project: &Project,
        tx_id: TransactionId,
        label: &str,
    ) -> Result<Option<Transaction>, MidiComposeProError> {
        let keys = self.validate_editable_targets(project)?;
        let has_global_selection = !self.selection.is_empty();
        let mut commands = Vec::new();

        for key in keys {
            let selected = self.selected_ids_for_clip(key);
            if has_global_selection && selected.is_empty() {
                continue;
            }
            let clip = &project.tracks[&key.track_id].clips[&key.clip_id];
            let plan = plan_reverse_horizontal(clip, &selected);
            push_plan_commands(&mut commands, key, plan);
        }

        Self::build_transaction(tx_id, label, commands)
    }

    pub fn build_joint_chord_inversion_tx(
        &self,
        project: &Project,
        tx_id: TransactionId,
        label: &str,
        direction: ChordInversionDirection,
    ) -> Result<Option<Transaction>, MidiComposeProError> {
        let keys = self.validate_editable_targets(project)?;
        let has_global_selection = !self.selection.is_empty();
        let mut commands = Vec::new();

        for key in keys {
            let selected = self.selected_ids_for_clip(key);
            if has_global_selection && selected.is_empty() {
                continue;
            }
            let clip = &project.tracks[&key.track_id].clips[&key.clip_id];
            let plan = plan_chord_inversion(clip, &selected, direction);
            push_plan_commands(&mut commands, key, plan);
        }

        Self::build_transaction(tx_id, label, commands)
    }
}

fn push_plan_commands(commands: &mut Vec<Command>, key: ClipKey, plan: NoteTransformPlan) {
    for note_id in plan.removed_note_ids {
        commands.push(Command::RemoveMidiNote {
            track_id: key.track_id,
            clip_id: key.clip_id,
            note_id,
        });
    }
    for note in plan.updated_notes {
        commands.push(Command::UpdateMidiNote {
            track_id: key.track_id,
            clip_id: key.clip_id,
            note,
        });
    }
}

pub fn clip_notes_fingerprint(project: &Project, key: ClipKey) -> Option<u64> {
    let clip = project.tracks.get(&key.track_id)?.clips.get(&key.clip_id)?;
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mix = |h: &mut u64, v: u64| {
        *h ^= v;
        *h = h.wrapping_mul(0x0100_0000_01b3);
    };
    mix(&mut hash, clip.start.get());
    mix(&mut hash, clip.duration.get());
    for (id, note) in &clip.notes {
        mix(&mut hash, id.get());
        mix(&mut hash, note.start_offset.get());
        mix(&mut hash, note.duration.get());
        mix(&mut hash, u64::from(note.pitch.get()));
        mix(&mut hash, u64::from(note.velocity.get()));
    }
    Some(hash)
}

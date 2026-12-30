use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::id::ProjectRevision;
use crate::model::Project;

use super::recommender::default_pad_bank_for_key;
use super::types::{
    CHORD_PAD_COUNT, ChordPadBank, ChordPadSlot, HARMONY_ASSISTANT_EXTENSION_KEY, HarmonicFunction,
    HarmonyAssistantState, HarmonyChord, HarmonyError, HarmonyEventId, HarmonyTimelineEvent,
    KeySignature, MAX_ARP_OCTAVES, MAX_CHORD_INVERSION, MAX_CHORD_TENSIONS, MAX_GATE_RATIO,
    MAX_HARMONY_EVENTS, MAX_MIDI_PITCH, MAX_PAD_OCTAVE_SHIFT, MAX_STRUM_SPREAD_TICKS,
    MAX_VELOCITY_DECAY, MIN_ARP_OCTAVES, MIN_GATE_RATIO, MIN_PAD_OCTAVE_SHIFT, PadPlayMode,
    VoiceLeadingConfig,
};

impl Default for ChordPadBank {
    fn default() -> Self {
        default_pad_bank_for_key(KeySignature::default())
    }
}

impl Default for HarmonyAssistantState {
    fn default() -> Self {
        let key = KeySignature::default();
        Self {
            key,
            timeline_chords: Vec::new(),
            pad_bank: default_pad_bank_for_key(key),
            voice_leading: VoiceLeadingConfig::default(),
            last_voicing: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum HarmonyCommand {
    SetKey {
        key: KeySignature,
        repopulate_pads: bool,
    },
    AssignPad {
        pad_index: u8,
        slot: ChordPadSlot,
    },
    SetPadPlayMode {
        pad_index: u8,
        play_mode: PadPlayMode,
    },
    ApplyProgressionToPads {
        chords: Vec<HarmonyChord>,
        start_pad_index: u8,
    },
    UpsertTimelineChord {
        event: HarmonyTimelineEvent,
    },
    RemoveTimelineChord {
        event_id: HarmonyEventId,
    },
    ReplaceTimelineChords {
        events: Vec<HarmonyTimelineEvent>,
    },
    SetVoiceLeadingConfig {
        config: VoiceLeadingConfig,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HarmonyUndoRecord {
    pub before_state: HarmonyAssistantState,
    pub after_state: HarmonyAssistantState,
    pub before_revision: ProjectRevision,
    pub after_revision: ProjectRevision,
}

pub fn validate_harmony_chord(chord: &HarmonyChord) -> Result<(), HarmonyError> {
    if chord.inversion > MAX_CHORD_INVERSION {
        return Err(HarmonyError::InvalidInversion {
            inversion: chord.inversion,
            max: MAX_CHORD_INVERSION,
        });
    }
    if chord.tensions.len() > MAX_CHORD_TENSIONS {
        return Err(HarmonyError::TooManyTensions {
            count: chord.tensions.len(),
            max: MAX_CHORD_TENSIONS,
        });
    }
    Ok(())
}

pub fn validate_voice_leading_config(config: &VoiceLeadingConfig) -> Result<(), HarmonyError> {
    if config.range.min_midi > MAX_MIDI_PITCH
        || config.range.max_midi > MAX_MIDI_PITCH
        || config.range.min_midi >= config.range.max_midi
    {
        return Err(HarmonyError::InvalidVoicingRange {
            min_midi: config.range.min_midi,
            max_midi: config.range.max_midi,
        });
    }
    if config.max_voice_step_semitones == 0 || config.max_voice_step_semitones > 48 {
        return Err(HarmonyError::InvalidIntRange {
            field: "max_voice_step_semitones",
            value: i64::from(config.max_voice_step_semitones),
            min: 1,
            max: 48,
        });
    }
    Ok(())
}

pub fn validate_pad_play_mode(mode: &PadPlayMode) -> Result<(), HarmonyError> {
    match mode {
        PadPlayMode::BlockChord { .. } | PadPlayMode::RhythmPattern { .. } => Ok(()),
        PadPlayMode::Arpeggio { octaves, gate, .. } => {
            if *octaves < MIN_ARP_OCTAVES || *octaves > MAX_ARP_OCTAVES {
                return Err(HarmonyError::InvalidIntRange {
                    field: "octaves",
                    value: i64::from(*octaves),
                    min: i64::from(MIN_ARP_OCTAVES),
                    max: i64::from(MAX_ARP_OCTAVES),
                });
            }
            if !gate.is_finite() || *gate < MIN_GATE_RATIO || *gate > MAX_GATE_RATIO {
                return Err(HarmonyError::InvalidFiniteRange {
                    field: "gate",
                    value: *gate,
                    min: MIN_GATE_RATIO,
                    max: MAX_GATE_RATIO,
                });
            }
            Ok(())
        }
        PadPlayMode::Strum {
            spread_ticks,
            velocity_decay,
            ..
        } => {
            if *spread_ticks > MAX_STRUM_SPREAD_TICKS {
                return Err(HarmonyError::InvalidIntRange {
                    field: "spread_ticks",
                    value: i64::from(*spread_ticks),
                    min: 0,
                    max: i64::from(MAX_STRUM_SPREAD_TICKS),
                });
            }
            if !velocity_decay.is_finite()
                || *velocity_decay < 0.0
                || *velocity_decay > MAX_VELOCITY_DECAY
            {
                return Err(HarmonyError::InvalidFiniteRange {
                    field: "velocity_decay",
                    value: *velocity_decay,
                    min: 0.0,
                    max: MAX_VELOCITY_DECAY,
                });
            }
            Ok(())
        }
    }
}

pub fn validate_pad_slot(slot: &ChordPadSlot) -> Result<(), HarmonyError> {
    if usize::from(slot.index) >= CHORD_PAD_COUNT {
        return Err(HarmonyError::InvalidPadIndex {
            index: slot.index,
            max: CHORD_PAD_COUNT,
        });
    }
    if slot.octave_shift < MIN_PAD_OCTAVE_SHIFT || slot.octave_shift > MAX_PAD_OCTAVE_SHIFT {
        return Err(HarmonyError::InvalidOctaveShift {
            shift: slot.octave_shift,
            min: MIN_PAD_OCTAVE_SHIFT,
            max: MAX_PAD_OCTAVE_SHIFT,
        });
    }
    validate_harmony_chord(&slot.chord)?;
    validate_pad_play_mode(&slot.play_mode)?;
    if let Some(voicing) = &slot.voicing_override {
        for &pitch in voicing {
            if pitch > MAX_MIDI_PITCH {
                return Err(HarmonyError::InvalidVoicingNote { pitch });
            }
        }
    }
    Ok(())
}

pub fn validate_harmony_state(state: &HarmonyAssistantState) -> Result<(), HarmonyError> {
    validate_voice_leading_config(&state.voice_leading)?;
    for (idx, slot) in state.pad_bank.slots.iter().enumerate() {
        if usize::from(slot.index) != idx {
            return Err(HarmonyError::InvalidPadIndex {
                index: slot.index,
                max: CHORD_PAD_COUNT,
            });
        }
        validate_pad_slot(slot)?;
    }
    if state.timeline_chords.len() > MAX_HARMONY_EVENTS {
        return Err(HarmonyError::TimelineCapacityExceeded {
            count: state.timeline_chords.len(),
            max: MAX_HARMONY_EVENTS,
        });
    }
    let mut seen_ids = BTreeSet::new();
    for event in &state.timeline_chords {
        if !seen_ids.insert(event.id) {
            return Err(HarmonyError::DuplicateTimelineEventId { id: event.id });
        }
        validate_harmony_chord(&event.chord)?;
        if let Some(voicing) = &event.voicing_override {
            for &pitch in voicing {
                if pitch > MAX_MIDI_PITCH {
                    return Err(HarmonyError::InvalidVoicingNote { pitch });
                }
            }
        }
    }
    for &pitch in &state.last_voicing {
        if pitch > MAX_MIDI_PITCH {
            return Err(HarmonyError::InvalidVoicingNote { pitch });
        }
    }
    Ok(())
}

pub fn load_harmony_assistant_state(
    project: &Project,
) -> Result<HarmonyAssistantState, HarmonyError> {
    let Some(raw) = project.extra_fields.get(HARMONY_ASSISTANT_EXTENSION_KEY) else {
        return Ok(HarmonyAssistantState::default());
    };
    let state: HarmonyAssistantState = serde_json::from_value(raw.clone()).map_err(|err| {
        HarmonyError::InvalidExtensionPayload {
            reason: err.to_string(),
        }
    })?;
    validate_harmony_state(&state)?;
    Ok(state)
}

pub fn store_harmony_assistant_state(
    project: &mut Project,
    state: &HarmonyAssistantState,
) -> Result<(), HarmonyError> {
    validate_harmony_state(state)?;
    let value =
        serde_json::to_value(state).map_err(|err| HarmonyError::InvalidExtensionPayload {
            reason: err.to_string(),
        })?;
    project
        .extra_fields
        .insert(HARMONY_ASSISTANT_EXTENSION_KEY.to_string(), value);
    Ok(())
}

pub fn apply_harmony_command(
    project: &mut Project,
    command: &HarmonyCommand,
) -> Result<HarmonyUndoRecord, HarmonyError> {
    let before_state = load_harmony_assistant_state(project)?;
    let mut after_state = before_state.clone();

    match command {
        HarmonyCommand::SetKey {
            key,
            repopulate_pads,
        } => {
            after_state.key = *key;
            if *repopulate_pads {
                after_state.pad_bank = default_pad_bank_for_key(*key);
            }
        }
        HarmonyCommand::AssignPad { pad_index, slot } => {
            let idx = usize::from(*pad_index);
            if idx >= CHORD_PAD_COUNT {
                return Err(HarmonyError::InvalidPadIndex {
                    index: *pad_index,
                    max: CHORD_PAD_COUNT,
                });
            }
            let mut normalized = slot.clone();
            normalized.index = *pad_index;
            normalized.chord.canonicalize();
            validate_pad_slot(&normalized)?;
            after_state.pad_bank.slots[idx] = normalized;
        }
        HarmonyCommand::SetPadPlayMode {
            pad_index,
            play_mode,
        } => {
            let idx = usize::from(*pad_index);
            if idx >= CHORD_PAD_COUNT {
                return Err(HarmonyError::InvalidPadIndex {
                    index: *pad_index,
                    max: CHORD_PAD_COUNT,
                });
            }
            validate_pad_play_mode(play_mode)?;
            after_state.pad_bank.slots[idx].play_mode = play_mode.clone();
        }
        HarmonyCommand::ApplyProgressionToPads {
            chords,
            start_pad_index,
        } => {
            if chords.is_empty() {
                return Err(HarmonyError::EmptyProgression);
            }
            let start = usize::from(*start_pad_index);
            if start >= CHORD_PAD_COUNT {
                return Err(HarmonyError::InvalidPadIndex {
                    index: *start_pad_index,
                    max: CHORD_PAD_COUNT,
                });
            }
            for (offset, chord) in chords.iter().enumerate() {
                let target_idx = start + offset;
                if target_idx >= CHORD_PAD_COUNT {
                    break;
                }
                let mut normalized = chord.clone();
                normalized.canonicalize();
                validate_harmony_chord(&normalized)?;
                let existing_mode = after_state.pad_bank.slots[target_idx].play_mode.clone();
                let mut slot =
                    ChordPadSlot::new(target_idx as u8, normalized, HarmonicFunction::Tonic);
                slot.play_mode = existing_mode;
                after_state.pad_bank.slots[target_idx] = slot;
            }
        }
        HarmonyCommand::UpsertTimelineChord { event } => {
            let mut normalized = event.clone();
            normalized.chord.canonicalize();
            validate_harmony_chord(&normalized.chord)?;
            if let Some(existing) = after_state
                .timeline_chords
                .iter_mut()
                .find(|item| item.id == normalized.id)
            {
                *existing = normalized;
            } else {
                if after_state.timeline_chords.len() >= MAX_HARMONY_EVENTS {
                    return Err(HarmonyError::TimelineCapacityExceeded {
                        count: after_state.timeline_chords.len() + 1,
                        max: MAX_HARMONY_EVENTS,
                    });
                }
                after_state.timeline_chords.push(normalized);
            }
            after_state.timeline_chords.sort_by(|a, b| {
                a.start_tick
                    .cmp(&b.start_tick)
                    .then_with(|| a.id.cmp(&b.id))
            });
        }
        HarmonyCommand::RemoveTimelineChord { event_id } => {
            let pos = after_state
                .timeline_chords
                .iter()
                .position(|item| item.id == *event_id)
                .ok_or(HarmonyError::TimelineEventNotFound { id: *event_id })?;
            after_state.timeline_chords.remove(pos);
        }
        HarmonyCommand::ReplaceTimelineChords { events } => {
            if events.len() > MAX_HARMONY_EVENTS {
                return Err(HarmonyError::TimelineCapacityExceeded {
                    count: events.len(),
                    max: MAX_HARMONY_EVENTS,
                });
            }
            let mut normalized: Vec<HarmonyTimelineEvent> = events
                .iter()
                .cloned()
                .map(|mut ev| {
                    ev.chord.canonicalize();
                    ev
                })
                .collect();
            normalized.sort_by(|a, b| {
                a.start_tick
                    .cmp(&b.start_tick)
                    .then_with(|| a.id.cmp(&b.id))
            });
            after_state.timeline_chords = normalized;
        }
        HarmonyCommand::SetVoiceLeadingConfig { config } => {
            validate_voice_leading_config(config)?;
            after_state.voice_leading = config.clone();
        }
    }

    validate_harmony_state(&after_state)?;
    let encoded = serde_json::to_value(&after_state).map_err(|err| {
        HarmonyError::InvalidExtensionPayload {
            reason: err.to_string(),
        }
    })?;

    let before_revision = project.revision;
    let after_revision = before_revision
        .next()
        .map_err(|_| HarmonyError::RevisionOverflow)?;

    project
        .extra_fields
        .insert(HARMONY_ASSISTANT_EXTENSION_KEY.to_string(), encoded);
    project.revision = after_revision;

    Ok(HarmonyUndoRecord {
        before_state,
        after_state,
        before_revision,
        after_revision,
    })
}

pub fn undo_harmony_record(
    project: &mut Project,
    record: &HarmonyUndoRecord,
) -> Result<(), HarmonyError> {
    store_harmony_assistant_state(project, &record.before_state)?;
    project.revision = record.before_revision;
    Ok(())
}

pub fn redo_harmony_record(
    project: &mut Project,
    record: &HarmonyUndoRecord,
) -> Result<(), HarmonyError> {
    store_harmony_assistant_state(project, &record.after_state)?;
    project.revision = record.after_revision;
    Ok(())
}

#[derive(Debug, Clone, Default)]
pub struct HarmonyHistory {
    undo_stack: Vec<HarmonyUndoRecord>,
    redo_stack: Vec<HarmonyUndoRecord>,
}

impl HarmonyHistory {
    pub const fn new() -> Self {
        Self {
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
        }
    }

    pub fn apply(
        &mut self,
        project: &mut Project,
        command: &HarmonyCommand,
    ) -> Result<HarmonyUndoRecord, HarmonyError> {
        let record = apply_harmony_command(project, command)?;
        self.undo_stack.push(record.clone());
        self.redo_stack.clear();
        Ok(record)
    }

    pub fn undo(
        &mut self,
        project: &mut Project,
    ) -> Result<Option<HarmonyUndoRecord>, HarmonyError> {
        let Some(record) = self.undo_stack.last().cloned() else {
            return Ok(None);
        };
        undo_harmony_record(project, &record)?;
        self.undo_stack.pop();
        self.redo_stack.push(record.clone());
        Ok(Some(record))
    }

    pub fn redo(
        &mut self,
        project: &mut Project,
    ) -> Result<Option<HarmonyUndoRecord>, HarmonyError> {
        let Some(record) = self.redo_stack.last().cloned() else {
            return Ok(None);
        };
        redo_harmony_record(project, &record)?;
        self.redo_stack.pop();
        self.undo_stack.push(record.clone());
        Ok(Some(record))
    }

    pub fn undo_len(&self) -> usize {
        self.undo_stack.len()
    }

    pub fn redo_len(&self) -> usize {
        self.redo_stack.len()
    }

    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }
}

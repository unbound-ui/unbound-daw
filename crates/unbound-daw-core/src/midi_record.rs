use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Deserializer, Serialize};
use thiserror::Error;

use crate::bus::BusError;
use crate::id::{ClipId, NoteId, TrackId};
use crate::model::{MidiClip, MidiNote, MidiPitch, MidiVelocity, ModelError, Project};
use crate::patch::NonEmptyString;
use crate::timebase::{PPQ, Tick, TickDuration, TickRange, TimebaseError};

pub const MAX_COUNT_IN_BARS: u8 = 4;
pub const DEFAULT_COUNT_IN_BARS: u8 = 1;
pub const MAX_MIDI_INPUT_CHANNEL: u8 = 15;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum MidiRecordError {
    #[error("count-in bars {0} is out of allowed range 0..=4")]
    InvalidCountInBars(u8),
    #[error("midi input channel {0} is out of allowed range 0..=15")]
    InvalidInputChannel(u8),
    #[error("invalid take range: start {} must be strictly less than end {}", start.get(), end.get())]
    InvalidTakeRange { start: Tick, end: Tick },
    #[error("insufficient allocated note ids: required {required}, provided {provided}")]
    InsufficientAllocatedNoteIds { required: usize, provided: usize },
    #[error(transparent)]
    Timebase(#[from] TimebaseError),
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct MidiPortDescriptor {
    pub port_id: NonEmptyString,
    pub name: NonEmptyString,
    pub is_virtual: bool,
    #[serde(default)]
    pub connected: bool,
}

impl MidiPortDescriptor {
    pub fn display_name(&self) -> &str {
        self.name.as_str()
    }

    pub const fn is_virtual_loopback(&self) -> bool {
        self.is_virtual
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum MidiInputDeviceSelection {
    #[default]
    None,
    VirtualLoopback,
    SpecificPort {
        port_id: NonEmptyString,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MidiRecordMode {
    #[default]
    Overdub,
    Replace,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MidiQuantizeGrid {
    #[default]
    Off,
    Quarter,
    Eighth,
    Sixteenth,
    ThirtySecond,
    TripletEighth,
}

impl MidiQuantizeGrid {
    pub const fn step_ticks(self) -> Option<u64> {
        match self {
            Self::Off => None,
            Self::Quarter => Some(PPQ),
            Self::Eighth => Some(PPQ / 2),
            Self::Sixteenth => Some(PPQ / 4),
            Self::ThirtySecond => Some(PPQ / 8),
            Self::TripletEighth => Some(PPQ / 3),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(transparent)]
pub struct CountInBars(u8);

impl CountInBars {
    pub fn new(bars: u8) -> Result<Self, MidiRecordError> {
        if bars > MAX_COUNT_IN_BARS {
            return Err(MidiRecordError::InvalidCountInBars(bars));
        }
        Ok(Self(bars))
    }

    pub const fn get(self) -> u8 {
        self.0
    }
}

impl Default for CountInBars {
    fn default() -> Self {
        Self(DEFAULT_COUNT_IN_BARS)
    }
}

impl<'de> Deserialize<'de> for CountInBars {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let raw = u8::deserialize(deserializer)?;
        Self::new(raw).map_err(serde::de::Error::custom)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct TrackRecordArm {
    #[serde(default)]
    pub armed: bool,
    #[serde(default)]
    pub monitor_input: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub input_channel: Option<u8>,
    #[serde(default)]
    pub input_device: MidiInputDeviceSelection,
}

impl TrackRecordArm {
    pub fn validate(&self) -> Result<(), ModelError> {
        if let Some(ch) = self.input_channel
            && ch > MAX_MIDI_INPUT_CHANNEL
        {
            return Err(ModelError::InvalidInputMidiChannel(ch));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecordedMidiNote {
    pub abs_start_tick: Tick,
    pub duration: TickDuration,
    pub pitch: MidiPitch,
    pub velocity: MidiVelocity,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(tag = "stage", rename_all = "snake_case")]
pub enum MidiRecordSessionState {
    #[default]
    Idle,
    CountIn {
        remaining_ticks: u64,
    },
    Recording {
        start_tick: Tick,
        active_note_count: usize,
        recorded_note_count: usize,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct MidiRecordingSnapshot {
    #[serde(default)]
    pub selected_device: MidiInputDeviceSelection,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_port: Option<MidiPortDescriptor>,
    #[serde(default)]
    pub available_ports: Vec<MidiPortDescriptor>,
    #[serde(default)]
    pub state: MidiRecordSessionState,
    #[serde(default)]
    pub mode: MidiRecordMode,
    #[serde(default)]
    pub quantize: MidiQuantizeGrid,
    #[serde(default)]
    pub count_in_bars: CountInBars,
    #[serde(default)]
    pub count_in_remaining_beats: u8,
    #[serde(default)]
    pub count_in_total_beats: u8,
    #[serde(default)]
    pub input_pulse_counter: u64,
    #[serde(default)]
    pub active_note_count: usize,
    #[serde(default)]
    pub recorded_note_count: usize,
}

impl MidiRecordingSnapshot {
    pub const fn is_recording(&self) -> bool {
        matches!(self.state, MidiRecordSessionState::Recording { .. })
    }

    pub const fn is_counting_in(&self) -> bool {
        matches!(self.state, MidiRecordSessionState::CountIn { .. })
    }
}

pub fn quantize_recorded_notes(
    notes: &[RecordedMidiNote],
    grid: MidiQuantizeGrid,
    take_range: TickRange,
) -> Vec<RecordedMidiNote> {
    let take_start = take_range.start().get();
    let take_end = take_range.end().get();
    if take_end <= take_start {
        return Vec::new();
    }
    let max_start = take_end - 1;
    let step = grid.step_ticks();

    let mut result = Vec::with_capacity(notes.len());
    for note in notes {
        let raw_start = note.abs_start_tick.get();
        let snapped = match step {
            Some(g) => (raw_start.saturating_add(g / 2) / g).saturating_mul(g),
            None => raw_start,
        };
        let clamped_start = snapped.clamp(take_start, max_start);
        let max_dur = take_end - clamped_start;
        let clamped_dur = note.duration.get().min(max_dur).max(1);
        if let Ok(duration) = TickDuration::new(clamped_dur) {
            result.push(RecordedMidiNote {
                abs_start_tick: Tick::new(clamped_start),
                duration,
                pitch: note.pitch,
                velocity: note.velocity,
            });
        }
    }
    result
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn apply_recorded_midi_take(
    project: &mut Project,
    track_id: TrackId,
    mode: MidiRecordMode,
    quantize: MidiQuantizeGrid,
    take_range: TickRange,
    notes: &[RecordedMidiNote],
    new_clip_id: ClipId,
    clip_name: &NonEmptyString,
    allocated_note_ids: &[NoteId],
) -> Result<(), BusError> {
    if take_range.start() >= take_range.end() {
        return Err(ModelError::InvalidLoopRegion {
            start: take_range.start(),
            end: take_range.end(),
        }
        .into());
    }

    let quantized = quantize_recorded_notes(notes, quantize, take_range);
    if allocated_note_ids.len() < quantized.len() {
        return Err(BusError::InsufficientAllocatedNoteIds {
            required: quantized.len(),
            provided: allocated_note_ids.len(),
        });
    }

    project.id_allocator.ensure_above(new_clip_id.get())?;
    for &note_id in allocated_note_ids.iter().take(quantized.len()) {
        project.id_allocator.ensure_above(note_id.get())?;
    }

    let track = project
        .tracks
        .get_mut(&track_id)
        .ok_or(BusError::TrackNotFound(track_id))?;

    let mut overlapping_ids = Vec::new();
    for (&clip_id, clip) in &track.clips {
        let range = clip.tick_range()?;
        if range.overlaps(take_range) {
            overlapping_ids.push(clip_id);
        }
    }

    match mode {
        MidiRecordMode::Overdub => {
            if overlapping_ids.is_empty() {
                if track.clips.contains_key(&new_clip_id) {
                    return Err(BusError::DuplicateClipId {
                        track_id,
                        clip_id: new_clip_id,
                    });
                }
                let clip_dur = TickDuration::new(take_range.end().get() - take_range.start().get())
                    .map_err(ModelError::from)?;
                let mut clip_notes = BTreeMap::new();
                for (rec, &note_id) in quantized.iter().zip(allocated_note_ids.iter()) {
                    if clip_notes.contains_key(&note_id) {
                        return Err(BusError::DuplicateNoteId {
                            track_id,
                            clip_id: new_clip_id,
                            note_id,
                        });
                    }
                    clip_notes.insert(
                        note_id,
                        MidiNote {
                            id: note_id,
                            start_offset: Tick::new(
                                rec.abs_start_tick.get() - take_range.start().get(),
                            ),
                            duration: rec.duration,
                            pitch: rec.pitch,
                            velocity: rec.velocity,
                            extra_fields: BTreeMap::new(),
                        },
                    );
                }
                track.clips.insert(
                    new_clip_id,
                    MidiClip {
                        id: new_clip_id,
                        name: clip_name.clone(),
                        start: take_range.start(),
                        duration: clip_dur,
                        notes: clip_notes,
                        extra_fields: BTreeMap::new(),
                    },
                );
            } else {
                let primary_id = overlapping_ids[0];
                let mut merged_start = take_range.start().get();
                let mut merged_end = take_range.end().get();
                let mut absorbed = Vec::with_capacity(overlapping_ids.len());
                for &cid in &overlapping_ids {
                    if let Some(clip) = track.clips.remove(&cid) {
                        let range = clip.tick_range()?;
                        merged_start = merged_start.min(range.start().get());
                        merged_end = merged_end.max(range.end().get());
                        absorbed.push(clip);
                    }
                }
                let primary_name = absorbed
                    .first()
                    .map(|c| c.name.clone())
                    .unwrap_or_else(|| clip_name.clone());
                let primary_extra = absorbed
                    .first()
                    .map(|c| c.extra_fields.clone())
                    .unwrap_or_default();

                let new_keys: BTreeSet<(u64, u8)> = quantized
                    .iter()
                    .map(|n| (n.abs_start_tick.get(), n.pitch.get()))
                    .collect();

                let mut merged_notes = BTreeMap::new();
                for old_clip in absorbed {
                    let old_start = old_clip.start.get();
                    for (nid, mut note) in old_clip.notes {
                        let abs_start = old_start + note.start_offset.get();
                        if new_keys.contains(&(abs_start, note.pitch.get())) {
                            continue;
                        }
                        note.start_offset = Tick::new(abs_start - merged_start);
                        merged_notes.insert(nid, note);
                    }
                }

                for (rec, &note_id) in quantized.iter().zip(allocated_note_ids.iter()) {
                    if merged_notes.contains_key(&note_id) {
                        return Err(BusError::DuplicateNoteId {
                            track_id,
                            clip_id: primary_id,
                            note_id,
                        });
                    }
                    merged_notes.insert(
                        note_id,
                        MidiNote {
                            id: note_id,
                            start_offset: Tick::new(rec.abs_start_tick.get() - merged_start),
                            duration: rec.duration,
                            pitch: rec.pitch,
                            velocity: rec.velocity,
                            extra_fields: BTreeMap::new(),
                        },
                    );
                }

                let merged_duration =
                    TickDuration::new(merged_end - merged_start).map_err(ModelError::from)?;
                track.clips.insert(
                    primary_id,
                    MidiClip {
                        id: primary_id,
                        name: primary_name,
                        start: Tick::new(merged_start),
                        duration: merged_duration,
                        notes: merged_notes,
                        extra_fields: primary_extra,
                    },
                );
            }
        }
        MidiRecordMode::Replace => {
            let take_start = take_range.start().get();
            let take_end = take_range.end().get();

            for &cid in &overlapping_ids {
                if let Some(mut old_clip) = track.clips.remove(&cid) {
                    let old_range = old_clip.tick_range()?;
                    let old_start = old_range.start().get();
                    let old_end = old_range.end().get();

                    if old_start >= take_start && old_end <= take_end {
                        continue;
                    } else if old_start < take_start {
                        let new_dur = take_start - old_start;
                        let mut kept_notes = BTreeMap::new();
                        for (nid, mut note) in old_clip.notes {
                            let ns = note.start_offset.get();
                            if ns >= new_dur {
                                continue;
                            }
                            let ne = note.end_offset()?.get().min(new_dur);
                            if ne > ns {
                                note.duration =
                                    TickDuration::new(ne - ns).map_err(ModelError::from)?;
                                kept_notes.insert(nid, note);
                            }
                        }
                        old_clip.duration = TickDuration::new(new_dur).map_err(ModelError::from)?;
                        old_clip.notes = kept_notes;
                        track.clips.insert(cid, old_clip);
                    } else {
                        let shift = take_end - old_start;
                        let new_dur = old_end - take_end;
                        let mut kept_notes = BTreeMap::new();
                        for (nid, mut note) in old_clip.notes {
                            let ns = note.start_offset.get();
                            let ne = note.end_offset()?.get();
                            if ne <= shift {
                                continue;
                            }
                            let adjusted_start = ns.saturating_sub(shift);
                            let adjusted_end = ne - shift;
                            if adjusted_end > adjusted_start {
                                note.start_offset = Tick::new(adjusted_start);
                                note.duration = TickDuration::new(adjusted_end - adjusted_start)
                                    .map_err(ModelError::from)?;
                                kept_notes.insert(nid, note);
                            }
                        }
                        old_clip.start = Tick::new(take_end);
                        old_clip.duration = TickDuration::new(new_dur).map_err(ModelError::from)?;
                        old_clip.notes = kept_notes;
                        track.clips.insert(cid, old_clip);
                    }
                }
            }

            if track.clips.contains_key(&new_clip_id) {
                return Err(BusError::DuplicateClipId {
                    track_id,
                    clip_id: new_clip_id,
                });
            }

            let clip_dur = TickDuration::new(take_end - take_start).map_err(ModelError::from)?;
            let mut clip_notes = BTreeMap::new();
            for (rec, &note_id) in quantized.iter().zip(allocated_note_ids.iter()) {
                if clip_notes.contains_key(&note_id) {
                    return Err(BusError::DuplicateNoteId {
                        track_id,
                        clip_id: new_clip_id,
                        note_id,
                    });
                }
                clip_notes.insert(
                    note_id,
                    MidiNote {
                        id: note_id,
                        start_offset: Tick::new(rec.abs_start_tick.get() - take_start),
                        duration: rec.duration,
                        pitch: rec.pitch,
                        velocity: rec.velocity,
                        extra_fields: BTreeMap::new(),
                    },
                );
            }

            track.clips.insert(
                new_clip_id,
                MidiClip {
                    id: new_clip_id,
                    name: clip_name.clone(),
                    start: take_range.start(),
                    duration: clip_dur,
                    notes: clip_notes,
                    extra_fields: BTreeMap::new(),
                },
            );
        }
    }

    Ok(())
}

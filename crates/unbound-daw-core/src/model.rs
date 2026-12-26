use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Deserializer, Serialize};
use thiserror::Error;

use crate::id::{BusId, ClipId, IdAllocator, NoteId, ProjectRevision, SendId, TrackId};
use crate::patch::{FiniteF64, NodeRegistry, NonEmptyString, PatchError, PatchGraph, ValueError};
use crate::timebase::{Tick, TickDuration, TickRange, Timebase, TimebaseError};

pub const MIN_TRACK_GAIN_DB: f64 = -96.0;
pub const MAX_TRACK_GAIN_DB: f64 = 12.0;
pub const MIN_TRACK_PAN: f64 = -1.0;
pub const MAX_TRACK_PAN: f64 = 1.0;
pub const MAX_TRACK_COLOR_INDEX: u8 = 11;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ModelError {
    #[error("midi pitch {0} is out of allowed range 0..=127")]
    InvalidMidiPitch(u8),
    #[error("midi velocity {0} is out of allowed range 1..=127")]
    InvalidMidiVelocity(u8),
    #[error("track gain_db {} is out of allowed range -96.0..=12.0", .0.get())]
    InvalidGainDb(FiniteF64),
    #[error("track pan {} is out of allowed range -1.0..=1.0", .0.get())]
    InvalidPan(FiniteF64),
    #[error("track color_index {0} is out of allowed range 0..=11")]
    InvalidTrackColorIndex(u8),
    #[error("invalid loop region: start {} must be strictly less than end {}", start.get(), end.get())]
    InvalidLoopRegion { start: Tick, end: Tick },
    #[error(transparent)]
    Value(#[from] ValueError),
    #[error(transparent)]
    Timebase(#[from] TimebaseError),
    #[error("track {} patch error: {source}", track_id.get())]
    Patch {
        track_id: TrackId,
        #[source]
        source: PatchError,
    },
    #[error("bus {} fx_chain patch error: {source}", bus_id.get())]
    BusPatch {
        bus_id: BusId,
        #[source]
        source: PatchError,
    },
    #[error("master_fx patch error: {0}")]
    MasterFxPatch(#[source] PatchError),
    #[error("track map key {} does not match track id {}", key.get(), track_id.get())]
    TrackIdMismatch { key: TrackId, track_id: TrackId },
    #[error("clip map key {} does not match clip id {}", key.get(), clip_id.get())]
    ClipIdMismatch { key: ClipId, clip_id: ClipId },
    #[error("note map key {} does not match note id {}", key.get(), note_id.get())]
    NoteIdMismatch { key: NoteId, note_id: NoteId },
    #[error("bus map key {} does not match bus id {}", key.get(), bus_id.get())]
    BusIdMismatch { key: BusId, bus_id: BusId },
    #[error("send map key {} does not match send id {} on track {}", key.get(), send_id.get(), track_id.get())]
    SendIdMismatch {
        track_id: TrackId,
        key: SendId,
        send_id: SendId,
    },
    #[error("track {} references missing output bus {}", track_id.get(), bus_id.get())]
    DanglingTrackOutputBus { track_id: TrackId, bus_id: BusId },
    #[error("send {} on track {} references missing target bus {}", send_id.get(), track_id.get(), bus_id.get())]
    DanglingSendTargetBus {
        track_id: TrackId,
        send_id: SendId,
        bus_id: BusId,
    },
    #[error("bus {} references missing output bus {}", bus_id.get(), target_bus_id.get())]
    DanglingBusOutputBus { bus_id: BusId, target_bus_id: BusId },
    #[error("mixer bus routing graph contains a cycle")]
    BusRoutingCycle,
    #[error("track {} has overlapping clips {} and {}", track_id.get(), first_clip.get(), second_clip.get())]
    OverlappingClips {
        track_id: TrackId,
        first_clip: ClipId,
        second_clip: ClipId,
    },
    #[error("note {} exceeds clip {} duration", note_id.get(), clip_id.get())]
    NoteOutOfClipBounds { clip_id: ClipId, note_id: NoteId },
    #[error(
        "id allocator next_id {next_id} is not strictly greater than max existing id {max_existing_id}"
    )]
    IdAllocatorOutOfSync { next_id: u64, max_existing_id: u64 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(transparent)]
pub struct MidiPitch(u8);

impl MidiPitch {
    pub fn new(value: u8) -> Result<Self, ModelError> {
        if value > 127 {
            return Err(ModelError::InvalidMidiPitch(value));
        }
        Ok(Self(value))
    }

    pub const fn get(self) -> u8 {
        self.0
    }
}

impl<'de> Deserialize<'de> for MidiPitch {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let raw = u8::deserialize(deserializer)?;
        Self::new(raw).map_err(serde::de::Error::custom)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(transparent)]
pub struct MidiVelocity(u8);

impl MidiVelocity {
    pub fn new(value: u8) -> Result<Self, ModelError> {
        if value == 0 || value > 127 {
            return Err(ModelError::InvalidMidiVelocity(value));
        }
        Ok(Self(value))
    }

    pub const fn get(self) -> u8 {
        self.0
    }
}

impl<'de> Deserialize<'de> for MidiVelocity {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let raw = u8::deserialize(deserializer)?;
        Self::new(raw).map_err(serde::de::Error::custom)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(transparent)]
pub struct GainDb(FiniteF64);

impl GainDb {
    pub fn new(value: f64) -> Result<Self, ModelError> {
        let finite = FiniteF64::new(value)?;
        if !(MIN_TRACK_GAIN_DB..=MAX_TRACK_GAIN_DB).contains(&finite.get()) {
            return Err(ModelError::InvalidGainDb(finite));
        }
        Ok(Self(finite))
    }

    pub const fn get(self) -> f64 {
        self.0.get()
    }
}

impl<'de> Deserialize<'de> for GainDb {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let raw = f64::deserialize(deserializer)?;
        Self::new(raw).map_err(serde::de::Error::custom)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(transparent)]
pub struct Pan(FiniteF64);

impl Pan {
    pub fn new(value: f64) -> Result<Self, ModelError> {
        let finite = FiniteF64::new(value)?;
        if !(MIN_TRACK_PAN..=MAX_TRACK_PAN).contains(&finite.get()) {
            return Err(ModelError::InvalidPan(finite));
        }
        Ok(Self(finite))
    }

    pub const fn get(self) -> f64 {
        self.0.get()
    }
}

impl<'de> Deserialize<'de> for Pan {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let raw = f64::deserialize(deserializer)?;
        Self::new(raw).map_err(serde::de::Error::custom)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BusKind {
    Group,
    Return,
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(tag = "type", content = "bus_id", rename_all = "snake_case")]
pub enum BusTarget {
    #[default]
    Master,
    Bus(BusId),
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum SendTap {
    PreFader,
    #[default]
    PostFader,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BusSend {
    pub id: SendId,
    pub target_bus: BusId,
    pub gain_db: GainDb,
    #[serde(default)]
    pub tap: SendTap,
    pub enabled: bool,
    #[serde(flatten)]
    pub extra_fields: BTreeMap<String, serde_json::Value>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MixerBus {
    pub id: BusId,
    pub name: NonEmptyString,
    pub kind: BusKind,
    pub mute: bool,
    pub solo: bool,
    pub gain_db: GainDb,
    pub pan: Pan,
    #[serde(default)]
    pub output_target: BusTarget,
    pub fx_chain: PatchGraph,
    #[serde(flatten)]
    pub extra_fields: BTreeMap<String, serde_json::Value>,
}

impl MixerBus {
    pub fn validate(&self, registry: &dyn NodeRegistry) -> Result<(), ModelError> {
        self.fx_chain
            .validate(registry)
            .map_err(|source| ModelError::BusPatch {
                bus_id: self.id,
                source,
            })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MidiNote {
    pub id: NoteId,
    pub start_offset: Tick,
    pub duration: TickDuration,
    pub pitch: MidiPitch,
    pub velocity: MidiVelocity,
    #[serde(flatten)]
    pub extra_fields: BTreeMap<String, serde_json::Value>,
}

impl MidiNote {
    pub fn end_offset(&self) -> Result<Tick, ModelError> {
        self.start_offset
            .checked_add(self.duration)
            .ok_or(ModelError::Timebase(TimebaseError::Overflow))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MidiClip {
    pub id: ClipId,
    pub name: NonEmptyString,
    pub start: Tick,
    pub duration: TickDuration,
    pub notes: BTreeMap<NoteId, MidiNote>,
    #[serde(flatten)]
    pub extra_fields: BTreeMap<String, serde_json::Value>,
}

impl MidiClip {
    pub fn tick_range(&self) -> Result<TickRange, ModelError> {
        TickRange::from_start_and_duration(self.start, self.duration).map_err(ModelError::from)
    }

    pub fn validate(&self) -> Result<(), ModelError> {
        let _ = self.tick_range()?;
        let clip_duration = self.duration.get();
        for (&key, note) in &self.notes {
            if key != note.id {
                return Err(ModelError::NoteIdMismatch {
                    key,
                    note_id: note.id,
                });
            }
            let note_end = note.end_offset()?;
            if note_end.get() > clip_duration {
                return Err(ModelError::NoteOutOfClipBounds {
                    clip_id: self.id,
                    note_id: note.id,
                });
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Track {
    pub id: TrackId,
    pub name: NonEmptyString,
    pub mute: bool,
    pub solo: bool,
    pub gain_db: GainDb,
    pub pan: Pan,
    #[serde(default)]
    pub color_index: u8,
    #[serde(default)]
    pub output_target: BusTarget,
    #[serde(default)]
    pub sends: BTreeMap<SendId, BusSend>,
    pub patch: PatchGraph,
    pub clips: BTreeMap<ClipId, MidiClip>,
    #[serde(flatten)]
    pub extra_fields: BTreeMap<String, serde_json::Value>,
}

impl Track {
    pub fn validate(&self, registry: &dyn NodeRegistry) -> Result<(), ModelError> {
        if self.color_index > MAX_TRACK_COLOR_INDEX {
            return Err(ModelError::InvalidTrackColorIndex(self.color_index));
        }

        for (&key, send) in &self.sends {
            if key != send.id {
                return Err(ModelError::SendIdMismatch {
                    track_id: self.id,
                    key,
                    send_id: send.id,
                });
            }
        }

        self.patch
            .validate(registry)
            .map_err(|source| ModelError::Patch {
                track_id: self.id,
                source,
            })?;

        let mut clip_ranges: Vec<(TickRange, ClipId)> = Vec::with_capacity(self.clips.len());
        for (&key, clip) in &self.clips {
            if key != clip.id {
                return Err(ModelError::ClipIdMismatch {
                    key,
                    clip_id: clip.id,
                });
            }
            clip.validate()?;
            clip_ranges.push((clip.tick_range()?, clip.id));
        }

        clip_ranges.sort_by_key(|(range, id)| (range.start(), range.end(), *id));
        for pair in clip_ranges.windows(2) {
            let (first_range, first_clip) = pair[0];
            let (second_range, second_clip) = pair[1];
            if first_range.overlaps(second_range) {
                return Err(ModelError::OverlappingClips {
                    track_id: self.id,
                    first_clip,
                    second_clip,
                });
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Project {
    pub name: NonEmptyString,
    pub revision: ProjectRevision,
    pub timebase: Timebase,
    #[serde(default)]
    pub loop_enabled: bool,
    #[serde(default)]
    pub loop_region: Option<TickRange>,
    pub id_allocator: IdAllocator,
    pub tracks: BTreeMap<TrackId, Track>,
    #[serde(default)]
    pub buses: BTreeMap<BusId, MixerBus>,
    #[serde(default)]
    pub master_fx: Option<PatchGraph>,
    #[serde(flatten)]
    pub extra_fields: BTreeMap<String, serde_json::Value>,
}

impl Project {
    pub fn new(name: NonEmptyString, timebase: Timebase) -> Self {
        Self {
            name,
            revision: ProjectRevision::INITIAL,
            timebase,
            loop_enabled: false,
            loop_region: None,
            id_allocator: IdAllocator::new(),
            tracks: BTreeMap::new(),
            buses: BTreeMap::new(),
            master_fx: None,
            extra_fields: BTreeMap::new(),
        }
    }

    pub fn validate(&self, registry: &dyn NodeRegistry) -> Result<(), ModelError> {
        if let Some(range) = self.loop_region
            && range.start() >= range.end()
        {
            return Err(ModelError::InvalidLoopRegion {
                start: range.start(),
                end: range.end(),
            });
        }

        let mut max_id = 0_u64;

        for (&key, bus) in &self.buses {
            if key != bus.id {
                return Err(ModelError::BusIdMismatch {
                    key,
                    bus_id: bus.id,
                });
            }
            max_id = max_id.max(bus.id.get());
            for &node_id in bus.fx_chain.nodes.keys() {
                max_id = max_id.max(node_id.get());
            }
            for &edge_id in bus.fx_chain.edges.keys() {
                max_id = max_id.max(edge_id.get());
            }
            bus.validate(registry)?;
            if let BusTarget::Bus(target_bus_id) = bus.output_target
                && !self.buses.contains_key(&target_bus_id)
            {
                return Err(ModelError::DanglingBusOutputBus {
                    bus_id: bus.id,
                    target_bus_id,
                });
            }
        }

        validate_bus_routing_acyclic(&self.buses)?;

        for (&key, track) in &self.tracks {
            if key != track.id {
                return Err(ModelError::TrackIdMismatch {
                    key,
                    track_id: track.id,
                });
            }
            max_id = max_id.max(track.id.get());
            for &node_id in track.patch.nodes.keys() {
                max_id = max_id.max(node_id.get());
            }
            for &edge_id in track.patch.edges.keys() {
                max_id = max_id.max(edge_id.get());
            }
            for (&send_id, send) in &track.sends {
                max_id = max_id.max(send_id.get());
                if !self.buses.contains_key(&send.target_bus) {
                    return Err(ModelError::DanglingSendTargetBus {
                        track_id: track.id,
                        send_id,
                        bus_id: send.target_bus,
                    });
                }
            }
            if let BusTarget::Bus(bus_id) = track.output_target
                && !self.buses.contains_key(&bus_id)
            {
                return Err(ModelError::DanglingTrackOutputBus {
                    track_id: track.id,
                    bus_id,
                });
            }
            for (&clip_id, clip) in &track.clips {
                max_id = max_id.max(clip_id.get());
                for &note_id in clip.notes.keys() {
                    max_id = max_id.max(note_id.get());
                }
            }
            track.validate(registry)?;
        }

        if let Some(master_fx) = &self.master_fx {
            master_fx
                .validate(registry)
                .map_err(ModelError::MasterFxPatch)?;
            for &node_id in master_fx.nodes.keys() {
                max_id = max_id.max(node_id.get());
            }
            for &edge_id in master_fx.edges.keys() {
                max_id = max_id.max(edge_id.get());
            }
        }

        if self.id_allocator.peek_next() <= max_id {
            return Err(ModelError::IdAllocatorOutOfSync {
                next_id: self.id_allocator.peek_next(),
                max_existing_id: max_id,
            });
        }

        Ok(())
    }
}

fn validate_bus_routing_acyclic(buses: &BTreeMap<BusId, MixerBus>) -> Result<(), ModelError> {
    if buses.is_empty() {
        return Ok(());
    }

    let mut indegree: BTreeMap<BusId, usize> = buses.keys().map(|&id| (id, 0)).collect();
    let mut adjacency: BTreeMap<BusId, Vec<BusId>> =
        buses.keys().map(|&id| (id, Vec::new())).collect();

    for (&bus_id, bus) in buses {
        if let BusTarget::Bus(target_id) = bus.output_target {
            if let Some(neighbors) = adjacency.get_mut(&bus_id) {
                neighbors.push(target_id);
            }
            if let Some(deg) = indegree.get_mut(&target_id) {
                *deg += 1;
            }
        }
    }

    let mut ready: BTreeSet<BusId> = indegree
        .iter()
        .filter_map(|(&id, &deg)| if deg == 0 { Some(id) } else { None })
        .collect();
    let mut visited = 0usize;

    while let Some(bus_id) = ready.pop_first() {
        visited += 1;
        if let Some(neighbors) = adjacency.get(&bus_id) {
            for &next in neighbors {
                if let Some(deg) = indegree.get_mut(&next) {
                    *deg -= 1;
                    if *deg == 0 {
                        ready.insert(next);
                    }
                }
            }
        }
    }

    if visited != buses.len() {
        return Err(ModelError::BusRoutingCycle);
    }

    Ok(())
}

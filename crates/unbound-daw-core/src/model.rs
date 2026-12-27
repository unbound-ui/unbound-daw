use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Deserializer, Serialize};
use thiserror::Error;

use crate::audio_clip::{AudioAssetRef, AudioClip};
use crate::automation::{
    AutomationCurve, AutomationLane, AutomationTarget, MAX_AUTOMATION_TENSION,
    MAX_MODULATION_DEPTH, MIN_AUTOMATION_TENSION, MIN_MODULATION_DEPTH, ModSourceSpec,
    ModulationRoute, Modulator,
};
use crate::id::{
    AudioAssetId, AudioClipId, AutomationLaneId, AutomationPointId, BusId, ClipId, IdAllocator,
    ModulationRouteId, ModulatorId, NoteId, ProjectRevision, SendId, TrackId,
};
use crate::midi_record::TrackRecordArm;
use crate::patch::{
    FiniteF64, NodeRegistry, NonEmptyString, ParamSpec, PatchError, PatchGraph, ValueError,
};
use crate::tempo_map::{TempoMap, TempoMapError};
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
    #[error(transparent)]
    TempoMap(#[from] TempoMapError),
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
    #[error("automation lane map key {} does not match lane id {}", key.get(), lane_id.get())]
    AutomationLaneIdMismatch {
        key: AutomationLaneId,
        lane_id: AutomationLaneId,
    },
    #[error("automation point map key {} does not match point id {} in lane {}", key.get(), point_id.get(), lane_id.get())]
    AutomationPointIdMismatch {
        lane_id: AutomationLaneId,
        key: AutomationPointId,
        point_id: AutomationPointId,
    },
    #[error("duplicate enabled automation lane for the same target: {} and {}", first_lane_id.get(), second_lane_id.get())]
    DuplicateEnabledAutomationTarget {
        first_lane_id: AutomationLaneId,
        second_lane_id: AutomationLaneId,
    },
    #[error("invalid automation target: {reason}")]
    InvalidAutomationTarget { reason: String },
    #[error("automation point {} in lane {} has value {} outside allowed range {}..={}", point_id.get(), lane_id.get(), value.get(), min.get(), max.get())]
    InvalidAutomationPointValue {
        lane_id: AutomationLaneId,
        point_id: AutomationPointId,
        value: FiniteF64,
        min: FiniteF64,
        max: FiniteF64,
    },
    #[error("automation point {} in lane {} has tension {} outside allowed range -1.0..=1.0", point_id.get(), lane_id.get(), tension.get())]
    InvalidAutomationTension {
        lane_id: AutomationLaneId,
        point_id: AutomationPointId,
        tension: FiniteF64,
    },
    #[error("modulator map key {} does not match modulator id {}", key.get(), modulator_id.get())]
    ModulatorIdMismatch {
        key: ModulatorId,
        modulator_id: ModulatorId,
    },
    #[error("modulator {} has invalid source configuration: {reason}", modulator_id.get())]
    InvalidModulatorSource {
        modulator_id: ModulatorId,
        reason: String,
    },
    #[error("modulation route map key {} does not match route id {}", key.get(), route_id.get())]
    ModulationRouteIdMismatch {
        key: ModulationRouteId,
        route_id: ModulationRouteId,
    },
    #[error("modulation route {} references missing modulator {}", route_id.get(), source_id.get())]
    DanglingModulationSource {
        route_id: ModulationRouteId,
        source_id: ModulatorId,
    },
    #[error("modulation route {} has depth {} outside allowed range -1.0..=1.0", route_id.get(), depth.get())]
    InvalidModulationDepth {
        route_id: ModulationRouteId,
        depth: FiniteF64,
    },
    #[error("midi input channel {0} is out of allowed range 0..=15")]
    InvalidInputMidiChannel(u8),
    #[error("audio asset map key {} does not match asset id {}", key.get(), asset_id.get())]
    AudioAssetIdMismatch {
        key: AudioAssetId,
        asset_id: AudioAssetId,
    },
    #[error("audio clip map key {} does not match clip id {} on track {}", key.get(), clip_id.get(), track_id.get())]
    AudioClipIdMismatch {
        track_id: TrackId,
        key: AudioClipId,
        clip_id: AudioClipId,
    },
    #[error("audio clip {} on track {} references missing audio asset {}", clip_id.get(), track_id.get(), asset_id.get())]
    DanglingAudioAsset {
        track_id: TrackId,
        clip_id: AudioClipId,
        asset_id: AudioAssetId,
    },
    #[error("track {} has overlapping audio clips {} and {}", track_id.get(), first_clip.get(), second_clip.get())]
    OverlappingAudioClips {
        track_id: TrackId,
        first_clip: AudioClipId,
        second_clip: AudioClipId,
    },
    #[error("audio asset {} has invalid metadata: {reason}", asset_id.get())]
    InvalidAudioAssetMeta {
        asset_id: AudioAssetId,
        reason: String,
    },
    #[error("audio clip {} source_offset_frames {source_offset_frames} out of bounds for asset {} frame_count {asset_frame_count}", clip_id.get(), asset_id.get())]
    AudioClipSourceOffsetOutOfBounds {
        clip_id: AudioClipId,
        asset_id: AudioAssetId,
        source_offset_frames: u64,
        asset_frame_count: u64,
    },
    #[error("audio clip {} fades ({fade_in_ticks} + {fade_out_ticks}) exceed duration {duration_ticks}", clip_id.get())]
    InvalidAudioClipFades {
        clip_id: AudioClipId,
        fade_in_ticks: u64,
        fade_out_ticks: u64,
        duration_ticks: u64,
    },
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
    #[serde(default)]
    pub record_arm: TrackRecordArm,
    pub patch: PatchGraph,
    pub clips: BTreeMap<ClipId, MidiClip>,
    #[serde(default)]
    pub audio_clips: BTreeMap<AudioClipId, AudioClip>,
    #[serde(flatten)]
    pub extra_fields: BTreeMap<String, serde_json::Value>,
}

impl Track {
    pub fn validate(&self, registry: &dyn NodeRegistry) -> Result<(), ModelError> {
        if self.color_index > MAX_TRACK_COLOR_INDEX {
            return Err(ModelError::InvalidTrackColorIndex(self.color_index));
        }

        self.record_arm.validate()?;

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

        let mut audio_clip_ranges: Vec<(TickRange, AudioClipId)> =
            Vec::with_capacity(self.audio_clips.len());
        for (&key, clip) in &self.audio_clips {
            if key != clip.id {
                return Err(ModelError::AudioClipIdMismatch {
                    track_id: self.id,
                    key,
                    clip_id: clip.id,
                });
            }
            audio_clip_ranges.push((clip.tick_range()?, clip.id));
        }

        audio_clip_ranges.sort_by_key(|(range, id)| (range.start(), range.end(), *id));
        for pair in audio_clip_ranges.windows(2) {
            let (first_range, first_clip) = pair[0];
            let (second_range, second_clip) = pair[1];
            if first_range.overlaps(second_range) {
                return Err(ModelError::OverlappingAudioClips {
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
    pub tempo_map: Option<TempoMap>,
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
    #[serde(default)]
    pub automation_lanes: BTreeMap<AutomationLaneId, AutomationLane>,
    #[serde(default)]
    pub modulators: BTreeMap<ModulatorId, Modulator>,
    #[serde(default)]
    pub modulation_routes: BTreeMap<ModulationRouteId, ModulationRoute>,
    #[serde(default)]
    pub audio_assets: BTreeMap<AudioAssetId, AudioAssetRef>,
    #[serde(flatten)]
    pub extra_fields: BTreeMap<String, serde_json::Value>,
}

impl Project {
    pub fn new(name: NonEmptyString, timebase: Timebase) -> Self {
        Self {
            name,
            revision: ProjectRevision::INITIAL,
            timebase,
            tempo_map: None,
            loop_enabled: false,
            loop_region: None,
            id_allocator: IdAllocator::new(),
            tracks: BTreeMap::new(),
            buses: BTreeMap::new(),
            master_fx: None,
            automation_lanes: BTreeMap::new(),
            modulators: BTreeMap::new(),
            modulation_routes: BTreeMap::new(),
            audio_assets: BTreeMap::new(),
            extra_fields: BTreeMap::new(),
        }
    }

    pub fn effective_tempo_map(&self) -> TempoMap {
        self.tempo_map
            .clone()
            .unwrap_or_else(|| TempoMap::constant(self.timebase))
    }

    pub fn validate(&self, registry: &dyn NodeRegistry) -> Result<(), ModelError> {
        if let Some(tempo_map) = &self.tempo_map {
            tempo_map.validate()?;
        }
        if let Some(range) = self.loop_region
            && range.start() >= range.end()
        {
            return Err(ModelError::InvalidLoopRegion {
                start: range.start(),
                end: range.end(),
            });
        }

        let mut max_id = 0_u64;

        for (&key, asset) in &self.audio_assets {
            if key != asset.id {
                return Err(ModelError::AudioAssetIdMismatch {
                    key,
                    asset_id: asset.id,
                });
            }
            max_id = max_id.max(asset.id.get());
            asset.validate()?;
        }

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
            for (&audio_clip_id, audio_clip) in &track.audio_clips {
                max_id = max_id.max(audio_clip_id.get());
                let asset = self.audio_assets.get(&audio_clip.asset_id).ok_or(
                    ModelError::DanglingAudioAsset {
                        track_id: track.id,
                        clip_id: audio_clip.id,
                        asset_id: audio_clip.asset_id,
                    },
                )?;
                audio_clip.validate(asset)?;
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

        let mut enabled_targets: BTreeMap<&AutomationTarget, AutomationLaneId> = BTreeMap::new();
        for (&key, lane) in &self.automation_lanes {
            if key != lane.id {
                return Err(ModelError::AutomationLaneIdMismatch {
                    key,
                    lane_id: lane.id,
                });
            }
            max_id = max_id.max(lane.id.get());
            let (min_val, max_val) =
                self.resolve_automation_target_bounds(&lane.target, registry)?;
            if lane.enabled {
                if let Some(&first_lane_id) = enabled_targets.get(&lane.target) {
                    return Err(ModelError::DuplicateEnabledAutomationTarget {
                        first_lane_id,
                        second_lane_id: lane.id,
                    });
                }
                enabled_targets.insert(&lane.target, lane.id);
            }
            for (&point_key, point) in &lane.points {
                if point_key != point.id {
                    return Err(ModelError::AutomationPointIdMismatch {
                        lane_id: lane.id,
                        key: point_key,
                        point_id: point.id,
                    });
                }
                max_id = max_id.max(point.id.get());
                if !(min_val..=max_val).contains(&point.value.get()) {
                    return Err(ModelError::InvalidAutomationPointValue {
                        lane_id: lane.id,
                        point_id: point.id,
                        value: point.value,
                        min: FiniteF64::new(min_val)?,
                        max: FiniteF64::new(max_val)?,
                    });
                }
                if let AutomationCurve::Exponential { tension } = point.curve
                    && !(MIN_AUTOMATION_TENSION..=MAX_AUTOMATION_TENSION).contains(&tension.get())
                {
                    return Err(ModelError::InvalidAutomationTension {
                        lane_id: lane.id,
                        point_id: point.id,
                        tension,
                    });
                }
            }
        }

        for (&key, modulator) in &self.modulators {
            if key != modulator.id {
                return Err(ModelError::ModulatorIdMismatch {
                    key,
                    modulator_id: modulator.id,
                });
            }
            max_id = max_id.max(modulator.id.get());
            self.validate_modulator_source(modulator)?;
        }

        for (&key, route) in &self.modulation_routes {
            if key != route.id {
                return Err(ModelError::ModulationRouteIdMismatch {
                    key,
                    route_id: route.id,
                });
            }
            max_id = max_id.max(route.id.get());
            if !self.modulators.contains_key(&route.source_id) {
                return Err(ModelError::DanglingModulationSource {
                    route_id: route.id,
                    source_id: route.source_id,
                });
            }
            let _ = self.resolve_automation_target_bounds(&route.target, registry)?;
            if !(MIN_MODULATION_DEPTH..=MAX_MODULATION_DEPTH).contains(&route.depth.get()) {
                return Err(ModelError::InvalidModulationDepth {
                    route_id: route.id,
                    depth: route.depth,
                });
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

    fn resolve_automation_target_bounds(
        &self,
        target: &AutomationTarget,
        registry: &dyn NodeRegistry,
    ) -> Result<(f64, f64), ModelError> {
        match target {
            AutomationTarget::TrackGainDb { track_id } => {
                if !self.tracks.contains_key(track_id) {
                    return Err(ModelError::InvalidAutomationTarget {
                        reason: format!("track {} does not exist", track_id.get()),
                    });
                }
                Ok((MIN_TRACK_GAIN_DB, MAX_TRACK_GAIN_DB))
            }
            AutomationTarget::TrackPan { track_id } => {
                if !self.tracks.contains_key(track_id) {
                    return Err(ModelError::InvalidAutomationTarget {
                        reason: format!("track {} does not exist", track_id.get()),
                    });
                }
                Ok((MIN_TRACK_PAN, MAX_TRACK_PAN))
            }
            AutomationTarget::TrackSendGainDb { track_id, send_id } => {
                let track = self.tracks.get(track_id).ok_or_else(|| {
                    ModelError::InvalidAutomationTarget {
                        reason: format!("track {} does not exist", track_id.get()),
                    }
                })?;
                if !track.sends.contains_key(send_id) {
                    return Err(ModelError::InvalidAutomationTarget {
                        reason: format!(
                            "send {} does not exist on track {}",
                            send_id.get(),
                            track_id.get()
                        ),
                    });
                }
                Ok((MIN_TRACK_GAIN_DB, MAX_TRACK_GAIN_DB))
            }
            AutomationTarget::TrackNodeParam {
                track_id,
                node_id,
                param_key,
            } => {
                let track = self.tracks.get(track_id).ok_or_else(|| {
                    ModelError::InvalidAutomationTarget {
                        reason: format!("track {} does not exist", track_id.get()),
                    }
                })?;
                resolve_patch_float_param_bounds(&track.patch, *node_id, param_key, registry)
            }
            AutomationTarget::BusGainDb { bus_id } => {
                if !self.buses.contains_key(bus_id) {
                    return Err(ModelError::InvalidAutomationTarget {
                        reason: format!("bus {} does not exist", bus_id.get()),
                    });
                }
                Ok((MIN_TRACK_GAIN_DB, MAX_TRACK_GAIN_DB))
            }
            AutomationTarget::BusPan { bus_id } => {
                if !self.buses.contains_key(bus_id) {
                    return Err(ModelError::InvalidAutomationTarget {
                        reason: format!("bus {} does not exist", bus_id.get()),
                    });
                }
                Ok((MIN_TRACK_PAN, MAX_TRACK_PAN))
            }
            AutomationTarget::BusNodeParam {
                bus_id,
                node_id,
                param_key,
            } => {
                let bus =
                    self.buses
                        .get(bus_id)
                        .ok_or_else(|| ModelError::InvalidAutomationTarget {
                            reason: format!("bus {} does not exist", bus_id.get()),
                        })?;
                resolve_patch_float_param_bounds(&bus.fx_chain, *node_id, param_key, registry)
            }
            AutomationTarget::MasterNodeParam { node_id, param_key } => {
                let master_fx =
                    self.master_fx
                        .as_ref()
                        .ok_or_else(|| ModelError::InvalidAutomationTarget {
                            reason: "master_fx is not configured".to_string(),
                        })?;
                resolve_patch_float_param_bounds(master_fx, *node_id, param_key, registry)
            }
        }
    }

    fn validate_modulator_source(&self, modulator: &Modulator) -> Result<(), ModelError> {
        match &modulator.source {
            ModSourceSpec::Lfo {
                rate_hz,
                phase_offset,
                sync_bpm,
                sync_beats,
                ..
            } => {
                if rate_hz.get() <= 0.0 {
                    return Err(ModelError::InvalidModulatorSource {
                        modulator_id: modulator.id,
                        reason: "lfo rate_hz must be strictly positive".to_string(),
                    });
                }
                if !(0.0..=1.0).contains(&phase_offset.get()) {
                    return Err(ModelError::InvalidModulatorSource {
                        modulator_id: modulator.id,
                        reason: "lfo phase_offset must be within 0.0..=1.0".to_string(),
                    });
                }
                if *sync_bpm {
                    match sync_beats {
                        Some(beats) if beats.get() > 0.0 => {}
                        _ => {
                            return Err(ModelError::InvalidModulatorSource {
                                modulator_id: modulator.id,
                                reason: "lfo sync_beats must be present and positive when sync_bpm is true".to_string(),
                            });
                        }
                    }
                } else if let Some(beats) = sync_beats
                    && beats.get() <= 0.0
                {
                    return Err(ModelError::InvalidModulatorSource {
                        modulator_id: modulator.id,
                        reason: "lfo sync_beats must be strictly positive".to_string(),
                    });
                }
            }
            ModSourceSpec::EnvelopeFollower {
                source_track_id,
                attack_ms,
                release_ms,
                gain,
            } => {
                if !self.tracks.contains_key(source_track_id) {
                    return Err(ModelError::InvalidModulatorSource {
                        modulator_id: modulator.id,
                        reason: format!(
                            "envelope follower source track {} does not exist",
                            source_track_id.get()
                        ),
                    });
                }
                if attack_ms.get() < 0.0 || release_ms.get() < 0.0 || gain.get() < 0.0 {
                    return Err(ModelError::InvalidModulatorSource {
                        modulator_id: modulator.id,
                        reason:
                            "envelope follower attack_ms, release_ms, and gain must be non-negative"
                                .to_string(),
                    });
                }
            }
            ModSourceSpec::AdsrMod {
                track_id,
                attack_ms,
                decay_ms,
                sustain,
                release_ms,
            } => {
                if !self.tracks.contains_key(track_id) {
                    return Err(ModelError::InvalidModulatorSource {
                        modulator_id: modulator.id,
                        reason: format!("adsr_mod track {} does not exist", track_id.get()),
                    });
                }
                if attack_ms.get() < 0.0
                    || decay_ms.get() < 0.0
                    || release_ms.get() < 0.0
                    || !(0.0..=1.0).contains(&sustain.get())
                {
                    return Err(ModelError::InvalidModulatorSource {
                        modulator_id: modulator.id,
                        reason: "adsr_mod times must be non-negative and sustain must be within 0.0..=1.0".to_string(),
                    });
                }
            }
        }
        Ok(())
    }
}

fn resolve_patch_float_param_bounds(
    patch: &PatchGraph,
    node_id: crate::id::PatchNodeId,
    param_key: &crate::patch::ParamKey,
    registry: &dyn NodeRegistry,
) -> Result<(f64, f64), ModelError> {
    let node = patch
        .nodes
        .get(&node_id)
        .ok_or_else(|| ModelError::InvalidAutomationTarget {
            reason: format!("patch node {} does not exist", node_id.get()),
        })?;
    let spec = registry
        .lookup(&node.kind)
        .ok_or_else(|| ModelError::InvalidAutomationTarget {
            reason: format!("unknown node kind '{}'", node.kind.as_str()),
        })?;
    match spec.params.get(param_key) {
        Some(ParamSpec::Float { min, max, .. }) => Ok((min.get(), max.get())),
        Some(_) => Err(ModelError::InvalidAutomationTarget {
            reason: format!(
                "parameter '{}' on node {} is not a float parameter",
                param_key.as_str(),
                node_id.get()
            ),
        }),
        None => Err(ModelError::InvalidAutomationTarget {
            reason: format!(
                "unknown parameter '{}' on node {}",
                param_key.as_str(),
                node_id.get()
            ),
        }),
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

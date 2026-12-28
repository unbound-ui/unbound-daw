use std::collections::BTreeMap;

use serde::{Deserialize, Deserializer, Serialize};

use crate::audio_clip::{AudioAssetRef, AudioClip};
use crate::automation::{AutomationLane, ModulationRoute, Modulator};
use crate::freeze::TrackFreezeState;
use crate::group_bus::GroupBusMetadata;
use crate::id::{
    AudioAssetId, AudioClipId, AutomationLaneId, BusId, ClipId, IdAllocator, ModulationRouteId,
    ModulatorId, NoteId, ProjectRevision, SendId, TrackId,
};
use crate::midi_record::TrackRecordArm;
use crate::patch::{FiniteF64, NonEmptyString, PatchGraph};
use crate::tempo_map::TempoMap;
use crate::timebase::{Tick, TickDuration, TickRange, Timebase, TimebaseError};

use super::error::ModelError;

pub const MIN_TRACK_GAIN_DB: f64 = -96.0;
pub const MAX_TRACK_GAIN_DB: f64 = 12.0;
pub const MIN_TRACK_PAN: f64 = -1.0;
pub const MAX_TRACK_PAN: f64 = 1.0;
pub const MAX_TRACK_COLOR_INDEX: u8 = 11;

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
    #[serde(default)]
    pub freeze_state: TrackFreezeState,
    #[serde(flatten)]
    pub extra_fields: BTreeMap<String, serde_json::Value>,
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
    pub group_bus_meta: BTreeMap<BusId, GroupBusMetadata>,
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
            group_bus_meta: BTreeMap::new(),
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
}

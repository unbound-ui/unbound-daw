use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::automation::{AutomationTarget, LfoWaveform};
use crate::id::{
    BusId, ModulationRouteId, ModulatorId, PatchNodeId, ProjectRevision, SendId, TrackId,
};
use crate::patch::NonEmptyString;
use crate::sampler_mastering::MACRO_SLOT_COUNT;

pub const MOD_MATRIX_EXTENSION_KEY: &str = "mod_matrix_v1";
pub const MOD_MATRIX_SCHEMA_VERSION_V1: u32 = 1;
pub const MAX_TRACK_MOD_SOURCES: usize = 16;
pub const MAX_TRACK_MOD_ROUTES: usize = 64;
pub const MIN_STEP_MOD_STEPS: u8 = 1;
pub const MAX_STEP_MOD_STEPS: usize = 32;
pub const MAX_STEP_MOD_STEPS_U8: u8 = 32;
pub const MOD_TELEMETRY_SLOTS: usize = 64;

pub const MIN_LFO_RATE_HZ: f64 = 0.01;
pub const MAX_LFO_RATE_HZ: f64 = 200.0;
pub const MIN_PHASE_OFFSET: f64 = 0.0;
pub const MAX_PHASE_OFFSET: f64 = 1.0;
pub const MIN_SMOOTH_MS: f64 = 0.0;
pub const MAX_SMOOTH_MS: f64 = 5_000.0;

pub const MIN_ENV_ATTACK_MS: f64 = 0.1;
pub const MAX_ENV_ATTACK_MS: f64 = 5_000.0;
pub const MIN_ENV_RELEASE_MS: f64 = 1.0;
pub const MAX_ENV_RELEASE_MS: f64 = 10_000.0;
pub const MIN_ENV_SENSITIVITY_DB: f64 = -48.0;
pub const MAX_ENV_SENSITIVITY_DB: f64 = 48.0;
pub const MIN_ENV_FILTER_HZ: f64 = 20.0;
pub const MAX_ENV_FILTER_HZ: f64 = 20_000.0;

pub const MIN_STEP_MOD_UNIPOLAR_VALUE: f64 = 0.0;
pub const MAX_STEP_MOD_UNIPOLAR_VALUE: f64 = 1.0;
pub const MIN_STEP_MOD_BIPOLAR_VALUE: f64 = -1.0;
pub const MAX_STEP_MOD_BIPOLAR_VALUE: f64 = 1.0;
pub const MIN_STEP_MOD_SWING: f64 = 0.0;
pub const MAX_STEP_MOD_SWING: f64 = 1.0;

pub const MIN_RANDOM_WALK_RATE_HZ: f64 = 0.01;
pub const MAX_RANDOM_WALK_RATE_HZ: f64 = 200.0;
pub const MIN_RANDOM_WALK_SLEW_MS: f64 = 0.0;
pub const MAX_RANDOM_WALK_SLEW_MS: f64 = 5_000.0;

pub const MIN_MOD_ROUTE_DEPTH: f64 = -1.0;
pub const MAX_MOD_ROUTE_DEPTH: f64 = 1.0;

fn default_true() -> bool {
    true
}

fn default_schema_version() -> u32 {
    MOD_MATRIX_SCHEMA_VERSION_V1
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum SyncDivision {
    Bar4,
    Bar2,
    Bar1,
    Half,
    HalfDotted,
    HalfTriplet,
    #[default]
    Quarter,
    QuarterDotted,
    QuarterTriplet,
    Eighth,
    EighthDotted,
    EighthTriplet,
    Sixteenth,
    SixteenthDotted,
    SixteenthTriplet,
    ThirtySecond,
}

impl SyncDivision {
    pub const fn beats(self) -> f64 {
        match self {
            Self::Bar4 => 16.0,
            Self::Bar2 => 8.0,
            Self::Bar1 => 4.0,
            Self::Half => 2.0,
            Self::HalfDotted => 3.0,
            Self::HalfTriplet => 4.0 / 3.0,
            Self::Quarter => 1.0,
            Self::QuarterDotted => 1.5,
            Self::QuarterTriplet => 2.0 / 3.0,
            Self::Eighth => 0.5,
            Self::EighthDotted => 0.75,
            Self::EighthTriplet => 1.0 / 3.0,
            Self::Sixteenth => 0.25,
            Self::SixteenthDotted => 0.375,
            Self::SixteenthTriplet => 1.0 / 6.0,
            Self::ThirtySecond => 0.125,
        }
    }
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum ModPolarity {
    Unipolar,
    #[default]
    Bipolar,
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum ModCurveKind {
    #[default]
    Linear,
    Exponential,
    Logarithmic,
    SCurve,
}

impl ModCurveKind {
    pub fn shape_unit(self, value: f64) -> f64 {
        let clamped = value.clamp(0.0, 1.0);
        match self {
            Self::Linear => clamped,
            Self::Exponential => clamped * clamped,
            Self::Logarithmic => clamped.sqrt(),
            Self::SCurve => clamped * clamped * (3.0 - 2.0 * clamped),
        }
    }

    pub fn shape_with_polarity(self, value: f64, polarity: ModPolarity) -> f64 {
        match polarity {
            ModPolarity::Unipolar => self.shape_unit(value),
            ModPolarity::Bipolar => {
                let clamped = value.clamp(-1.0, 1.0);
                clamped.signum() * self.shape_unit(clamped.abs())
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MpeAxis {
    ChannelPressure,
    PolyAftertouch,
    SlideCc74,
    PitchBend,
    Velocity,
    ReleaseVelocity,
    KeyTrack,
    ModWheelCc1,
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum ModScope {
    #[default]
    TrackControlRate,
    PolyPerVoice,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum UniversalModSourceSpec {
    Lfo {
        waveform: LfoWaveform,
        rate_hz: f64,
        sync_bpm: bool,
        sync_division: SyncDivision,
        phase_offset: f64,
        retrigger: bool,
        smooth_ms: f64,
        polarity: ModPolarity,
    },
    EnvelopeFollower {
        tap_node_id: Option<PatchNodeId>,
        attack_ms: f64,
        release_ms: f64,
        sensitivity_db: f64,
        low_cut_hz: f64,
        high_cut_hz: f64,
    },
    StepModulator {
        step_count: u8,
        steps: Vec<f64>,
        sync_division: SyncDivision,
        swing: f64,
        smooth_ms: f64,
        polarity: ModPolarity,
    },
    Mpe {
        axis: MpeAxis,
        curve: ModCurveKind,
        smooth_ms: f64,
    },
    Macro {
        slot_index: u8,
    },
    RandomWalk {
        rate_hz: f64,
        sync_bpm: bool,
        slew_ms: f64,
        seed: u64,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UniversalModSource {
    pub id: ModulatorId,
    pub name: NonEmptyString,
    pub spec: UniversalModSourceSpec,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default, flatten)]
    pub extra_fields: BTreeMap<String, serde_json::Value>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UniversalModRouteSpec {
    pub id: ModulationRouteId,
    pub source_id: ModulatorId,
    pub via_source_id: Option<ModulatorId>,
    pub target: AutomationTarget,
    pub depth: f64,
    pub polarity: ModPolarity,
    pub curve: ModCurveKind,
    pub scope: ModScope,
    #[serde(default = "default_true")]
    pub enabled: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TrackModMatrixSpec {
    pub track_id: TrackId,
    #[serde(default)]
    pub sources: BTreeMap<ModulatorId, UniversalModSource>,
    #[serde(default)]
    pub routes: BTreeMap<ModulationRouteId, UniversalModRouteSpec>,
    #[serde(default, flatten)]
    pub extra_fields: BTreeMap<String, serde_json::Value>,
}

impl TrackModMatrixSpec {
    pub fn new(track_id: TrackId) -> Self {
        Self {
            track_id,
            sources: BTreeMap::new(),
            routes: BTreeMap::new(),
            extra_fields: BTreeMap::new(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.sources.is_empty() && self.routes.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProjectModMatrixState {
    #[serde(default = "default_schema_version")]
    pub schema_version: u32,
    #[serde(default)]
    pub tracks: BTreeMap<TrackId, TrackModMatrixSpec>,
    #[serde(default, flatten)]
    pub extra_fields: BTreeMap<String, serde_json::Value>,
}

impl Default for ProjectModMatrixState {
    fn default() -> Self {
        Self {
            schema_version: MOD_MATRIX_SCHEMA_VERSION_V1,
            tracks: BTreeMap::new(),
            extra_fields: BTreeMap::new(),
        }
    }
}

impl ProjectModMatrixState {
    pub fn is_empty(&self) -> bool {
        self.tracks.values().all(TrackModMatrixSpec::is_empty)
    }

    pub fn prune_empty_tracks(&mut self) {
        self.tracks.retain(|_, matrix| !matrix.is_empty());
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ModMatrixCommand {
    AddSource {
        track_id: TrackId,
        source: UniversalModSource,
    },
    UpdateSource {
        track_id: TrackId,
        source: UniversalModSource,
    },
    RemoveSource {
        track_id: TrackId,
        source_id: ModulatorId,
        cascade_routes: bool,
    },
    SetSourceEnabled {
        track_id: TrackId,
        source_id: ModulatorId,
        enabled: bool,
    },
    AddRoute {
        track_id: TrackId,
        route: UniversalModRouteSpec,
    },
    UpdateRoute {
        track_id: TrackId,
        route: UniversalModRouteSpec,
    },
    RemoveRoute {
        track_id: TrackId,
        route_id: ModulationRouteId,
    },
    SetRouteDepth {
        track_id: TrackId,
        route_id: ModulationRouteId,
        depth: f64,
    },
    SetRouteEnabled {
        track_id: TrackId,
        route_id: ModulationRouteId,
        enabled: bool,
    },
    ClearTrackMatrix {
        track_id: TrackId,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct ModMatrixUndoRecord {
    pub track_id: TrackId,
    pub command: ModMatrixCommand,
    pub previous_revision: ProjectRevision,
    pub next_revision: ProjectRevision,
    pub before_state: ProjectModMatrixState,
    pub after_state: ProjectModMatrixState,
}

#[derive(Debug, Clone, PartialEq, Error)]
pub enum ModMatrixError {
    #[error("unsupported mod matrix schema version {found}; expected {expected}")]
    UnsupportedSchemaVersion { found: u32, expected: u32 },
    #[error("track {0:?} not found")]
    TrackNotFound(TrackId),
    #[error("track {track_id:?} is frozen and write-protected")]
    TrackFrozenWriteProtected { track_id: TrackId },
    #[error("track map key {key:?} does not match track_id {track_id:?}")]
    TrackIdMismatch { key: TrackId, track_id: TrackId },
    #[error("bus {0:?} not found")]
    BusNotFound(BusId),
    #[error("send {send_id:?} not found on track {track_id:?}")]
    SendNotFound { track_id: TrackId, send_id: SendId },
    #[error("patch node {node_id:?} not found on track {track_id:?}")]
    TrackNodeNotFound {
        track_id: TrackId,
        node_id: PatchNodeId,
    },
    #[error("patch node {node_id:?} not found on bus {bus_id:?}")]
    BusNodeNotFound { bus_id: BusId, node_id: PatchNodeId },
    #[error("patch node {node_id:?} not found in master fx chain")]
    MasterNodeNotFound { node_id: PatchNodeId },
    #[error("master fx chain is not present in project")]
    MasterFxMissing,
    #[error("modulator source {source_id:?} not found on track {track_id:?}")]
    SourceNotFound {
        track_id: TrackId,
        source_id: ModulatorId,
    },
    #[error("duplicate modulator source id {source_id:?} on track {track_id:?}")]
    DuplicateSourceId {
        track_id: TrackId,
        source_id: ModulatorId,
    },
    #[error("source map key {key:?} does not match source id {source_id:?}")]
    SourceIdMismatch {
        key: ModulatorId,
        source_id: ModulatorId,
    },
    #[error(
        "source {source_id:?} on track {track_id:?} is still referenced by routes {route_ids:?}"
    )]
    SourceInUseByRoutes {
        track_id: TrackId,
        source_id: ModulatorId,
        route_ids: Vec<ModulationRouteId>,
    },
    #[error("track {track_id:?} exceeded max mod sources ({count} > {max})")]
    SourceLimitExceeded {
        track_id: TrackId,
        count: usize,
        max: usize,
    },
    #[error("modulation route {route_id:?} not found on track {track_id:?}")]
    RouteNotFound {
        track_id: TrackId,
        route_id: ModulationRouteId,
    },
    #[error("duplicate modulation route id {route_id:?} on track {track_id:?}")]
    DuplicateRouteId {
        track_id: TrackId,
        route_id: ModulationRouteId,
    },
    #[error("route map key {key:?} does not match route id {route_id:?}")]
    RouteIdMismatch {
        key: ModulationRouteId,
        route_id: ModulationRouteId,
    },
    #[error("track {track_id:?} exceeded max mod routes ({count} > {max})")]
    RouteLimitExceeded {
        track_id: TrackId,
        count: usize,
        max: usize,
    },
    #[error(
        "route {route_id:?} references missing via_source {via_source_id:?} on track {track_id:?}"
    )]
    ViaSourceNotFound {
        track_id: TrackId,
        route_id: ModulationRouteId,
        via_source_id: ModulatorId,
    },
    #[error("route {route_id:?} cannot use source {source_id:?} as its own via_source")]
    SelfViaModulation {
        route_id: ModulationRouteId,
        source_id: ModulatorId,
    },
    #[error("invalid finite parameter {field}={value}; expected finite value in {min}..={max}")]
    ParameterOutOfRange {
        field: &'static str,
        value: f64,
        min: f64,
        max: f64,
    },
    #[error(
        "envelope follower low_cut_hz ({low_cut_hz}) must be strictly less than high_cut_hz ({high_cut_hz})"
    )]
    InvalidFilterBand { low_cut_hz: f64, high_cut_hz: f64 },
    #[error(
        "invalid step modulator step_count {step_count}; expected {MIN_STEP_MOD_STEPS}..={MAX_STEP_MOD_STEPS_U8}"
    )]
    InvalidStepCount { step_count: u8 },
    #[error("step modulator steps length {actual} does not match step_count {expected}")]
    StepLengthMismatch { expected: usize, actual: usize },
    #[error(
        "step modulator value at index {index} is {value}; expected finite value in {min}..={max}"
    )]
    InvalidStepValue {
        index: usize,
        value: f64,
        min: f64,
        max: f64,
    },
    #[error("invalid macro slot index {slot_index}; expected 0..{MACRO_SLOT_COUNT}")]
    InvalidMacroSlotIndex { slot_index: u8 },
    #[error(
        "poly_per_voice route {route_id:?} on track {track_id:?} must target a TrackNodeParam on the same track"
    )]
    InvalidPolyPerVoiceTarget {
        track_id: TrackId,
        route_id: ModulationRouteId,
    },
    #[error(
        "modulation feedback cycle detected on track {track_id:?} involving nodes {cycle_nodes:?}"
    )]
    ModulationCycleDetected {
        track_id: TrackId,
        cycle_nodes: Vec<PatchNodeId>,
    },
    #[error("project revision overflow")]
    RevisionOverflow,
    #[error("invalid mod matrix extension payload: {reason}")]
    InvalidExtensionPayload { reason: String },
}

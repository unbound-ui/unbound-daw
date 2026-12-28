use std::collections::BTreeMap;
use std::num::NonZeroU64;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::arrangement::MAX_MASTERING_TRUE_PEAK_CEILING_DBTP;
use crate::id::{AudioAssetId, BusId, ProjectRevision, TrackId};
use crate::patch::{NonEmptyString, ParamKey};

pub const SAMPLER_MASTERING_EXTENSION_KEY: &str = "sampler_mastering_v1";
pub const MACRO_SLOT_COUNT: usize = 8;

pub const MIN_MIDI_KEY: u8 = 0;
pub const MAX_MIDI_KEY: u8 = 127;
pub const MIN_MIDI_VELOCITY: u8 = 1;
pub const MAX_MIDI_VELOCITY: u8 = 127;

pub const MIN_SAMPLER_POLYPHONY: u16 = 1;
pub const MAX_SAMPLER_POLYPHONY: u16 = 256;
pub const MIN_CHOKE_FADE_MS: f64 = 0.0;
pub const MAX_CHOKE_FADE_MS: f64 = 50.0;

pub const MIN_PITCH_SEMITONES: i8 = -48;
pub const MAX_PITCH_SEMITONES: i8 = 48;
pub const MIN_PITCH_CENTS: f64 = -100.0;
pub const MAX_PITCH_CENTS: f64 = 100.0;
pub const MIN_ZONE_GAIN_DB: f64 = -60.0;
pub const MAX_ZONE_GAIN_DB: f64 = 24.0;
pub const MIN_ZONE_PAN: f64 = -1.0;
pub const MAX_ZONE_PAN: f64 = 1.0;

pub const MIN_FILTER_CUTOFF_HZ: f64 = 20.0;
pub const MAX_FILTER_CUTOFF_HZ: f64 = 20_000.0;
pub const MIN_FILTER_RESONANCE: f64 = 0.0;
pub const MAX_FILTER_RESONANCE: f64 = 1.0;
pub const MIN_ADSR_TIME_MS: f64 = 0.0;
pub const MAX_ADSR_TIME_MS: f64 = 10_000.0;
pub const MIN_ADSR_SUSTAIN: f64 = 0.0;
pub const MAX_ADSR_SUSTAIN: f64 = 1.0;
pub const MIN_FILTER_ENV_AMOUNT: f64 = -1.0;
pub const MAX_FILTER_ENV_AMOUNT: f64 = 1.0;

pub const MIN_SIDECHAIN_THRESHOLD_DB: f64 = -60.0;
pub const MAX_SIDECHAIN_THRESHOLD_DB: f64 = 0.0;
pub const MIN_SIDECHAIN_RATIO: f64 = 1.0;
pub const MAX_SIDECHAIN_RATIO: f64 = 20.0;
pub const MIN_SIDECHAIN_ATTACK_MS: f64 = 0.1;
pub const MAX_SIDECHAIN_ATTACK_MS: f64 = 250.0;
pub const MIN_SIDECHAIN_RELEASE_MS: f64 = 5.0;
pub const MAX_SIDECHAIN_RELEASE_MS: f64 = 2_000.0;
pub const MIN_SIDECHAIN_KNEE_DB: f64 = 0.0;
pub const MAX_SIDECHAIN_KNEE_DB: f64 = 24.0;
pub const MIN_SIDECHAIN_WET_MIX: f64 = 0.0;
pub const MAX_SIDECHAIN_WET_MIX: f64 = 1.0;

pub const MIN_DYNAMIC_EQ_FREQ_HZ: f64 = 20.0;
pub const MAX_DYNAMIC_EQ_FREQ_HZ: f64 = 20_000.0;
pub const MIN_DYNAMIC_EQ_Q: f64 = 0.1;
pub const MAX_DYNAMIC_EQ_Q: f64 = 24.0;
pub const MIN_DYNAMIC_EQ_GAIN_DB: f64 = -24.0;
pub const MAX_DYNAMIC_EQ_GAIN_DB: f64 = 24.0;
pub const MIN_DYNAMIC_EQ_THRESHOLD_DB: f64 = -60.0;
pub const MAX_DYNAMIC_EQ_THRESHOLD_DB: f64 = 0.0;
pub const MIN_DYNAMIC_EQ_ATTACK_MS: f64 = 0.1;
pub const MAX_DYNAMIC_EQ_ATTACK_MS: f64 = 250.0;
pub const MIN_DYNAMIC_EQ_RELEASE_MS: f64 = 5.0;
pub const MAX_DYNAMIC_EQ_RELEASE_MS: f64 = 2_000.0;

pub const MIN_MASTERING_TRUE_PEAK_CEILING_DBTP: f64 = -12.0;
pub const MIN_LIMITER_RELEASE_MS: f64 = 5.0;
pub const MAX_LIMITER_RELEASE_MS: f64 = 2_000.0;
pub const MIN_LIMITER_LOOKAHEAD_MS: f64 = 0.0;
pub const MAX_LIMITER_LOOKAHEAD_MS: f64 = 10.0;
pub const MIN_MASTERING_TARGET_LUFS: f64 = -36.0;
pub const MAX_MASTERING_TARGET_LUFS: f64 = -5.0;
pub const MIN_SATURATION_DRIVE_DB: f64 = 0.0;
pub const MAX_SATURATION_DRIVE_DB: f64 = 12.0;
pub const MIN_STEREO_WIDTH: f64 = 0.0;
pub const MAX_STEREO_WIDTH: f64 = 2.0;

pub const MIN_MACRO_VALUE: f64 = 0.0;
pub const MAX_MACRO_VALUE: f64 = 1.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct SamplerZoneId(NonZeroU64);

impl SamplerZoneId {
    pub fn new(value: u64) -> Result<Self, SamplerMasteringError> {
        NonZeroU64::new(value)
            .map(Self)
            .ok_or(SamplerMasteringError::ZeroSamplerZoneId)
    }

    pub const fn from_non_zero(value: NonZeroU64) -> Self {
        Self(value)
    }

    pub const fn get(self) -> u64 {
        self.0.get()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct RoundRobinGroupId(NonZeroU64);

impl RoundRobinGroupId {
    pub fn new(value: u64) -> Result<Self, SamplerMasteringError> {
        NonZeroU64::new(value)
            .map(Self)
            .ok_or(SamplerMasteringError::ZeroRoundRobinGroupId)
    }

    pub const fn from_non_zero(value: NonZeroU64) -> Self {
        Self(value)
    }

    pub const fn get(self) -> u64 {
        self.0.get()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ChokeGroupId(NonZeroU64);

impl ChokeGroupId {
    pub fn new(value: u64) -> Result<Self, SamplerMasteringError> {
        NonZeroU64::new(value)
            .map(Self)
            .ok_or(SamplerMasteringError::ZeroChokeGroupId)
    }

    pub const fn from_non_zero(value: NonZeroU64) -> Self {
        Self(value)
    }

    pub const fn get(self) -> u64 {
        self.0.get()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SamplerKeyRange {
    pub low: u8,
    pub high: u8,
}

impl SamplerKeyRange {
    pub fn new(low: u8, high: u8) -> Result<Self, SamplerMasteringError> {
        if low > high || high > MAX_MIDI_KEY {
            return Err(SamplerMasteringError::InvalidKeyRange { low, high });
        }
        Ok(Self { low, high })
    }

    pub const fn contains(self, key: u8) -> bool {
        key >= self.low && key <= self.high
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SamplerVelocityRange {
    pub low: u8,
    pub high: u8,
}

impl SamplerVelocityRange {
    pub fn new(low: u8, high: u8) -> Result<Self, SamplerMasteringError> {
        if low < MIN_MIDI_VELOCITY || low > high || high > MAX_MIDI_VELOCITY {
            return Err(SamplerMasteringError::InvalidVelocityRange { low, high });
        }
        Ok(Self { low, high })
    }

    pub const fn contains(self, velocity: u8) -> bool {
        velocity >= self.low && velocity <= self.high
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SamplerLoopRange {
    pub start_frame: u64,
    pub end_frame: u64,
}

impl SamplerLoopRange {
    pub fn new(start_frame: u64, end_frame: u64) -> Result<Self, SamplerMasteringError> {
        if start_frame >= end_frame {
            return Err(SamplerMasteringError::InvalidLoopRange {
                start_frame,
                end_frame,
            });
        }
        Ok(Self {
            start_frame,
            end_frame,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SamplerFilterKind {
    LowPass,
    HighPass,
    BandPass,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SamplerFilterAdsr {
    pub filter_kind: SamplerFilterKind,
    pub cutoff_hz: f64,
    pub resonance: f64,
    pub attack_ms: f64,
    pub decay_ms: f64,
    pub sustain: f64,
    pub release_ms: f64,
    pub envelope_amount: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SamplerZoneSpec {
    pub zone_id: SamplerZoneId,
    pub name: NonEmptyString,
    pub asset_id: AudioAssetId,
    pub key_range: SamplerKeyRange,
    pub root_key: u8,
    pub velocity_range: SamplerVelocityRange,
    pub start_frame: u64,
    pub end_frame: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub loop_range: Option<SamplerLoopRange>,
    pub pitch_semitones: i8,
    pub pitch_cents: f64,
    pub gain_db: f64,
    pub pan: f64,
    pub filter_adsr: SamplerFilterAdsr,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub round_robin_group: Option<RoundRobinGroupId>,
    pub round_robin_order: u16,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub choke_group: Option<ChokeGroupId>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SamplerMatrixSpec {
    pub track_id: TrackId,
    pub name: NonEmptyString,
    pub max_polyphony: u16,
    pub choke_fade_ms: f64,
    pub zones: Vec<SamplerZoneSpec>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MasteringPresetKind {
    StreamingBalanced,
    WarmTape,
    HighDynamicAcoustic,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SidechainEndpoint {
    Track { track_id: TrackId },
    Bus { bus_id: BusId },
    Master,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SidechainBinding {
    pub target: SidechainEndpoint,
    pub source: SidechainEndpoint,
    pub threshold_db: f64,
    pub ratio: f64,
    pub attack_ms: f64,
    pub release_ms: f64,
    pub knee_db: f64,
    pub wet_mix: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DynamicEqBandSpec {
    pub band_id: NonEmptyString,
    pub frequency_hz: f64,
    pub q: f64,
    pub static_gain_db: f64,
    pub dynamic_threshold_db: f64,
    pub max_dynamic_gain_db: f64,
    pub attack_ms: f64,
    pub release_ms: f64,
    pub enabled: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct MasteringLimiterSpec {
    pub true_peak_ceiling_dbtp: f64,
    pub release_ms: f64,
    pub lookahead_ms: f64,
    pub target_lufs: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MasteringChainSpec {
    pub preset: MasteringPresetKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sidechain: Option<SidechainBinding>,
    pub dynamic_eq_bands: Vec<DynamicEqBandSpec>,
    pub limiter: MasteringLimiterSpec,
    pub saturation_drive_db: f64,
    pub stereo_width: f64,
    pub bypass: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MacroCurve {
    Linear,
    Logarithmic,
    Bipolar,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MacroBinding {
    pub target_param: ParamKey,
    pub min_value: f64,
    pub max_value: f64,
    pub curve: MacroCurve,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MacroSlot {
    pub index: u8,
    pub name: NonEmptyString,
    pub value: f64,
    pub bindings: Vec<MacroBinding>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MacroBankSpec {
    pub slots: [MacroSlot; MACRO_SLOT_COUNT],
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EvaluatedMacroTarget {
    pub slot_index: u8,
    pub target_param: ParamKey,
    pub value: f64,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct ProjectSamplerMasteringState {
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub sampler_matrices: BTreeMap<TrackId, SamplerMatrixSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mastering_chain: Option<MasteringChainSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub macro_bank: Option<MacroBankSpec>,
}

impl ProjectSamplerMasteringState {
    pub fn is_empty(&self) -> bool {
        self.sampler_matrices.is_empty()
            && self.mastering_chain.is_none()
            && self.macro_bank.is_none()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum SamplerMasteringCommand {
    UpsertSamplerMatrix {
        matrix: SamplerMatrixSpec,
    },
    RemoveSamplerMatrix {
        track_id: TrackId,
    },
    UpsertSamplerZone {
        track_id: TrackId,
        zone: SamplerZoneSpec,
    },
    RemoveSamplerZone {
        track_id: TrackId,
        zone_id: SamplerZoneId,
    },
    SetMasteringChain {
        chain: MasteringChainSpec,
    },
    ApplyMasteringPreset {
        preset: MasteringPresetKind,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        sidechain: Option<SidechainBinding>,
    },
    ClearMasteringChain,
    SetMacroBank {
        bank: Box<MacroBankSpec>,
    },
    UpdateMacroSlot {
        slot: MacroSlot,
    },
    SetMacroValue {
        slot_index: u8,
        value: f64,
    },
    ClearMacroBank,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SamplerMasteringEntityKind {
    SamplerMatrix,
    SamplerZone,
    MasteringChain,
    MacroSlot,
    MacroBank,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SamplerMasteringDiffAction {
    Added,
    Modified,
    Removed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SamplerMasteringDiffChange {
    pub entity_kind: SamplerMasteringEntityKind,
    pub entity_id: String,
    pub action: SamplerMasteringDiffAction,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct SamplerMasteringDiffSummary {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sampler_matrices_added: Vec<TrackId>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sampler_matrices_removed: Vec<TrackId>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sampler_matrices_modified: Vec<TrackId>,
    pub mastering_chain_changed: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub macro_slots_changed: Vec<u8>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub changes: Vec<SamplerMasteringDiffChange>,
}

impl SamplerMasteringDiffSummary {
    pub fn is_empty(&self) -> bool {
        self.sampler_matrices_added.is_empty()
            && self.sampler_matrices_removed.is_empty()
            && self.sampler_matrices_modified.is_empty()
            && !self.mastering_chain_changed
            && self.macro_slots_changed.is_empty()
            && self.changes.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SamplerMasteringUndoRecord {
    pub command: SamplerMasteringCommand,
    pub previous_revision: ProjectRevision,
    pub next_revision: ProjectRevision,
    pub before_state: ProjectSamplerMasteringState,
    pub after_state: ProjectSamplerMasteringState,
    pub diff: SamplerMasteringDiffSummary,
}

#[derive(Debug, Clone, PartialEq, Error)]
pub enum SamplerMasteringError {
    #[error("sampler zone id must be non-zero")]
    ZeroSamplerZoneId,
    #[error("round robin group id must be non-zero")]
    ZeroRoundRobinGroupId,
    #[error("choke group id must be non-zero")]
    ZeroChokeGroupId,
    #[error("track {} not found", .0.get())]
    TrackNotFound(TrackId),
    #[error("bus {} not found", .0.get())]
    BusNotFound(BusId),
    #[error("audio asset {} not found", .0.get())]
    AudioAssetNotFound(AudioAssetId),
    #[error("sampler matrix not found for track {}", .0.get())]
    SamplerMatrixNotFound(TrackId),
    #[error("sampler zone {} not found on track {}", zone_id.get(), track_id.get())]
    SamplerZoneNotFound {
        track_id: TrackId,
        zone_id: SamplerZoneId,
    },
    #[error("duplicate sampler zone id {} on track {}", zone_id.get(), track_id.get())]
    DuplicateSamplerZoneId {
        track_id: TrackId,
        zone_id: SamplerZoneId,
    },
    #[error("sampler matrix track_id mismatch: map key {} vs spec {}", key.get(), spec.get())]
    SamplerMatrixTrackMismatch { key: TrackId, spec: TrackId },
    #[error("invalid MIDI key range {low}..={high}; expected 0..=127 and low <= high")]
    InvalidKeyRange { low: u8, high: u8 },
    #[error("invalid MIDI root key {root_key}; expected 0..=127")]
    InvalidRootKey { root_key: u8 },
    #[error("invalid MIDI velocity range {low}..={high}; expected 1..=127 and low <= high")]
    InvalidVelocityRange { low: u8, high: u8 },
    #[error(
        "invalid sampler frame range {start_frame}..{end_frame}; expected start_frame < end_frame"
    )]
    InvalidFrameRange { start_frame: u64, end_frame: u64 },
    #[error("sampler zone frame end {end_frame} exceeds audio asset length {asset_frame_count}")]
    FrameRangeExceedsAsset {
        end_frame: u64,
        asset_frame_count: u64,
    },
    #[error("invalid loop range {start_frame}..{end_frame}; expected start_frame < end_frame")]
    InvalidLoopRange { start_frame: u64, end_frame: u64 },
    #[error("loop range {loop_start}..{loop_end} lies outside zone range {zone_start}..{zone_end}")]
    LoopRangeOutOfZoneBounds {
        loop_start: u64,
        loop_end: u64,
        zone_start: u64,
        zone_end: u64,
    },
    #[error(
        "invalid max_polyphony {value}; expected {MIN_SAMPLER_POLYPHONY}..={MAX_SAMPLER_POLYPHONY}"
    )]
    InvalidPolyphony { value: u16 },
    #[error(
        "invalid pitch_semitones {value}; expected {MIN_PITCH_SEMITONES}..={MAX_PITCH_SEMITONES}"
    )]
    InvalidPitchSemitones { value: i8 },
    #[error("non-finite float for field '{field}': {value}")]
    NonFiniteFloat { field: &'static str, value: f64 },
    #[error("field '{field}' value {value} out of range {min}..={max}")]
    FloatOutOfRange {
        field: &'static str,
        value: f64,
        min: f64,
        max: f64,
    },
    #[error("self-loop sidechain binding is forbidden for endpoint {endpoint:?}")]
    SelfLoopSidechainBinding { endpoint: SidechainEndpoint },
    #[error("duplicate dynamic EQ band id '{band_id}'")]
    DuplicateDynamicEqBandId { band_id: String },
    #[error(
        "mastering true_peak_ceiling_dbtp {value} must be finite and within {MIN_MASTERING_TRUE_PEAK_CEILING_DBTP}..={MAX_MASTERING_TRUE_PEAK_CEILING_DBTP}"
    )]
    InvalidTruePeakCeilingDbtp { value: f64 },
    #[error("invalid macro slot index {index}; expected 0..{MACRO_SLOT_COUNT}")]
    InvalidMacroSlotIndex { index: u8 },
    #[error("macro slot at position {expected} has mismatched index {actual}")]
    MacroSlotIndexMismatch { expected: u8, actual: u8 },
    #[error(
        "macro slot {slot_index} binding for '{target_param}' has inverted range [{min_value}, {max_value}]"
    )]
    InvertedMacroRange {
        slot_index: u8,
        target_param: String,
        min_value: f64,
        max_value: f64,
    },
    #[error("duplicate macro binding target '{target_param}' in macro slot {slot_index}")]
    DuplicateMacroBindingTarget {
        slot_index: u8,
        target_param: String,
    },
    #[error("macro bank is not initialized")]
    MacroBankNotInitialized,
    #[error("project revision overflow")]
    RevisionOverflow,
    #[error("invalid sampler_mastering extension payload: {reason}")]
    InvalidExtensionPayload { reason: String },
}

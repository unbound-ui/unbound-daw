pub mod beatgrid;
pub mod cues_loops;
pub mod deck;
pub mod persistence;
pub mod stem_mixer_state;

#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};
use thiserror::Error;

pub use beatgrid::{Beatgrid, BeatgridAnchor};
pub use cues_loops::{
    AutoLoopLength, AutoLoopState, DeckCueLoopBank, HotCueSlot, LoopRollState, MemoryCuePoint,
};
pub use deck::{DeckTransportState, DjDeckState, PlatterMode, QuantizeGrid, SlipState};
pub use persistence::{
    compute_dj_stem_fingerprint_fnv1a64, decode_dj_stem_state_json, encode_dj_stem_state_json,
    load_dj_stem_state, save_dj_stem_state,
};
pub use stem_mixer_state::{
    BeatFxSlotState, BeatFxType, ColorFilterState, DeckChannelMixerState, DjStemStudioState,
    IsolatorEqBand, IsolatorEqState, StemChannelState,
};

pub const DJ_STEM_EXTRA_FIELD_KEY: &str = "dj_stem_performance_v1";
pub const DJ_STEM_SCHEMA_VERSION: u32 = 1;
pub const MAX_DJ_DECKS: usize = 4;
pub const MAX_HOT_CUES_PER_DECK: usize = 8;
pub const MAX_MEMORY_CUES_PER_DECK: usize = 8;

pub const MIN_DJ_BPM_MILLI: u32 = 20_000;
pub const MAX_DJ_BPM_MILLI: u32 = 300_000;
pub const DEFAULT_DJ_BPM_MILLI: u32 = 128_000;
pub const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
pub const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
pub const DEFAULT_SAMPLE_RATE_HZ: u32 = 48_000;
pub const MAX_COLOR_ROLE_INDEX: u8 = 15;
pub const MIN_KEY_SHIFT_SEMITONES: i8 = -12;
pub const MAX_KEY_SHIFT_SEMITONES: i8 = 12;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum DeckSlot {
    A,
    B,
    C,
    D,
}

impl DeckSlot {
    pub const ALL: [Self; MAX_DJ_DECKS] = [Self::A, Self::B, Self::C, Self::D];

    pub const fn index(self) -> usize {
        match self {
            Self::A => 0,
            Self::B => 1,
            Self::C => 2,
            Self::D => 3,
        }
    }

    pub const fn default_crossfader_assign(self) -> CrossfaderAssign {
        match self {
            Self::A | Self::C => CrossfaderAssign::SideA,
            Self::B | Self::D => CrossfaderAssign::SideB,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum StemKind {
    Drums,
    Bass,
    Vocals,
    Other,
}

impl StemKind {
    pub const ALL: [Self; 4] = [Self::Drums, Self::Bass, Self::Vocals, Self::Other];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum CrossfaderAssign {
    SideA,
    Thru,
    SideB,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum CrossfaderCurve {
    Linear,
    ConstantPower,
    FastCutScratch,
    CenterDip,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum TempoRangeMode {
    Pct8,
    Pct16,
    Pct50,
    Wide,
}

impl TempoRangeMode {
    pub const fn max_ratio_offset(self) -> f32 {
        match self {
            Self::Pct8 => 0.08,
            Self::Pct16 => 0.16,
            Self::Pct50 => 0.50,
            Self::Wide => 1.00,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Error)]
pub enum DjDeckModelError {
    #[error("schema version mismatch: expected {expected}, got {actual}")]
    SchemaVersionMismatch { expected: u32, actual: u32 },
    #[error("invalid dj stem json: {reason}")]
    InvalidJson { reason: String },
    #[error("serialization failed: {reason}")]
    SerializationFailed { reason: String },
    #[error("non-finite floating-point value for field {field}")]
    NonFiniteFloat { field: String },
    #[error("field {field} value {value} out of range [{min}, {max}]")]
    FloatOutOfRange {
        field: String,
        value: f64,
        min: f64,
        max: f64,
    },
    #[error("bpm_milli {bpm_milli} out of range [{min}, {max}]")]
    BpmOutOfRange { bpm_milli: u32, min: u32, max: u32 },
    #[error("sample_rate_hz {sample_rate_hz} out of range [{min}, {max}]")]
    SampleRateOutOfRange {
        sample_rate_hz: u32,
        min: u32,
        max: u32,
    },
    #[error("hot cue index {index} out of range [0, {max_exclusive})")]
    HotCueIndexOutOfRange { index: u8, max_exclusive: usize },
    #[error("memory cue index {index} out of range [0, {max_exclusive})")]
    MemoryCueIndexOutOfRange { index: u8, max_exclusive: usize },
    #[error("cue key {key} does not match slot index {slot_index}")]
    CueKeyMismatch { key: u8, slot_index: u8 },
    #[error("invalid cue or loop sample range: start {start_sample} >= end {loop_end_sample}")]
    InvalidCueLoopRange {
        start_sample: u64,
        loop_end_sample: u64,
    },
    #[error("invalid beatgrid anchor: {reason}")]
    InvalidBeatgridAnchor { reason: String },
    #[error("non-monotonic beatgrid anchor: previous {previous_sample}, current {current_sample}")]
    NonMonotonicBeatgridAnchor {
        previous_sample: u64,
        current_sample: u64,
    },
    #[error("invalid deck count {count}, expected {expected}")]
    InvalidDeckCount { count: usize, expected: usize },
    #[error("missing deck slot {slot:?}")]
    MissingDeckSlot { slot: DeckSlot },
    #[error("deck slot key {key:?} mismatches inner slot {inner:?}")]
    DeckSlotMismatch { key: DeckSlot, inner: DeckSlot },
    #[error("invalid master deck {slot:?}")]
    InvalidMasterDeck { slot: DeckSlot },
    #[error("invalid stem set on deck {deck:?}")]
    InvalidStemSet { deck: DeckSlot },
    #[error("invalid color role index {index}, max {max}")]
    InvalidColorRoleIndex { index: u8, max: u8 },
    #[error("key shift {semitones} out of range [{min}, {max}]")]
    KeyShiftOutOfRange { semitones: i8, min: i8, max: i8 },
    #[error("invalid beat fx division {numerator}/{denominator}")]
    InvalidBeatFxDivision { numerator: u8, denominator: u8 },
}

pub(crate) fn validate_finite_f32_range(
    field: &str,
    value: f32,
    min: f32,
    max: f32,
) -> Result<(), DjDeckModelError> {
    if !value.is_finite() {
        return Err(DjDeckModelError::NonFiniteFloat {
            field: field.to_owned(),
        });
    }
    if value < min || value > max {
        return Err(DjDeckModelError::FloatOutOfRange {
            field: field.to_owned(),
            value: f64::from(value),
            min: f64::from(min),
            max: f64::from(max),
        });
    }
    Ok(())
}

pub(crate) fn validate_bpm_milli(bpm_milli: u32) -> Result<(), DjDeckModelError> {
    if !(MIN_DJ_BPM_MILLI..=MAX_DJ_BPM_MILLI).contains(&bpm_milli) {
        return Err(DjDeckModelError::BpmOutOfRange {
            bpm_milli,
            min: MIN_DJ_BPM_MILLI,
            max: MAX_DJ_BPM_MILLI,
        });
    }
    Ok(())
}

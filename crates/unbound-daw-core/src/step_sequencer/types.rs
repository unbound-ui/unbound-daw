use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::id::{ClipId, IdAllocator, ProjectRevision, TrackId};
use crate::model::{MidiClip, MidiPitch, MidiVelocity};
use crate::patch::NonEmptyString;
use crate::timebase::{PPQ, Tick, TickDuration};

pub const STEP_SEQUENCER_EXTENSION_KEY: &str = "step_sequencer_v1";
pub const MAX_STEP_COUNT: usize = 64;
pub const MIN_STEP_COUNT: u8 = 1;
pub const MAX_STEP_COUNT_U8: u8 = 64;
pub const MIN_RATCHET_COUNT: u8 = 1;
pub const MAX_RATCHET_COUNT: u8 = 8;
pub const MAX_EVALUATED_STEP_EVENTS: usize = 8;
pub const MIN_PROBABILITY: f64 = 0.0;
pub const MAX_PROBABILITY: f64 = 1.0;
pub const MIN_PITCH_OFFSET: i8 = -48;
pub const MAX_PITCH_OFFSET: i8 = 48;
pub const MIN_GATE_RATIO: f64 = 0.05;
pub const MAX_GATE_RATIO: f64 = 2.0;
pub const MIN_SWING: f64 = 0.0;
pub const MAX_SWING: f64 = 1.0;
pub const DEFAULT_STEP_VELOCITY: u8 = 100;
pub const DEFAULT_PROBABILITY: f64 = 1.0;
pub const DEFAULT_GATE_RATIO: f64 = 0.8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct StepPatternId(u64);

impl StepPatternId {
    pub const fn new(value: u64) -> Self {
        Self(value)
    }

    pub const fn get(self) -> u64 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct StepLaneId(u64);

impl StepLaneId {
    pub const fn new(value: u64) -> Self {
        Self(value)
    }

    pub const fn get(self) -> u64 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StepResolution {
    Steps16,
    Steps32,
    Steps64,
}

impl StepResolution {
    pub const fn step_count(self) -> u8 {
        match self {
            Self::Steps16 => 16,
            Self::Steps32 => 32,
            Self::Steps64 => 64,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StepDivision {
    Sixteenth,
    SixteenthTriplet,
    ThirtySecond,
}

impl StepDivision {
    pub const fn ticks_per_step(self) -> u64 {
        match self {
            Self::Sixteenth => PPQ / 4,
            Self::SixteenthTriplet => PPQ / 6,
            Self::ThirtySecond => PPQ / 8,
        }
    }

    pub const fn max_micro_timing_ticks(self) -> i64 {
        (self.ticks_per_step() / 2) as i64
    }
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum RatchetVelocityCurve {
    #[default]
    Flat,
    RampUp,
    RampDown,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct StepCell {
    pub active: bool,
    pub velocity: MidiVelocity,
    pub probability: f64,
    pub ratchet_count: u8,
    pub ratchet_curve: RatchetVelocityCurve,
    pub micro_timing_ticks: i64,
    pub pitch_offset: i8,
    pub gate_ratio: f64,
}

impl StepCell {
    pub fn inactive() -> Self {
        let velocity = match MidiVelocity::new(DEFAULT_STEP_VELOCITY) {
            Ok(v) => v,
            Err(_) => unreachable!(),
        };
        Self {
            active: false,
            velocity,
            probability: DEFAULT_PROBABILITY,
            ratchet_count: MIN_RATCHET_COUNT,
            ratchet_curve: RatchetVelocityCurve::Flat,
            micro_timing_ticks: 0,
            pitch_offset: 0,
            gate_ratio: DEFAULT_GATE_RATIO,
        }
    }

    pub fn active_default() -> Self {
        let mut cell = Self::inactive();
        cell.active = true;
        cell
    }
}

impl Default for StepCell {
    fn default() -> Self {
        Self::inactive()
    }
}

mod step_array_serde {
    use serde::de::{Error, SeqAccess, Visitor};
    use serde::ser::SerializeTuple;
    use serde::{Deserializer, Serializer};
    use std::fmt;

    use super::{MAX_STEP_COUNT, StepCell};

    pub fn serialize<S>(
        steps: &[StepCell; MAX_STEP_COUNT],
        serializer: S,
    ) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut seq = serializer.serialize_tuple(MAX_STEP_COUNT)?;
        for cell in steps {
            seq.serialize_element(cell)?;
        }
        seq.end()
    }

    pub fn deserialize<'de, D>(deserializer: D) -> Result<[StepCell; MAX_STEP_COUNT], D::Error>
    where
        D: Deserializer<'de>,
    {
        struct StepArrayVisitor;

        impl<'de> Visitor<'de> for StepArrayVisitor {
            type Value = [StepCell; MAX_STEP_COUNT];

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(formatter, "an array of exactly {MAX_STEP_COUNT} step cells")
            }

            fn visit_seq<A>(self, mut seq: A) -> Result<Self::Value, A::Error>
            where
                A: SeqAccess<'de>,
            {
                let mut result = [StepCell::inactive(); MAX_STEP_COUNT];
                for (index, slot) in result.iter_mut().enumerate() {
                    let Some(cell) = seq.next_element()? else {
                        return Err(Error::invalid_length(index, &self));
                    };
                    *slot = cell;
                }
                if seq.next_element::<StepCell>()?.is_some() {
                    return Err(Error::invalid_length(MAX_STEP_COUNT + 1, &self));
                }
                Ok(result)
            }
        }

        deserializer.deserialize_seq(StepArrayVisitor)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StepLane {
    pub id: StepLaneId,
    pub name: NonEmptyString,
    pub pitch: MidiPitch,
    pub step_count: u8,
    pub division: StepDivision,
    pub swing_override: Option<f64>,
    #[serde(default)]
    pub mute: bool,
    #[serde(default)]
    pub solo: bool,
    #[serde(with = "step_array_serde")]
    pub steps: [StepCell; MAX_STEP_COUNT],
}

impl StepLane {
    pub fn new(
        id: StepLaneId,
        name: NonEmptyString,
        pitch: MidiPitch,
        step_count: u8,
        division: StepDivision,
    ) -> Self {
        Self {
            id,
            name,
            pitch,
            step_count,
            division,
            swing_override: None,
            mute: false,
            solo: false,
            steps: [StepCell::inactive(); MAX_STEP_COUNT],
        }
    }

    pub const fn step_at(&self, step_index: usize) -> Option<&StepCell> {
        let limit = self.step_count as usize;
        if step_index < limit && step_index < MAX_STEP_COUNT {
            Some(&self.steps[step_index])
        } else {
            None
        }
    }

    pub const fn active_steps(&self) -> &[StepCell] {
        let limit = if (self.step_count as usize) <= MAX_STEP_COUNT {
            self.step_count as usize
        } else {
            MAX_STEP_COUNT
        };
        self.steps.split_at(limit).0
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StepPattern {
    pub id: StepPatternId,
    pub track_id: TrackId,
    pub name: NonEmptyString,
    pub resolution: StepResolution,
    pub division: StepDivision,
    pub swing: f64,
    pub lanes: Vec<StepLane>,
}

impl StepPattern {
    pub fn new(
        id: StepPatternId,
        track_id: TrackId,
        name: NonEmptyString,
        resolution: StepResolution,
        division: StepDivision,
        swing: f64,
    ) -> Self {
        Self {
            id,
            track_id,
            name,
            resolution,
            division,
            swing,
            lanes: Vec::new(),
        }
    }

    pub fn lane(&self, lane_id: StepLaneId) -> Option<&StepLane> {
        self.lanes.iter().find(|lane| lane.id == lane_id)
    }

    pub fn has_solo_lane(&self) -> bool {
        self.lanes.iter().any(|lane| lane.solo)
    }

    pub fn is_lane_audible(&self, lane: &StepLane) -> bool {
        if self.has_solo_lane() {
            lane.solo && !lane.mute
        } else {
            !lane.mute
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ProjectStepSequencerState {
    pub patterns: BTreeMap<StepPatternId, StepPattern>,
}

impl ProjectStepSequencerState {
    pub fn is_empty(&self) -> bool {
        self.patterns.is_empty()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EvaluatedStepEvent {
    pub start_offset: Tick,
    pub duration: TickDuration,
    pub pitch: MidiPitch,
    pub velocity: MidiVelocity,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct StepCellUpdate {
    pub step_index: usize,
    pub cell: StepCell,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum StepSequencerCommand {
    CreatePattern {
        pattern: StepPattern,
    },
    DeletePattern {
        pattern_id: StepPatternId,
    },
    UpdatePatternSettings {
        pattern_id: StepPatternId,
        name: NonEmptyString,
        resolution: StepResolution,
        division: StepDivision,
        swing: f64,
    },
    AddLane {
        pattern_id: StepPatternId,
        lane: Box<StepLane>,
    },
    RemoveLane {
        pattern_id: StepPatternId,
        lane_id: StepLaneId,
    },
    UpdateLaneSettings {
        pattern_id: StepPatternId,
        lane_id: StepLaneId,
        name: NonEmptyString,
        pitch: MidiPitch,
        division: StepDivision,
        swing_override: Option<f64>,
        mute: bool,
        solo: bool,
    },
    SetLaneStepCount {
        pattern_id: StepPatternId,
        lane_id: StepLaneId,
        step_count: u8,
    },
    SetStepCell {
        pattern_id: StepPatternId,
        lane_id: StepLaneId,
        step_index: usize,
        cell: StepCell,
    },
    BatchSetStepCells {
        pattern_id: StepPatternId,
        lane_id: StepLaneId,
        updates: Vec<StepCellUpdate>,
    },
    ClearLane {
        pattern_id: StepPatternId,
        lane_id: StepLaneId,
    },
    ShiftLane {
        pattern_id: StepPatternId,
        lane_id: StepLaneId,
        offset: i32,
    },
    BakePatternToMidiClip {
        pattern_id: StepPatternId,
        start_tick: Tick,
        target_bars: u32,
        seed: u64,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BakedClipRecord {
    pub track_id: TrackId,
    pub clip: MidiClip,
    pub before_id_allocator: IdAllocator,
    pub after_id_allocator: IdAllocator,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StepSequencerUndoRecord {
    pub track_id: TrackId,
    pub command: StepSequencerCommand,
    pub previous_revision: ProjectRevision,
    pub next_revision: ProjectRevision,
    pub before_state: ProjectStepSequencerState,
    pub after_state: ProjectStepSequencerState,
    pub baked_clip: Option<BakedClipRecord>,
}

#[derive(Debug, Clone, PartialEq, Error)]
pub enum StepSequencerError {
    #[error("track {0:?} not found")]
    TrackNotFound(TrackId),
    #[error("track {track_id:?} is frozen and write-protected")]
    TrackFrozenWriteProtected { track_id: TrackId },
    #[error("step pattern {0:?} not found")]
    PatternNotFound(StepPatternId),
    #[error("duplicate step pattern id {0:?}")]
    DuplicatePatternId(StepPatternId),
    #[error("pattern map key {key:?} does not match pattern id {pattern_id:?}")]
    PatternIdMismatch {
        key: StepPatternId,
        pattern_id: StepPatternId,
    },
    #[error("step lane {lane_id:?} not found in pattern {pattern_id:?}")]
    LaneNotFound {
        pattern_id: StepPatternId,
        lane_id: StepLaneId,
    },
    #[error("duplicate step lane id {lane_id:?} in pattern {pattern_id:?}")]
    DuplicateLaneId {
        pattern_id: StepPatternId,
        lane_id: StepLaneId,
    },
    #[error("invalid step count {value} for lane {lane_id:?}; expected 1..=64")]
    InvalidStepCount { lane_id: StepLaneId, value: u8 },
    #[error(
        "step index {step_index} is out of bounds for lane {lane_id:?} with step_count {step_count}"
    )]
    StepIndexOutOfBounds {
        lane_id: StepLaneId,
        step_index: usize,
        step_count: u8,
    },
    #[error("invalid probability {value}; expected finite value in 0.0..=1.0")]
    InvalidProbability { value: f64 },
    #[error("invalid ratchet count {value}; expected 1..=8")]
    InvalidRatchetCount { value: u8 },
    #[error("micro_timing_ticks {value} out of allowed range {min}..={max}")]
    MicroTimingOutOfRange { value: i64, min: i64, max: i64 },
    #[error("invalid pitch offset {value}; expected -48..=48")]
    InvalidPitchOffset { value: i8 },
    #[error("invalid gate ratio {value}; expected finite value in 0.05..=2.0")]
    InvalidGateRatio { value: f64 },
    #[error("invalid swing {value}; expected finite value in 0.0..=1.0")]
    InvalidSwing { value: f64 },
    #[error("target_bars must be >= 1, got {value}")]
    InvalidTargetBars { value: u32 },
    #[error("baked clip overlaps existing clip {conflicting_clip_id:?} on track {track_id:?}")]
    ClipRangeOverlap {
        track_id: TrackId,
        conflicting_clip_id: ClipId,
    },
    #[error("arithmetic overflow in step sequencer timing calculation")]
    TimingOverflow,
    #[error("id allocator overflow")]
    IdAllocationOverflow,
    #[error("project revision overflow")]
    RevisionOverflow,
    #[error("invalid step sequencer extension payload: {reason}")]
    InvalidExtensionPayload { reason: String },
}

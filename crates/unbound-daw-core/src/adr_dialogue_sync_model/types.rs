use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub const ADR_SYNC_SCHEMA_KEY: &str = "adr_dialogue_sync_model_v1";
pub const MAX_ADR_CUES_PER_SESSION: usize = 8192;
pub const MAX_TAKES_PER_CUE: usize = 128;
pub const MAX_LIP_SYNC_TOLERANCE_SAMPLES: u64 = 48_000;
pub const MAX_SUBFRAME_INDEX: u8 = 79;
pub const MAX_TAKE_RATING: u8 = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct AdrCueId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct AdrTakeId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct AdrCharacterId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FrameRateSpec {
    Fps23976,
    Fps24,
    Fps25,
    Fps2997Drop,
    Fps2997NonDrop,
    Fps30,
    Fps5994,
    Fps60,
}

impl FrameRateSpec {
    pub const fn max_frames_per_second(self) -> u8 {
        match self {
            Self::Fps23976 | Self::Fps24 => 24,
            Self::Fps25 => 25,
            Self::Fps2997Drop | Self::Fps2997NonDrop | Self::Fps30 => 30,
            Self::Fps5994 | Self::Fps60 => 60,
        }
    }

    pub const fn is_drop_frame(self) -> bool {
        matches!(self, Self::Fps2997Drop)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TimecodePosition {
    pub hours: u8,
    pub minutes: u8,
    pub seconds: u8,
    pub frames: u8,
    pub subframes: u8,
    pub rate: FrameRateSpec,
}

impl TimecodePosition {
    pub const fn is_valid(self) -> bool {
        if self.hours >= 24
            || self.minutes >= 60
            || self.seconds >= 60
            || self.frames >= self.rate.max_frames_per_second()
            || self.subframes > MAX_SUBFRAME_INDEX
        {
            return false;
        }
        if self.rate.is_drop_frame()
            && self.seconds == 0
            && !self.minutes.is_multiple_of(10)
            && self.frames < 2
        {
            return false;
        }
        true
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AdrCueStatus {
    Pending,
    InProgress,
    Recorded,
    Approved,
    Omitted,
}

impl AdrCueStatus {
    pub const fn can_transition_to(self, target: Self) -> bool {
        matches!(
            (self, target),
            (
                Self::Pending,
                Self::Pending | Self::InProgress | Self::Recorded | Self::Omitted
            ) | (
                Self::InProgress,
                Self::Pending | Self::InProgress | Self::Recorded | Self::Omitted
            ) | (
                Self::Recorded,
                Self::InProgress | Self::Recorded | Self::Approved | Self::Omitted
            ) | (
                Self::Approved,
                Self::Recorded | Self::Approved | Self::Omitted
            ) | (Self::Omitted, Self::Pending | Self::Omitted)
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AdrBeepCadence {
    ThreeBeepOneSecond,
    TwoPopOnly,
    StreamerOnly,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AdrTakeRecord {
    pub take_id: AdrTakeId,
    pub take_number: u16,
    pub recorded_samples: u64,
    pub lip_sync_offset_samples: i64,
    pub rating: u8,
    pub circle_take: bool,
    pub engineer_note: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AdrCueEntry {
    pub cue_id: AdrCueId,
    pub reel_name: String,
    pub cue_code: String,
    pub character_id: AdrCharacterId,
    pub character_name: String,
    pub tc_in: TimecodePosition,
    pub tc_out: TimecodePosition,
    pub in_samples: u64,
    pub out_samples: u64,
    pub pre_roll_samples: u64,
    pub post_roll_samples: u64,
    pub cadence: AdrBeepCadence,
    pub status: AdrCueStatus,
    pub dialogue_text: String,
    pub active_take_id: Option<AdrTakeId>,
    pub takes: BTreeMap<AdrTakeId, AdrTakeRecord>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AdrBeepEvent {
    pub cue_id: AdrCueId,
    pub trigger_samples: u64,
    pub beep_index: u8,
    pub is_record_in_boundary: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AdrSessionState {
    pub schema_key: String,
    pub sample_rate_hz: u32,
    pub frame_rate: FrameRateSpec,
    pub cues: BTreeMap<AdrCueId, AdrCueEntry>,
    pub locked_cues: BTreeSet<AdrCueId>,
}

impl AdrSessionState {
    pub fn new(sample_rate_hz: u32, frame_rate: FrameRateSpec) -> Self {
        Self {
            schema_key: ADR_SYNC_SCHEMA_KEY.to_string(),
            sample_rate_hz,
            frame_rate,
            cues: BTreeMap::new(),
            locked_cues: BTreeSet::new(),
        }
    }
}

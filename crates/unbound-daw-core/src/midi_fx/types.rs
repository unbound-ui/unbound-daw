use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::id::{ProjectRevision, TrackId};

pub const MIDI_FX_RACK_EXTENSION_KEY: &str = "midi_fx_rack_v1";
pub const MAX_MIDI_FX_SLOTS: usize = 8;

pub const MIN_ARP_OCTAVES: u8 = 1;
pub const MAX_ARP_OCTAVES: u8 = 4;
pub const MIN_GATE_RATIO: f64 = 0.05;
pub const MAX_GATE_RATIO: f64 = 1.0;
pub const MIN_SWING_AMOUNT: f64 = 0.0;
pub const MAX_SWING_AMOUNT: f64 = 0.5;

pub const MIN_CHORD_INVERSION: i8 = -3;
pub const MAX_CHORD_INVERSION: i8 = 3;
pub const MAX_CHORD_VOICES: usize = 8;
pub const MIN_CHORD_OFFSET_SEMITONES: i8 = -36;
pub const MAX_CHORD_OFFSET_SEMITONES: i8 = 36;
pub const MAX_STRUM_FRAMES: u32 = 48_000;
pub const MAX_VELOCITY_DECAY: f64 = 0.8;

pub const MAX_NOTE_REPEATS: u8 = 64;
pub const MIN_VELOCITY_VALUE: u8 = 1;
pub const MAX_VELOCITY_VALUE: u8 = 127;

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Default,
)]
pub struct MidiFxSlotId(u64);

impl MidiFxSlotId {
    pub const fn new(raw: u64) -> Self {
        Self(raw)
    }

    pub const fn get(self) -> u64 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum SyncRate {
    Quarter,
    QuarterTriplet,
    Eighth,
    EighthTriplet,
    #[default]
    Sixteenth,
    SixteenthTriplet,
    ThirtySecond,
    ThirtySecondTriplet,
}

impl SyncRate {
    pub const ALL: [Self; 8] = [
        Self::Quarter,
        Self::QuarterTriplet,
        Self::Eighth,
        Self::EighthTriplet,
        Self::Sixteenth,
        Self::SixteenthTriplet,
        Self::ThirtySecond,
        Self::ThirtySecondTriplet,
    ];

    pub const fn beat_fraction(self) -> f64 {
        match self {
            Self::Quarter => 1.0,
            Self::QuarterTriplet => 2.0 / 3.0,
            Self::Eighth => 0.5,
            Self::EighthTriplet => 1.0 / 3.0,
            Self::Sixteenth => 0.25,
            Self::SixteenthTriplet => 1.0 / 6.0,
            Self::ThirtySecond => 0.125,
            Self::ThirtySecondTriplet => 1.0 / 12.0,
        }
    }

    pub const fn triplet_variant(self) -> Self {
        match self {
            Self::Quarter | Self::QuarterTriplet => Self::QuarterTriplet,
            Self::Eighth | Self::EighthTriplet => Self::EighthTriplet,
            Self::Sixteenth | Self::SixteenthTriplet => Self::SixteenthTriplet,
            Self::ThirtySecond | Self::ThirtySecondTriplet => Self::ThirtySecondTriplet,
        }
    }

    pub fn step_frames(self, sample_rate_hz: u32, bpm_milli: u32) -> u64 {
        let rate = f64::from(sample_rate_hz.max(1));
        let bpm = f64::from(bpm_milli.max(1)) / 1000.0;
        let frames_per_beat = rate * 60.0 / bpm;
        (frames_per_beat * self.beat_fraction()).round().max(1.0) as u64
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum ArpMode {
    #[default]
    Up,
    Down,
    UpDown,
    DownUp,
    AsPlayed,
    Random,
}

impl ArpMode {
    pub const ALL: [Self; 6] = [
        Self::Up,
        Self::Down,
        Self::UpDown,
        Self::DownUp,
        Self::AsPlayed,
        Self::Random,
    ];
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ArpeggiatorParams {
    pub mode: ArpMode,
    pub octaves: u8,
    pub rate: SyncRate,
    pub gate: f64,
    pub hold: bool,
    pub swing: f64,
}

impl Default for ArpeggiatorParams {
    fn default() -> Self {
        Self {
            mode: ArpMode::Up,
            octaves: 1,
            rate: SyncRate::Sixteenth,
            gate: 0.75,
            hold: false,
            swing: 0.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum ChordPreset {
    #[default]
    MajorTriad,
    MinorTriad,
    AugmentedTriad,
    DiminishedTriad,
    MajorSeventh,
    MinorSeventh,
    DominantSeventh,
    Sus2,
    Sus4,
    Custom,
}

impl ChordPreset {
    pub const ALL: [Self; 10] = [
        Self::MajorTriad,
        Self::MinorTriad,
        Self::AugmentedTriad,
        Self::DiminishedTriad,
        Self::MajorSeventh,
        Self::MinorSeventh,
        Self::DominantSeventh,
        Self::Sus2,
        Self::Sus4,
        Self::Custom,
    ];

    pub const fn preset_offsets(self) -> &'static [i8] {
        match self {
            Self::MajorTriad => &[0, 4, 7],
            Self::MinorTriad => &[0, 3, 7],
            Self::AugmentedTriad => &[0, 4, 8],
            Self::DiminishedTriad => &[0, 3, 6],
            Self::MajorSeventh => &[0, 4, 7, 11],
            Self::MinorSeventh => &[0, 3, 7, 10],
            Self::DominantSeventh => &[0, 4, 7, 10],
            Self::Sus2 => &[0, 2, 7],
            Self::Sus4 => &[0, 5, 7],
            Self::Custom => &[0, 4, 7],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum StrumDirection {
    #[default]
    Up,
    Down,
    Alternate,
}

impl StrumDirection {
    pub const ALL: [Self; 3] = [Self::Up, Self::Down, Self::Alternate];
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChordTriggerParams {
    pub preset: ChordPreset,
    pub custom_offsets: Vec<i8>,
    pub inversion: i8,
    pub strum_frames: u32,
    pub strum_direction: StrumDirection,
    pub velocity_decay: f64,
}

impl Default for ChordTriggerParams {
    fn default() -> Self {
        Self {
            preset: ChordPreset::MajorTriad,
            custom_offsets: vec![0, 4, 7],
            inversion: 0,
            strum_frames: 0,
            strum_direction: StrumDirection::Up,
            velocity_decay: 0.0,
        }
    }
}

impl ChordTriggerParams {
    pub fn effective_offsets(&self) -> &[i8] {
        if self.preset == ChordPreset::Custom {
            &self.custom_offsets
        } else {
            self.preset.preset_offsets()
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum PitchClass {
    #[default]
    C,
    CSharp,
    D,
    DSharp,
    E,
    F,
    FSharp,
    G,
    GSharp,
    A,
    ASharp,
    B,
}

impl PitchClass {
    pub const ALL: [Self; 12] = [
        Self::C,
        Self::CSharp,
        Self::D,
        Self::DSharp,
        Self::E,
        Self::F,
        Self::FSharp,
        Self::G,
        Self::GSharp,
        Self::A,
        Self::ASharp,
        Self::B,
    ];

    pub const fn semitone(self) -> u8 {
        match self {
            Self::C => 0,
            Self::CSharp => 1,
            Self::D => 2,
            Self::DSharp => 3,
            Self::E => 4,
            Self::F => 5,
            Self::FSharp => 6,
            Self::G => 7,
            Self::GSharp => 8,
            Self::A => 9,
            Self::ASharp => 10,
            Self::B => 11,
        }
    }

    pub const fn from_semitone(semitone: u8) -> Self {
        match semitone % 12 {
            0 => Self::C,
            1 => Self::CSharp,
            2 => Self::D,
            3 => Self::DSharp,
            4 => Self::E,
            5 => Self::F,
            6 => Self::FSharp,
            7 => Self::G,
            8 => Self::GSharp,
            9 => Self::A,
            10 => Self::ASharp,
            _ => Self::B,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum ScaleType {
    #[default]
    Major,
    NaturalMinor,
    HarmonicMinor,
    MelodicMinor,
    Dorian,
    Mixolydian,
    MajorPentatonic,
    MinorPentatonic,
    Blues,
    Chromatic,
}

impl ScaleType {
    pub const ALL: [Self; 10] = [
        Self::Major,
        Self::NaturalMinor,
        Self::HarmonicMinor,
        Self::MelodicMinor,
        Self::Dorian,
        Self::Mixolydian,
        Self::MajorPentatonic,
        Self::MinorPentatonic,
        Self::Blues,
        Self::Chromatic,
    ];

    pub const fn bitmask(self) -> u16 {
        match self {
            Self::Major => 0b1010_1011_0101,
            Self::NaturalMinor => 0b0101_1010_1101,
            Self::HarmonicMinor => 0b1001_1010_1101,
            Self::MelodicMinor => 0b1010_1010_1101,
            Self::Dorian => 0b0110_1010_1101,
            Self::Mixolydian => 0b0110_1011_0101,
            Self::MajorPentatonic => 0b0010_1001_0101,
            Self::MinorPentatonic => 0b0100_1010_1001,
            Self::Blues => 0b0100_1110_1001,
            Self::Chromatic => 0b1111_1111_1111,
        }
    }

    pub const fn contains_interval(self, interval: u8) -> bool {
        (self.bitmask() & (1_u16 << (interval % 12))) != 0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum ScaleSnapMode {
    #[default]
    Nearest,
    SnapUp,
    SnapDown,
    DropOutOfScale,
}

impl ScaleSnapMode {
    pub const ALL: [Self; 4] = [
        Self::Nearest,
        Self::SnapUp,
        Self::SnapDown,
        Self::DropOutOfScale,
    ];
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct ScaleQuantizerParams {
    pub root: PitchClass,
    pub scale: ScaleType,
    pub snap_mode: ScaleSnapMode,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NoteRepeatParams {
    pub rate: SyncRate,
    pub triplet: bool,
    pub gate: f64,
    pub velocity_slope: f64,
    pub max_repeats: u8,
}

impl Default for NoteRepeatParams {
    fn default() -> Self {
        Self {
            rate: SyncRate::Sixteenth,
            triplet: false,
            gate: 0.65,
            velocity_slope: 0.0,
            max_repeats: 0,
        }
    }
}

impl NoteRepeatParams {
    pub const fn effective_rate(&self) -> SyncRate {
        if self.triplet {
            self.rate.triplet_variant()
        } else {
            self.rate
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum VelocityCurveMode {
    #[default]
    Linear,
    Exponential,
    SCurve,
    Fixed,
}

impl VelocityCurveMode {
    pub const ALL: [Self; 4] = [Self::Linear, Self::Exponential, Self::SCurve, Self::Fixed];
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VelocityCurveParams {
    pub mode: VelocityCurveMode,
    pub curve_amount: f64,
    pub fixed_velocity: u8,
    pub in_min: u8,
    pub in_max: u8,
    pub out_min: u8,
    pub out_max: u8,
    pub randomize_amount: f64,
}

impl Default for VelocityCurveParams {
    fn default() -> Self {
        Self {
            mode: VelocityCurveMode::Linear,
            curve_amount: 0.0,
            fixed_velocity: 100,
            in_min: MIN_VELOCITY_VALUE,
            in_max: MAX_VELOCITY_VALUE,
            out_min: MIN_VELOCITY_VALUE,
            out_max: MAX_VELOCITY_VALUE,
            randomize_amount: 0.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MidiFxKind {
    Arpeggiator,
    ChordTrigger,
    ScaleQuantizer,
    NoteRepeat,
    VelocityCurve,
}

impl MidiFxKind {
    pub const ALL: [Self; 5] = [
        Self::Arpeggiator,
        Self::ChordTrigger,
        Self::ScaleQuantizer,
        Self::NoteRepeat,
        Self::VelocityCurve,
    ];
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum MidiFxParams {
    Arpeggiator(ArpeggiatorParams),
    ChordTrigger(ChordTriggerParams),
    ScaleQuantizer(ScaleQuantizerParams),
    NoteRepeat(NoteRepeatParams),
    VelocityCurve(VelocityCurveParams),
}

impl MidiFxParams {
    pub const fn kind(&self) -> MidiFxKind {
        match self {
            Self::Arpeggiator(_) => MidiFxKind::Arpeggiator,
            Self::ChordTrigger(_) => MidiFxKind::ChordTrigger,
            Self::ScaleQuantizer(_) => MidiFxKind::ScaleQuantizer,
            Self::NoteRepeat(_) => MidiFxKind::NoteRepeat,
            Self::VelocityCurve(_) => MidiFxKind::VelocityCurve,
        }
    }

    pub fn default_for(kind: MidiFxKind) -> Self {
        match kind {
            MidiFxKind::Arpeggiator => Self::Arpeggiator(ArpeggiatorParams::default()),
            MidiFxKind::ChordTrigger => Self::ChordTrigger(ChordTriggerParams::default()),
            MidiFxKind::ScaleQuantizer => Self::ScaleQuantizer(ScaleQuantizerParams::default()),
            MidiFxKind::NoteRepeat => Self::NoteRepeat(NoteRepeatParams::default()),
            MidiFxKind::VelocityCurve => Self::VelocityCurve(VelocityCurveParams::default()),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MidiFxSlot {
    pub id: MidiFxSlotId,
    pub bypass: bool,
    pub params: MidiFxParams,
}

impl MidiFxSlot {
    pub fn new(id: MidiFxSlotId, params: MidiFxParams) -> Self {
        Self {
            id,
            bypass: false,
            params,
        }
    }

    pub const fn kind(&self) -> MidiFxKind {
        self.params.kind()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct TrackMidiFxRack {
    pub bypass: bool,
    pub slots: Vec<MidiFxSlot>,
}

impl TrackMidiFxRack {
    pub fn is_empty(&self) -> bool {
        !self.bypass && self.slots.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct ProjectMidiFxState {
    pub tracks: BTreeMap<TrackId, TrackMidiFxRack>,
}

impl ProjectMidiFxState {
    pub fn is_empty(&self) -> bool {
        self.tracks.values().all(TrackMidiFxRack::is_empty)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum MidiFxCommand {
    AddSlot {
        track_id: TrackId,
        slot: MidiFxSlot,
        index: Option<usize>,
    },
    RemoveSlot {
        track_id: TrackId,
        slot_id: MidiFxSlotId,
    },
    ReorderSlot {
        track_id: TrackId,
        slot_id: MidiFxSlotId,
        new_index: usize,
    },
    SetSlotBypass {
        track_id: TrackId,
        slot_id: MidiFxSlotId,
        bypass: bool,
    },
    SetRackBypass {
        track_id: TrackId,
        bypass: bool,
    },
    UpdateParams {
        track_id: TrackId,
        slot_id: MidiFxSlotId,
        params: MidiFxParams,
    },
    ClearTrackRack {
        track_id: TrackId,
    },
}

impl MidiFxCommand {
    pub const fn track_id(&self) -> TrackId {
        match self {
            Self::AddSlot { track_id, .. }
            | Self::RemoveSlot { track_id, .. }
            | Self::ReorderSlot { track_id, .. }
            | Self::SetSlotBypass { track_id, .. }
            | Self::SetRackBypass { track_id, .. }
            | Self::UpdateParams { track_id, .. }
            | Self::ClearTrackRack { track_id } => *track_id,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MidiFxUndoRecord {
    pub track_id: TrackId,
    pub before_rack: Option<TrackMidiFxRack>,
    pub after_rack: Option<TrackMidiFxRack>,
    pub before_revision: ProjectRevision,
    pub after_revision: ProjectRevision,
}

#[derive(Debug, Clone, PartialEq, Error)]
pub enum MidiFxError {
    #[error("track {} not found", track_id.get())]
    TrackNotFound { track_id: TrackId },
    #[error("track {} is frozen and write-protected", track_id.get())]
    TrackFrozenWriteProtected { track_id: TrackId },
    #[error("midi fx slot {} not found on track {}", slot_id.get(), track_id.get())]
    SlotNotFound {
        track_id: TrackId,
        slot_id: MidiFxSlotId,
    },
    #[error("duplicate midi fx slot {} on track {}", slot_id.get(), track_id.get())]
    DuplicateSlotId {
        track_id: TrackId,
        slot_id: MidiFxSlotId,
    },
    #[error("midi fx rack on track {} exceeds capacity {max} (got {count})", track_id.get())]
    RackCapacityExceeded {
        track_id: TrackId,
        count: usize,
        max: usize,
    },
    #[error("slot index {index} out of bounds for rack length {len}")]
    IndexOutOfBounds { index: usize, len: usize },
    #[error("field '{field}' value {value} must be finite and within [{min}, {max}]")]
    InvalidFiniteRange {
        field: &'static str,
        value: f64,
        min: f64,
        max: f64,
    },
    #[error("field '{field}' value {value} must be within [{min}, {max}]")]
    InvalidIntRange {
        field: &'static str,
        value: i64,
        min: i64,
        max: i64,
    },
    #[error("velocity range '{field}' invalid: min {min}, max {max}")]
    InvalidVelocityRange {
        field: &'static str,
        min: u8,
        max: u8,
    },
    #[error("invalid custom chord offsets: {reason}")]
    InvalidChordOffsets { reason: &'static str },
    #[error("invalid midi fx extension payload: {message}")]
    InvalidExtensionPayload { message: String },
    #[error("project revision overflow")]
    RevisionOverflow,
}

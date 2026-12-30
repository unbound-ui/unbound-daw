use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::drum_beat_studio::DrumBeatStudioError;
use crate::id::AudioAssetId;
use crate::model::{MidiPitch, MidiVelocity};
use crate::timebase::{PPQ, Tick, TickDuration};

pub const DRUM_BEAT_STUDIO_EXTENSION_KEY: &str = "drum_beat_studio_v1";
pub const DRUM_BEAT_STUDIO_SCHEMA_VERSION: u32 = 1;
pub const TOTAL_PAD_COUNT: u8 = 64;
pub const PADS_PER_BANK: u8 = 16;
pub const MAX_CHOKE_GROUP: u8 = 16;
pub const MAX_MUTE_GROUP: u8 = 16;
pub const MAX_STEP_COUNT: u8 = 64;
pub const MAX_PROBABILITY_BP: u16 = 10_000;
pub const MAX_RATCHET_COUNT: u8 = 8;
pub const MIN_SWING_BP: i16 = -5_000;
pub const MAX_SWING_BP: i16 = 5_000;
pub const MIN_GATE_BP: u16 = 500;
pub const MAX_GATE_BP: u16 = 20_000;
pub const DEFAULT_GATE_BP: u16 = 8_000;
pub const BASE_DRUM_MIDI_PITCH: u8 = 36;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum PadBankId {
    BankA,
    BankB,
    BankC,
    BankD,
}

impl PadBankId {
    pub const ALL: [Self; 4] = [Self::BankA, Self::BankB, Self::BankC, Self::BankD];

    pub const fn index(self) -> u8 {
        match self {
            Self::BankA => 0,
            Self::BankB => 1,
            Self::BankC => 2,
            Self::BankD => 3,
        }
    }

    pub const fn from_index(index: u8) -> Option<Self> {
        match index {
            0 => Some(Self::BankA),
            1 => Some(Self::BankB),
            2 => Some(Self::BankC),
            3 => Some(Self::BankD),
            _ => None,
        }
    }

    pub const fn base_pad_index(self) -> u8 {
        self.index() * PADS_PER_BANK
    }

    pub const fn display_name_zh(self) -> &'static str {
        match self {
            Self::BankA => "打击垫库 A",
            Self::BankB => "打击垫库 B",
            Self::BankC => "打击垫库 C",
            Self::BankD => "打击垫库 D",
        }
    }

    pub fn pad_id(self, slot_in_bank: u8) -> Result<PadId, DrumBeatStudioError> {
        if slot_in_bank >= PADS_PER_BANK {
            return Err(DrumBeatStudioError::InvalidBankSlot(slot_in_bank));
        }
        PadId::new(self.base_pad_index() + slot_in_bank)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct PadId(pub u8);

impl PadId {
    pub fn new(index: u8) -> Result<Self, DrumBeatStudioError> {
        if index >= TOTAL_PAD_COUNT {
            return Err(DrumBeatStudioError::InvalidPadId(index));
        }
        Ok(Self(index))
    }

    pub fn from_bank_slot(bank: PadBankId, slot_in_bank: u8) -> Result<Self, DrumBeatStudioError> {
        bank.pad_id(slot_in_bank)
    }

    pub const fn get(self) -> u8 {
        self.0
    }

    pub const fn bank(self) -> PadBankId {
        match self.0 / PADS_PER_BANK {
            0 => PadBankId::BankA,
            1 => PadBankId::BankB,
            2 => PadBankId::BankC,
            _ => PadBankId::BankD,
        }
    }

    pub const fn slot_in_bank(self) -> u8 {
        self.0 % PADS_PER_BANK
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ChokeGroup(pub u8);

impl ChokeGroup {
    pub const NONE: Self = Self(0);

    pub fn new(group: u8) -> Result<Self, DrumBeatStudioError> {
        if group > MAX_CHOKE_GROUP {
            return Err(DrumBeatStudioError::InvalidChokeGroup(group));
        }
        Ok(Self(group))
    }

    pub const fn is_none(self) -> bool {
        self.0 == 0
    }

    pub const fn get(self) -> u8 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct MuteGroup(pub u8);

impl MuteGroup {
    pub const NONE: Self = Self(0);

    pub fn new(group: u8) -> Result<Self, DrumBeatStudioError> {
        if group > MAX_MUTE_GROUP {
            return Err(DrumBeatStudioError::InvalidMuteGroup(group));
        }
        Ok(Self(group))
    }

    pub const fn is_none(self) -> bool {
        self.0 == 0
    }

    pub const fn get(self) -> u8 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct PatternId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct GrooveId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DrumPadSource {
    SampleLayers,
    WhiteboxSynth,
    Hybrid,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RoundRobinMode {
    Off,
    Cycle,
    PingPong,
    DeterministicRandom,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SampleSlotRef {
    pub asset_id: Option<AudioAssetId>,
    pub label: String,
    pub start_frame: u64,
    pub end_frame: Option<u64>,
    pub gain_db_centi: i16,
}

impl SampleSlotRef {
    pub fn new(label: impl Into<String>, asset_id: Option<AudioAssetId>) -> Self {
        Self {
            asset_id,
            label: label.into(),
            start_frame: 0,
            end_frame: None,
            gain_db_centi: 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VelocitySampleLayer {
    pub vel_min: u8,
    pub vel_max: u8,
    pub round_robin_slots: Vec<SampleSlotRef>,
    pub gain_db_centi: i16,
}

impl VelocitySampleLayer {
    pub fn matches_velocity(&self, velocity: u8) -> bool {
        velocity >= self.vel_min && velocity <= self.vel_max
    }

    pub fn span(&self) -> u8 {
        self.vel_max.saturating_sub(self.vel_min)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SelectedSampleSlot {
    pub layer_index: u16,
    pub rr_slot_index: u16,
    pub slot: SampleSlotRef,
    pub effective_gain_db_centi: i16,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DrumPadSpec {
    pub id: PadId,
    pub name: String,
    pub midi_pitch: MidiPitch,
    pub source: DrumPadSource,
    pub velocity_layers: Vec<VelocitySampleLayer>,
    pub round_robin_mode: RoundRobinMode,
    pub choke_group: ChokeGroup,
    pub mute_group: MuteGroup,
    pub gain_db_centi: i16,
    pub pan_bp: i16,
    pub tune_cents: i16,
    pub transient_attack_bp: i16,
    pub transient_sustain_bp: i16,
    pub muted: bool,
    pub soloed: bool,
}

impl DrumPadSpec {
    pub fn default_for_pad(id: PadId) -> Self {
        let raw_pitch = BASE_DRUM_MIDI_PITCH.saturating_add(id.get()).min(127);
        let midi_pitch = MidiPitch::new(raw_pitch).unwrap_or_else(|_| {
            MidiPitch::new(BASE_DRUM_MIDI_PITCH).unwrap_or_else(|_| match MidiPitch::new(0) {
                Ok(p) => p,
                Err(_) => unreachable!(),
            })
        });
        let (name, choke_group) = default_pad_label_and_choke(id);
        Self {
            id,
            name,
            midi_pitch,
            source: DrumPadSource::WhiteboxSynth,
            velocity_layers: Vec::new(),
            round_robin_mode: RoundRobinMode::Off,
            choke_group,
            mute_group: MuteGroup::NONE,
            gain_db_centi: 0,
            pan_bp: 0,
            tune_cents: 0,
            transient_attack_bp: 0,
            transient_sustain_bp: 0,
            muted: false,
            soloed: false,
        }
    }
}

fn default_pad_label_and_choke(id: PadId) -> (String, ChokeGroup) {
    match id.get() {
        0 => ("底鼓 808".to_string(), ChokeGroup::NONE),
        1 => ("军鼓".to_string(), ChokeGroup::NONE),
        2 => ("闭合踩镲".to_string(), ChokeGroup(1)),
        3 => ("开放踩镲".to_string(), ChokeGroup(1)),
        4 => ("拍手".to_string(), ChokeGroup::NONE),
        5 => ("边击".to_string(), ChokeGroup::NONE),
        6 => ("低通鼓".to_string(), ChokeGroup::NONE),
        7 => ("中通鼓".to_string(), ChokeGroup::NONE),
        8 => ("高通鼓".to_string(), ChokeGroup::NONE),
        9 => ("碎音镲".to_string(), ChokeGroup(2)),
        10 => ("叮叮镲".to_string(), ChokeGroup(2)),
        11 => ("牛铃".to_string(), ChokeGroup::NONE),
        12 => ("底鼓 909".to_string(), ChokeGroup::NONE),
        13 => ("沙锤".to_string(), ChokeGroup::NONE),
        14 => ("康加鼓".to_string(), ChokeGroup::NONE),
        15 => ("特效打击".to_string(), ChokeGroup::NONE),
        idx => {
            let bank = id.bank().display_name_zh();
            let slot = id.slot_in_bank() + 1;
            (
                format!("{bank} 打击垫 {slot:02} (#{:02})", idx + 1),
                ChokeGroup::NONE,
            )
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum StepDivision {
    Eighth,
    Sixteenth,
    ThirtySecond,
    EighthTriplet,
    SixteenthTriplet,
}

impl StepDivision {
    pub const fn ticks_per_step(self) -> u64 {
        match self {
            Self::Eighth => PPQ / 2,
            Self::Sixteenth => PPQ / 4,
            Self::ThirtySecond => PPQ / 8,
            Self::EighthTriplet => PPQ / 3,
            Self::SixteenthTriplet => PPQ / 6,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RatchetVelocityCurve {
    Flat,
    RampUp,
    RampDown,
    ExponentialUp,
    ExponentialDown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BeatStepCell {
    pub active: bool,
    pub velocity: u8,
    pub probability_bp: u16,
    pub ratchet_count: u8,
    pub ratchet_curve: RatchetVelocityCurve,
    pub micro_timing_ticks: i32,
    pub gate_bp: u16,
}

impl Default for BeatStepCell {
    fn default() -> Self {
        Self {
            active: false,
            velocity: 100,
            probability_bp: MAX_PROBABILITY_BP,
            ratchet_count: 1,
            ratchet_curve: RatchetVelocityCurve::Flat,
            micro_timing_ticks: 0,
            gate_bp: DEFAULT_GATE_BP,
        }
    }
}

impl BeatStepCell {
    pub fn active_with_velocity(velocity: u8) -> Self {
        Self {
            active: true,
            velocity: velocity.clamp(1, 127),
            ..Self::default()
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct EuclideanConfig {
    pub steps: u8,
    pub pulses: u8,
    pub rotation: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PadStepLane {
    pub steps: Vec<BeatStepCell>,
    pub euclidean: Option<EuclideanConfig>,
    pub lane_mute: bool,
    pub lane_solo: bool,
}

impl PadStepLane {
    pub fn empty(step_count: u8) -> Self {
        Self {
            steps: vec![BeatStepCell::default(); usize::from(step_count)],
            euclidean: None,
            lane_mute: false,
            lane_solo: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DrumBeatPattern {
    pub id: PatternId,
    pub name: String,
    pub step_count: u8,
    pub step_division: StepDivision,
    pub lanes: BTreeMap<PadId, PadStepLane>,
    pub pattern_seed: u64,
}

impl DrumBeatPattern {
    pub fn new(
        id: PatternId,
        name: impl Into<String>,
        step_count: u8,
        step_division: StepDivision,
        pattern_seed: u64,
    ) -> Result<Self, DrumBeatStudioError> {
        validate_pattern_step_count(step_count)?;
        Ok(Self {
            id,
            name: name.into(),
            step_count,
            step_division,
            lanes: BTreeMap::new(),
            pattern_seed,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BeatGrooveTemplate {
    pub id: GrooveId,
    pub name: String,
    pub grid_steps: u8,
    pub timing_offsets_ticks: Vec<i32>,
    pub velocity_scales_bp: Vec<u16>,
    pub timing_amount_bp: u16,
    pub velocity_amount_bp: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScheduledDrumHit {
    pub tick: Tick,
    pub pad_id: PadId,
    pub midi_pitch: MidiPitch,
    pub velocity: MidiVelocity,
    pub duration_ticks: TickDuration,
    pub choke_group: ChokeGroup,
    pub layer_index: u16,
    pub rr_slot_index: u16,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DrumBeatStudioState {
    pub schema_version: u32,
    pub active_bank: PadBankId,
    pub pads: BTreeMap<PadId, DrumPadSpec>,
    pub patterns: BTreeMap<PatternId, DrumBeatPattern>,
    pub active_pattern_id: PatternId,
    pub groove_library: BTreeMap<GrooveId, BeatGrooveTemplate>,
    pub active_groove_id: Option<GrooveId>,
    pub global_swing_bp: i16,
}

impl Default for DrumBeatStudioState {
    fn default() -> Self {
        Self::new_default()
    }
}

impl DrumBeatStudioState {
    pub fn new_default() -> Self {
        let mut pads = BTreeMap::new();
        for idx in 0..TOTAL_PAD_COUNT {
            let pad_id = PadId(idx);
            pads.insert(pad_id, DrumPadSpec::default_for_pad(pad_id));
        }
        let default_pattern_id = PatternId(1);
        let default_pattern = DrumBeatPattern {
            id: default_pattern_id,
            name: "默认节奏型 1".to_string(),
            step_count: 16,
            step_division: StepDivision::Sixteenth,
            lanes: BTreeMap::new(),
            pattern_seed: 0x5490_0001,
        };
        let mut patterns = BTreeMap::new();
        patterns.insert(default_pattern_id, default_pattern);

        let mut groove_library = BTreeMap::new();
        groove_library.insert(
            GrooveId(1),
            BeatGrooveTemplate {
                id: GrooveId(1),
                name: "经典十六分摇摆 58%".to_string(),
                grid_steps: 16,
                timing_offsets_ticks: vec![0, 38, 0, 38, 0, 38, 0, 38, 0, 38, 0, 38, 0, 38, 0, 38],
                velocity_scales_bp: vec![
                    10_500, 8_800, 9_600, 8_800, 10_500, 8_800, 9_600, 8_800, 10_500, 8_800, 9_600,
                    8_800, 10_500, 8_800, 9_600, 8_800,
                ],
                timing_amount_bp: MAX_PROBABILITY_BP,
                velocity_amount_bp: 5_000,
            },
        );

        Self {
            schema_version: DRUM_BEAT_STUDIO_SCHEMA_VERSION,
            active_bank: PadBankId::BankA,
            pads,
            patterns,
            active_pattern_id: default_pattern_id,
            groove_library,
            active_groove_id: None,
            global_swing_bp: 0,
        }
    }

    pub fn validate(&self) -> Result<(), DrumBeatStudioError> {
        if self.schema_version != DRUM_BEAT_STUDIO_SCHEMA_VERSION {
            return Err(DrumBeatStudioError::UnsupportedSchemaVersion(
                self.schema_version,
            ));
        }
        for (&pad_id, pad) in &self.pads {
            if pad_id.get() >= TOTAL_PAD_COUNT || pad.id != pad_id {
                return Err(DrumBeatStudioError::InvalidPadId(pad_id.get()));
            }
            if pad.choke_group.get() > MAX_CHOKE_GROUP {
                return Err(DrumBeatStudioError::InvalidChokeGroup(
                    pad.choke_group.get(),
                ));
            }
            if pad.mute_group.get() > MAX_MUTE_GROUP {
                return Err(DrumBeatStudioError::InvalidMuteGroup(pad.mute_group.get()));
            }
            for layer in &pad.velocity_layers {
                if layer.vel_min == 0 || layer.vel_max > 127 || layer.vel_min > layer.vel_max {
                    return Err(DrumBeatStudioError::InvalidVelocityLayerRange {
                        pad: pad_id,
                        vel_min: layer.vel_min,
                        vel_max: layer.vel_max,
                    });
                }
            }
        }
        for pattern in self.patterns.values() {
            validate_pattern_step_count(pattern.step_count)?;
            for &pad_id in pattern.lanes.keys() {
                if pad_id.get() >= TOTAL_PAD_COUNT {
                    return Err(DrumBeatStudioError::InvalidPadId(pad_id.get()));
                }
            }
        }
        for groove in self.groove_library.values() {
            validate_groove_template(groove)?;
        }
        Ok(())
    }
}

pub fn validate_pattern_step_count(step_count: u8) -> Result<(), DrumBeatStudioError> {
    if matches!(step_count, 16 | 32 | 64) {
        Ok(())
    } else {
        Err(DrumBeatStudioError::InvalidPatternStepCount(step_count))
    }
}

pub fn validate_groove_template(groove: &BeatGrooveTemplate) -> Result<(), DrumBeatStudioError> {
    if groove.name.trim().is_empty() {
        return Err(DrumBeatStudioError::EmptyGrooveName);
    }
    if groove.grid_steps == 0 || groove.grid_steps > MAX_STEP_COUNT {
        return Err(DrumBeatStudioError::InvalidGrooveGridSteps(
            groove.grid_steps,
        ));
    }
    let expected = usize::from(groove.grid_steps);
    if groove.timing_offsets_ticks.len() != expected {
        return Err(DrumBeatStudioError::GrooveLengthMismatch {
            expected,
            actual: groove.timing_offsets_ticks.len(),
        });
    }
    if groove.velocity_scales_bp.len() != expected {
        return Err(DrumBeatStudioError::GrooveLengthMismatch {
            expected,
            actual: groove.velocity_scales_bp.len(),
        });
    }
    Ok(())
}

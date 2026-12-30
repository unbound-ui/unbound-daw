use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use super::euclidean::EuclideanRingSpec;
use super::lsystem::LSystemGrammarSpec;
use super::markov::MarkovMatrixSpec;
use super::{MAX_HUMANIZE_TIMING_MS, MAX_MIDI_PITCH, MAX_POLYRHYTHM_LANES, ModelValidationError};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ScaleMode {
    #[default]
    Major,
    NaturalMinor,
    HarmonicMinor,
    Dorian,
    Phrygian,
    Lydian,
    Mixolydian,
    PentatonicMajor,
    PentatonicMinor,
    Chromatic,
    Custom,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScaleConstraintSpec {
    pub enabled: bool,
    pub root_pitch_class: u8,
    #[serde(default)]
    pub mode: ScaleMode,
    #[serde(default)]
    pub custom_pitch_classes: BTreeSet<u8>,
    pub min_pitch: u8,
    pub max_pitch: u8,
    pub chord_tone_weight: f32,
}

impl Default for ScaleConstraintSpec {
    fn default() -> Self {
        Self {
            enabled: true,
            root_pitch_class: 0,
            mode: ScaleMode::Major,
            custom_pitch_classes: BTreeSet::new(),
            min_pitch: 36,
            max_pitch: 84,
            chord_tone_weight: 0.7,
        }
    }
}

impl ScaleConstraintSpec {
    pub fn validate(&self) -> Result<(), ModelValidationError> {
        if self.root_pitch_class > 11 {
            return Err(ModelValidationError::InvalidScaleConstraint {
                reason: "root_pitch_class must be in 0..=11",
            });
        }
        if self.min_pitch > MAX_MIDI_PITCH
            || self.max_pitch > MAX_MIDI_PITCH
            || self.min_pitch > self.max_pitch
        {
            return Err(ModelValidationError::InvalidMidiPitchRange {
                min_pitch: self.min_pitch,
                max_pitch: self.max_pitch,
            });
        }
        if !self.chord_tone_weight.is_finite() || !(0.0..=1.0).contains(&self.chord_tone_weight) {
            return Err(ModelValidationError::InvalidProbability {
                field: "chord_tone_weight",
                value: self.chord_tone_weight,
            });
        }
        for &pc in &self.custom_pitch_classes {
            if pc > 11 {
                return Err(ModelValidationError::InvalidScaleConstraint {
                    reason: "custom_pitch_classes entries must be in 0..=11",
                });
            }
        }
        if self.mode == ScaleMode::Custom && self.custom_pitch_classes.is_empty() {
            return Err(ModelValidationError::InvalidScaleConstraint {
                reason: "custom scale mode requires at least one pitch class",
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChordProgressionSlot {
    pub bar_offset: u16,
    pub duration_bars: u16,
    pub root_pitch_class: u8,
    #[serde(default)]
    pub chord_intervals: BTreeSet<u8>,
}

impl ChordProgressionSlot {
    pub fn validate(&self) -> Result<(), ModelValidationError> {
        if self.duration_bars == 0 {
            return Err(ModelValidationError::InvalidChordSlot {
                bar_offset: self.bar_offset,
                reason: "duration_bars must be >= 1",
            });
        }
        if self.root_pitch_class > 11 {
            return Err(ModelValidationError::InvalidChordSlot {
                bar_offset: self.bar_offset,
                reason: "root_pitch_class must be in 0..=11",
            });
        }
        if self.chord_intervals.is_empty() {
            return Err(ModelValidationError::InvalidChordSlot {
                bar_offset: self.bar_offset,
                reason: "chord_intervals must not be empty",
            });
        }
        for &interval in &self.chord_intervals {
            if interval > 11 {
                return Err(ModelValidationError::InvalidChordSlot {
                    bar_offset: self.bar_offset,
                    reason: "chord_intervals entries must be in 0..=11",
                });
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct SeedFreezeMask {
    #[serde(default)]
    pub freeze_rhythm: bool,
    #[serde(default)]
    pub freeze_pitch: bool,
    #[serde(default)]
    pub freeze_velocity: bool,
    #[serde(default)]
    pub freeze_probability: bool,
}

impl SeedFreezeMask {
    pub const BIT_RHYTHM: u8 = 0b0001;
    pub const BIT_PITCH: u8 = 0b0010;
    pub const BIT_VELOCITY: u8 = 0b0100;
    pub const BIT_PROBABILITY: u8 = 0b1000;

    pub const fn to_bits(&self) -> u8 {
        let mut bits = 0u8;
        if self.freeze_rhythm {
            bits |= Self::BIT_RHYTHM;
        }
        if self.freeze_pitch {
            bits |= Self::BIT_PITCH;
        }
        if self.freeze_velocity {
            bits |= Self::BIT_VELOCITY;
        }
        if self.freeze_probability {
            bits |= Self::BIT_PROBABILITY;
        }
        bits
    }

    pub const fn from_bits(bits: u8) -> Self {
        Self {
            freeze_rhythm: (bits & Self::BIT_RHYTHM) != 0,
            freeze_pitch: (bits & Self::BIT_PITCH) != 0,
            freeze_velocity: (bits & Self::BIT_VELOCITY) != 0,
            freeze_probability: (bits & Self::BIT_PROBABILITY) != 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct EvolutionSpec {
    pub mutation_amount: f32,
    pub evolution_cycle_bars: u16,
}

impl Default for EvolutionSpec {
    fn default() -> Self {
        Self {
            mutation_amount: 0.0,
            evolution_cycle_bars: 4,
        }
    }
}

impl EvolutionSpec {
    pub fn validate(&self) -> Result<(), ModelValidationError> {
        if !self.mutation_amount.is_finite() || !(0.0..=1.0).contains(&self.mutation_amount) {
            return Err(ModelValidationError::InvalidEvolutionMutation {
                mutation_amount: self.mutation_amount,
            });
        }
        if self.evolution_cycle_bars == 0 || self.evolution_cycle_bars > 256 {
            return Err(ModelValidationError::InvalidEvolutionCycleBars {
                cycle_bars: self.evolution_cycle_bars,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct HumanizeSpec {
    pub swing_amount: f32,
    pub micro_timing_ms: f32,
    pub velocity_jitter: f32,
}

impl Default for HumanizeSpec {
    fn default() -> Self {
        Self {
            swing_amount: 0.0,
            micro_timing_ms: 0.0,
            velocity_jitter: 0.0,
        }
    }
}

impl HumanizeSpec {
    pub fn validate(&self) -> Result<(), ModelValidationError> {
        if !self.swing_amount.is_finite() || !(0.0..=1.0).contains(&self.swing_amount) {
            return Err(ModelValidationError::InvalidHumanizeParam {
                field: "swing_amount",
                value: self.swing_amount,
            });
        }
        if !self.micro_timing_ms.is_finite()
            || !(-MAX_HUMANIZE_TIMING_MS..=MAX_HUMANIZE_TIMING_MS).contains(&self.micro_timing_ms)
        {
            return Err(ModelValidationError::InvalidHumanizeTiming {
                timing_ms: self.micro_timing_ms,
                max_abs_ms: MAX_HUMANIZE_TIMING_MS,
            });
        }
        if !self.velocity_jitter.is_finite() || !(0.0..=1.0).contains(&self.velocity_jitter) {
            return Err(ModelValidationError::InvalidHumanizeParam {
                field: "velocity_jitter",
                value: self.velocity_jitter,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Serialize, Deserialize)]
pub enum VariationSlotId {
    #[default]
    A,
    B,
    C,
    D,
}

impl VariationSlotId {
    pub const ALL: [Self; 4] = [Self::A, Self::B, Self::C, Self::D];
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AlgorithmicLaneSpec {
    pub lane_id: u8,
    pub name: String,
    pub enabled: bool,
    pub muted: bool,
    pub solo: bool,
    pub midi_channel: u8,
    pub base_pitch: u8,
    pub base_velocity: u8,
    #[serde(default)]
    pub euclidean: EuclideanRingSpec,
    #[serde(default)]
    pub markov: MarkovMatrixSpec,
    #[serde(default)]
    pub lsystem: LSystemGrammarSpec,
    #[serde(default)]
    pub freeze_mask: SeedFreezeMask,
    #[serde(default)]
    pub evolution: EvolutionSpec,
    #[serde(default)]
    pub humanize: HumanizeSpec,
}

impl Default for AlgorithmicLaneSpec {
    fn default() -> Self {
        Self::new(0, "Lane 1")
    }
}

impl AlgorithmicLaneSpec {
    pub fn new(lane_id: u8, name: impl Into<String>) -> Self {
        Self {
            lane_id,
            name: name.into(),
            enabled: true,
            muted: false,
            solo: false,
            midi_channel: 0,
            base_pitch: 60,
            base_velocity: 100,
            euclidean: EuclideanRingSpec::default(),
            markov: MarkovMatrixSpec::default(),
            lsystem: LSystemGrammarSpec::default(),
            freeze_mask: SeedFreezeMask::default(),
            evolution: EvolutionSpec::default(),
            humanize: HumanizeSpec::default(),
        }
    }

    pub fn validate(&self) -> Result<(), ModelValidationError> {
        if self.midi_channel > 15 {
            return Err(ModelValidationError::InvalidMidiValue {
                field: "midi_channel",
                value: self.midi_channel,
            });
        }
        if self.base_pitch > MAX_MIDI_PITCH {
            return Err(ModelValidationError::InvalidMidiValue {
                field: "base_pitch",
                value: self.base_pitch,
            });
        }
        if self.base_velocity == 0 || self.base_velocity > MAX_MIDI_PITCH {
            return Err(ModelValidationError::InvalidMidiValue {
                field: "base_velocity",
                value: self.base_velocity,
            });
        }
        self.euclidean.validate()?;
        self.markov.validate()?;
        self.lsystem.validate()?;
        self.evolution.validate()?;
        self.humanize.validate()?;
        Ok(())
    }

    pub fn normalized(&self) -> Result<Self, ModelValidationError> {
        self.validate()?;
        let mut cloned = self.clone();
        cloned.euclidean = self.euclidean.normalized()?;
        Ok(cloned)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VariationSnapshot {
    pub slot: VariationSlotId,
    pub master_seed: u64,
    #[serde(default)]
    pub lanes: Vec<AlgorithmicLaneSpec>,
    #[serde(default)]
    pub scale: ScaleConstraintSpec,
    #[serde(default)]
    pub chord_progression: Vec<ChordProgressionSlot>,
}

impl VariationSnapshot {
    pub fn validate(&self) -> Result<(), ModelValidationError> {
        if self.lanes.len() > MAX_POLYRHYTHM_LANES {
            return Err(ModelValidationError::TooManyLanes {
                count: self.lanes.len(),
                max: MAX_POLYRHYTHM_LANES,
            });
        }
        let mut seen_ids = BTreeSet::new();
        for lane in &self.lanes {
            if !seen_ids.insert(lane.lane_id) {
                return Err(ModelValidationError::DuplicateLaneId {
                    lane_id: lane.lane_id,
                });
            }
            lane.validate()?;
        }
        self.scale.validate()?;
        for chord in &self.chord_progression {
            chord.validate()?;
        }
        Ok(())
    }

    pub fn normalized(&self) -> Result<Self, ModelValidationError> {
        self.validate()?;
        let mut cloned = self.clone();
        let mut normalized_lanes = Vec::with_capacity(self.lanes.len());
        for lane in &self.lanes {
            normalized_lanes.push(lane.normalized()?);
        }
        cloned.lanes = normalized_lanes;
        Ok(cloned)
    }
}

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::model::Project;

use super::error::TuningError;
use super::presets::{BuiltinTuningPresetId, builtin_tuning_preset};

pub const TUNING_SYSTEM_EXTENSION_KEY: &str = "tuning_system_v1";
pub const TUNING_SYSTEM_SCHEMA_VERSION: u32 = 1;
pub const MIN_REFERENCE_FREQ_HZ: f64 = 380.0;
pub const MAX_REFERENCE_FREQ_HZ: f64 = 480.0;
pub const MIN_CUSTOM_MILLI_HZ: u32 = 380_000;
pub const MAX_CUSTOM_MILLI_HZ: u32 = 480_000;
pub const DEFAULT_MIDDLE_MIDI_KEY: u8 = 60;
pub const DEFAULT_REFERENCE_MIDI_KEY: u8 = 69;
pub const MAX_MIDI_KEY_VALUE: u8 = 127;

const PERIOD_TOLERANCE_CENTS: f64 = 1e-6;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum TuningCategory {
    EqualTemperament,
    ChineseTraditional,
    JustAndPythagorean,
    HistoricalWellTemperament,
    MiddleEasternMaqam,
    IndonesianGamelan,
    Experimental,
    CustomImported,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ReferencePitchPreset {
    Baroque415,
    Verdi432,
    Standard440,
    Orchestral442,
    CustomMilliHz(u32),
}

impl ReferencePitchPreset {
    pub fn freq_hz(self) -> Result<f64, TuningError> {
        match self {
            Self::Baroque415 => Ok(415.0),
            Self::Verdi432 => Ok(432.0),
            Self::Standard440 => Ok(440.0),
            Self::Orchestral442 => Ok(442.0),
            Self::CustomMilliHz(milli_hz) => {
                let hz = f64::from(milli_hz) / 1000.0;
                if !(MIN_CUSTOM_MILLI_HZ..=MAX_CUSTOM_MILLI_HZ).contains(&milli_hz) {
                    return Err(TuningError::InvalidReferenceFreqHz { value: hz });
                }
                Ok(hz)
            }
        }
    }

    pub fn from_hz(hz: f64) -> Result<Self, TuningError> {
        if !hz.is_finite() || !(MIN_REFERENCE_FREQ_HZ..=MAX_REFERENCE_FREQ_HZ).contains(&hz) {
            return Err(TuningError::InvalidReferenceFreqHz { value: hz });
        }
        let milli = (hz * 1000.0).round() as u32;
        match milli {
            415_000 => Ok(Self::Baroque415),
            432_000 => Ok(Self::Verdi432),
            440_000 => Ok(Self::Standard440),
            442_000 => Ok(Self::Orchestral442),
            other => Ok(Self::CustomMilliHz(other)),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum PitchInterval {
    Cents(f64),
    Ratio { numerator: u64, denominator: u64 },
}

impl PitchInterval {
    pub fn to_cents(&self, index: usize) -> Result<f64, TuningError> {
        match *self {
            Self::Cents(value) => {
                if !value.is_finite() || value <= 0.0 {
                    return Err(TuningError::InvalidIntervalCents { index, value });
                }
                Ok(value)
            }
            Self::Ratio {
                numerator,
                denominator,
            } => {
                if numerator == 0 || denominator == 0 || numerator <= denominator {
                    return Err(TuningError::InvalidIntervalRatio {
                        index,
                        numerator,
                        denominator,
                    });
                }
                Ok(1200.0 * (numerator as f64 / denominator as f64).log2())
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TuningScaleDefinition {
    pub id: String,
    pub name_zh: String,
    pub category: TuningCategory,
    pub description_zh: String,
    pub period_cents: f64,
    pub degrees: Vec<PitchInterval>,
    pub degree_labels_zh: Vec<String>,
}

impl TuningScaleDefinition {
    pub fn validate(&self) -> Result<(), TuningError> {
        if self.id.trim().is_empty() {
            return Err(TuningError::EmptyScaleId);
        }
        if self.name_zh.trim().is_empty() {
            return Err(TuningError::EmptyScaleName);
        }
        if self.degrees.is_empty() {
            return Err(TuningError::EmptyDegrees);
        }
        if !self.period_cents.is_finite() || self.period_cents <= 0.0 {
            return Err(TuningError::InvalidPeriodCents {
                value: self.period_cents,
            });
        }
        if !self.degree_labels_zh.is_empty() && self.degree_labels_zh.len() != self.degrees.len() {
            return Err(TuningError::DegreeLabelsLengthMismatch {
                labels_len: self.degree_labels_zh.len(),
                degrees_len: self.degrees.len(),
            });
        }

        let mut prev_cents = 0.0_f64;
        for (index, interval) in self.degrees.iter().enumerate() {
            let current_cents = interval.to_cents(index)?;
            if current_cents <= prev_cents {
                return Err(TuningError::NonMonotonicDegrees {
                    index,
                    prev_cents,
                    current_cents,
                });
            }
            prev_cents = current_cents;
        }

        if (prev_cents - self.period_cents).abs() > PERIOD_TOLERANCE_CENTS {
            return Err(TuningError::PeriodMismatch {
                last_degree_cents: prev_cents,
                period_cents: self.period_cents,
            });
        }

        Ok(())
    }

    pub fn degree_cents(&self, index: usize) -> Result<f64, TuningError> {
        if index == 0 {
            return Ok(0.0);
        }
        let Some(interval) = self.degrees.get(index - 1) else {
            return Err(TuningError::DegreeIndexOutOfBounds {
                index,
                len: self.degrees.len(),
            });
        };
        interval.to_cents(index - 1)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TuningKeyboardMap {
    pub map_size: usize,
    pub first_midi_key: u8,
    pub last_midi_key: u8,
    pub middle_midi_key: u8,
    pub reference_midi_key: u8,
    pub reference_freq_hz: f64,
    pub formal_octave_degree: usize,
    pub key_to_degree: Vec<Option<usize>>,
}

impl TuningKeyboardMap {
    pub fn linear_default() -> Self {
        Self {
            map_size: 0,
            first_midi_key: 0,
            last_midi_key: MAX_MIDI_KEY_VALUE,
            middle_midi_key: DEFAULT_MIDDLE_MIDI_KEY,
            reference_midi_key: DEFAULT_REFERENCE_MIDI_KEY,
            reference_freq_hz: 440.0,
            formal_octave_degree: 0,
            key_to_degree: Vec::new(),
        }
    }

    pub fn validate(&self, scale_degrees: usize) -> Result<(), TuningError> {
        if scale_degrees == 0 {
            return Err(TuningError::EmptyDegrees);
        }
        for key in [
            self.first_midi_key,
            self.last_midi_key,
            self.middle_midi_key,
            self.reference_midi_key,
        ] {
            if key > MAX_MIDI_KEY_VALUE {
                return Err(TuningError::InvalidMidiKey { key });
            }
        }
        if self.first_midi_key > self.last_midi_key {
            return Err(TuningError::InvalidMidiRange {
                first: self.first_midi_key,
                last: self.last_midi_key,
            });
        }
        if self.reference_midi_key < self.first_midi_key
            || self.reference_midi_key > self.last_midi_key
        {
            return Err(TuningError::ReferenceKeyOutOfRange {
                reference_midi_key: self.reference_midi_key,
                first: self.first_midi_key,
                last: self.last_midi_key,
            });
        }
        if !self.reference_freq_hz.is_finite()
            || !(MIN_REFERENCE_FREQ_HZ..=MAX_REFERENCE_FREQ_HZ).contains(&self.reference_freq_hz)
        {
            return Err(TuningError::InvalidReferenceFreqHz {
                value: self.reference_freq_hz,
            });
        }
        if self.formal_octave_degree > scale_degrees {
            return Err(TuningError::InvalidFormalOctaveDegree {
                formal_octave_degree: self.formal_octave_degree,
                scale_degrees,
            });
        }
        if self.map_size != self.key_to_degree.len() {
            return Err(TuningError::KeyboardMapLengthMismatch {
                expected: self.map_size,
                actual: self.key_to_degree.len(),
            });
        }
        for (map_index, entry) in self.key_to_degree.iter().enumerate() {
            if let Some(degree) = *entry
                && degree >= scale_degrees
            {
                return Err(TuningError::KeyboardMapDegreeOutOfRange {
                    map_index,
                    degree,
                    scale_degrees,
                });
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TuningSystemState {
    pub schema_version: u32,
    pub active_scale: TuningScaleDefinition,
    pub keyboard_map: TuningKeyboardMap,
    pub reference_pitch: ReferencePitchPreset,
    pub adaptive_just_enabled: bool,
    pub adaptive_just_depth: f32,
    pub custom_scales: BTreeMap<String, TuningScaleDefinition>,
}

impl TuningSystemState {
    pub fn standard_12tet() -> Self {
        Self {
            schema_version: TUNING_SYSTEM_SCHEMA_VERSION,
            active_scale: builtin_tuning_preset(BuiltinTuningPresetId::TwelveTet),
            keyboard_map: TuningKeyboardMap::linear_default(),
            reference_pitch: ReferencePitchPreset::Standard440,
            adaptive_just_enabled: false,
            adaptive_just_depth: 0.0,
            custom_scales: BTreeMap::new(),
        }
    }

    pub fn validate(&self) -> Result<(), TuningError> {
        if self.schema_version != TUNING_SYSTEM_SCHEMA_VERSION {
            return Err(TuningError::UnsupportedSchemaVersion {
                found: self.schema_version,
                expected: TUNING_SYSTEM_SCHEMA_VERSION,
            });
        }
        self.active_scale.validate()?;
        self.keyboard_map
            .validate(self.active_scale.degrees.len())?;
        let _ = self.reference_pitch.freq_hz()?;
        if !self.adaptive_just_depth.is_finite()
            || !(0.0_f32..=1.0_f32).contains(&self.adaptive_just_depth)
        {
            return Err(TuningError::InvalidAdaptiveJustDepth {
                value: self.adaptive_just_depth,
            });
        }
        for scale in self.custom_scales.values() {
            scale.validate()?;
        }
        Ok(())
    }
}

pub fn load_from_project(project: &Project) -> Result<Option<TuningSystemState>, TuningError> {
    let Some(raw) = project.extra_fields.get(TUNING_SYSTEM_EXTENSION_KEY) else {
        return Ok(None);
    };
    let state: TuningSystemState = serde_json::from_value(raw.clone())?;
    state.validate()?;
    Ok(Some(state))
}

pub fn save_to_project(
    project: &mut Project,
    state: &TuningSystemState,
) -> Result<(), TuningError> {
    state.validate()?;
    let value = serde_json::to_value(state)?;
    project
        .extra_fields
        .insert(TUNING_SYSTEM_EXTENSION_KEY.to_owned(), value);
    Ok(())
}

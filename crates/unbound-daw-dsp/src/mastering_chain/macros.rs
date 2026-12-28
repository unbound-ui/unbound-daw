use serde::{Deserialize, Serialize};
use unbound_daw_core::arrangement::MAX_MASTERING_TRUE_PEAK_CEILING_DBTP;

use crate::mastering_chain::dynamic_eq::{
    MAX_DYNAMIC_EQ_MAX_DELTA_DB, MAX_DYNAMIC_EQ_OUTPUT_GAIN_DB, MAX_DYNAMIC_EQ_Q,
    MAX_DYNAMIC_EQ_STATIC_GAIN_DB, MAX_DYNAMIC_EQ_THRESHOLD_DB, MIN_DYNAMIC_EQ_FREQ_HZ,
    MIN_DYNAMIC_EQ_MAX_DELTA_DB, MIN_DYNAMIC_EQ_OUTPUT_GAIN_DB, MIN_DYNAMIC_EQ_Q,
    MIN_DYNAMIC_EQ_STATIC_GAIN_DB, MIN_DYNAMIC_EQ_THRESHOLD_DB,
};
use crate::mastering_chain::error::MasteringChainError;
use crate::mastering_chain::limiter::{
    MAX_LIMITER_DRIVE_DB, MAX_LIMITER_RELEASE_MS, MIN_LIMITER_CEILING_DBTP, MIN_LIMITER_DRIVE_DB,
    MIN_LIMITER_RELEASE_MS,
};
use crate::mastering_chain::sidechain_compressor::{
    MAX_COMPRESSOR_ATTACK_MS, MAX_COMPRESSOR_KNEE_DB, MAX_COMPRESSOR_MAKEUP_GAIN_DB,
    MAX_COMPRESSOR_RATIO, MAX_COMPRESSOR_RELEASE_MS, MAX_COMPRESSOR_THRESHOLD_DB,
    MIN_COMPRESSOR_ATTACK_MS, MIN_COMPRESSOR_KNEE_DB, MIN_COMPRESSOR_MAKEUP_GAIN_DB,
    MIN_COMPRESSOR_RATIO, MIN_COMPRESSOR_RELEASE_MS, MIN_COMPRESSOR_THRESHOLD_DB, validate_finite,
    validate_range,
};

pub const MACRO_SLOT_COUNT: usize = 8;
pub const MAX_MAPPINGS_PER_MACRO: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct MacroSlot(u8);

impl MacroSlot {
    pub fn new(index: usize) -> Result<Self, MasteringChainError> {
        if index >= MACRO_SLOT_COUNT {
            return Err(MasteringChainError::InvalidMacroSlot { index });
        }
        Ok(Self(index as u8))
    }

    pub const fn index(self) -> usize {
        self.0 as usize
    }

    pub const fn all() -> [Self; MACRO_SLOT_COUNT] {
        [
            Self(0),
            Self(1),
            Self(2),
            Self(3),
            Self(4),
            Self(5),
            Self(6),
            Self(7),
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MacroCurveKind {
    Linear,
    Logarithmic,
    Bipolar,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MasteringParamId {
    CompressorThresholdDb,
    CompressorRatio,
    CompressorAttackMs,
    CompressorReleaseMs,
    CompressorKneeDb,
    CompressorMakeupGainDb,
    CompressorDryWet,
    DynamicEqBandFreqHz(u8),
    DynamicEqBandQ(u8),
    DynamicEqBandStaticGainDb(u8),
    DynamicEqBandThresholdDb(u8),
    DynamicEqBandMaxDynamicGainDb(u8),
    DynamicEqOutputGainDb,
    DynamicEqDryWet,
    LimiterDriveDb,
    LimiterCeilingDbtp,
    LimiterReleaseMs,
    LimiterTapeWarmth,
}

impl MasteringParamId {
    pub fn domain(
        self,
        sample_rate_hz: f64,
        band_count: usize,
    ) -> Result<(f64, f64), MasteringChainError> {
        let nyquist_hz = sample_rate_hz * 0.5;
        let max_freq_hz = nyquist_hz * 0.95;
        match self {
            Self::CompressorThresholdDb => {
                Ok((MIN_COMPRESSOR_THRESHOLD_DB, MAX_COMPRESSOR_THRESHOLD_DB))
            }
            Self::CompressorRatio => Ok((MIN_COMPRESSOR_RATIO, MAX_COMPRESSOR_RATIO)),
            Self::CompressorAttackMs => Ok((MIN_COMPRESSOR_ATTACK_MS, MAX_COMPRESSOR_ATTACK_MS)),
            Self::CompressorReleaseMs => Ok((MIN_COMPRESSOR_RELEASE_MS, MAX_COMPRESSOR_RELEASE_MS)),
            Self::CompressorKneeDb => Ok((MIN_COMPRESSOR_KNEE_DB, MAX_COMPRESSOR_KNEE_DB)),
            Self::CompressorMakeupGainDb => {
                Ok((MIN_COMPRESSOR_MAKEUP_GAIN_DB, MAX_COMPRESSOR_MAKEUP_GAIN_DB))
            }
            Self::CompressorDryWet | Self::DynamicEqDryWet | Self::LimiterTapeWarmth => {
                Ok((0.0, 1.0))
            }
            Self::DynamicEqBandFreqHz(idx) => {
                ensure_band_index(usize::from(idx), band_count)?;
                Ok((MIN_DYNAMIC_EQ_FREQ_HZ, max_freq_hz))
            }
            Self::DynamicEqBandQ(idx) => {
                ensure_band_index(usize::from(idx), band_count)?;
                Ok((MIN_DYNAMIC_EQ_Q, MAX_DYNAMIC_EQ_Q))
            }
            Self::DynamicEqBandStaticGainDb(idx) => {
                ensure_band_index(usize::from(idx), band_count)?;
                Ok((MIN_DYNAMIC_EQ_STATIC_GAIN_DB, MAX_DYNAMIC_EQ_STATIC_GAIN_DB))
            }
            Self::DynamicEqBandThresholdDb(idx) => {
                ensure_band_index(usize::from(idx), band_count)?;
                Ok((MIN_DYNAMIC_EQ_THRESHOLD_DB, MAX_DYNAMIC_EQ_THRESHOLD_DB))
            }
            Self::DynamicEqBandMaxDynamicGainDb(idx) => {
                ensure_band_index(usize::from(idx), band_count)?;
                Ok((MIN_DYNAMIC_EQ_MAX_DELTA_DB, MAX_DYNAMIC_EQ_MAX_DELTA_DB))
            }
            Self::DynamicEqOutputGainDb => {
                Ok((MIN_DYNAMIC_EQ_OUTPUT_GAIN_DB, MAX_DYNAMIC_EQ_OUTPUT_GAIN_DB))
            }
            Self::LimiterDriveDb => Ok((MIN_LIMITER_DRIVE_DB, MAX_LIMITER_DRIVE_DB)),
            Self::LimiterCeilingDbtp => Ok((
                MIN_LIMITER_CEILING_DBTP,
                MAX_MASTERING_TRUE_PEAK_CEILING_DBTP,
            )),
            Self::LimiterReleaseMs => Ok((MIN_LIMITER_RELEASE_MS, MAX_LIMITER_RELEASE_MS)),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct MacroMapping {
    pub target: MasteringParamId,
    pub min: f64,
    pub max: f64,
    pub curve: MacroCurveKind,
}

impl MacroMapping {
    pub fn validate(
        &self,
        sample_rate_hz: f64,
        band_count: usize,
    ) -> Result<(), MasteringChainError> {
        validate_finite("macro.mapping.min", self.min)?;
        validate_finite("macro.mapping.max", self.max)?;
        if self.min > self.max {
            return Err(MasteringChainError::InvalidRange {
                field: "macro.mapping",
                min: self.min,
                max: self.max,
            });
        }
        if matches!(self.target, MasteringParamId::DynamicEqBandFreqHz(_)) {
            let nyquist_hz = sample_rate_hz * 0.5;
            if self.max >= nyquist_hz {
                return Err(MasteringChainError::FrequencyExceedsNyquist {
                    field: "macro.mapping.max",
                    freq_hz: self.max,
                    nyquist_hz,
                });
            }
        }
        if matches!(self.target, MasteringParamId::LimiterCeilingDbtp)
            && self.max > MAX_MASTERING_TRUE_PEAK_CEILING_DBTP
        {
            return Err(MasteringChainError::TruePeakCeilingExceeded {
                ceiling_dbtp: self.max,
            });
        }
        let (domain_min, domain_max) = self.target.domain(sample_rate_hz, band_count)?;
        if self.min < domain_min || self.max > domain_max {
            return Err(MasteringChainError::MacroMappingOutOfDomain {
                target: self.target,
                min: self.min,
                max: self.max,
                domain_min,
                domain_max,
            });
        }
        Ok(())
    }

    pub fn evaluate(&self, normalized_value: f64) -> Result<f64, MasteringChainError> {
        validate_range("macro.value", normalized_value, 0.0, 1.0)?;
        Ok(self.evaluate_unchecked(normalized_value))
    }

    #[inline]
    pub(crate) fn evaluate_unchecked(&self, t: f64) -> f64 {
        let clamped = t.clamp(0.0, 1.0);
        if (self.max - self.min).abs() <= f64::EPSILON {
            return self.min;
        }
        match self.curve {
            MacroCurveKind::Linear => self.min + clamped * (self.max - self.min),
            MacroCurveKind::Logarithmic => {
                if self.min > 0.0 && self.max > 0.0 {
                    self.min * (self.max / self.min).powf(clamped)
                } else {
                    let shaped = (1.0 + 9.0 * clamped).log10();
                    self.min + shaped * (self.max - self.min)
                }
            }
            MacroCurveKind::Bipolar => {
                let u = 2.0 * clamped - 1.0;
                let shaped = u * (0.5 + 0.5 * u.abs());
                let mid = 0.5 * (self.min + self.max);
                let half = 0.5 * (self.max - self.min);
                mid + half * shaped
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MacroSlotSpec {
    pub slot: MacroSlot,
    pub label: String,
    pub default_value: f64,
    pub mappings: Vec<MacroMapping>,
}

impl MacroSlotSpec {
    pub fn validate(
        &self,
        sample_rate_hz: f64,
        band_count: usize,
    ) -> Result<(), MasteringChainError> {
        if self.slot.index() >= MACRO_SLOT_COUNT {
            return Err(MasteringChainError::InvalidMacroSlot {
                index: self.slot.index(),
            });
        }
        validate_range("macro.default_value", self.default_value, 0.0, 1.0)?;
        if self.mappings.len() > MAX_MAPPINGS_PER_MACRO {
            return Err(MasteringChainError::TooManyMacroMappings {
                slot: self.slot.index(),
                max_mappings: MAX_MAPPINGS_PER_MACRO,
            });
        }
        for mapping in &self.mappings {
            mapping.validate(sample_rate_hz, band_count)?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MacroEvaluatedParam {
    pub target: MasteringParamId,
    pub value: f64,
}

#[derive(Debug, Clone, Copy)]
struct MacroSlotRuntime {
    value: f64,
    mapping_count: usize,
    mappings: [Option<MacroMapping>; MAX_MAPPINGS_PER_MACRO],
}

impl MacroSlotRuntime {
    const fn empty() -> Self {
        Self {
            value: 0.0,
            mapping_count: 0,
            mappings: [None; MAX_MAPPINGS_PER_MACRO],
        }
    }
}

#[derive(Debug, Clone)]
pub struct MacroRouter {
    slots: [MacroSlotRuntime; MACRO_SLOT_COUNT],
}

impl MacroRouter {
    pub fn new(
        specs: &[MacroSlotSpec],
        sample_rate_hz: f64,
        band_count: usize,
    ) -> Result<Self, MasteringChainError> {
        let mut slots = [MacroSlotRuntime::empty(); MACRO_SLOT_COUNT];
        for spec in specs {
            spec.validate(sample_rate_hz, band_count)?;
            let idx = spec.slot.index();
            let mut runtime = MacroSlotRuntime {
                value: spec.default_value,
                mapping_count: spec.mappings.len(),
                mappings: [None; MAX_MAPPINGS_PER_MACRO],
            };
            for (m_idx, mapping) in spec.mappings.iter().enumerate() {
                runtime.mappings[m_idx] = Some(*mapping);
            }
            slots[idx] = runtime;
        }
        Ok(Self { slots })
    }

    pub const fn value(&self, slot: MacroSlot) -> f64 {
        self.slots[slot.index()].value
    }

    pub fn set_value_and_evaluate(
        &mut self,
        slot: MacroSlot,
        normalized_value: f64,
        out: &mut [MacroEvaluatedParam; MAX_MAPPINGS_PER_MACRO],
    ) -> Result<usize, MasteringChainError> {
        validate_range("macro.value", normalized_value, 0.0, 1.0)?;
        let slot_rt = &mut self.slots[slot.index()];
        slot_rt.value = normalized_value;
        let count = slot_rt.mapping_count;
        for (idx, dst) in out.iter_mut().enumerate().take(count) {
            if let Some(mapping) = slot_rt.mappings[idx] {
                *dst = MacroEvaluatedParam {
                    target: mapping.target,
                    value: mapping.evaluate_unchecked(normalized_value),
                };
            }
        }
        Ok(count)
    }

    pub fn evaluate_slot(
        &self,
        slot: MacroSlot,
        normalized_value: f64,
    ) -> Result<Vec<MacroEvaluatedParam>, MasteringChainError> {
        validate_range("macro.value", normalized_value, 0.0, 1.0)?;
        let slot_rt = &self.slots[slot.index()];
        let mut result = Vec::with_capacity(slot_rt.mapping_count);
        for mapping in slot_rt
            .mappings
            .iter()
            .take(slot_rt.mapping_count)
            .flatten()
        {
            result.push(MacroEvaluatedParam {
                target: mapping.target,
                value: mapping.evaluate_unchecked(normalized_value),
            });
        }
        Ok(result)
    }

    pub fn evaluate_all(&self) -> Vec<MacroEvaluatedParam> {
        let mut result = Vec::new();
        for slot in MacroSlot::all() {
            let slot_rt = &self.slots[slot.index()];
            for mapping in slot_rt
                .mappings
                .iter()
                .take(slot_rt.mapping_count)
                .flatten()
            {
                result.push(MacroEvaluatedParam {
                    target: mapping.target,
                    value: mapping.evaluate_unchecked(slot_rt.value),
                });
            }
        }
        result
    }
}

fn ensure_band_index(band_index: usize, band_count: usize) -> Result<(), MasteringChainError> {
    if band_index >= band_count {
        return Err(MasteringChainError::InvalidDynamicBandIndex {
            band_index,
            band_count,
        });
    }
    Ok(())
}

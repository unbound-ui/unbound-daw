use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MAX_MIDI_VELOCITY: u8 = 127;
const MIN_EXPONENT: f64 = 0.25;
const MAX_EXPONENT: f64 = 4.0;
const EPSILON: f64 = 1e-12;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum VelocityCurveMode {
    Linear,
    Exponential { exponent: f64 },
    Fixed { gain: f64 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LaunchDecisionReason {
    Triggered,
    MutedByZeroVelocity,
    MutedByThreshold,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClipLaunchVelocitySpec {
    pub curve_mode: VelocityCurveMode,
    pub sensitivity: f64,
    pub mute_threshold: u8,
    pub min_gain: f64,
    pub max_gain: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScaledLaunchOutput {
    pub raw_velocity: u8,
    pub normalized_input: f64,
    pub curved_factor: f64,
    pub effective_gain: f64,
    pub gain_db: Option<f64>,
    pub muted: bool,
    pub reason: LaunchDecisionReason,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LaunchSpecBatchReport {
    pub total_slots: usize,
    pub triggered_count: usize,
    pub muted_count: usize,
    pub slot_gains: BTreeMap<u16, f64>,
    pub active_slots: BTreeSet<u16>,
    pub muted_slots: BTreeSet<u16>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum VelocityScaleError {
    InvalidVelocity { velocity: u8 },
    InvalidSensitivity { value: f64 },
    InvalidExponent { value: f64 },
    InvalidFixedGain { value: f64 },
    InvalidMuteThreshold { threshold: u8 },
    InvalidGainRange { min_gain: f64, max_gain: f64 },
    DuplicateSlot { slot_id: u16 },
    SlotNotFound { slot_id: u16 },
    EmptyBatch,
}

impl fmt::Display for VelocityScaleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidVelocity { velocity } => {
                write!(f, "触发力度值 {velocity} 超出有效范围 0 至 127")
            }
            Self::InvalidSensitivity { value } => {
                write!(f, "力度敏感度 {value} 必须是 0.0 至 1.0 之间的有限数值")
            }
            Self::InvalidExponent { value } => {
                write!(f, "指数系数 {value} 必须是 0.25 至 4.0 之间的有限数值")
            }
            Self::InvalidFixedGain { value } => {
                write!(f, "固定增益 {value} 必须是 0.0 至 1.0 之间的有限数值")
            }
            Self::InvalidMuteThreshold { threshold } => {
                write!(f, "静音阈值 {threshold} 超出有效范围 0 至 127")
            }
            Self::InvalidGainRange { min_gain, max_gain } => {
                write!(
                    f,
                    "增益范围 [{min_gain}, {max_gain}] 无效，须位于 0.0 至 1.0 且最小值不大于最大值"
                )
            }
            Self::DuplicateSlot { slot_id } => {
                write!(f, "槽位 {slot_id} 已存在力度缩放规范配置")
            }
            Self::SlotNotFound { slot_id } => {
                write!(f, "未找到槽位 {slot_id} 的力度缩放规范配置")
            }
            Self::EmptyBatch => {
                write!(f, "批量力度校验输入列表不能为空")
            }
        }
    }
}

impl Error for VelocityScaleError {}

pub fn gain_to_db(gain: f64) -> Option<f64> {
    if !gain.is_finite() || gain <= EPSILON {
        None
    } else {
        Some(20.0 * gain.log10())
    }
}

fn validate_unit_f64(value: f64) -> bool {
    value.is_finite() && (0.0..=1.0).contains(&value)
}

fn validate_velocity(velocity: u8) -> Result<(), VelocityScaleError> {
    if velocity > MAX_MIDI_VELOCITY {
        return Err(VelocityScaleError::InvalidVelocity { velocity });
    }
    Ok(())
}

impl ClipLaunchVelocitySpec {
    pub fn default_linear() -> Self {
        Self {
            curve_mode: VelocityCurveMode::Linear,
            sensitivity: 1.0,
            mute_threshold: 0,
            min_gain: 0.0,
            max_gain: 1.0,
        }
    }

    pub fn default_exponential(exponent: f64) -> Result<Self, VelocityScaleError> {
        let spec = Self {
            curve_mode: VelocityCurveMode::Exponential { exponent },
            sensitivity: 1.0,
            mute_threshold: 0,
            min_gain: 0.0,
            max_gain: 1.0,
        };
        spec.validate()?;
        Ok(spec)
    }

    pub fn with_fixed_gain(gain: f64, mute_threshold: u8) -> Result<Self, VelocityScaleError> {
        let spec = Self {
            curve_mode: VelocityCurveMode::Fixed { gain },
            sensitivity: 1.0,
            mute_threshold,
            min_gain: 0.0,
            max_gain: 1.0,
        };
        spec.validate()?;
        Ok(spec)
    }

    pub fn validate(&self) -> Result<(), VelocityScaleError> {
        if !validate_unit_f64(self.sensitivity) {
            return Err(VelocityScaleError::InvalidSensitivity {
                value: self.sensitivity,
            });
        }
        if self.mute_threshold > MAX_MIDI_VELOCITY {
            return Err(VelocityScaleError::InvalidMuteThreshold {
                threshold: self.mute_threshold,
            });
        }
        if !validate_unit_f64(self.min_gain)
            || !validate_unit_f64(self.max_gain)
            || self.min_gain > self.max_gain
        {
            return Err(VelocityScaleError::InvalidGainRange {
                min_gain: self.min_gain,
                max_gain: self.max_gain,
            });
        }
        match self.curve_mode {
            VelocityCurveMode::Linear => Ok(()),
            VelocityCurveMode::Exponential { exponent } => {
                if !exponent.is_finite() || !(MIN_EXPONENT..=MAX_EXPONENT).contains(&exponent) {
                    return Err(VelocityScaleError::InvalidExponent { value: exponent });
                }
                Ok(())
            }
            VelocityCurveMode::Fixed { gain } => {
                if !validate_unit_f64(gain) {
                    return Err(VelocityScaleError::InvalidFixedGain { value: gain });
                }
                Ok(())
            }
        }
    }

    pub fn evaluate(&self, velocity: u8) -> Result<ScaledLaunchOutput, VelocityScaleError> {
        self.validate()?;
        validate_velocity(velocity)?;

        let normalized_input = f64::from(velocity) / f64::from(MAX_MIDI_VELOCITY);

        if velocity == 0 {
            return Ok(ScaledLaunchOutput {
                raw_velocity: velocity,
                normalized_input,
                curved_factor: 0.0,
                effective_gain: 0.0,
                gain_db: None,
                muted: true,
                reason: LaunchDecisionReason::MutedByZeroVelocity,
            });
        }

        if velocity <= self.mute_threshold {
            return Ok(ScaledLaunchOutput {
                raw_velocity: velocity,
                normalized_input,
                curved_factor: 0.0,
                effective_gain: 0.0,
                gain_db: None,
                muted: true,
                reason: LaunchDecisionReason::MutedByThreshold,
            });
        }

        let effective_input = if self.mute_threshold == 0 {
            normalized_input
        } else {
            let span = f64::from(MAX_MIDI_VELOCITY - self.mute_threshold);
            let shifted = f64::from(velocity - self.mute_threshold);
            if span <= EPSILON { 0.0 } else { shifted / span }
        };

        let raw_curve = match self.curve_mode {
            VelocityCurveMode::Linear => effective_input,
            VelocityCurveMode::Exponential { exponent } => effective_input.powf(exponent),
            VelocityCurveMode::Fixed { gain } => gain,
        };

        let curved_factor = match self.curve_mode {
            VelocityCurveMode::Fixed { .. } => raw_curve.clamp(0.0, 1.0),
            VelocityCurveMode::Linear | VelocityCurveMode::Exponential { .. } => {
                let blended = (1.0 - self.sensitivity) + self.sensitivity * raw_curve;
                blended.clamp(0.0, 1.0)
            }
        };

        let mapped_gain = self.min_gain + (self.max_gain - self.min_gain) * curved_factor;
        let effective_gain = mapped_gain.clamp(self.min_gain, self.max_gain);
        let gain_db = gain_to_db(effective_gain);
        let muted = effective_gain <= EPSILON;

        Ok(ScaledLaunchOutput {
            raw_velocity: velocity,
            normalized_input,
            curved_factor,
            effective_gain,
            gain_db,
            muted,
            reason: if muted {
                LaunchDecisionReason::MutedByThreshold
            } else {
                LaunchDecisionReason::Triggered
            },
        })
    }

    pub fn evaluate_batch(
        &self,
        velocities: &[u8],
    ) -> Result<Vec<ScaledLaunchOutput>, VelocityScaleError> {
        if velocities.is_empty() {
            return Err(VelocityScaleError::EmptyBatch);
        }
        self.validate()?;
        let mut results = Vec::with_capacity(velocities.len());
        for &velocity in velocities {
            results.push(self.evaluate(velocity)?);
        }
        Ok(results)
    }

    pub fn build_lookup_table(&self) -> Result<[f64; 128], VelocityScaleError> {
        self.validate()?;
        let mut table = [0.0; 128];
        for (idx, entry) in table.iter_mut().enumerate() {
            let velocity = u8::try_from(idx).map_err(|_| VelocityScaleError::InvalidVelocity {
                velocity: MAX_MIDI_VELOCITY,
            })?;
            *entry = self.evaluate(velocity)?.effective_gain;
        }
        Ok(table)
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct VelocityScaleRegistry {
    slots: BTreeMap<u16, ClipLaunchVelocitySpec>,
}

impl VelocityScaleRegistry {
    pub fn new() -> Self {
        Self {
            slots: BTreeMap::new(),
        }
    }

    pub fn register(
        &mut self,
        slot_id: u16,
        spec: ClipLaunchVelocitySpec,
    ) -> Result<(), VelocityScaleError> {
        spec.validate()?;
        if self.slots.contains_key(&slot_id) {
            return Err(VelocityScaleError::DuplicateSlot { slot_id });
        }
        self.slots.insert(slot_id, spec);
        Ok(())
    }

    pub fn upsert(
        &mut self,
        slot_id: u16,
        spec: ClipLaunchVelocitySpec,
    ) -> Result<Option<ClipLaunchVelocitySpec>, VelocityScaleError> {
        spec.validate()?;
        Ok(self.slots.insert(slot_id, spec))
    }

    pub fn get(&self, slot_id: u16) -> Option<&ClipLaunchVelocitySpec> {
        self.slots.get(&slot_id)
    }

    pub fn remove(&mut self, slot_id: u16) -> Option<ClipLaunchVelocitySpec> {
        self.slots.remove(&slot_id)
    }

    pub fn slot_ids(&self) -> BTreeSet<u16> {
        self.slots.keys().copied().collect()
    }

    pub fn validate_all(&self) -> Result<(), VelocityScaleError> {
        for spec in self.slots.values() {
            spec.validate()?;
        }
        Ok(())
    }

    pub fn evaluate_slot(
        &self,
        slot_id: u16,
        velocity: u8,
    ) -> Result<ScaledLaunchOutput, VelocityScaleError> {
        let spec = self
            .slots
            .get(&slot_id)
            .ok_or(VelocityScaleError::SlotNotFound { slot_id })?;
        spec.evaluate(velocity)
    }

    pub fn evaluate_scene_triggers(
        &self,
        triggers: &BTreeMap<u16, u8>,
    ) -> Result<LaunchSpecBatchReport, VelocityScaleError> {
        if triggers.is_empty() {
            return Err(VelocityScaleError::EmptyBatch);
        }

        let mut slot_gains = BTreeMap::new();
        let mut active_slots = BTreeSet::new();
        let mut muted_slots = BTreeSet::new();
        let mut triggered_count = 0usize;
        let mut muted_count = 0usize;

        for (&slot_id, &velocity) in triggers {
            let output = self.evaluate_slot(slot_id, velocity)?;
            slot_gains.insert(slot_id, output.effective_gain);
            if output.muted {
                muted_slots.insert(slot_id);
                muted_count += 1;
            } else {
                active_slots.insert(slot_id);
                triggered_count += 1;
            }
        }

        Ok(LaunchSpecBatchReport {
            total_slots: triggers.len(),
            triggered_count,
            muted_count,
            slot_gains,
            active_slots,
            muted_slots,
        })
    }
}

#[cfg(test)]
mod tests;

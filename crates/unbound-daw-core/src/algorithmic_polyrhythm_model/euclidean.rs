use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{
    MAX_EUCLIDEAN_STEPS, MAX_POLYMETER_VALUE, MAX_RATCHET_MULTIPLIER, MIN_POLYMETER_VALUE,
    MIN_RATCHET_MULTIPLIER, ModelValidationError,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct PolymeterRatio {
    pub numerator: u8,
    pub denominator: u8,
}

impl Default for PolymeterRatio {
    fn default() -> Self {
        Self {
            numerator: 1,
            denominator: 1,
        }
    }
}

impl PolymeterRatio {
    pub const fn gcd_u8(mut a: u8, mut b: u8) -> u8 {
        while b != 0 {
            let r = a % b;
            a = b;
            b = r;
        }
        a
    }

    pub fn new(numerator: u8, denominator: u8) -> Result<Self, ModelValidationError> {
        let raw = Self {
            numerator,
            denominator,
        };
        raw.normalized()
    }

    pub fn validate(&self) -> Result<(), ModelValidationError> {
        if self.numerator < MIN_POLYMETER_VALUE
            || self.numerator > MAX_POLYMETER_VALUE
            || self.denominator < MIN_POLYMETER_VALUE
            || self.denominator > MAX_POLYMETER_VALUE
        {
            return Err(ModelValidationError::InvalidPolymeterRatio {
                numerator: self.numerator,
                denominator: self.denominator,
            });
        }
        Ok(())
    }

    pub fn normalized(&self) -> Result<Self, ModelValidationError> {
        self.validate()?;
        let divisor = Self::gcd_u8(self.numerator, self.denominator);
        Ok(Self {
            numerator: self.numerator / divisor,
            denominator: self.denominator / divisor,
        })
    }

    pub fn as_f64(&self) -> f64 {
        f64::from(self.numerator) / f64::from(self.denominator)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum RatchetDecayCurve {
    Flat,
    #[default]
    Linear,
    Exponential,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct RatchetSpec {
    pub multiplier: u8,
    pub decay_curve: RatchetDecayCurve,
    pub decay_amount: f32,
}

impl Default for RatchetSpec {
    fn default() -> Self {
        Self {
            multiplier: MIN_RATCHET_MULTIPLIER,
            decay_curve: RatchetDecayCurve::Linear,
            decay_amount: 0.25,
        }
    }
}

impl RatchetSpec {
    pub fn validate(&self) -> Result<(), ModelValidationError> {
        if self.multiplier < MIN_RATCHET_MULTIPLIER || self.multiplier > MAX_RATCHET_MULTIPLIER {
            return Err(ModelValidationError::InvalidRatchetMultiplier {
                multiplier: self.multiplier,
                min: MIN_RATCHET_MULTIPLIER,
                max: MAX_RATCHET_MULTIPLIER,
            });
        }
        if !self.decay_amount.is_finite() || !(0.0..=1.0).contains(&self.decay_amount) {
            return Err(ModelValidationError::InvalidRatchetDecay {
                decay: self.decay_amount,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct StepProbabilityOverride {
    #[serde(default)]
    pub overrides: BTreeMap<u8, f32>,
}

impl StepProbabilityOverride {
    pub fn set(&mut self, step: u8, probability: f32) -> Result<(), ModelValidationError> {
        if !probability.is_finite() || !(0.0..=1.0).contains(&probability) {
            return Err(ModelValidationError::InvalidProbability {
                field: "step_probability_override",
                value: probability,
            });
        }
        self.overrides.insert(step, probability);
        Ok(())
    }

    pub fn probability_for_step(&self, step: u8, base_probability: f32) -> f32 {
        self.overrides
            .get(&step)
            .copied()
            .unwrap_or(base_probability)
    }

    pub fn validate_for_steps(&self, steps: u8) -> Result<(), ModelValidationError> {
        for (&step, &probability) in &self.overrides {
            if step >= steps {
                return Err(ModelValidationError::InvalidStepOverrideIndex { step, steps });
            }
            if !probability.is_finite() || !(0.0..=1.0).contains(&probability) {
                return Err(ModelValidationError::InvalidProbability {
                    field: "step_probability_override",
                    value: probability,
                });
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EuclideanRingSpec {
    pub steps: u8,
    pub pulses: u8,
    pub rotation: u8,
    pub base_probability: f32,
    pub accent_velocity_boost: f32,
    pub accent_every_n: u8,
    #[serde(default)]
    pub polymeter: PolymeterRatio,
    #[serde(default)]
    pub step_probabilities: StepProbabilityOverride,
    #[serde(default)]
    pub step_ratchets: BTreeMap<u8, RatchetSpec>,
}

impl Default for EuclideanRingSpec {
    fn default() -> Self {
        Self {
            steps: 16,
            pulses: 4,
            rotation: 0,
            base_probability: 1.0,
            accent_velocity_boost: 0.25,
            accent_every_n: 4,
            polymeter: PolymeterRatio::default(),
            step_probabilities: StepProbabilityOverride::default(),
            step_ratchets: BTreeMap::new(),
        }
    }
}

impl EuclideanRingSpec {
    pub fn new(steps: u8, pulses: u8, rotation: u8) -> Result<Self, ModelValidationError> {
        let spec = Self {
            steps,
            pulses,
            rotation,
            ..Self::default()
        };
        spec.validate()?;
        Ok(spec)
    }

    pub fn validate(&self) -> Result<(), ModelValidationError> {
        if self.steps == 0 || usize::from(self.steps) > MAX_EUCLIDEAN_STEPS {
            return Err(ModelValidationError::InvalidEuclideanSteps {
                steps: self.steps,
                max: MAX_EUCLIDEAN_STEPS,
            });
        }
        if self.pulses > self.steps {
            return Err(ModelValidationError::InvalidEuclideanPulses {
                pulses: self.pulses,
                steps: self.steps,
            });
        }
        if self.rotation >= self.steps {
            return Err(ModelValidationError::InvalidEuclideanRotation {
                rotation: self.rotation,
                steps: self.steps,
            });
        }
        if !self.base_probability.is_finite() || !(0.0..=1.0).contains(&self.base_probability) {
            return Err(ModelValidationError::InvalidProbability {
                field: "base_probability",
                value: self.base_probability,
            });
        }
        if !self.accent_velocity_boost.is_finite()
            || !(0.0..=1.0).contains(&self.accent_velocity_boost)
        {
            return Err(ModelValidationError::InvalidProbability {
                field: "accent_velocity_boost",
                value: self.accent_velocity_boost,
            });
        }
        self.polymeter.validate()?;
        self.step_probabilities.validate_for_steps(self.steps)?;
        for (&step, ratchet) in &self.step_ratchets {
            if step >= self.steps {
                return Err(ModelValidationError::InvalidStepOverrideIndex {
                    step,
                    steps: self.steps,
                });
            }
            ratchet.validate()?;
        }
        Ok(())
    }

    pub fn normalized(&self) -> Result<Self, ModelValidationError> {
        self.validate()?;
        let mut cloned = self.clone();
        cloned.polymeter = self.polymeter.normalized()?;
        Ok(cloned)
    }
}

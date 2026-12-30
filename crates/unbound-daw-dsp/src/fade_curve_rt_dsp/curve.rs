#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FadeCurveKind {
    Linear,
    EqualPower,
    Logarithmic,
    Exponential,
    SCurve,
    TensionScaled,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FadeCurveSpec {
    pub kind: FadeCurveKind,
    pub tension: f32,
}

impl FadeCurveSpec {
    pub const fn new(kind: FadeCurveKind, tension: f32) -> Self {
        Self { kind, tension }
    }

    pub const fn linear() -> Self {
        Self {
            kind: FadeCurveKind::Linear,
            tension: 0.0,
        }
    }

    pub const fn equal_power() -> Self {
        Self {
            kind: FadeCurveKind::EqualPower,
            tension: 0.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FadeDspError {
    ZeroLength,
    BufferLengthMismatch,
    NonFiniteParameter,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FadeEvaluator {
    pub spec: FadeCurveSpec,
}

impl FadeEvaluator {
    pub const fn new(spec: FadeCurveSpec) -> Self {
        Self { spec }
    }

    pub fn validate(&self) -> Result<(), FadeDspError> {
        if !self.spec.tension.is_finite() {
            return Err(FadeDspError::NonFiniteParameter);
        }
        Ok(())
    }

    pub fn gain_at(&self, progress: f32) -> f32 {
        let t = if progress.is_nan() || progress.is_sign_negative() && progress.is_infinite() {
            return 0.0;
        } else if progress.is_infinite() {
            return 1.0;
        } else {
            progress.clamp(0.0, 1.0)
        };

        if t <= 0.0 {
            return 0.0;
        }
        if t >= 1.0 {
            return 1.0;
        }

        let gain = match self.spec.kind {
            FadeCurveKind::Linear => t,
            FadeCurveKind::EqualPower => (t * core::f32::consts::FRAC_PI_2).sin(),
            FadeCurveKind::Logarithmic => {
                let k = 9.0_f32;
                (1.0 + k * t).ln() / (1.0 + k).ln()
            }
            FadeCurveKind::Exponential => {
                let k = 4.0_f32;
                ((k * t).exp() - 1.0) / (k.exp() - 1.0)
            }
            FadeCurveKind::SCurve => t * t * (3.0 - 2.0 * t),
            FadeCurveKind::TensionScaled => {
                let tension = if self.spec.tension.is_finite() {
                    self.spec.tension.clamp(-1.0, 1.0)
                } else {
                    0.0
                };
                let exponent = 2.0_f32.powf(-tension * 2.0);
                t.powf(exponent)
            }
        };

        if gain.is_finite() {
            gain.clamp(0.0, 1.0)
        } else {
            0.0
        }
    }

    pub fn apply_fade_in_inplace(&self, samples: &mut [f32]) -> Result<(), FadeDspError> {
        self.validate()?;
        let len = samples.len();
        if len == 0 {
            return Err(FadeDspError::ZeroLength);
        }
        if len == 1 {
            if let Some(first) = samples.first_mut() {
                *first *= self.gain_at(1.0);
            }
            return Ok(());
        }
        let inv_last = 1.0_f32 / (len - 1) as f32;
        for (idx, sample) in samples.iter_mut().enumerate() {
            let progress = idx as f32 * inv_last;
            *sample *= self.gain_at(progress);
        }
        Ok(())
    }

    pub fn apply_fade_out_inplace(&self, samples: &mut [f32]) -> Result<(), FadeDspError> {
        self.validate()?;
        let len = samples.len();
        if len == 0 {
            return Err(FadeDspError::ZeroLength);
        }
        if len == 1 {
            if let Some(first) = samples.first_mut() {
                *first *= self.gain_at(0.0);
            }
            return Ok(());
        }
        let inv_last = 1.0_f32 / (len - 1) as f32;
        for (idx, sample) in samples.iter_mut().enumerate() {
            let progress = (len - 1 - idx) as f32 * inv_last;
            *sample *= self.gain_at(progress);
        }
        Ok(())
    }
}

use serde::{Deserialize, Serialize};

use super::error::AdaptiveMusicError;

pub const MAX_RTPC_PARAMS: usize = 32;
pub const MIN_RTPC_SMOOTH_MS: f64 = 0.0;
pub const MAX_RTPC_SMOOTH_MS: f64 = 5_000.0;
pub const MIN_RTPC_CURVE_Y: f64 = 0.0;
pub const MAX_RTPC_CURVE_Y: f64 = 2.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct RtpcId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CurveInterpolation {
    Linear,
    SCurve,
    Logarithmic,
    Exponential,
    Step,
}

impl CurveInterpolation {
    pub fn evaluate_unit(self, u: f64) -> f64 {
        let clamped = u.clamp(0.0, 1.0);
        match self {
            Self::Linear => clamped,
            Self::SCurve => clamped * clamped * (3.0 - 2.0 * clamped),
            Self::Logarithmic => (1.0 + 9.0 * clamped).log10(),
            Self::Exponential => (10.0_f64.powf(clamped) - 1.0) / 9.0,
            Self::Step => {
                if clamped < 1.0 {
                    0.0
                } else {
                    1.0
                }
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct RtpcCurvePoint {
    pub x_norm: f64,
    pub y_value: f64,
    pub interp_to_next: CurveInterpolation,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RtpcParameterSpec {
    pub id: RtpcId,
    pub name_zh: String,
    pub min_value: f64,
    pub max_value: f64,
    pub default_value: f64,
    pub smooth_ms: f64,
}

impl RtpcParameterSpec {
    pub fn validate(&self) -> Result<(), AdaptiveMusicError> {
        if self.name_zh.trim().is_empty() {
            return Err(AdaptiveMusicError::EmptyRtpcName { rtpc_id: self.id });
        }
        if !self.min_value.is_finite() {
            return Err(AdaptiveMusicError::NonFiniteValue {
                field: "rtpc.min_value",
            });
        }
        if !self.max_value.is_finite() {
            return Err(AdaptiveMusicError::NonFiniteValue {
                field: "rtpc.max_value",
            });
        }
        if !self.default_value.is_finite() {
            return Err(AdaptiveMusicError::NonFiniteValue {
                field: "rtpc.default_value",
            });
        }
        if !self.smooth_ms.is_finite() {
            return Err(AdaptiveMusicError::NonFiniteValue {
                field: "rtpc.smooth_ms",
            });
        }
        if self.min_value >= self.max_value {
            return Err(AdaptiveMusicError::InvalidRtpcRange {
                rtpc_id: self.id,
                min_value: self.min_value,
                max_value: self.max_value,
            });
        }
        if self.default_value < self.min_value || self.default_value > self.max_value {
            return Err(AdaptiveMusicError::RtpcDefaultOutOfRange {
                rtpc_id: self.id,
                default_value: self.default_value,
                min_value: self.min_value,
                max_value: self.max_value,
            });
        }
        if !(MIN_RTPC_SMOOTH_MS..=MAX_RTPC_SMOOTH_MS).contains(&self.smooth_ms) {
            return Err(AdaptiveMusicError::ValueOutOfRange {
                field: "rtpc.smooth_ms",
                value: self.smooth_ms,
                min: MIN_RTPC_SMOOTH_MS,
                max: MAX_RTPC_SMOOTH_MS,
            });
        }
        Ok(())
    }

    pub fn normalize_value(&self, raw_value: f64) -> Result<f64, AdaptiveMusicError> {
        self.validate()?;
        if !raw_value.is_finite() {
            return Err(AdaptiveMusicError::NonFiniteValue {
                field: "rtpc.raw_value",
            });
        }
        let span = self.max_value - self.min_value;
        let normalized = ((raw_value - self.min_value) / span).clamp(0.0, 1.0);
        Ok(normalized)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RtpcLayerBinding {
    pub rtpc_id: RtpcId,
    pub points: Vec<RtpcCurvePoint>,
    pub mute_below_threshold: Option<f64>,
}

impl RtpcLayerBinding {
    pub fn validate(&self) -> Result<(), AdaptiveMusicError> {
        if self.points.is_empty() {
            return Err(AdaptiveMusicError::EmptyRtpcCurve {
                rtpc_id: self.rtpc_id,
            });
        }
        for (index, point) in self.points.iter().enumerate() {
            if !point.x_norm.is_finite()
                || !(0.0..=1.0).contains(&point.x_norm)
                || !point.y_value.is_finite()
                || !(MIN_RTPC_CURVE_Y..=MAX_RTPC_CURVE_Y).contains(&point.y_value)
            {
                return Err(AdaptiveMusicError::InvalidRtpcCurvePoint {
                    rtpc_id: self.rtpc_id,
                    index,
                });
            }
            if index > 0 && self.points[index - 1].x_norm >= point.x_norm {
                return Err(AdaptiveMusicError::NonMonotonicRtpcCurve {
                    rtpc_id: self.rtpc_id,
                    index,
                });
            }
        }
        if let Some(threshold) = self.mute_below_threshold {
            if !threshold.is_finite() {
                return Err(AdaptiveMusicError::NonFiniteValue {
                    field: "rtpc_binding.mute_below_threshold",
                });
            }
            if !(MIN_RTPC_CURVE_Y..=MAX_RTPC_CURVE_Y).contains(&threshold) {
                return Err(AdaptiveMusicError::ValueOutOfRange {
                    field: "rtpc_binding.mute_below_threshold",
                    value: threshold,
                    min: MIN_RTPC_CURVE_Y,
                    max: MAX_RTPC_CURVE_Y,
                });
            }
        }
        Ok(())
    }

    pub fn evaluate_with_spec(
        &self,
        raw_value: f64,
        spec: &RtpcParameterSpec,
    ) -> Result<f64, AdaptiveMusicError> {
        if self.rtpc_id != spec.id {
            return Err(AdaptiveMusicError::RtpcBindingSpecMismatch {
                binding_id: self.rtpc_id,
                spec_id: spec.id,
            });
        }
        self.validate()?;
        let x_norm = spec.normalize_value(raw_value)?;
        let Some(first) = self.points.first() else {
            return Err(AdaptiveMusicError::EmptyRtpcCurve {
                rtpc_id: self.rtpc_id,
            });
        };
        let Some(last) = self.points.last() else {
            return Err(AdaptiveMusicError::EmptyRtpcCurve {
                rtpc_id: self.rtpc_id,
            });
        };

        let raw_y = if x_norm <= first.x_norm {
            first.y_value
        } else if x_norm >= last.x_norm {
            last.y_value
        } else {
            let mut evaluated = last.y_value;
            for pair in self.points.windows(2) {
                let p0 = pair[0];
                let p1 = pair[1];
                if x_norm >= p0.x_norm && x_norm <= p1.x_norm {
                    let span = p1.x_norm - p0.x_norm;
                    let u = if span > 0.0 {
                        ((x_norm - p0.x_norm) / span).clamp(0.0, 1.0)
                    } else {
                        1.0
                    };
                    let t = p0.interp_to_next.evaluate_unit(u);
                    evaluated = p0.y_value + (p1.y_value - p0.y_value) * t;
                    break;
                }
            }
            evaluated
        };

        if let Some(threshold) = self.mute_below_threshold
            && raw_y < threshold
        {
            return Ok(0.0);
        }
        Ok(raw_y)
    }
}

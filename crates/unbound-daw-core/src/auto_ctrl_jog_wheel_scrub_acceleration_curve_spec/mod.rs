use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const DEFAULT_MIN_DETENT_COUNT: usize = 1;
const MIN_LUT_POINTS: usize = 2;
const MAX_LUT_POINTS: usize = 4096;
const HYBRID_SHUTTLE_RATIO_THRESHOLD: f64 = 0.72;
const EPSILON: f64 = 1e-12;

#[derive(Debug, Clone, PartialEq)]
pub enum JogWheelScrubError {
    NonFiniteParameter { field: String },
    NonPositiveParameter { field: String, value: f64 },
    NegativeParameter { field: String, value: f64 },
    InvalidRange { field: String, low: f64, high: f64 },
    InvalidUnitInterval { field: String, value: f64 },
    InvalidDetentTable { reason: String },
    ZeroTicksPerRevolution,
    InvalidLutPointCount { count: usize },
    EmptyProfileId,
    DuplicateProfileId { id: String },
    ProfileNotFound { id: String },
}

impl fmt::Display for JogWheelScrubError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonFiniteParameter { field } => {
                write!(f, "参数 {field} 必须为有限数值")
            }
            Self::NonPositiveParameter { field, value } => {
                write!(f, "参数 {field} 必须大于零，当前值：{value}")
            }
            Self::NegativeParameter { field, value } => {
                write!(f, "参数 {field} 不能为负数，当前值：{value}")
            }
            Self::InvalidRange { field, low, high } => {
                write!(f, "参数 {field} 范围无效：下界 {low} 不得大于上界 {high}")
            }
            Self::InvalidUnitInterval { field, value } => {
                write!(f, "参数 {field} 必须位于区间 [0.0, 1.0]，当前值：{value}")
            }
            Self::InvalidDetentTable { reason } => {
                write!(f, "穿梭档位倍速表无效：{reason}")
            }
            Self::ZeroTicksPerRevolution => {
                write!(f, "每圈编码器脉冲数必须大于零")
            }
            Self::InvalidLutPointCount { count } => {
                write!(
                    f,
                    "加速曲线采样点数必须在 {MIN_LUT_POINTS} 至 {MAX_LUT_POINTS} 之间，当前值：{count}"
                )
            }
            Self::EmptyProfileId => {
                write!(f, "飞梭轮曲线配置标识不能为空")
            }
            Self::DuplicateProfileId { id } => {
                write!(f, "飞梭轮曲线配置已存在：{id}")
            }
            Self::ProfileNotFound { id } => {
                write!(f, "未找到飞梭轮曲线配置：{id}")
            }
        }
    }
}

impl core::error::Error for JogWheelScrubError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ScrubWheelMode {
    Jog,
    Shuttle,
    HybridAuto,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AccelerationCurveKind {
    Linear,
    Power,
    Exponential,
    SCurve,
    StepDetent,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ScrubAccelerationCurveSpec {
    pub curve_kind: AccelerationCurveKind,
    pub base_ticks_per_second: f64,
    pub min_angular_velocity_dps: f64,
    pub max_angular_velocity_dps: f64,
    pub min_multiplier: f64,
    pub max_multiplier: f64,
    pub exponent: f64,
    pub deadzone_dps: f64,
    pub velocity_smoothing_alpha: f64,
    pub shuttle_detent_multipliers: Vec<f64>,
}

impl Default for ScrubAccelerationCurveSpec {
    fn default() -> Self {
        Self {
            curve_kind: AccelerationCurveKind::Power,
            base_ticks_per_second: 120.0,
            min_angular_velocity_dps: 15.0,
            max_angular_velocity_dps: 720.0,
            min_multiplier: 0.25,
            max_multiplier: 16.0,
            exponent: 2.0,
            deadzone_dps: 4.0,
            velocity_smoothing_alpha: 0.35,
            shuttle_detent_multipliers: vec![0.25, 0.5, 1.0, 2.0, 4.0, 8.0, 16.0],
        }
    }
}

impl ScrubAccelerationCurveSpec {
    pub fn validate(&self) -> Result<(), JogWheelScrubError> {
        ensure_positive_finite("base_ticks_per_second", self.base_ticks_per_second)?;
        ensure_non_negative_finite("min_angular_velocity_dps", self.min_angular_velocity_dps)?;
        ensure_positive_finite("max_angular_velocity_dps", self.max_angular_velocity_dps)?;
        if self.min_angular_velocity_dps > self.max_angular_velocity_dps {
            return Err(JogWheelScrubError::InvalidRange {
                field: "angular_velocity_dps".to_owned(),
                low: self.min_angular_velocity_dps,
                high: self.max_angular_velocity_dps,
            });
        }
        ensure_positive_finite("min_multiplier", self.min_multiplier)?;
        ensure_positive_finite("max_multiplier", self.max_multiplier)?;
        if self.min_multiplier > self.max_multiplier {
            return Err(JogWheelScrubError::InvalidRange {
                field: "multiplier".to_owned(),
                low: self.min_multiplier,
                high: self.max_multiplier,
            });
        }
        ensure_positive_finite("exponent", self.exponent)?;
        ensure_non_negative_finite("deadzone_dps", self.deadzone_dps)?;
        if self.deadzone_dps >= self.max_angular_velocity_dps {
            return Err(JogWheelScrubError::InvalidRange {
                field: "deadzone_dps".to_owned(),
                low: self.deadzone_dps,
                high: self.max_angular_velocity_dps,
            });
        }
        ensure_finite("velocity_smoothing_alpha", self.velocity_smoothing_alpha)?;
        if self.velocity_smoothing_alpha <= 0.0 || self.velocity_smoothing_alpha > 1.0 {
            return Err(JogWheelScrubError::InvalidUnitInterval {
                field: "velocity_smoothing_alpha".to_owned(),
                value: self.velocity_smoothing_alpha,
            });
        }
        if self.shuttle_detent_multipliers.len() < DEFAULT_MIN_DETENT_COUNT {
            return Err(JogWheelScrubError::InvalidDetentTable {
                reason: "档位数量不能少于 1".to_owned(),
            });
        }
        let mut prev = 0.0;
        for (idx, value) in self.shuttle_detent_multipliers.iter().copied().enumerate() {
            if !value.is_finite() || value <= 0.0 {
                return Err(JogWheelScrubError::InvalidDetentTable {
                    reason: format!("第 {idx} 档倍速必须为大于零的有限值"),
                });
            }
            if idx > 0 && value < prev {
                return Err(JogWheelScrubError::InvalidDetentTable {
                    reason: format!("第 {idx} 档倍速 {value} 小于前一档 {prev}"),
                });
            }
            prev = value;
        }
        Ok(())
    }

    pub fn normalized_ratio(&self, abs_velocity_dps: f64) -> Result<f64, JogWheelScrubError> {
        ensure_non_negative_finite("abs_velocity_dps", abs_velocity_dps)?;
        if abs_velocity_dps <= self.deadzone_dps {
            return Ok(0.0);
        }
        let effective_min = self.min_angular_velocity_dps.max(self.deadzone_dps);
        let span = self.max_angular_velocity_dps - effective_min;
        if span <= EPSILON {
            return Ok(1.0);
        }
        Ok(((abs_velocity_dps - effective_min) / span).clamp(0.0, 1.0))
    }

    pub fn multiplier_for_ratio(&self, ratio: f64) -> Result<f64, JogWheelScrubError> {
        self.validate()?;
        ensure_finite("ratio", ratio)?;
        if !(0.0..=1.0).contains(&ratio) {
            return Err(JogWheelScrubError::InvalidUnitInterval {
                field: "ratio".to_owned(),
                value: ratio,
            });
        }
        let shaped = match self.curve_kind {
            AccelerationCurveKind::Linear => ratio,
            AccelerationCurveKind::Power => ratio.powf(self.exponent),
            AccelerationCurveKind::Exponential => {
                let denom = self.exponent.exp() - 1.0;
                if denom.abs() <= EPSILON {
                    ratio
                } else {
                    ((self.exponent * ratio).exp() - 1.0) / denom
                }
            }
            AccelerationCurveKind::SCurve => {
                let smooth = ratio * ratio * (3.0 - 2.0 * ratio);
                smooth.powf(self.exponent)
            }
            AccelerationCurveKind::StepDetent => {
                let steps = self.shuttle_detent_multipliers.len();
                let max_index = steps.saturating_sub(1);
                let index = ((ratio * max_index as f64).round() as usize).min(max_index);
                let first = self.shuttle_detent_multipliers[0];
                let last = self.shuttle_detent_multipliers[max_index];
                let span = last - first;
                if span <= EPSILON {
                    0.0
                } else {
                    ((self.shuttle_detent_multipliers[index] - first) / span).clamp(0.0, 1.0)
                }
            }
        };
        let clamped = shaped.clamp(0.0, 1.0);
        Ok(self.min_multiplier + (self.max_multiplier - self.min_multiplier) * clamped)
    }

    pub fn sample_curve_lut(
        &self,
        point_count: usize,
    ) -> Result<Vec<(f64, f64)>, JogWheelScrubError> {
        self.validate()?;
        if !(MIN_LUT_POINTS..=MAX_LUT_POINTS).contains(&point_count) {
            return Err(JogWheelScrubError::InvalidLutPointCount { count: point_count });
        }
        let mut points = Vec::with_capacity(point_count);
        let denom = (point_count - 1) as f64;
        for idx in 0..point_count {
            let ratio = idx as f64 / denom;
            let mult = self.multiplier_for_ratio(ratio)?;
            points.push((ratio, mult));
        }
        Ok(points)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct JogWheelInputSample {
    pub delta_ticks: i32,
    pub ticks_per_revolution: u32,
    pub delta_time_ms: f64,
    pub fine_modifier_active: bool,
    pub coarse_modifier_active: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScrubMotionOutput {
    pub raw_angular_velocity_dps: f64,
    pub smoothed_angular_velocity_dps: f64,
    pub effective_multiplier: f64,
    pub scrub_delta_frames: f64,
    pub shuttle_playback_rate: f64,
    pub resolved_mode: ScrubWheelMode,
    pub is_in_deadzone: bool,
    pub is_saturated: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct JogWheelScrubEvaluator {
    mode: ScrubWheelMode,
    spec: ScrubAccelerationCurveSpec,
    sample_rate_hz: f64,
    frames_per_revolution: f64,
    fine_modifier_scale: f64,
    coarse_modifier_scale: f64,
    smoothed_velocity_dps: f64,
    last_shuttle_detent_index: Option<usize>,
    accumulated_frames: f64,
}

impl JogWheelScrubEvaluator {
    pub fn new(
        mode: ScrubWheelMode,
        spec: ScrubAccelerationCurveSpec,
        sample_rate_hz: f64,
        frames_per_revolution: f64,
        fine_modifier_scale: f64,
        coarse_modifier_scale: f64,
    ) -> Result<Self, JogWheelScrubError> {
        spec.validate()?;
        ensure_positive_finite("sample_rate_hz", sample_rate_hz)?;
        ensure_positive_finite("frames_per_revolution", frames_per_revolution)?;
        ensure_positive_finite("fine_modifier_scale", fine_modifier_scale)?;
        ensure_positive_finite("coarse_modifier_scale", coarse_modifier_scale)?;
        Ok(Self {
            mode,
            spec,
            sample_rate_hz,
            frames_per_revolution,
            fine_modifier_scale,
            coarse_modifier_scale,
            smoothed_velocity_dps: 0.0,
            last_shuttle_detent_index: None,
            accumulated_frames: 0.0,
        })
    }

    pub fn mode(&self) -> ScrubWheelMode {
        self.mode
    }

    pub fn spec(&self) -> &ScrubAccelerationCurveSpec {
        &self.spec
    }

    pub fn smoothed_velocity_dps(&self) -> f64 {
        self.smoothed_velocity_dps
    }

    pub fn last_shuttle_detent_index(&self) -> Option<usize> {
        self.last_shuttle_detent_index
    }

    pub fn accumulated_frames(&self) -> f64 {
        self.accumulated_frames
    }

    pub fn reset_motion_state(&mut self) {
        self.smoothed_velocity_dps = 0.0;
        self.last_shuttle_detent_index = None;
        self.accumulated_frames = 0.0;
    }

    pub fn evaluate_jog_sample(
        &mut self,
        sample: &JogWheelInputSample,
    ) -> Result<ScrubMotionOutput, JogWheelScrubError> {
        if sample.ticks_per_revolution == 0 {
            return Err(JogWheelScrubError::ZeroTicksPerRevolution);
        }
        ensure_positive_finite("delta_time_ms", sample.delta_time_ms)?;
        let delta_sec = sample.delta_time_ms / 1000.0;
        let degrees =
            (f64::from(sample.delta_ticks) / f64::from(sample.ticks_per_revolution)) * 360.0;
        let raw_velocity_dps = degrees / delta_sec;
        let alpha = self.spec.velocity_smoothing_alpha;
        let smoothed_velocity_dps =
            alpha * raw_velocity_dps + (1.0 - alpha) * self.smoothed_velocity_dps;
        self.smoothed_velocity_dps = smoothed_velocity_dps;

        let abs_velocity = smoothed_velocity_dps.abs();
        let is_in_deadzone = abs_velocity <= self.spec.deadzone_dps;
        if is_in_deadzone {
            return Ok(ScrubMotionOutput {
                raw_angular_velocity_dps: raw_velocity_dps,
                smoothed_angular_velocity_dps: smoothed_velocity_dps,
                effective_multiplier: 0.0,
                scrub_delta_frames: 0.0,
                shuttle_playback_rate: 0.0,
                resolved_mode: self.mode,
                is_in_deadzone: true,
                is_saturated: false,
            });
        }

        let ratio = self.spec.normalized_ratio(abs_velocity)?;
        let is_saturated = abs_velocity >= self.spec.max_angular_velocity_dps;
        let mut multiplier = self.spec.multiplier_for_ratio(ratio)?;
        if sample.fine_modifier_active && !sample.coarse_modifier_active {
            multiplier *= self.fine_modifier_scale;
        } else if sample.coarse_modifier_active && !sample.fine_modifier_active {
            multiplier *= self.coarse_modifier_scale;
        }

        let resolved_mode = match self.mode {
            ScrubWheelMode::HybridAuto => {
                if ratio >= HYBRID_SHUTTLE_RATIO_THRESHOLD {
                    ScrubWheelMode::Shuttle
                } else {
                    ScrubWheelMode::Jog
                }
            }
            other => other,
        };

        let sign = if smoothed_velocity_dps >= 0.0 {
            1.0
        } else {
            -1.0
        };
        let base_frames = (f64::from(sample.delta_ticks) / f64::from(sample.ticks_per_revolution))
            * self.frames_per_revolution;
        let scrub_delta_frames = base_frames * multiplier;
        self.accumulated_frames += scrub_delta_frames;

        let shuttle_playback_rate = if resolved_mode == ScrubWheelMode::Shuttle {
            sign * self.nearest_detent_rate(ratio)
        } else {
            let max_rate = (self.spec.base_ticks_per_second / self.sample_rate_hz) * multiplier;
            sign * max_rate.max(0.0)
        };

        Ok(ScrubMotionOutput {
            raw_angular_velocity_dps: raw_velocity_dps,
            smoothed_angular_velocity_dps: smoothed_velocity_dps,
            effective_multiplier: multiplier,
            scrub_delta_frames,
            shuttle_playback_rate,
            resolved_mode,
            is_in_deadzone: false,
            is_saturated,
        })
    }

    pub fn evaluate_shuttle_deflection(
        &mut self,
        deflection: f64,
    ) -> Result<ScrubMotionOutput, JogWheelScrubError> {
        ensure_finite("deflection", deflection)?;
        let clamped = deflection.clamp(-1.0, 1.0);
        let abs_deflection = clamped.abs();
        let deadzone_ratio =
            (self.spec.deadzone_dps / self.spec.max_angular_velocity_dps).clamp(0.0, 0.99);
        if abs_deflection <= deadzone_ratio {
            self.last_shuttle_detent_index = None;
            return Ok(ScrubMotionOutput {
                raw_angular_velocity_dps: 0.0,
                smoothed_angular_velocity_dps: 0.0,
                effective_multiplier: 0.0,
                scrub_delta_frames: 0.0,
                shuttle_playback_rate: 0.0,
                resolved_mode: ScrubWheelMode::Shuttle,
                is_in_deadzone: true,
                is_saturated: false,
            });
        }

        let span = 1.0 - deadzone_ratio;
        let ratio = ((abs_deflection - deadzone_ratio) / span).clamp(0.0, 1.0);
        let detents = &self.spec.shuttle_detent_multipliers;
        let max_index = detents.len().saturating_sub(1);
        let index = ((ratio * max_index as f64).round() as usize).min(max_index);
        self.last_shuttle_detent_index = Some(index);

        let sign = if clamped >= 0.0 { 1.0 } else { -1.0 };
        let rate = detents[index];
        let angular_velocity = clamped * self.spec.max_angular_velocity_dps;
        self.smoothed_velocity_dps = angular_velocity;

        Ok(ScrubMotionOutput {
            raw_angular_velocity_dps: angular_velocity,
            smoothed_angular_velocity_dps: angular_velocity,
            effective_multiplier: rate,
            scrub_delta_frames: sign * rate * (self.frames_per_revolution / 360.0),
            shuttle_playback_rate: sign * rate,
            resolved_mode: ScrubWheelMode::Shuttle,
            is_in_deadzone: false,
            is_saturated: abs_deflection >= 1.0,
        })
    }

    fn nearest_detent_rate(&mut self, ratio: f64) -> f64 {
        let detents = &self.spec.shuttle_detent_multipliers;
        let max_index = detents.len().saturating_sub(1);
        let index = ((ratio.clamp(0.0, 1.0) * max_index as f64).round() as usize).min(max_index);
        self.last_shuttle_detent_index = Some(index);
        detents[index]
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ScrubCurveProfileRegistry {
    profiles: BTreeMap<String, ScrubAccelerationCurveSpec>,
}

impl ScrubCurveProfileRegistry {
    pub fn new() -> Self {
        Self {
            profiles: BTreeMap::new(),
        }
    }

    pub fn register(
        &mut self,
        id: &str,
        spec: ScrubAccelerationCurveSpec,
    ) -> Result<(), JogWheelScrubError> {
        let trimmed = id.trim();
        if trimmed.is_empty() {
            return Err(JogWheelScrubError::EmptyProfileId);
        }
        spec.validate()?;
        if self.profiles.contains_key(trimmed) {
            return Err(JogWheelScrubError::DuplicateProfileId {
                id: trimmed.to_owned(),
            });
        }
        self.profiles.insert(trimmed.to_owned(), spec);
        Ok(())
    }

    pub fn get(&self, id: &str) -> Result<&ScrubAccelerationCurveSpec, JogWheelScrubError> {
        self.profiles
            .get(id.trim())
            .ok_or_else(|| JogWheelScrubError::ProfileNotFound {
                id: id.trim().to_owned(),
            })
    }

    pub fn remove(&mut self, id: &str) -> Result<ScrubAccelerationCurveSpec, JogWheelScrubError> {
        self.profiles
            .remove(id.trim())
            .ok_or_else(|| JogWheelScrubError::ProfileNotFound {
                id: id.trim().to_owned(),
            })
    }

    pub fn profile_ids(&self) -> BTreeSet<String> {
        self.profiles.keys().cloned().collect()
    }

    pub fn len(&self) -> usize {
        self.profiles.len()
    }

    pub fn is_empty(&self) -> bool {
        self.profiles.is_empty()
    }

    pub fn register_builtin_presets(&mut self) -> Result<(), JogWheelScrubError> {
        let presets = [
            (
                "precision_edit",
                ScrubAccelerationCurveSpec {
                    curve_kind: AccelerationCurveKind::SCurve,
                    base_ticks_per_second: 60.0,
                    min_angular_velocity_dps: 10.0,
                    max_angular_velocity_dps: 540.0,
                    min_multiplier: 0.125,
                    max_multiplier: 8.0,
                    exponent: 1.8,
                    deadzone_dps: 3.0,
                    velocity_smoothing_alpha: 0.25,
                    shuttle_detent_multipliers: vec![0.125, 0.25, 0.5, 1.0, 2.0, 4.0],
                },
            ),
            ("balanced_mix", ScrubAccelerationCurveSpec::default()),
            (
                "fast_timeline",
                ScrubAccelerationCurveSpec {
                    curve_kind: AccelerationCurveKind::Exponential,
                    base_ticks_per_second: 240.0,
                    min_angular_velocity_dps: 12.0,
                    max_angular_velocity_dps: 900.0,
                    min_multiplier: 0.5,
                    max_multiplier: 64.0,
                    exponent: 3.2,
                    deadzone_dps: 5.0,
                    velocity_smoothing_alpha: 0.45,
                    shuttle_detent_multipliers: vec![0.5, 1.0, 2.0, 4.0, 8.0, 16.0, 32.0, 64.0],
                },
            ),
            (
                "shuttle_broadcast",
                ScrubAccelerationCurveSpec {
                    curve_kind: AccelerationCurveKind::StepDetent,
                    base_ticks_per_second: 100.0,
                    min_angular_velocity_dps: 20.0,
                    max_angular_velocity_dps: 600.0,
                    min_multiplier: 0.25,
                    max_multiplier: 32.0,
                    exponent: 1.0,
                    deadzone_dps: 18.0,
                    velocity_smoothing_alpha: 0.5,
                    shuttle_detent_multipliers: vec![0.25, 0.5, 1.0, 2.0, 4.0, 8.0, 16.0, 32.0],
                },
            ),
        ];
        for (id, spec) in presets {
            self.register(id, spec)?;
        }
        Ok(())
    }
}

fn ensure_finite(field: &str, value: f64) -> Result<(), JogWheelScrubError> {
    if !value.is_finite() {
        return Err(JogWheelScrubError::NonFiniteParameter {
            field: field.to_owned(),
        });
    }
    Ok(())
}

fn ensure_positive_finite(field: &str, value: f64) -> Result<(), JogWheelScrubError> {
    ensure_finite(field, value)?;
    if value <= 0.0 {
        return Err(JogWheelScrubError::NonPositiveParameter {
            field: field.to_owned(),
            value,
        });
    }
    Ok(())
}

fn ensure_non_negative_finite(field: &str, value: f64) -> Result<(), JogWheelScrubError> {
    ensure_finite(field, value)?;
    if value < 0.0 {
        return Err(JogWheelScrubError::NegativeParameter {
            field: field.to_owned(),
            value,
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests;

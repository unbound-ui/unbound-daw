use std::f64::consts::FRAC_PI_2;
use std::fmt;

const DEFAULT_MIN_GAIN_DB: f64 = -60.0;
const BEZIER_SOLVE_EPS: f64 = 1e-10;
const BEZIER_NEWTON_STEPS: usize = 8;
const BEZIER_BISECT_STEPS: usize = 56;
const MIN_LOOKUP_STEPS: usize = 2;
const MAX_LOOKUP_STEPS: usize = 65_536;
const EQUAL_POWER_ZERO_EPS: f64 = 1e-12;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FadeDirection {
    FadeIn,
    FadeOut,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FadeCurvePreset {
    Linear,
    EqualPower,
    Exponential,
    Logarithmic,
    SCurve,
    CustomBezier,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BezierControlPoints {
    x1: f64,
    y1: f64,
    x2: f64,
    y2: f64,
}

impl BezierControlPoints {
    pub fn new(x1: f64, y1: f64, x2: f64, y2: f64) -> Result<Self, FadeCurveError> {
        validate_unit_value("x1", x1)?;
        validate_unit_value("y1", y1)?;
        validate_unit_value("x2", x2)?;
        validate_unit_value("y2", y2)?;
        Ok(Self { x1, y1, x2, y2 })
    }

    pub fn from_preset(preset: FadeCurvePreset) -> Self {
        match preset {
            FadeCurvePreset::Linear => Self {
                x1: 0.25,
                y1: 0.25,
                x2: 0.75,
                y2: 0.75,
            },
            FadeCurvePreset::EqualPower => Self {
                x1: 0.36,
                y1: 0.56,
                x2: 0.64,
                y2: 0.88,
            },
            FadeCurvePreset::Exponential => Self {
                x1: 0.55,
                y1: 0.05,
                x2: 0.85,
                y2: 0.25,
            },
            FadeCurvePreset::Logarithmic => Self {
                x1: 0.15,
                y1: 0.75,
                x2: 0.45,
                y2: 0.95,
            },
            FadeCurvePreset::SCurve => Self {
                x1: 0.42,
                y1: 0.0,
                x2: 0.58,
                y2: 1.0,
            },
            FadeCurvePreset::CustomBezier => Self {
                x1: 0.33,
                y1: 0.33,
                x2: 0.67,
                y2: 0.67,
            },
        }
    }

    pub fn x1(&self) -> f64 {
        self.x1
    }

    pub fn y1(&self) -> f64 {
        self.y1
    }

    pub fn x2(&self) -> f64 {
        self.x2
    }

    pub fn y2(&self) -> f64 {
        self.y2
    }

    pub fn sample_x(&self, u: f64) -> f64 {
        cubic_bezier(u, self.x1, self.x2)
    }

    pub fn sample_y(&self, u: f64) -> f64 {
        cubic_bezier(u, self.y1, self.y2)
    }

    pub fn derivative_x(&self, u: f64) -> f64 {
        cubic_bezier_derivative(u, self.x1, self.x2)
    }

    pub fn solve_u_for_x(&self, target_x: f64) -> Result<f64, FadeCurveError> {
        validate_progress(target_x)?;
        if target_x <= 0.0 {
            return Ok(0.0);
        }
        if target_x >= 1.0 {
            return Ok(1.0);
        }

        let mut u = target_x;
        for _ in 0..BEZIER_NEWTON_STEPS {
            let err = self.sample_x(u) - target_x;
            if err.abs() <= BEZIER_SOLVE_EPS {
                return Ok(u.clamp(0.0, 1.0));
            }
            let deriv = self.derivative_x(u);
            if deriv.abs() <= EQUAL_POWER_ZERO_EPS {
                break;
            }
            let next = u - err / deriv;
            if !(0.0..=1.0).contains(&next) {
                break;
            }
            u = next;
        }

        let mut low = 0.0;
        let mut high = 1.0;
        let mut mid = 0.5;
        for _ in 0..BEZIER_BISECT_STEPS {
            mid = 0.5 * (low + high);
            let x = self.sample_x(mid);
            if (x - target_x).abs() <= BEZIER_SOLVE_EPS {
                return Ok(mid);
            }
            if x < target_x {
                low = mid;
            } else {
                high = mid;
            }
        }
        Ok(mid)
    }

    pub fn evaluate_gain(
        &self,
        progress: f64,
        direction: FadeDirection,
    ) -> Result<f64, FadeCurveError> {
        validate_progress(progress)?;
        let u = self.solve_u_for_x(progress)?;
        let shaped = self.sample_y(u).clamp(0.0, 1.0);
        Ok(match direction {
            FadeDirection::FadeIn => shaped,
            FadeDirection::FadeOut => (1.0 - shaped).clamp(0.0, 1.0),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CrossfadeGains {
    out_gain: f64,
    in_gain: f64,
}

impl CrossfadeGains {
    pub fn out_gain(&self) -> f64 {
        self.out_gain
    }

    pub fn in_gain(&self) -> f64 {
        self.in_gain
    }

    pub fn total_power(&self) -> f64 {
        self.out_gain * self.out_gain + self.in_gain * self.in_gain
    }

    pub fn amplitude_sum(&self) -> f64 {
        self.out_gain + self.in_gain
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FadeSegmentSpec {
    direction: FadeDirection,
    preset: FadeCurvePreset,
    duration_samples: u64,
    sample_rate_hz: u32,
    control_points: BezierControlPoints,
    min_gain_db: f64,
}

impl FadeSegmentSpec {
    pub fn new(
        direction: FadeDirection,
        preset: FadeCurvePreset,
        duration_samples: u64,
        sample_rate_hz: u32,
        control_points: BezierControlPoints,
        min_gain_db: f64,
    ) -> Result<Self, FadeCurveError> {
        if duration_samples == 0 {
            return Err(FadeCurveError::InvalidDuration);
        }
        if sample_rate_hz == 0 {
            return Err(FadeCurveError::InvalidSampleRate {
                value: sample_rate_hz,
            });
        }
        if !min_gain_db.is_finite() || min_gain_db >= 0.0 {
            return Err(FadeCurveError::InvalidGainFloorDb { value: min_gain_db });
        }
        Ok(Self {
            direction,
            preset,
            duration_samples,
            sample_rate_hz,
            control_points,
            min_gain_db,
        })
    }

    pub fn from_preset(
        direction: FadeDirection,
        preset: FadeCurvePreset,
        duration_samples: u64,
        sample_rate_hz: u32,
    ) -> Result<Self, FadeCurveError> {
        Self::new(
            direction,
            preset,
            duration_samples,
            sample_rate_hz,
            BezierControlPoints::from_preset(preset),
            DEFAULT_MIN_GAIN_DB,
        )
    }

    pub fn direction(&self) -> FadeDirection {
        self.direction
    }

    pub fn preset(&self) -> FadeCurvePreset {
        self.preset
    }

    pub fn duration_samples(&self) -> u64 {
        self.duration_samples
    }

    pub fn sample_rate_hz(&self) -> u32 {
        self.sample_rate_hz
    }

    pub fn control_points(&self) -> BezierControlPoints {
        self.control_points
    }

    pub fn min_gain_db(&self) -> f64 {
        self.min_gain_db
    }

    pub fn duration_seconds(&self) -> f64 {
        self.duration_samples as f64 / self.sample_rate_hz as f64
    }

    pub fn evaluate_at_progress(&self, progress: f64) -> Result<f64, FadeCurveError> {
        validate_progress(progress)?;
        if self.preset == FadeCurvePreset::EqualPower {
            let gains = evaluate_equal_power_gains(progress)?;
            return Ok(match self.direction {
                FadeDirection::FadeIn => gains.in_gain(),
                FadeDirection::FadeOut => gains.out_gain(),
            });
        }
        if self.preset == FadeCurvePreset::Linear {
            return Ok(match self.direction {
                FadeDirection::FadeIn => progress,
                FadeDirection::FadeOut => 1.0 - progress,
            });
        }
        self.control_points.evaluate_gain(progress, self.direction)
    }

    pub fn evaluate_at_sample(&self, sample_offset: u64) -> Result<f64, FadeCurveError> {
        if sample_offset > self.duration_samples {
            return Err(FadeCurveError::SampleOffsetOutOfRange {
                offset: sample_offset,
                duration_samples: self.duration_samples,
            });
        }
        let progress = sample_offset as f64 / self.duration_samples as f64;
        self.evaluate_at_progress(progress)
    }

    pub fn evaluate_db_at_progress(&self, progress: f64) -> Result<f64, FadeCurveError> {
        let gain = self.evaluate_at_progress(progress)?;
        linear_gain_to_db(gain, self.min_gain_db)
    }

    pub fn build_lookup_table(&self, steps: usize) -> Result<Vec<f64>, FadeCurveError> {
        if !(MIN_LOOKUP_STEPS..=MAX_LOOKUP_STEPS).contains(&steps) {
            return Err(FadeCurveError::InvalidLookupSteps { value: steps });
        }
        let denom = (steps - 1) as f64;
        let mut table = Vec::with_capacity(steps);
        for index in 0..steps {
            let progress = index as f64 / denom;
            table.push(self.evaluate_at_progress(progress)?);
        }
        Ok(table)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CrossfadePairSpec {
    fade_out: FadeSegmentSpec,
    fade_in: FadeSegmentSpec,
    equal_power_blend: bool,
}

impl CrossfadePairSpec {
    pub fn new(
        fade_out: FadeSegmentSpec,
        fade_in: FadeSegmentSpec,
        equal_power_blend: bool,
    ) -> Result<Self, FadeCurveError> {
        if fade_out.direction() != FadeDirection::FadeOut
            || fade_in.direction() != FadeDirection::FadeIn
        {
            return Err(FadeCurveError::DirectionMismatch);
        }
        if fade_out.duration_samples() != fade_in.duration_samples() {
            return Err(FadeCurveError::CrossfadeDurationMismatch {
                out_samples: fade_out.duration_samples(),
                in_samples: fade_in.duration_samples(),
            });
        }
        if fade_out.sample_rate_hz() != fade_in.sample_rate_hz() {
            return Err(FadeCurveError::CrossfadeSampleRateMismatch {
                out_rate: fade_out.sample_rate_hz(),
                in_rate: fade_in.sample_rate_hz(),
            });
        }
        Ok(Self {
            fade_out,
            fade_in,
            equal_power_blend,
        })
    }

    pub fn equal_power(duration_samples: u64, sample_rate_hz: u32) -> Result<Self, FadeCurveError> {
        let fade_out = FadeSegmentSpec::from_preset(
            FadeDirection::FadeOut,
            FadeCurvePreset::EqualPower,
            duration_samples,
            sample_rate_hz,
        )?;
        let fade_in = FadeSegmentSpec::from_preset(
            FadeDirection::FadeIn,
            FadeCurvePreset::EqualPower,
            duration_samples,
            sample_rate_hz,
        )?;
        Self::new(fade_out, fade_in, true)
    }

    pub fn fade_out(&self) -> FadeSegmentSpec {
        self.fade_out
    }

    pub fn fade_in(&self) -> FadeSegmentSpec {
        self.fade_in
    }

    pub fn equal_power_blend(&self) -> bool {
        self.equal_power_blend
    }

    pub fn evaluate_gains(&self, progress: f64) -> Result<CrossfadeGains, FadeCurveError> {
        validate_progress(progress)?;
        if self.equal_power_blend {
            return evaluate_equal_power_gains(progress);
        }
        let out_gain = self.fade_out.evaluate_at_progress(progress)?;
        let in_gain = self.fade_in.evaluate_at_progress(progress)?;
        Ok(CrossfadeGains { out_gain, in_gain })
    }

    pub fn power_sum(&self, progress: f64) -> Result<f64, FadeCurveError> {
        Ok(self.evaluate_gains(progress)?.total_power())
    }

    pub fn verify_equal_power_tolerance(
        &self,
        steps: usize,
        max_deviation: f64,
    ) -> Result<f64, FadeCurveError> {
        if !(MIN_LOOKUP_STEPS..=MAX_LOOKUP_STEPS).contains(&steps) {
            return Err(FadeCurveError::InvalidLookupSteps { value: steps });
        }
        if !max_deviation.is_finite() || max_deviation < 0.0 {
            return Err(FadeCurveError::InvalidTolerance {
                value: max_deviation,
            });
        }
        let denom = (steps - 1) as f64;
        let mut worst_deviation = 0.0_f64;
        for index in 0..steps {
            let progress = index as f64 / denom;
            let deviation = (self.power_sum(progress)? - 1.0).abs();
            if deviation > worst_deviation {
                worst_deviation = deviation;
            }
        }
        if worst_deviation > max_deviation {
            return Err(FadeCurveError::EqualPowerDeviationExceeded {
                actual: worst_deviation,
                max_allowed: max_deviation,
            });
        }
        Ok(worst_deviation)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum FadeCurveError {
    InvalidControlPoint { axis: &'static str, value: f64 },
    InvalidProgress { value: f64 },
    InvalidDuration,
    InvalidSampleRate { value: u32 },
    InvalidLookupSteps { value: usize },
    InvalidGainFloorDb { value: f64 },
    InvalidTolerance { value: f64 },
    DirectionMismatch,
    CrossfadeDurationMismatch { out_samples: u64, in_samples: u64 },
    CrossfadeSampleRateMismatch { out_rate: u32, in_rate: u32 },
    SampleOffsetOutOfRange { offset: u64, duration_samples: u64 },
    EqualPowerDeviationExceeded { actual: f64, max_allowed: f64 },
}

impl fmt::Display for FadeCurveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidControlPoint { axis, value } => {
                write!(
                    f,
                    "贝塞尔控制点 {axis} 无效：{value}，必须在 0.0 到 1.0 之间且为有限值"
                )
            }
            Self::InvalidProgress { value } => {
                write!(
                    f,
                    "淡入淡出进度无效：{value}，必须在 0.0 到 1.0 之间且为有限值"
                )
            }
            Self::InvalidDuration => write!(f, "淡入淡出采样时长必须大于 0"),
            Self::InvalidSampleRate { value } => write!(f, "采样率无效：{value}，必须大于 0"),
            Self::InvalidLookupSteps { value } => {
                write!(
                    f,
                    "查找表步数无效：{value}，必须在 {MIN_LOOKUP_STEPS} 到 {MAX_LOOKUP_STEPS} 之间"
                )
            }
            Self::InvalidGainFloorDb { value } => {
                write!(f, "分贝下限无效：{value}，必须为小于 0.0 的有限值")
            }
            Self::InvalidTolerance { value } => {
                write!(f, "等功率容差无效：{value}，必须为非负有限值")
            }
            Self::DirectionMismatch => {
                write!(f, "交叉淡化方向不匹配：前段必须为淡出，后段必须为淡入")
            }
            Self::CrossfadeDurationMismatch {
                out_samples,
                in_samples,
            } => {
                write!(
                    f,
                    "交叉淡化采样时长不一致：淡出 {out_samples}，淡入 {in_samples}"
                )
            }
            Self::CrossfadeSampleRateMismatch { out_rate, in_rate } => {
                write!(f, "交叉淡化采样率不一致：淡出 {out_rate}，淡入 {in_rate}")
            }
            Self::SampleOffsetOutOfRange {
                offset,
                duration_samples,
            } => {
                write!(
                    f,
                    "采样偏移超出范围：偏移 {offset}，总时长 {duration_samples}"
                )
            }
            Self::EqualPowerDeviationExceeded {
                actual,
                max_allowed,
            } => {
                write!(
                    f,
                    "等功率总和偏差超限：实测 {actual:.8}，允许上限 {max_allowed:.8}"
                )
            }
        }
    }
}

impl std::error::Error for FadeCurveError {}

pub fn default_min_gain_db() -> f64 {
    DEFAULT_MIN_GAIN_DB
}

pub fn evaluate_equal_power_gains(progress: f64) -> Result<CrossfadeGains, FadeCurveError> {
    validate_progress(progress)?;
    let angle = progress * FRAC_PI_2;
    let out_gain = angle.cos().clamp(0.0, 1.0);
    let in_gain = angle.sin().clamp(0.0, 1.0);
    Ok(CrossfadeGains { out_gain, in_gain })
}

pub fn linear_gain_to_db(gain: f64, floor_db: f64) -> Result<f64, FadeCurveError> {
    if !floor_db.is_finite() || floor_db >= 0.0 {
        return Err(FadeCurveError::InvalidGainFloorDb { value: floor_db });
    }
    if !gain.is_finite() || gain < 0.0 {
        return Err(FadeCurveError::InvalidProgress { value: gain });
    }
    let floor_linear = 10.0_f64.powf(floor_db / 20.0);
    if gain <= floor_linear {
        return Ok(floor_db);
    }
    Ok(20.0 * gain.log10())
}

pub fn db_to_linear_gain(db: f64, floor_db: f64) -> Result<f64, FadeCurveError> {
    if !floor_db.is_finite() || floor_db >= 0.0 {
        return Err(FadeCurveError::InvalidGainFloorDb { value: floor_db });
    }
    if !db.is_finite() {
        return Err(FadeCurveError::InvalidGainFloorDb { value: db });
    }
    if db <= floor_db {
        return Ok(0.0);
    }
    Ok(10.0_f64.powf(db / 20.0))
}

fn validate_unit_value(axis: &'static str, value: f64) -> Result<(), FadeCurveError> {
    if !value.is_finite() || !(0.0..=1.0).contains(&value) {
        return Err(FadeCurveError::InvalidControlPoint { axis, value });
    }
    Ok(())
}

fn validate_progress(value: f64) -> Result<(), FadeCurveError> {
    if !value.is_finite() || !(0.0..=1.0).contains(&value) {
        return Err(FadeCurveError::InvalidProgress { value });
    }
    Ok(())
}

fn cubic_bezier(u: f64, p1: f64, p2: f64) -> f64 {
    let inv = 1.0 - u;
    3.0 * inv * inv * u * p1 + 3.0 * inv * u * u * p2 + u * u * u
}

fn cubic_bezier_derivative(u: f64, p1: f64, p2: f64) -> f64 {
    let inv = 1.0 - u;
    3.0 * inv * inv * p1 + 6.0 * inv * u * (p2 - p1) + 3.0 * u * u * (1.0 - p2)
}

#[cfg(test)]
mod tests;

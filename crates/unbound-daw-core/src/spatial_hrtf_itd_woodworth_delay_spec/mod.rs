use std::f64::consts::{FRAC_PI_2, PI};
use std::fmt;

#[cfg(test)]
mod tests;

const MIN_HEAD_RADIUS_M: f64 = 0.04;
const MAX_HEAD_RADIUS_M: f64 = 0.15;
const DEFAULT_HEAD_RADIUS_M: f64 = 0.0875;

const MIN_SPEED_OF_SOUND_MPS: f64 = 250.0;
const MAX_SPEED_OF_SOUND_MPS: f64 = 450.0;
const DEFAULT_SPEED_OF_SOUND_MPS: f64 = 343.0;

const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 768_000.0;

const DEFAULT_HEAD_SHADOW_ALPHA_MIN: f64 = 0.1;
const MIN_HEAD_SHADOW_THETA_MIN_DEG: f64 = 90.0;
const MAX_HEAD_SHADOW_THETA_MIN_DEG: f64 = 180.0;
const DEFAULT_HEAD_SHADOW_THETA_MIN_DEG: f64 = 150.0;

const MIN_DISTANCE_RADIUS_RATIO: f64 = 1.05;
const MAX_DISTANCE_RADIUS_RATIO: f64 = 5.0;
const DEFAULT_DISTANCE_RADIUS_RATIO: f64 = 1.15;

const ZERO_SNAP_EPSILON: f64 = 1.0e-12;

#[derive(Clone, Debug, PartialEq)]
pub enum HrtfItdSpecError {
    NonFiniteParameter {
        field: &'static str,
    },
    HeadRadiusOutOfRange {
        radius_m: f64,
        min_m: f64,
        max_m: f64,
    },
    SpeedOfSoundOutOfRange {
        speed_mps: f64,
        min_mps: f64,
        max_mps: f64,
    },
    SampleRateOutOfRange {
        sample_rate_hz: f64,
        min_hz: f64,
        max_hz: f64,
    },
    ElevationOutOfRange {
        elevation_deg: f64,
    },
    HeadShadowAlphaMinOutOfRange {
        alpha_min: f64,
    },
    HeadShadowThetaMinOutOfRange {
        theta_min_deg: f64,
    },
    DistanceRatioOutOfRange {
        ratio: f64,
        min_ratio: f64,
        max_ratio: f64,
    },
    SourceDistanceTooClose {
        distance_m: f64,
        min_distance_m: f64,
    },
    FrequencyOutOfRange {
        frequency_hz: f64,
        nyquist_hz: f64,
    },
    EmptySourceBatch,
}

impl fmt::Display for HrtfItdSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonFiniteParameter { field } => {
                write!(f, "参数「{field}」必须为有限实数")
            }
            Self::HeadRadiusOutOfRange {
                radius_m,
                min_m,
                max_m,
            } => {
                write!(
                    f,
                    "球形头模半径 {radius_m:.4} 米超出有效范围 [{min_m:.4}, {max_m:.4}] 米"
                )
            }
            Self::SpeedOfSoundOutOfRange {
                speed_mps,
                min_mps,
                max_mps,
            } => {
                write!(
                    f,
                    "声速 {speed_mps:.2} 米每秒超出有效范围 [{min_mps:.2}, {max_mps:.2}] 米每秒"
                )
            }
            Self::SampleRateOutOfRange {
                sample_rate_hz,
                min_hz,
                max_hz,
            } => {
                write!(
                    f,
                    "采样率 {sample_rate_hz:.2} 赫兹超出有效范围 [{min_hz:.2}, {max_hz:.2}] 赫兹"
                )
            }
            Self::ElevationOutOfRange { elevation_deg } => {
                write!(
                    f,
                    "仰角 {elevation_deg:.2} 度超出有效范围 [-90.00, 90.00] 度"
                )
            }
            Self::HeadShadowAlphaMinOutOfRange { alpha_min } => {
                write!(
                    f,
                    "头影最小高频增益系数 {alpha_min:.4} 超出有效范围 (0.0000, 1.0000]"
                )
            }
            Self::HeadShadowThetaMinOutOfRange { theta_min_deg } => {
                write!(
                    f,
                    "头影特征角 {theta_min_deg:.2} 度超出有效范围 [90.00, 180.00] 度"
                )
            }
            Self::DistanceRatioOutOfRange {
                ratio,
                min_ratio,
                max_ratio,
            } => {
                write!(
                    f,
                    "近场安全距离倍率 {ratio:.4} 超出有效范围 [{min_ratio:.4}, {max_ratio:.4}]"
                )
            }
            Self::SourceDistanceTooClose {
                distance_m,
                min_distance_m,
            } => {
                write!(
                    f,
                    "声源距离 {distance_m:.4} 米过近，不能小于最小安全距离 {min_distance_m:.4} 米"
                )
            }
            Self::FrequencyOutOfRange {
                frequency_hz,
                nyquist_hz,
            } => {
                write!(
                    f,
                    "评估频率 {frequency_hz:.2} 赫兹超出有效范围 [0.00, {nyquist_hz:.2}] 赫兹"
                )
            }
            Self::EmptySourceBatch => write!(f, "声源方向批次不能为空"),
        }
    }
}

impl std::error::Error for HrtfItdSpecError {}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SphericalHeadModel {
    pub head_radius_m: f64,
    pub speed_of_sound_mps: f64,
    pub alpha_min: f64,
    pub theta_min_deg: f64,
    pub min_distance_radius_ratio: f64,
}

impl SphericalHeadModel {
    pub fn standard_adult() -> Self {
        Self {
            head_radius_m: DEFAULT_HEAD_RADIUS_M,
            speed_of_sound_mps: DEFAULT_SPEED_OF_SOUND_MPS,
            alpha_min: DEFAULT_HEAD_SHADOW_ALPHA_MIN,
            theta_min_deg: DEFAULT_HEAD_SHADOW_THETA_MIN_DEG,
            min_distance_radius_ratio: DEFAULT_DISTANCE_RADIUS_RATIO,
        }
    }

    pub fn new(head_radius_m: f64, speed_of_sound_mps: f64) -> Result<Self, HrtfItdSpecError> {
        let model = Self {
            head_radius_m,
            speed_of_sound_mps,
            alpha_min: DEFAULT_HEAD_SHADOW_ALPHA_MIN,
            theta_min_deg: DEFAULT_HEAD_SHADOW_THETA_MIN_DEG,
            min_distance_radius_ratio: DEFAULT_DISTANCE_RADIUS_RATIO,
        };
        model.validate()?;
        Ok(model)
    }

    pub fn with_head_shadow_tuning(
        mut self,
        alpha_min: f64,
        theta_min_deg: f64,
    ) -> Result<Self, HrtfItdSpecError> {
        self.alpha_min = alpha_min;
        self.theta_min_deg = theta_min_deg;
        self.validate()?;
        Ok(self)
    }

    pub fn with_min_distance_radius_ratio(mut self, ratio: f64) -> Result<Self, HrtfItdSpecError> {
        self.min_distance_radius_ratio = ratio;
        self.validate()?;
        Ok(self)
    }

    pub fn validate(&self) -> Result<(), HrtfItdSpecError> {
        ensure_finite(self.head_radius_m, "头模半径")?;
        if !(MIN_HEAD_RADIUS_M..=MAX_HEAD_RADIUS_M).contains(&self.head_radius_m) {
            return Err(HrtfItdSpecError::HeadRadiusOutOfRange {
                radius_m: self.head_radius_m,
                min_m: MIN_HEAD_RADIUS_M,
                max_m: MAX_HEAD_RADIUS_M,
            });
        }

        ensure_finite(self.speed_of_sound_mps, "声速")?;
        if !(MIN_SPEED_OF_SOUND_MPS..=MAX_SPEED_OF_SOUND_MPS).contains(&self.speed_of_sound_mps) {
            return Err(HrtfItdSpecError::SpeedOfSoundOutOfRange {
                speed_mps: self.speed_of_sound_mps,
                min_mps: MIN_SPEED_OF_SOUND_MPS,
                max_mps: MAX_SPEED_OF_SOUND_MPS,
            });
        }

        ensure_finite(self.alpha_min, "头影最小高频增益系数")?;
        if !(self.alpha_min > 0.0 && self.alpha_min <= 1.0) {
            return Err(HrtfItdSpecError::HeadShadowAlphaMinOutOfRange {
                alpha_min: self.alpha_min,
            });
        }

        ensure_finite(self.theta_min_deg, "头影特征角")?;
        if !(MIN_HEAD_SHADOW_THETA_MIN_DEG..=MAX_HEAD_SHADOW_THETA_MIN_DEG)
            .contains(&self.theta_min_deg)
        {
            return Err(HrtfItdSpecError::HeadShadowThetaMinOutOfRange {
                theta_min_deg: self.theta_min_deg,
            });
        }

        ensure_finite(self.min_distance_radius_ratio, "近场安全距离倍率")?;
        if !(MIN_DISTANCE_RADIUS_RATIO..=MAX_DISTANCE_RADIUS_RATIO)
            .contains(&self.min_distance_radius_ratio)
        {
            return Err(HrtfItdSpecError::DistanceRatioOutOfRange {
                ratio: self.min_distance_radius_ratio,
                min_ratio: MIN_DISTANCE_RADIUS_RATIO,
                max_ratio: MAX_DISTANCE_RADIUS_RATIO,
            });
        }

        Ok(())
    }

    pub fn characteristic_angular_frequency_rad_s(&self) -> f64 {
        self.speed_of_sound_mps / self.head_radius_m
    }

    pub fn characteristic_frequency_hz(&self) -> f64 {
        self.characteristic_angular_frequency_rad_s() / (2.0 * PI)
    }

    pub fn max_itd_seconds(&self) -> f64 {
        (self.head_radius_m / self.speed_of_sound_mps) * (1.0 + FRAC_PI_2)
    }

    pub fn min_safe_distance_m(&self) -> f64 {
        self.head_radius_m * self.min_distance_radius_ratio
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpatialSourceDirection {
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
}

impl SpatialSourceDirection {
    pub fn new(azimuth_deg: f64, elevation_deg: f64) -> Result<Self, HrtfItdSpecError> {
        ensure_finite(azimuth_deg, "方位角")?;
        ensure_finite(elevation_deg, "仰角")?;

        if !(-90.0..=90.0).contains(&elevation_deg) {
            return Err(HrtfItdSpecError::ElevationOutOfRange { elevation_deg });
        }

        let mut normalized_azimuth = ((azimuth_deg + 180.0).rem_euclid(360.0)) - 180.0;
        if (normalized_azimuth + 180.0).abs() <= ZERO_SNAP_EPSILON {
            normalized_azimuth = 180.0;
        }
        if normalized_azimuth.abs() <= ZERO_SNAP_EPSILON {
            normalized_azimuth = 0.0;
        }

        let normalized_elevation = if elevation_deg.abs() <= ZERO_SNAP_EPSILON {
            0.0
        } else {
            elevation_deg
        };

        Ok(Self {
            azimuth_deg: normalized_azimuth,
            elevation_deg: normalized_elevation,
        })
    }

    pub fn lateral_projection(&self) -> f64 {
        let az_rad = self.azimuth_deg.to_radians();
        let el_rad = self.elevation_deg.to_radians();
        let raw = (el_rad.cos() * az_rad.sin()).clamp(-1.0, 1.0);
        if raw.abs() <= ZERO_SNAP_EPSILON {
            0.0
        } else {
            raw
        }
    }

    pub fn lateral_angle_rad(&self) -> f64 {
        let projection = self.lateral_projection();
        let angle = projection.asin();
        if angle.abs() <= ZERO_SNAP_EPSILON {
            0.0
        } else {
            angle
        }
    }

    pub fn ear_incidence_angles_rad(&self) -> (f64, f64) {
        let projection = self.lateral_projection();
        let right_theta = projection.clamp(-1.0, 1.0).acos();
        let left_theta = (-projection).clamp(-1.0, 1.0).acos();
        (left_theta, right_theta)
    }

    pub fn mirrored_left_right(&self) -> Self {
        let mirrored_azimuth = if (self.azimuth_deg - 180.0).abs() <= ZERO_SNAP_EPSILON
            || self.azimuth_deg.abs() <= ZERO_SNAP_EPSILON
        {
            self.azimuth_deg
        } else {
            -self.azimuth_deg
        };
        Self {
            azimuth_deg: mirrored_azimuth,
            elevation_deg: self.elevation_deg,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LeadingEar {
    Center,
    Left,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WoodworthItdEstimate {
    pub lateral_angle_rad: f64,
    pub itd_seconds: f64,
    pub itd_microseconds: f64,
    pub leading_ear: LeadingEar,
    pub left_delay_seconds: f64,
    pub right_delay_seconds: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EarSampleDelayOffset {
    pub total_samples: f64,
    pub integer_samples: u32,
    pub fractional_samples: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BinauralDelaySpec {
    pub sample_rate_hz: f64,
    pub itd: WoodworthItdEstimate,
    pub left: EarSampleDelayOffset,
    pub right: EarSampleDelayOffset,
    pub max_itd_samples: f64,
    pub required_buffer_samples: usize,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BrownDudaShelfCoeffs {
    pub incidence_angle_rad: f64,
    pub alpha: f64,
    pub beta: f64,
    pub b0: f64,
    pub b1: f64,
    pub a0: f64,
    pub a1: f64,
    pub zero_location: f64,
    pub pole_location: f64,
}

impl BrownDudaShelfCoeffs {
    pub fn is_stable_minimum_phase(&self) -> bool {
        self.pole_location.abs() < 1.0 && self.zero_location.abs() < 1.0
    }

    pub fn dc_gain(&self) -> f64 {
        (self.b0 + self.b1) / (self.a0 + self.a1)
    }

    pub fn nyquist_gain(&self) -> f64 {
        (self.b0 - self.b1) / (self.a0 - self.a1)
    }

    pub fn magnitude_at_hz(
        &self,
        frequency_hz: f64,
        sample_rate_hz: f64,
    ) -> Result<f64, HrtfItdSpecError> {
        validate_sample_rate(sample_rate_hz)?;
        ensure_finite(frequency_hz, "评估频率")?;
        let nyquist_hz = 0.5 * sample_rate_hz;
        if !(0.0..=nyquist_hz).contains(&frequency_hz) {
            return Err(HrtfItdSpecError::FrequencyOutOfRange {
                frequency_hz,
                nyquist_hz,
            });
        }
        let omega = 2.0 * PI * frequency_hz / sample_rate_hz;
        let cos_w = omega.cos();
        let num = self.b0 * self.b0 + self.b1 * self.b1 + 2.0 * self.b0 * self.b1 * cos_w;
        let den = self.a0 * self.a0 + self.a1 * self.a1 + 2.0 * self.a0 * self.a1 * cos_w;
        Ok((num.max(0.0) / den.max(ZERO_SNAP_EPSILON)).sqrt())
    }

    pub fn magnitude_db_at_hz(
        &self,
        frequency_hz: f64,
        sample_rate_hz: f64,
    ) -> Result<f64, HrtfItdSpecError> {
        let mag = self.magnitude_at_hz(frequency_hz, sample_rate_hz)?;
        Ok(20.0 * mag.max(ZERO_SNAP_EPSILON).log10())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BinauralHeadShadowSpec {
    pub sample_rate_hz: f64,
    pub characteristic_frequency_hz: f64,
    pub left: BrownDudaShelfCoeffs,
    pub right: BrownDudaShelfCoeffs,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NearFieldIldCompensation {
    pub source_distance_m: f64,
    pub left_ear_distance_m: f64,
    pub right_ear_distance_m: f64,
    pub left_gain_linear: f64,
    pub right_gain_linear: f64,
    pub left_gain_db: f64,
    pub right_gain_db: f64,
    pub ild_right_minus_left_db: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BinauralHrtfCueSpec {
    pub direction: SpatialSourceDirection,
    pub delay: BinauralDelaySpec,
    pub head_shadow: BinauralHeadShadowSpec,
    pub near_field_ild: Option<NearFieldIldCompensation>,
}

pub fn compute_woodworth_itd(
    head: &SphericalHeadModel,
    direction: SpatialSourceDirection,
) -> Result<WoodworthItdEstimate, HrtfItdSpecError> {
    head.validate()?;
    let direction = SpatialSourceDirection::new(direction.azimuth_deg, direction.elevation_deg)?;

    let lateral_angle_rad = direction.lateral_angle_rad();
    let raw_itd_seconds = (head.head_radius_m / head.speed_of_sound_mps)
        * (lateral_angle_rad + lateral_angle_rad.sin());
    let itd_seconds = if raw_itd_seconds.abs() <= ZERO_SNAP_EPSILON {
        0.0
    } else {
        raw_itd_seconds
    };

    let (leading_ear, left_delay_seconds, right_delay_seconds) = if itd_seconds > 0.0 {
        (LeadingEar::Right, itd_seconds, 0.0)
    } else if itd_seconds < 0.0 {
        (LeadingEar::Left, 0.0, -itd_seconds)
    } else {
        (LeadingEar::Center, 0.0, 0.0)
    };

    Ok(WoodworthItdEstimate {
        lateral_angle_rad,
        itd_seconds,
        itd_microseconds: itd_seconds * 1_000_000.0,
        leading_ear,
        left_delay_seconds,
        right_delay_seconds,
    })
}

pub fn compute_binaural_delay_spec(
    head: &SphericalHeadModel,
    direction: SpatialSourceDirection,
    sample_rate_hz: f64,
) -> Result<BinauralDelaySpec, HrtfItdSpecError> {
    validate_sample_rate(sample_rate_hz)?;
    let itd = compute_woodworth_itd(head, direction)?;
    let left = decompose_sample_delay(itd.left_delay_seconds * sample_rate_hz);
    let right = decompose_sample_delay(itd.right_delay_seconds * sample_rate_hz);
    let max_itd_samples = head.max_itd_seconds() * sample_rate_hz;
    let required_buffer_samples = (max_itd_samples.ceil() as usize) + 2;

    Ok(BinauralDelaySpec {
        sample_rate_hz,
        itd,
        left,
        right,
        max_itd_samples,
        required_buffer_samples,
    })
}

pub fn compute_brown_duda_head_shadow(
    head: &SphericalHeadModel,
    direction: SpatialSourceDirection,
    sample_rate_hz: f64,
) -> Result<BinauralHeadShadowSpec, HrtfItdSpecError> {
    head.validate()?;
    validate_sample_rate(sample_rate_hz)?;
    let direction = SpatialSourceDirection::new(direction.azimuth_deg, direction.elevation_deg)?;

    let (left_theta_rad, right_theta_rad) = direction.ear_incidence_angles_rad();
    let omega_0 = head.characteristic_angular_frequency_rad_s();
    let beta = (2.0 * sample_rate_hz) / omega_0;
    let theta_min_rad = head.theta_min_deg.to_radians();

    let left = build_brown_duda_shelf(left_theta_rad, head.alpha_min, theta_min_rad, beta);
    let right = build_brown_duda_shelf(right_theta_rad, head.alpha_min, theta_min_rad, beta);

    Ok(BinauralHeadShadowSpec {
        sample_rate_hz,
        characteristic_frequency_hz: head.characteristic_frequency_hz(),
        left,
        right,
    })
}

pub fn compute_near_field_ild(
    head: &SphericalHeadModel,
    direction: SpatialSourceDirection,
    source_distance_m: f64,
) -> Result<NearFieldIldCompensation, HrtfItdSpecError> {
    head.validate()?;
    ensure_finite(source_distance_m, "声源距离")?;
    let min_distance_m = head.min_safe_distance_m();
    if source_distance_m < min_distance_m {
        return Err(HrtfItdSpecError::SourceDistanceTooClose {
            distance_m: source_distance_m,
            min_distance_m,
        });
    }

    let direction = SpatialSourceDirection::new(direction.azimuth_deg, direction.elevation_deg)?;
    let projection = direction.lateral_projection();
    let r = source_distance_m;
    let a = head.head_radius_m;
    let base = r * r + a * a;
    let cross = 2.0 * a * r * projection;

    let right_ear_distance_m = (base - cross).max(ZERO_SNAP_EPSILON).sqrt();
    let left_ear_distance_m = (base + cross).max(ZERO_SNAP_EPSILON).sqrt();

    let left_gain_linear = r / left_ear_distance_m;
    let right_gain_linear = r / right_ear_distance_m;
    let left_gain_db = 20.0 * left_gain_linear.log10();
    let right_gain_db = 20.0 * right_gain_linear.log10();
    let raw_ild = right_gain_db - left_gain_db;
    let ild_right_minus_left_db = if raw_ild.abs() <= ZERO_SNAP_EPSILON {
        0.0
    } else {
        raw_ild
    };

    Ok(NearFieldIldCompensation {
        source_distance_m: r,
        left_ear_distance_m,
        right_ear_distance_m,
        left_gain_linear,
        right_gain_linear,
        left_gain_db,
        right_gain_db,
        ild_right_minus_left_db,
    })
}

pub fn build_binaural_hrtf_cue_spec(
    head: &SphericalHeadModel,
    direction: SpatialSourceDirection,
    sample_rate_hz: f64,
    source_distance_m: Option<f64>,
) -> Result<BinauralHrtfCueSpec, HrtfItdSpecError> {
    let normalized = SpatialSourceDirection::new(direction.azimuth_deg, direction.elevation_deg)?;
    let delay = compute_binaural_delay_spec(head, normalized, sample_rate_hz)?;
    let head_shadow = compute_brown_duda_head_shadow(head, normalized, sample_rate_hz)?;
    let near_field_ild = match source_distance_m {
        Some(distance_m) => Some(compute_near_field_ild(head, normalized, distance_m)?),
        None => None,
    };

    Ok(BinauralHrtfCueSpec {
        direction: normalized,
        delay,
        head_shadow,
        near_field_ild,
    })
}

pub fn build_binaural_hrtf_cue_table(
    head: &SphericalHeadModel,
    directions: &[SpatialSourceDirection],
    sample_rate_hz: f64,
    source_distance_m: Option<f64>,
) -> Result<Vec<BinauralHrtfCueSpec>, HrtfItdSpecError> {
    if directions.is_empty() {
        return Err(HrtfItdSpecError::EmptySourceBatch);
    }
    let mut specs = Vec::with_capacity(directions.len());
    for &direction in directions {
        specs.push(build_binaural_hrtf_cue_spec(
            head,
            direction,
            sample_rate_hz,
            source_distance_m,
        )?);
    }
    Ok(specs)
}

fn ensure_finite(value: f64, field: &'static str) -> Result<(), HrtfItdSpecError> {
    if value.is_finite() {
        Ok(())
    } else {
        Err(HrtfItdSpecError::NonFiniteParameter { field })
    }
}

fn validate_sample_rate(sample_rate_hz: f64) -> Result<(), HrtfItdSpecError> {
    ensure_finite(sample_rate_hz, "采样率")?;
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
        return Err(HrtfItdSpecError::SampleRateOutOfRange {
            sample_rate_hz,
            min_hz: MIN_SAMPLE_RATE_HZ,
            max_hz: MAX_SAMPLE_RATE_HZ,
        });
    }
    Ok(())
}

fn decompose_sample_delay(total_samples: f64) -> EarSampleDelayOffset {
    let clamped = if total_samples <= ZERO_SNAP_EPSILON {
        0.0
    } else {
        total_samples
    };
    let floor_samples = clamped.floor();
    let fractional = (clamped - floor_samples).clamp(0.0, 1.0 - f64::EPSILON);
    EarSampleDelayOffset {
        total_samples: clamped,
        integer_samples: floor_samples as u32,
        fractional_samples: fractional,
    }
}

fn build_brown_duda_shelf(
    incidence_angle_rad: f64,
    alpha_min: f64,
    theta_min_rad: f64,
    beta: f64,
) -> BrownDudaShelfCoeffs {
    let half_alpha_min = 0.5 * alpha_min;
    let alpha = (1.0 + half_alpha_min)
        + (1.0 - half_alpha_min) * ((incidence_angle_rad / theta_min_rad) * PI).cos();
    let denom = beta + 1.0;
    let b0 = (alpha * beta + 1.0) / denom;
    let b1 = (1.0 - alpha * beta) / denom;
    let a1 = (1.0 - beta) / denom;
    let zero_location = (alpha * beta - 1.0) / (alpha * beta + 1.0);
    let pole_location = (beta - 1.0) / denom;

    BrownDudaShelfCoeffs {
        incidence_angle_rad,
        alpha,
        beta,
        b0,
        b1,
        a0: 1.0,
        a1,
        zero_location,
        pole_location,
    }
}

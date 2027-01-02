use core::f64::consts::PI;
use std::collections::{BTreeMap, BTreeSet};

const MIN_HEAD_RADIUS_M: f64 = 0.075;
const MAX_HEAD_RADIUS_M: f64 = 0.105;
const DEFAULT_HEAD_RADIUS_M: f64 = 0.0875;
const MIN_SPEED_OF_SOUND_MPS: f64 = 300.0;
const MAX_SPEED_OF_SOUND_MPS: f64 = 380.0;
const DEFAULT_SPEED_OF_SOUND_MPS: f64 = 343.0;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const DEFAULT_SAMPLE_RATE_HZ: f64 = 48_000.0;
const MIN_ALPHA_MIN: f64 = 0.05;
const MAX_ALPHA_MIN: f64 = 1.0;
const DEFAULT_ALPHA_MIN: f64 = 0.1;
const MIN_THETA_MIN_DEG: f64 = 90.0;
const MAX_THETA_MIN_DEG: f64 = 180.0;
const DEFAULT_THETA_MIN_DEG: f64 = 150.0;
const MIN_NEAR_FIELD_RATIO: f64 = 1.05;
const DEFAULT_DISTANCE_M: f64 = 2.0;
const MAX_SYMMETRY_TOLERANCE: f64 = 1e-6;
const MICROSECONDS_PER_SECOND: f64 = 1_000_000.0;
const MAX_ELEVATION_DEG: f64 = 90.0;
const MIN_ELEVATION_DEG: f64 = -90.0;
const DEG_TO_RAD: f64 = PI / 180.0;

#[derive(Debug, Clone, PartialEq)]
pub enum WoodworthSpecError {
    InvalidHeadRadius(f64),
    InvalidSpeedOfSound(f64),
    InvalidSampleRate(f64),
    InvalidAlphaMin(f64),
    InvalidThetaMinDeg(f64),
    InvalidAzimuthDeg(f64),
    InvalidElevationDeg(f64),
    InvalidDistanceM(f64),
    DistanceTooClose {
        distance_m: f64,
        min_distance_m: f64,
    },
    InvalidTolerance(f64),
    EmptyBatch,
}

impl core::fmt::Display for WoodworthSpecError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::InvalidHeadRadius(v) => write!(
                f,
                "头围半径无效：{v} 米，允许范围为 0.075 到 0.105 米（7.5 到 10.5 厘米）"
            ),
            Self::InvalidSpeedOfSound(v) => {
                write!(
                    f,
                    "声速参数无效：{v} 米/秒，允许范围为 300.0 到 380.0 米/秒"
                )
            }
            Self::InvalidSampleRate(v) => {
                write!(f, "采样率无效：{v} 赫兹，允许范围为 8000 到 384000 赫兹")
            }
            Self::InvalidAlphaMin(v) => {
                write!(
                    f,
                    "头影最小参数 alpha_min 无效：{v}，允许范围为 0.05 到 1.0"
                )
            }
            Self::InvalidThetaMinDeg(v) => {
                write!(
                    f,
                    "头影最小角度 theta_min 无效：{v} 度，允许范围为 90.0 到 180.0 度"
                )
            }
            Self::InvalidAzimuthDeg(v) => write!(f, "方位角无效：{v} 度，必须为有限数值"),
            Self::InvalidElevationDeg(v) => {
                write!(f, "仰角无效：{v} 度，允许范围为 -90.0 到 90.0 度")
            }
            Self::InvalidDistanceM(v) => write!(f, "声源距离无效：{v} 米，必须为有限正数"),
            Self::DistanceTooClose {
                distance_m,
                min_distance_m,
            } => write!(
                f,
                "声源距离过近：{distance_m} 米，最小允许距离为 {min_distance_m:.4} 米"
            ),
            Self::InvalidTolerance(v) => write!(f, "对称性容差无效：{v}，必须为有限正数"),
            Self::EmptyBatch => write!(f, "批量方位角集合不能为空"),
        }
    }
}

impl std::error::Error for WoodworthSpecError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WoodworthConfig {
    head_radius_m: f64,
    speed_of_sound_mps: f64,
    sample_rate_hz: f64,
    alpha_min: f64,
    theta_min_deg: f64,
    clamp_rear_bright_spot: bool,
}

impl Default for WoodworthConfig {
    fn default() -> Self {
        Self {
            head_radius_m: DEFAULT_HEAD_RADIUS_M,
            speed_of_sound_mps: DEFAULT_SPEED_OF_SOUND_MPS,
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            alpha_min: DEFAULT_ALPHA_MIN,
            theta_min_deg: DEFAULT_THETA_MIN_DEG,
            clamp_rear_bright_spot: false,
        }
    }
}

impl WoodworthConfig {
    pub fn new(
        head_radius_m: f64,
        speed_of_sound_mps: f64,
        sample_rate_hz: f64,
        alpha_min: f64,
        theta_min_deg: f64,
        clamp_rear_bright_spot: bool,
    ) -> Result<Self, WoodworthSpecError> {
        let cfg = Self {
            head_radius_m,
            speed_of_sound_mps,
            sample_rate_hz,
            alpha_min,
            theta_min_deg,
            clamp_rear_bright_spot,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&self) -> Result<(), WoodworthSpecError> {
        if !self.head_radius_m.is_finite()
            || self.head_radius_m < MIN_HEAD_RADIUS_M
            || self.head_radius_m > MAX_HEAD_RADIUS_M
        {
            return Err(WoodworthSpecError::InvalidHeadRadius(self.head_radius_m));
        }
        if !self.speed_of_sound_mps.is_finite()
            || self.speed_of_sound_mps < MIN_SPEED_OF_SOUND_MPS
            || self.speed_of_sound_mps > MAX_SPEED_OF_SOUND_MPS
        {
            return Err(WoodworthSpecError::InvalidSpeedOfSound(
                self.speed_of_sound_mps,
            ));
        }
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(WoodworthSpecError::InvalidSampleRate(self.sample_rate_hz));
        }
        if !self.alpha_min.is_finite()
            || self.alpha_min < MIN_ALPHA_MIN
            || self.alpha_min > MAX_ALPHA_MIN
        {
            return Err(WoodworthSpecError::InvalidAlphaMin(self.alpha_min));
        }
        if !self.theta_min_deg.is_finite()
            || self.theta_min_deg < MIN_THETA_MIN_DEG
            || self.theta_min_deg > MAX_THETA_MIN_DEG
        {
            return Err(WoodworthSpecError::InvalidThetaMinDeg(self.theta_min_deg));
        }
        Ok(())
    }

    pub fn head_radius_m(&self) -> f64 {
        self.head_radius_m
    }

    pub fn head_radius_cm(&self) -> f64 {
        self.head_radius_m * 100.0
    }

    pub fn speed_of_sound_mps(&self) -> f64 {
        self.speed_of_sound_mps
    }

    pub fn sample_rate_hz(&self) -> f64 {
        self.sample_rate_hz
    }

    pub fn alpha_min(&self) -> f64 {
        self.alpha_min
    }

    pub fn theta_min_deg(&self) -> f64 {
        self.theta_min_deg
    }

    pub fn clamp_rear_bright_spot(&self) -> bool {
        self.clamp_rear_bright_spot
    }

    pub fn omega_zero_rad_per_sec(&self) -> f64 {
        self.speed_of_sound_mps / self.head_radius_m
    }

    pub fn min_distance_m(&self) -> f64 {
        self.head_radius_m * MIN_NEAR_FIELD_RATIO
    }

    pub fn max_itd_seconds(&self) -> f64 {
        (self.head_radius_m / self.speed_of_sound_mps) * (PI * 0.5 + 1.0)
    }

    pub fn max_itd_microseconds(&self) -> f64 {
        self.max_itd_seconds() * MICROSECONDS_PER_SECOND
    }

    pub fn max_itd_samples(&self) -> f64 {
        self.max_itd_seconds() * self.sample_rate_hz
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SourceDirection {
    azimuth_deg: f64,
    elevation_deg: f64,
    distance_m: f64,
}

impl SourceDirection {
    pub fn new(
        azimuth_deg: f64,
        elevation_deg: f64,
        distance_m: f64,
    ) -> Result<Self, WoodworthSpecError> {
        if !azimuth_deg.is_finite() {
            return Err(WoodworthSpecError::InvalidAzimuthDeg(azimuth_deg));
        }
        if !elevation_deg.is_finite()
            || elevation_deg < MIN_ELEVATION_DEG
            || elevation_deg > MAX_ELEVATION_DEG
        {
            return Err(WoodworthSpecError::InvalidElevationDeg(elevation_deg));
        }
        if !distance_m.is_finite() || distance_m <= 0.0 {
            return Err(WoodworthSpecError::InvalidDistanceM(distance_m));
        }
        let normalized_az = normalize_azimuth_deg(azimuth_deg);
        Ok(Self {
            azimuth_deg: normalized_az,
            elevation_deg,
            distance_m,
        })
    }

    pub fn horizontal_at_distance(
        azimuth_deg: f64,
        distance_m: f64,
    ) -> Result<Self, WoodworthSpecError> {
        Self::new(azimuth_deg, 0.0, distance_m)
    }

    pub fn horizontal(azimuth_deg: f64) -> Result<Self, WoodworthSpecError> {
        Self::new(azimuth_deg, 0.0, DEFAULT_DISTANCE_M)
    }

    pub fn azimuth_deg(&self) -> f64 {
        self.azimuth_deg
    }

    pub fn elevation_deg(&self) -> f64 {
        self.elevation_deg
    }

    pub fn distance_m(&self) -> f64 {
        self.distance_m
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FractionalDelay {
    pub total_samples: f64,
    pub integer_samples: usize,
    pub fraction: f64,
    pub microseconds: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ItdResult {
    pub lateral_angle_deg: f64,
    pub itd_seconds: f64,
    pub itd_microseconds: f64,
    pub itd_samples: f64,
    pub left_delay: FractionalDelay,
    pub right_delay: FractionalDelay,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HeadShadowFilter {
    pub ear_incidence_deg: f64,
    pub alpha: f64,
    pub omega_zero_rad_per_sec: f64,
    pub b0: f64,
    pub b1: f64,
    pub a1: f64,
    pub nyquist_gain_db: f64,
}

impl HeadShadowFilter {
    pub fn process_sample(&self, input: f64, prev_input: f64, prev_output: f64) -> f64 {
        self.b0 * input + self.b1 * prev_input - self.a1 * prev_output
    }

    pub fn is_stable(&self) -> bool {
        self.a1.is_finite() && self.a1.abs() < 1.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NearFieldIld {
    pub left_distance_m: f64,
    pub right_distance_m: f64,
    pub left_gain: f64,
    pub right_gain: f64,
    pub ild_db: f64,
    pub high_freq_shadow_ild_db: f64,
    pub combined_high_freq_ild_db: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BinauralCue {
    pub direction: SourceDirection,
    pub itd: ItdResult,
    pub left_filter: HeadShadowFilter,
    pub right_filter: HeadShadowFilter,
    pub near_field_ild: NearFieldIld,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SymmetryReport {
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
    pub distance_m: f64,
    pub itd_antisymmetry_error_us: f64,
    pub delay_swap_error_samples: f64,
    pub alpha_swap_error: f64,
    pub filter_coeff_swap_error: f64,
    pub ild_antisymmetry_error_db: f64,
    pub gain_swap_error: f64,
    pub is_symmetric: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BinauralCueTable {
    pub entries: BTreeMap<i32, BinauralCue>,
    pub checked_angles_deg: BTreeSet<i32>,
}

pub fn normalize_azimuth_deg(azimuth_deg: f64) -> f64 {
    let mut wrapped = (azimuth_deg + 180.0) % 360.0;
    if wrapped < 0.0 {
        wrapped += 360.0;
    }
    let normalized = wrapped - 180.0;
    if normalized == -180.0 && azimuth_deg > 0.0 {
        180.0
    } else if normalized == 0.0 {
        0.0
    } else {
        normalized
    }
}

pub fn compute_lateral_angle_rad(direction: SourceDirection) -> f64 {
    let az_rad = direction.azimuth_deg * DEG_TO_RAD;
    let el_rad = direction.elevation_deg * DEG_TO_RAD;
    let sin_theta = (el_rad.cos() * az_rad.sin()).clamp(-1.0, 1.0);
    sin_theta.asin()
}

fn build_fractional_delay(seconds: f64, sample_rate_hz: f64) -> FractionalDelay {
    let clamped_seconds = if seconds < 0.0 { 0.0 } else { seconds };
    let total_samples = clamped_seconds * sample_rate_hz;
    let integer_samples = total_samples.floor() as usize;
    let fraction = total_samples - (integer_samples as f64);
    let microseconds = clamped_seconds * MICROSECONDS_PER_SECOND;
    FractionalDelay {
        total_samples,
        integer_samples,
        fraction,
        microseconds,
    }
}

pub fn compute_itd(
    config: &WoodworthConfig,
    direction: SourceDirection,
) -> Result<ItdResult, WoodworthSpecError> {
    config.validate()?;
    let theta = compute_lateral_angle_rad(direction);
    let itd_seconds = (config.head_radius_m / config.speed_of_sound_mps) * (theta + theta.sin());
    let itd_microseconds = itd_seconds * MICROSECONDS_PER_SECOND;
    let itd_samples = itd_seconds * config.sample_rate_hz;
    let (left_sec, right_sec) = if itd_seconds >= 0.0 {
        (itd_seconds, 0.0)
    } else {
        (0.0, -itd_seconds)
    };
    Ok(ItdResult {
        lateral_angle_deg: theta / DEG_TO_RAD,
        itd_seconds,
        itd_microseconds,
        itd_samples,
        left_delay: build_fractional_delay(left_sec, config.sample_rate_hz),
        right_delay: build_fractional_delay(right_sec, config.sample_rate_hz),
    })
}

pub fn compute_head_shadow_alpha(config: &WoodworthConfig, ear_incidence_deg: f64) -> f64 {
    let abs_angle = ear_incidence_deg.abs().clamp(0.0, 180.0);
    let effective_angle = if config.clamp_rear_bright_spot {
        abs_angle.min(config.theta_min_deg)
    } else {
        abs_angle
    };
    let ratio = effective_angle / config.theta_min_deg;
    let cos_term = (ratio * PI).cos();
    let half_alpha_min = 0.5 * config.alpha_min;
    let alpha = (1.0 + half_alpha_min) + (1.0 - half_alpha_min) * cos_term;
    alpha.clamp(config.alpha_min, 2.0)
}

pub fn compute_head_shadow_filter(
    config: &WoodworthConfig,
    ear_incidence_deg: f64,
) -> Result<HeadShadowFilter, WoodworthSpecError> {
    config.validate()?;
    let clamped_deg = ear_incidence_deg.abs().clamp(0.0, 180.0);
    let alpha = compute_head_shadow_alpha(config, clamped_deg);
    let omega_zero = config.omega_zero_rad_per_sec();
    let warped = (omega_zero / (2.0 * config.sample_rate_hz)).tan();
    let denom = 1.0 + warped;
    let b0 = (alpha + warped) / denom;
    let b1 = (warped - alpha) / denom;
    let a1 = (warped - 1.0) / denom;
    let nyquist_gain_db = 20.0 * alpha.log10();
    Ok(HeadShadowFilter {
        ear_incidence_deg: clamped_deg,
        alpha,
        omega_zero_rad_per_sec: omega_zero,
        b0,
        b1,
        a1,
        nyquist_gain_db,
    })
}

pub fn compute_binaural_cue(
    config: &WoodworthConfig,
    direction: SourceDirection,
) -> Result<BinauralCue, WoodworthSpecError> {
    config.validate()?;
    let min_distance_m = config.min_distance_m();
    if direction.distance_m < min_distance_m {
        return Err(WoodworthSpecError::DistanceTooClose {
            distance_m: direction.distance_m,
            min_distance_m,
        });
    }

    let itd = compute_itd(config, direction)?;
    let lateral_deg = itd.lateral_angle_deg;
    let right_ear_incidence_deg = (90.0 - lateral_deg).clamp(0.0, 180.0);
    let left_ear_incidence_deg = (90.0 + lateral_deg).clamp(0.0, 180.0);

    let left_filter = compute_head_shadow_filter(config, left_ear_incidence_deg)?;
    let right_filter = compute_head_shadow_filter(config, right_ear_incidence_deg)?;

    let sin_theta = compute_lateral_angle_rad(direction).sin();
    let d = direction.distance_m;
    let a = config.head_radius_m;
    let d2_plus_a2 = d * d + a * a;
    let two_d_a = 2.0 * d * a;

    let right_distance_m = (d2_plus_a2 - two_d_a * sin_theta).max(1e-12).sqrt();
    let left_distance_m = (d2_plus_a2 + two_d_a * sin_theta).max(1e-12).sqrt();

    let right_gain = d / right_distance_m;
    let left_gain = d / left_distance_m;
    let ild_db = 20.0 * (left_distance_m / right_distance_m).log10();
    let high_freq_shadow_ild_db = right_filter.nyquist_gain_db - left_filter.nyquist_gain_db;
    let combined_high_freq_ild_db = ild_db + high_freq_shadow_ild_db;

    let near_field_ild = NearFieldIld {
        left_distance_m,
        right_distance_m,
        left_gain,
        right_gain,
        ild_db,
        high_freq_shadow_ild_db,
        combined_high_freq_ild_db,
    };

    Ok(BinauralCue {
        direction,
        itd,
        left_filter,
        right_filter,
        near_field_ild,
    })
}

pub fn verify_left_right_symmetry(
    config: &WoodworthConfig,
    azimuth_deg: f64,
    elevation_deg: f64,
    distance_m: f64,
    tolerance: f64,
) -> Result<SymmetryReport, WoodworthSpecError> {
    if !tolerance.is_finite() || tolerance <= 0.0 {
        return Err(WoodworthSpecError::InvalidTolerance(tolerance));
    }
    let pos_dir = SourceDirection::new(azimuth_deg, elevation_deg, distance_m)?;
    let neg_dir = SourceDirection::new(-azimuth_deg, elevation_deg, distance_m)?;
    let pos_cue = compute_binaural_cue(config, pos_dir)?;
    let neg_cue = compute_binaural_cue(config, neg_dir)?;

    let itd_antisymmetry_error_us =
        (pos_cue.itd.itd_microseconds + neg_cue.itd.itd_microseconds).abs();
    let delay_swap_error_samples = (pos_cue.itd.left_delay.total_samples
        - neg_cue.itd.right_delay.total_samples)
        .abs()
        .max((pos_cue.itd.right_delay.total_samples - neg_cue.itd.left_delay.total_samples).abs());
    let alpha_swap_error = (pos_cue.left_filter.alpha - neg_cue.right_filter.alpha)
        .abs()
        .max((pos_cue.right_filter.alpha - neg_cue.left_filter.alpha).abs());

    let b0_err = (pos_cue.left_filter.b0 - neg_cue.right_filter.b0)
        .abs()
        .max((pos_cue.right_filter.b0 - neg_cue.left_filter.b0).abs());
    let b1_err = (pos_cue.left_filter.b1 - neg_cue.right_filter.b1)
        .abs()
        .max((pos_cue.right_filter.b1 - neg_cue.left_filter.b1).abs());
    let a1_err = (pos_cue.left_filter.a1 - neg_cue.right_filter.a1)
        .abs()
        .max((pos_cue.right_filter.a1 - neg_cue.left_filter.a1).abs());
    let filter_coeff_swap_error = b0_err.max(b1_err).max(a1_err);

    let ild_antisymmetry_error_db =
        (pos_cue.near_field_ild.ild_db + neg_cue.near_field_ild.ild_db).abs();
    let gain_swap_error = (pos_cue.near_field_ild.left_gain - neg_cue.near_field_ild.right_gain)
        .abs()
        .max((pos_cue.near_field_ild.right_gain - neg_cue.near_field_ild.left_gain).abs());

    let is_symmetric = itd_antisymmetry_error_us <= tolerance
        && delay_swap_error_samples <= tolerance
        && alpha_swap_error <= tolerance
        && filter_coeff_swap_error <= tolerance
        && ild_antisymmetry_error_db <= tolerance
        && gain_swap_error <= tolerance;

    Ok(SymmetryReport {
        azimuth_deg: pos_dir.azimuth_deg,
        elevation_deg: pos_dir.elevation_deg,
        distance_m: pos_dir.distance_m,
        itd_antisymmetry_error_us,
        delay_swap_error_samples,
        alpha_swap_error,
        filter_coeff_swap_error,
        ild_antisymmetry_error_db,
        gain_swap_error,
        is_symmetric,
    })
}

pub fn build_horizontal_cue_table(
    config: &WoodworthConfig,
    azimuths_deg: &[i32],
    distance_m: f64,
) -> Result<BinauralCueTable, WoodworthSpecError> {
    if azimuths_deg.is_empty() {
        return Err(WoodworthSpecError::EmptyBatch);
    }
    config.validate()?;
    let mut entries = BTreeMap::new();
    let mut checked_angles_deg = BTreeSet::new();
    for &az in azimuths_deg {
        let dir = SourceDirection::horizontal_at_distance(az as f64, distance_m)?;
        let cue = compute_binaural_cue(config, dir)?;
        entries.insert(az, cue);
        checked_angles_deg.insert(az);
    }
    Ok(BinauralCueTable {
        entries,
        checked_angles_deg,
    })
}

pub fn default_symmetry_tolerance() -> f64 {
    MAX_SYMMETRY_TOLERANCE
}

#[cfg(test)]
mod tests;

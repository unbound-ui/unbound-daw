use std::error::Error;
use std::fmt;

const DEFAULT_SOUND_SPEED_MPS: f64 = 343.0;
const DEFAULT_MAX_MACH: f64 = 0.9;
const DEFAULT_REF_DISTANCE_M: f64 = 1.0;
const DEFAULT_MAX_DISTANCE_M: f64 = 100.0;
const DEFAULT_ROLLOFF_FACTOR: f64 = 1.0;
const DEFAULT_AIR_TEMP_C: f64 = 20.0;
const DEFAULT_REL_HUMIDITY_PCT: f64 = 50.0;
const DEFAULT_HIGH_SHELF_HZ: f64 = 4000.0;
const MIN_LINEAR_GAIN_FLOOR: f64 = 1e-12;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, PartialEq)]
pub enum DopplerTrajectoryError {
    InvalidVector(&'static str),
    InvalidScalar(&'static str),
    InvalidSoundSpeed,
    InvalidMachLimit,
    InvalidDistanceRange,
    InvalidRolloffFactor,
    InvalidAbsorptionParams,
    InvalidFrequency,
    EmptyTrajectory,
    InsufficientKeyframes,
    NonMonotonicTimestamp {
        index: usize,
    },
    VelocityLimitExceeded {
        index: usize,
        speed_mps: f64,
        limit_mps: f64,
    },
    AccelerationLimitExceeded {
        index: usize,
        accel_mps2: f64,
        limit_mps2: f64,
    },
    InvalidDuration,
}

impl fmt::Display for DopplerTrajectoryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidVector(label) => write!(f, "矢量包含非有限数值：{label}"),
            Self::InvalidScalar(label) => write!(f, "标量参数无效：{label}"),
            Self::InvalidSoundSpeed => write!(f, "声速必须为大于零的有限数值"),
            Self::InvalidMachLimit => write!(f, "最大马赫数必须位于 (0, 1) 开区间内"),
            Self::InvalidDistanceRange => {
                write!(
                    f,
                    "距离衰减参数无效：参考距离须大于零且最大距离不小于参考距离"
                )
            }
            Self::InvalidRolloffFactor => write!(f, "距离衰减滚降因子必须为非负有限数值"),
            Self::InvalidAbsorptionParams => write!(f, "空气高频吸收参数无效"),
            Self::InvalidFrequency => write!(f, "基准频率必须为大于零的有限数值"),
            Self::EmptyTrajectory => write!(f, "轨迹关键帧列表不能为空"),
            Self::InsufficientKeyframes => write!(f, "轨迹校验至少需要两个关键帧"),
            Self::NonMonotonicTimestamp { index } => {
                write!(f, "轨迹第 {index} 个关键帧时间戳未严格递增")
            }
            Self::VelocityLimitExceeded {
                index,
                speed_mps,
                limit_mps,
            } => write!(
                f,
                "轨迹第 {index} 段瞬时速度 {speed_mps:.3} 米/秒 超过上限 {limit_mps:.3} 米/秒"
            ),
            Self::AccelerationLimitExceeded {
                index,
                accel_mps2,
                limit_mps2,
            } => write!(
                f,
                "轨迹第 {index} 段加速度 {accel_mps2:.3} 米/秒² 超过上限 {limit_mps2:.3} 米/秒²"
            ),
            Self::InvalidDuration => write!(f, "采样时间间隔必须为大于零的有限数值"),
        }
    }
}

impl Error for DopplerTrajectoryError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vec3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl Vec3 {
    pub fn new(x: f64, y: f64, z: f64) -> Result<Self, DopplerTrajectoryError> {
        let v = Self { x, y, z };
        v.validate("三维矢量")?;
        Ok(v)
    }

    pub fn zero() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            z: 0.0,
        }
    }

    pub fn validate(&self, label: &'static str) -> Result<(), DopplerTrajectoryError> {
        if self.x.is_finite() && self.y.is_finite() && self.z.is_finite() {
            Ok(())
        } else {
            Err(DopplerTrajectoryError::InvalidVector(label))
        }
    }

    pub fn dot(self, other: Self) -> f64 {
        self.x * other.x + self.y * other.y + self.z * other.z
    }

    pub fn length_sq(self) -> f64 {
        self.dot(self)
    }

    pub fn length(self) -> f64 {
        self.length_sq().sqrt()
    }

    pub fn add(self, other: Self) -> Self {
        Self {
            x: self.x + other.x,
            y: self.y + other.y,
            z: self.z + other.z,
        }
    }

    pub fn sub(self, other: Self) -> Self {
        Self {
            x: self.x - other.x,
            y: self.y - other.y,
            z: self.z - other.z,
        }
    }

    pub fn scale(self, factor: f64) -> Self {
        Self {
            x: self.x * factor,
            y: self.y * factor,
            z: self.z * factor,
        }
    }

    pub fn distance_to(self, other: Self) -> f64 {
        self.sub(other).length()
    }

    pub fn try_normalize(self) -> Option<Self> {
        let len = self.length();
        if len > 0.0 && len.is_finite() {
            Some(self.scale(1.0 / len))
        } else {
            None
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DopplerConfig {
    pub sound_speed_mps: f64,
    pub max_mach: f64,
    pub reference_distance_m: f64,
    pub max_distance_m: f64,
    pub rolloff_factor: f64,
    pub air_temperature_c: f64,
    pub relative_humidity_pct: f64,
    pub high_shelf_freq_hz: f64,
}

impl DopplerConfig {
    pub fn default_studio() -> Self {
        Self {
            sound_speed_mps: DEFAULT_SOUND_SPEED_MPS,
            max_mach: DEFAULT_MAX_MACH,
            reference_distance_m: DEFAULT_REF_DISTANCE_M,
            max_distance_m: DEFAULT_MAX_DISTANCE_M,
            rolloff_factor: DEFAULT_ROLLOFF_FACTOR,
            air_temperature_c: DEFAULT_AIR_TEMP_C,
            relative_humidity_pct: DEFAULT_REL_HUMIDITY_PCT,
            high_shelf_freq_hz: DEFAULT_HIGH_SHELF_HZ,
        }
    }

    pub fn sound_speed_from_temperature_c(temp_c: f64) -> Result<f64, DopplerTrajectoryError> {
        if !temp_c.is_finite() || !(-50.0..=60.0).contains(&temp_c) {
            return Err(DopplerTrajectoryError::InvalidAbsorptionParams);
        }
        let speed = 331.3 + 0.606 * temp_c;
        if speed.is_finite() && speed > 0.0 {
            Ok(speed)
        } else {
            Err(DopplerTrajectoryError::InvalidSoundSpeed)
        }
    }

    pub fn validate(&self) -> Result<(), DopplerTrajectoryError> {
        if !self.sound_speed_mps.is_finite() || self.sound_speed_mps <= 0.0 {
            return Err(DopplerTrajectoryError::InvalidSoundSpeed);
        }
        if !self.max_mach.is_finite() || self.max_mach <= 0.0 || self.max_mach >= 1.0 {
            return Err(DopplerTrajectoryError::InvalidMachLimit);
        }
        if !self.reference_distance_m.is_finite()
            || self.reference_distance_m <= 0.0
            || !self.max_distance_m.is_finite()
            || self.max_distance_m < self.reference_distance_m
        {
            return Err(DopplerTrajectoryError::InvalidDistanceRange);
        }
        if !self.rolloff_factor.is_finite() || self.rolloff_factor < 0.0 {
            return Err(DopplerTrajectoryError::InvalidRolloffFactor);
        }
        if !self.air_temperature_c.is_finite()
            || !(-50.0..=60.0).contains(&self.air_temperature_c)
            || !self.relative_humidity_pct.is_finite()
            || !(0.0..=100.0).contains(&self.relative_humidity_pct)
        {
            return Err(DopplerTrajectoryError::InvalidAbsorptionParams);
        }
        if !self.high_shelf_freq_hz.is_finite() || self.high_shelf_freq_hz <= 0.0 {
            return Err(DopplerTrajectoryError::InvalidFrequency);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AcousticState {
    pub position: Vec3,
    pub velocity: Vec3,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DopplerFrameMetrics {
    pub distance_m: f64,
    pub radial_source_speed_mps: f64,
    pub radial_listener_speed_mps: f64,
    pub source_mach_raw: f64,
    pub source_mach_clamped: f64,
    pub listener_mach_raw: f64,
    pub listener_mach_clamped: f64,
    pub mach_clamped: bool,
    pub doppler_ratio: f64,
    pub shifted_frequency_hz: f64,
    pub inverse_square_gain: f64,
    pub distance_attenuation_db: f64,
    pub air_absorption_db_per_m: f64,
    pub air_absorption_total_db: f64,
    pub air_absorption_gain: f64,
    pub combined_linear_gain: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TrajectoryKeyframe {
    pub timestamp_sec: f64,
    pub position: Vec3,
    pub velocity: Vec3,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TrajectoryConstraints {
    pub max_speed_mps: f64,
    pub max_acceleration_mps2: f64,
    pub min_dt_sec: f64,
}

impl TrajectoryConstraints {
    pub fn validate(&self) -> Result<(), DopplerTrajectoryError> {
        if !self.max_speed_mps.is_finite() || self.max_speed_mps <= 0.0 {
            return Err(DopplerTrajectoryError::InvalidScalar("最大速度上限"));
        }
        if !self.max_acceleration_mps2.is_finite() || self.max_acceleration_mps2 <= 0.0 {
            return Err(DopplerTrajectoryError::InvalidScalar("最大加速度上限"));
        }
        if !self.min_dt_sec.is_finite() || self.min_dt_sec <= 0.0 {
            return Err(DopplerTrajectoryError::InvalidDuration);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TrajectoryContinuityReport {
    pub keyframe_count: usize,
    pub duration_sec: f64,
    pub total_path_length_m: f64,
    pub max_speed_mps: f64,
    pub max_acceleration_mps2: f64,
    pub digest_fnv1a64: u64,
}

pub fn clamp_mach(raw_mach: f64, max_mach: f64) -> Result<(f64, bool), DopplerTrajectoryError> {
    if !raw_mach.is_finite() {
        return Err(DopplerTrajectoryError::InvalidScalar("马赫数"));
    }
    if !max_mach.is_finite() || max_mach <= 0.0 || max_mach >= 1.0 {
        return Err(DopplerTrajectoryError::InvalidMachLimit);
    }
    if raw_mach > max_mach {
        Ok((max_mach, true))
    } else if raw_mach < -max_mach {
        Ok((-max_mach, true))
    } else {
        Ok((raw_mach, false))
    }
}

pub fn project_radial_velocity(
    source: AcousticState,
    listener: AcousticState,
) -> Result<(f64, f64, f64), DopplerTrajectoryError> {
    source.position.validate("声源位置")?;
    source.velocity.validate("声源速度")?;
    listener.position.validate("听者位置")?;
    listener.velocity.validate("听者速度")?;

    let delta = source.position.sub(listener.position);
    let distance = delta.length();
    if let Some(dir) = delta.try_normalize() {
        let radial_source = source.velocity.dot(dir);
        let radial_listener = listener.velocity.dot(dir);
        Ok((distance, radial_source, radial_listener))
    } else {
        Ok((0.0, 0.0, 0.0))
    }
}

pub fn compute_inverse_square_attenuation(
    distance_m: f64,
    reference_distance_m: f64,
    max_distance_m: f64,
    rolloff_factor: f64,
) -> Result<(f64, f64), DopplerTrajectoryError> {
    if !distance_m.is_finite() || distance_m < 0.0 {
        return Err(DopplerTrajectoryError::InvalidScalar("传播距离"));
    }
    if !reference_distance_m.is_finite()
        || reference_distance_m <= 0.0
        || !max_distance_m.is_finite()
        || max_distance_m < reference_distance_m
    {
        return Err(DopplerTrajectoryError::InvalidDistanceRange);
    }
    if !rolloff_factor.is_finite() || rolloff_factor < 0.0 {
        return Err(DopplerTrajectoryError::InvalidRolloffFactor);
    }

    let clamped_dist = distance_m.clamp(reference_distance_m, max_distance_m);
    let ratio = clamped_dist / reference_distance_m;
    let denom = 1.0 + rolloff_factor * (ratio * ratio - 1.0);
    let gain = if denom > 0.0 && denom.is_finite() {
        (1.0 / denom).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let db = 20.0 * gain.max(MIN_LINEAR_GAIN_FLOOR).log10();
    Ok((gain, db))
}

pub fn compute_air_absorption_db_per_m(
    frequency_hz: f64,
    temperature_c: f64,
    relative_humidity_pct: f64,
) -> Result<f64, DopplerTrajectoryError> {
    if !frequency_hz.is_finite() || frequency_hz <= 0.0 {
        return Err(DopplerTrajectoryError::InvalidFrequency);
    }
    if !temperature_c.is_finite()
        || !(-50.0..=60.0).contains(&temperature_c)
        || !relative_humidity_pct.is_finite()
        || !(0.0..=100.0).contains(&relative_humidity_pct)
    {
        return Err(DopplerTrajectoryError::InvalidAbsorptionParams);
    }

    let f_khz = frequency_hz / 1000.0;
    let hum_factor = 1.0 / (0.2 + 0.015 * relative_humidity_pct);
    let temp_factor = 1.0 + 0.004 * (temperature_c - 20.0).abs();
    let alpha = (0.00045 * f_khz * f_khz * hum_factor * temp_factor).clamp(0.0, 2.0);
    Ok(alpha)
}

pub fn evaluate_doppler_frame(
    source: AcousticState,
    listener: AcousticState,
    base_frequency_hz: f64,
    config: &DopplerConfig,
) -> Result<DopplerFrameMetrics, DopplerTrajectoryError> {
    config.validate()?;
    if !base_frequency_hz.is_finite() || base_frequency_hz <= 0.0 {
        return Err(DopplerTrajectoryError::InvalidFrequency);
    }

    let (distance_m, radial_source_speed_mps, radial_listener_speed_mps) =
        project_radial_velocity(source, listener)?;

    let source_mach_raw = radial_source_speed_mps / config.sound_speed_mps;
    let listener_mach_raw = radial_listener_speed_mps / config.sound_speed_mps;
    let (source_mach_clamped, src_clamped) = clamp_mach(source_mach_raw, config.max_mach)?;
    let (listener_mach_clamped, lst_clamped) = clamp_mach(listener_mach_raw, config.max_mach)?;

    let doppler_ratio = (1.0 + listener_mach_clamped) / (1.0 + source_mach_clamped);
    let shifted_frequency_hz = base_frequency_hz * doppler_ratio;

    let (inverse_square_gain, distance_attenuation_db) = compute_inverse_square_attenuation(
        distance_m,
        config.reference_distance_m,
        config.max_distance_m,
        config.rolloff_factor,
    )?;

    let air_absorption_db_per_m = compute_air_absorption_db_per_m(
        config.high_shelf_freq_hz,
        config.air_temperature_c,
        config.relative_humidity_pct,
    )?;
    let effective_dist = distance_m.min(config.max_distance_m);
    let air_absorption_total_db = air_absorption_db_per_m * effective_dist;
    let air_absorption_gain = 10.0_f64
        .powf(-air_absorption_total_db / 20.0)
        .clamp(0.0, 1.0);
    let combined_linear_gain = inverse_square_gain * air_absorption_gain;

    Ok(DopplerFrameMetrics {
        distance_m,
        radial_source_speed_mps,
        radial_listener_speed_mps,
        source_mach_raw,
        source_mach_clamped,
        listener_mach_raw,
        listener_mach_clamped,
        mach_clamped: src_clamped || lst_clamped,
        doppler_ratio,
        shifted_frequency_hz,
        inverse_square_gain,
        distance_attenuation_db,
        air_absorption_db_per_m,
        air_absorption_total_db,
        air_absorption_gain,
        combined_linear_gain,
    })
}

fn fnv1a_update_u64(hash: u64, value: u64) -> u64 {
    let mut h = hash;
    for byte in value.to_le_bytes() {
        h ^= u64::from(byte);
        h = h.wrapping_mul(FNV_PRIME);
    }
    h
}

fn fnv1a_update_f64(hash: u64, value: f64) -> u64 {
    let normalized = if value == 0.0 { 0.0_f64 } else { value };
    fnv1a_update_u64(hash, normalized.to_bits())
}

pub fn validate_trajectory_continuity(
    keyframes: &[TrajectoryKeyframe],
    constraints: &TrajectoryConstraints,
) -> Result<TrajectoryContinuityReport, DopplerTrajectoryError> {
    constraints.validate()?;
    if keyframes.is_empty() {
        return Err(DopplerTrajectoryError::EmptyTrajectory);
    }
    if keyframes.len() < 2 {
        return Err(DopplerTrajectoryError::InsufficientKeyframes);
    }

    let first = keyframes[0];
    if !first.timestamp_sec.is_finite() {
        return Err(DopplerTrajectoryError::InvalidScalar("首帧时间戳"));
    }
    first.position.validate("首帧位置")?;
    first.velocity.validate("首帧速度")?;

    let mut hash = fnv1a_update_u64(FNV_OFFSET_BASIS, keyframes.len() as u64);
    hash = fnv1a_update_f64(hash, first.timestamp_sec);
    hash = fnv1a_update_f64(hash, first.position.x);
    hash = fnv1a_update_f64(hash, first.position.y);
    hash = fnv1a_update_f64(hash, first.position.z);
    hash = fnv1a_update_f64(hash, first.velocity.x);
    hash = fnv1a_update_f64(hash, first.velocity.y);
    hash = fnv1a_update_f64(hash, first.velocity.z);

    let mut total_path_length_m = 0.0;
    let mut max_speed_mps = first.velocity.length();
    if max_speed_mps > constraints.max_speed_mps {
        return Err(DopplerTrajectoryError::VelocityLimitExceeded {
            index: 0,
            speed_mps: max_speed_mps,
            limit_mps: constraints.max_speed_mps,
        });
    }
    let mut max_acceleration_mps2 = 0.0;

    for idx in 1..keyframes.len() {
        let prev = keyframes[idx - 1];
        let curr = keyframes[idx];
        if !curr.timestamp_sec.is_finite() {
            return Err(DopplerTrajectoryError::InvalidScalar("关键帧时间戳"));
        }
        curr.position.validate("关键帧位置")?;
        curr.velocity.validate("关键帧速度")?;

        let dt = curr.timestamp_sec - prev.timestamp_sec;
        if dt <= 0.0 || dt < constraints.min_dt_sec {
            return Err(DopplerTrajectoryError::NonMonotonicTimestamp { index: idx });
        }

        let seg_dist = curr.position.distance_to(prev.position);
        let seg_speed = seg_dist / dt;
        let vel_speed = curr.velocity.length();
        let peak_speed = seg_speed.max(vel_speed);
        if peak_speed > constraints.max_speed_mps {
            return Err(DopplerTrajectoryError::VelocityLimitExceeded {
                index: idx,
                speed_mps: peak_speed,
                limit_mps: constraints.max_speed_mps,
            });
        }

        let accel = curr.velocity.sub(prev.velocity).length() / dt;
        if accel > constraints.max_acceleration_mps2 {
            return Err(DopplerTrajectoryError::AccelerationLimitExceeded {
                index: idx,
                accel_mps2: accel,
                limit_mps2: constraints.max_acceleration_mps2,
            });
        }

        total_path_length_m += seg_dist;
        if peak_speed > max_speed_mps {
            max_speed_mps = peak_speed;
        }
        if accel > max_acceleration_mps2 {
            max_acceleration_mps2 = accel;
        }

        hash = fnv1a_update_f64(hash, curr.timestamp_sec);
        hash = fnv1a_update_f64(hash, curr.position.x);
        hash = fnv1a_update_f64(hash, curr.position.y);
        hash = fnv1a_update_f64(hash, curr.position.z);
        hash = fnv1a_update_f64(hash, curr.velocity.x);
        hash = fnv1a_update_f64(hash, curr.velocity.y);
        hash = fnv1a_update_f64(hash, curr.velocity.z);
    }

    let duration_sec = keyframes[keyframes.len() - 1].timestamp_sec - first.timestamp_sec;
    Ok(TrajectoryContinuityReport {
        keyframe_count: keyframes.len(),
        duration_sec,
        total_path_length_m,
        max_speed_mps,
        max_acceleration_mps2,
        digest_fnv1a64: hash,
    })
}

#[cfg(test)]
mod tests;

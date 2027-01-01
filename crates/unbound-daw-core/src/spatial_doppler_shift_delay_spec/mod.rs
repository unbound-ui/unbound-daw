use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

const DEFAULT_SPEED_OF_SOUND_MPS: f64 = 343.0;
const MIN_SPEED_OF_SOUND_MPS: f64 = 100.0;
const MAX_SPEED_OF_SOUND_MPS: f64 = 1500.0;
const MIN_TEMPERATURE_C: f64 = -50.0;
const MAX_TEMPERATURE_C: f64 = 80.0;
const MIN_SAMPLE_RATE_HZ: f64 = 8000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384000.0;
const MIN_DISTANCE_M: f64 = 1.0e-3;
const DEFAULT_MAX_MACH: f64 = 0.85;
const ABSOLUTE_MAX_MACH: f64 = 0.98;
const DENORMAL_THRESHOLD: f64 = 1.0e-20;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0000_0100_0000_01b3;
const MAX_FRAMES_LIMIT: usize = 16_384;

#[derive(Debug, Clone, PartialEq)]
pub enum DopplerShiftDelayError {
    NonFiniteInput {
        field: &'static str,
    },
    InvalidSampleRate {
        value: f64,
    },
    InvalidSpeedOfSound {
        value: f64,
    },
    InvalidTemperature {
        value: f64,
    },
    InvalidHumidity {
        value: f64,
    },
    InvalidMachLimit {
        value: f64,
    },
    InvalidDistanceBounds {
        ref_distance: f64,
        max_distance: f64,
    },
    InvalidRolloffFactor {
        value: f64,
    },
    InvalidAirAbsorption {
        value: f64,
    },
    InvalidSmoothingTime {
        value: f64,
    },
    InvalidRateLimit {
        field: &'static str,
        value: f64,
    },
    InvalidPitchRatioBounds {
        min_ratio: f64,
        max_ratio: f64,
    },
    InvalidDelayBounds {
        min_delay_ms: f64,
        max_delay_ms: f64,
    },
    SupersonicVelocityRejected {
        mach: f64,
        limit: f64,
    },
    EmptyTrajectory,
    TrajectoryTooLong {
        count: usize,
        max_count: usize,
    },
    NonMonotonicTimestamp {
        index: usize,
        previous_s: f64,
        current_s: f64,
    },
    NegativeTimestamp {
        index: usize,
        time_s: f64,
    },
    ZeroRelativeSpeedVector,
}

impl DopplerShiftDelayError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::NonFiniteInput { field } => {
                format!("字段「{field}」包含非有限数值（NaN 或无穷大）")
            }
            Self::InvalidSampleRate { value } => {
                format!(
                    "采样率 {value:.2} Hz 超出有效范围 [{MIN_SAMPLE_RATE_HZ:.0}, {MAX_SAMPLE_RATE_HZ:.0}]"
                )
            }
            Self::InvalidSpeedOfSound { value } => {
                format!(
                    "声速 {value:.2} m/s 超出有效范围 [{MIN_SPEED_OF_SOUND_MPS:.0}, {MAX_SPEED_OF_SOUND_MPS:.0}]"
                )
            }
            Self::InvalidTemperature { value } => {
                format!(
                    "环境温度 {value:.2} ℃ 超出有效范围 [{MIN_TEMPERATURE_C:.0}, {MAX_TEMPERATURE_C:.0}]"
                )
            }
            Self::InvalidHumidity { value } => {
                format!("相对湿度 {value:.2}% 超出有效范围 [0, 100]")
            }
            Self::InvalidMachLimit { value } => {
                format!("亚音速马赫数上限 {value:.4} 超出有效范围 (0, {ABSOLUTE_MAX_MACH:.2}]")
            }
            Self::InvalidDistanceBounds {
                ref_distance,
                max_distance,
            } => {
                format!(
                    "距离边界无效：参考距离 {ref_distance:.4} m 与最大距离 {max_distance:.4} m 必须为正且满足参考距离小于等于最大距离"
                )
            }
            Self::InvalidRolloffFactor { value } => {
                format!("距离衰减滚降系数 {value:.4} 必须为非负有限数")
            }
            Self::InvalidAirAbsorption { value } => {
                format!("空气衰减系数 {value:.6} 必须为非负有限数")
            }
            Self::InvalidSmoothingTime { value } => {
                format!("平滑时间常数 {value:.4} ms 必须为非负有限数")
            }
            Self::InvalidRateLimit { field, value } => {
                format!("速率限幅参数「{field}」={value:.6} 必须为正有限数")
            }
            Self::InvalidPitchRatioBounds {
                min_ratio,
                max_ratio,
            } => {
                format!(
                    "音高倍率边界无效：最小值 {min_ratio:.4} 与最大值 {max_ratio:.4} 必须为正且满足最小值小于等于最大值"
                )
            }
            Self::InvalidDelayBounds {
                min_delay_ms,
                max_delay_ms,
            } => {
                format!(
                    "延迟边界无效：最小值 {min_delay_ms:.4} ms 与最大值 {max_delay_ms:.4} ms 必须非负且满足最小值小于等于最大值"
                )
            }
            Self::SupersonicVelocityRejected { mach, limit } => {
                format!("相对径向马赫数 {mach:.4} 超出亚音速限制 {limit:.4}，严格模式已拒绝")
            }
            Self::EmptyTrajectory => String::from("轨迹关键帧列表为空，无法计算多普勒延迟序列"),
            Self::TrajectoryTooLong { count, max_count } => {
                format!("轨迹关键帧数量 {count} 超出上限 {max_count}")
            }
            Self::NonMonotonicTimestamp {
                index,
                previous_s,
                current_s,
            } => {
                format!(
                    "第 {index} 帧时间戳 {current_s:.6} s 未严格大于前一帧时间戳 {previous_s:.6} s"
                )
            }
            Self::NegativeTimestamp { index, time_s } => {
                format!("第 {index} 帧时间戳 {time_s:.6} s 不能为负数")
            }
            Self::ZeroRelativeSpeedVector => String::from("声源与听者位置重合且无法确定方向矢量"),
        }
    }
}

impl fmt::Display for DopplerShiftDelayError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for DopplerShiftDelayError {}

pub fn sanitize_f64(value: f64) -> f64 {
    if !value.is_finite() || value.abs() < DENORMAL_THRESHOLD {
        0.0
    } else {
        value
    }
}

pub fn ensure_finite(field: &'static str, value: f64) -> Result<f64, DopplerShiftDelayError> {
    if value.is_finite() {
        Ok(sanitize_f64(value))
    } else {
        Err(DopplerShiftDelayError::NonFiniteInput { field })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MachClampPolicy {
    ClampSubsonic,
    RejectSupersonic,
}

impl MachClampPolicy {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::ClampSubsonic => "亚音速钳位",
            Self::RejectSupersonic => "拒绝超音速",
        }
    }
}

impl fmt::Display for MachClampPolicy {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AttenuationModel {
    InverseSquare,
    Linear,
    Logarithmic,
    Exponential,
}

impl AttenuationModel {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::InverseSquare => "平方反比衰减",
            Self::Linear => "线性衰减",
            Self::Logarithmic => "对数衰减",
            Self::Exponential => "指数衰减",
        }
    }
}

impl fmt::Display for AttenuationModel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MotionRegime {
    Stationary,
    Approaching,
    Receding,
    ClampedSubsonic,
    CoincidentFallback,
}

impl MotionRegime {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Stationary => "相对静止",
            Self::Approaching => "正在接近",
            Self::Receding => "正在远离",
            Self::ClampedSubsonic => "亚音速钳位",
            Self::CoincidentFallback => "重合退化保护",
        }
    }
}

impl fmt::Display for MotionRegime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vec3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl Vec3 {
    pub fn zero() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            z: 0.0,
        }
    }

    pub fn new(x: f64, y: f64, z: f64) -> Result<Self, DopplerShiftDelayError> {
        Ok(Self {
            x: ensure_finite("x", x)?,
            y: ensure_finite("y", y)?,
            z: ensure_finite("z", z)?,
        })
    }

    pub fn validate(&self, prefix: &'static str) -> Result<(), DopplerShiftDelayError> {
        if !self.x.is_finite() || !self.y.is_finite() || !self.z.is_finite() {
            return Err(DopplerShiftDelayError::NonFiniteInput { field: prefix });
        }
        Ok(())
    }

    pub fn sub(self, other: Self) -> Self {
        Self {
            x: sanitize_f64(self.x - other.x),
            y: sanitize_f64(self.y - other.y),
            z: sanitize_f64(self.z - other.z),
        }
    }

    pub fn dot(self, other: Self) -> f64 {
        sanitize_f64(self.x * other.x + self.y * other.y + self.z * other.z)
    }

    pub fn norm_squared(self) -> f64 {
        sanitize_f64(self.dot(self))
    }

    pub fn norm(self) -> f64 {
        sanitize_f64(self.norm_squared().sqrt())
    }

    pub fn scale(self, factor: f64) -> Self {
        Self {
            x: sanitize_f64(self.x * factor),
            y: sanitize_f64(self.y * factor),
            z: sanitize_f64(self.z * factor),
        }
    }

    pub fn normalized(self) -> Option<Self> {
        let len = self.norm();
        if len < MIN_DISTANCE_M {
            None
        } else {
            Some(self.scale(1.0 / len))
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AirMediumSpec {
    pub temperature_c: f64,
    pub relative_humidity_pct: f64,
    pub speed_of_sound_mps: f64,
    pub absorption_db_per_meter_high: f64,
    pub absorption_reference_hz: f64,
}

impl Default for AirMediumSpec {
    fn default() -> Self {
        Self {
            temperature_c: 20.0,
            relative_humidity_pct: 50.0,
            speed_of_sound_mps: DEFAULT_SPEED_OF_SOUND_MPS,
            absorption_db_per_meter_high: 0.02,
            absorption_reference_hz: 8000.0,
        }
    }
}

impl AirMediumSpec {
    pub fn from_environment(
        temperature_c: f64,
        relative_humidity_pct: f64,
    ) -> Result<Self, DopplerShiftDelayError> {
        let temp = ensure_finite("temperature_c", temperature_c)?;
        let humidity = ensure_finite("relative_humidity_pct", relative_humidity_pct)?;
        if !(MIN_TEMPERATURE_C..=MAX_TEMPERATURE_C).contains(&temp) {
            return Err(DopplerShiftDelayError::InvalidTemperature { value: temp });
        }
        if !(0.0..=100.0).contains(&humidity) {
            return Err(DopplerShiftDelayError::InvalidHumidity { value: humidity });
        }
        let c = estimate_speed_of_sound_mps(temp, humidity)?;
        let humidity_factor = 1.0 + (50.0 - humidity).abs() * 0.008;
        let absorption_db = sanitize_f64(0.015 * humidity_factor);
        Ok(Self {
            temperature_c: temp,
            relative_humidity_pct: humidity,
            speed_of_sound_mps: c,
            absorption_db_per_meter_high: absorption_db,
            absorption_reference_hz: 8000.0,
        })
    }

    pub fn validate(&self) -> Result<(), DopplerShiftDelayError> {
        let temp = ensure_finite("temperature_c", self.temperature_c)?;
        let humidity = ensure_finite("relative_humidity_pct", self.relative_humidity_pct)?;
        let speed = ensure_finite("speed_of_sound_mps", self.speed_of_sound_mps)?;
        let absorption = ensure_finite(
            "absorption_db_per_meter_high",
            self.absorption_db_per_meter_high,
        )?;
        let ref_hz = ensure_finite("absorption_reference_hz", self.absorption_reference_hz)?;
        if !(MIN_TEMPERATURE_C..=MAX_TEMPERATURE_C).contains(&temp) {
            return Err(DopplerShiftDelayError::InvalidTemperature { value: temp });
        }
        if !(0.0..=100.0).contains(&humidity) {
            return Err(DopplerShiftDelayError::InvalidHumidity { value: humidity });
        }
        if !(MIN_SPEED_OF_SOUND_MPS..=MAX_SPEED_OF_SOUND_MPS).contains(&speed) {
            return Err(DopplerShiftDelayError::InvalidSpeedOfSound { value: speed });
        }
        if absorption < 0.0 {
            return Err(DopplerShiftDelayError::InvalidAirAbsorption { value: absorption });
        }
        if ref_hz <= 0.0 {
            return Err(DopplerShiftDelayError::InvalidAirAbsorption { value: ref_hz });
        }
        Ok(())
    }
}

pub fn estimate_speed_of_sound_mps(
    temperature_c: f64,
    relative_humidity_pct: f64,
) -> Result<f64, DopplerShiftDelayError> {
    let temp = ensure_finite("temperature_c", temperature_c)?;
    let humidity = ensure_finite("relative_humidity_pct", relative_humidity_pct)?;
    if !(MIN_TEMPERATURE_C..=MAX_TEMPERATURE_C).contains(&temp) {
        return Err(DopplerShiftDelayError::InvalidTemperature { value: temp });
    }
    if !(0.0..=100.0).contains(&humidity) {
        return Err(DopplerShiftDelayError::InvalidHumidity { value: humidity });
    }
    let dry = 331.3 + 0.606 * temp;
    let wet_correction = 0.0124 * humidity;
    let c =
        sanitize_f64((dry + wet_correction).clamp(MIN_SPEED_OF_SOUND_MPS, MAX_SPEED_OF_SOUND_MPS));
    Ok(c)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DistanceAttenuationSpec {
    pub model: AttenuationModel,
    pub ref_distance_m: f64,
    pub max_distance_m: f64,
    pub rolloff_factor: f64,
    pub min_gain_linear: f64,
}

impl Default for DistanceAttenuationSpec {
    fn default() -> Self {
        Self {
            model: AttenuationModel::InverseSquare,
            ref_distance_m: 1.0,
            max_distance_m: 100.0,
            rolloff_factor: 1.0,
            min_gain_linear: 0.0,
        }
    }
}

impl DistanceAttenuationSpec {
    pub fn validate(&self) -> Result<(), DopplerShiftDelayError> {
        let ref_d = ensure_finite("ref_distance_m", self.ref_distance_m)?;
        let max_d = ensure_finite("max_distance_m", self.max_distance_m)?;
        let rolloff = ensure_finite("rolloff_factor", self.rolloff_factor)?;
        let min_gain = ensure_finite("min_gain_linear", self.min_gain_linear)?;
        if ref_d <= 0.0 || max_d <= 0.0 || ref_d > max_d {
            return Err(DopplerShiftDelayError::InvalidDistanceBounds {
                ref_distance: ref_d,
                max_distance: max_d,
            });
        }
        if rolloff < 0.0 {
            return Err(DopplerShiftDelayError::InvalidRolloffFactor { value: rolloff });
        }
        if !(0.0..=1.0).contains(&min_gain) {
            return Err(DopplerShiftDelayError::InvalidRolloffFactor { value: min_gain });
        }
        Ok(())
    }

    pub fn evaluate_gain(&self, distance_m: f64) -> Result<f64, DopplerShiftDelayError> {
        self.validate()?;
        let dist = ensure_finite("distance_m", distance_m)?;
        let clamped_d = dist.clamp(self.ref_distance_m, self.max_distance_m);
        let raw_gain = match self.model {
            AttenuationModel::InverseSquare => {
                let denom =
                    self.ref_distance_m + self.rolloff_factor * (clamped_d - self.ref_distance_m);
                self.ref_distance_m / denom.max(MIN_DISTANCE_M)
            }
            AttenuationModel::Linear => {
                let span = (self.max_distance_m - self.ref_distance_m).max(MIN_DISTANCE_M);
                1.0 - self.rolloff_factor * ((clamped_d - self.ref_distance_m) / span)
            }
            AttenuationModel::Logarithmic => {
                let ratio = (clamped_d / self.ref_distance_m).max(1.0);
                let atten_db = 20.0 * self.rolloff_factor * ratio.log10();
                10.0_f64.powf(-atten_db / 20.0)
            }
            AttenuationModel::Exponential => {
                let ratio = (clamped_d / self.ref_distance_m).max(1.0);
                ratio.powf(-self.rolloff_factor)
            }
        };
        Ok(sanitize_f64(raw_gain.clamp(self.min_gain_linear, 1.0)))
    }
}

pub fn evaluate_air_absorption_db(
    medium: &AirMediumSpec,
    distance_m: f64,
    frequency_hz: f64,
) -> Result<f64, DopplerShiftDelayError> {
    medium.validate()?;
    let dist = ensure_finite("distance_m", distance_m)?;
    let freq = ensure_finite("frequency_hz", frequency_hz)?;
    if freq < 0.0 {
        return Err(DopplerShiftDelayError::InvalidAirAbsorption { value: freq });
    }
    let effective_d = dist.max(0.0);
    let freq_ratio = freq / medium.absorption_reference_hz;
    let freq_scale = freq_ratio * freq_ratio;
    let loss_db = medium.absorption_db_per_meter_high * effective_d * freq_scale;
    Ok(sanitize_f64(loss_db.max(0.0)))
}

pub fn suggest_air_lowpass_cutoff_hz(
    medium: &AirMediumSpec,
    distance_m: f64,
    sample_rate_hz: f64,
) -> Result<f64, DopplerShiftDelayError> {
    medium.validate()?;
    let dist = ensure_finite("distance_m", distance_m)?;
    let sr = ensure_finite("sample_rate_hz", sample_rate_hz)?;
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sr) {
        return Err(DopplerShiftDelayError::InvalidSampleRate { value: sr });
    }
    let nyquist = sr * 0.45;
    let effective_d = dist.max(0.0);
    let decay = (-medium.absorption_db_per_meter_high * effective_d * 0.06).exp();
    let cutoff = (nyquist * decay).clamp(250.0, nyquist);
    Ok(sanitize_f64(cutoff))
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DelaySmoothingSpec {
    pub smoothing_time_ms: f64,
    pub max_delay_rate_ms_per_sec: f64,
    pub max_pitch_ratio_step_per_sec: f64,
    pub min_delay_ms: f64,
    pub max_delay_ms: f64,
    pub min_pitch_ratio: f64,
    pub max_pitch_ratio: f64,
}

impl Default for DelaySmoothingSpec {
    fn default() -> Self {
        Self {
            smoothing_time_ms: 15.0,
            max_delay_rate_ms_per_sec: 850.0,
            max_pitch_ratio_step_per_sec: 12.0,
            min_delay_ms: 0.0,
            max_delay_ms: 2000.0,
            min_pitch_ratio: 0.25,
            max_pitch_ratio: 4.0,
        }
    }
}

impl DelaySmoothingSpec {
    pub fn validate(&self) -> Result<(), DopplerShiftDelayError> {
        let smooth_ms = ensure_finite("smoothing_time_ms", self.smoothing_time_ms)?;
        let max_rate = ensure_finite("max_delay_rate_ms_per_sec", self.max_delay_rate_ms_per_sec)?;
        let max_pitch_step = ensure_finite(
            "max_pitch_ratio_step_per_sec",
            self.max_pitch_ratio_step_per_sec,
        )?;
        let min_delay = ensure_finite("min_delay_ms", self.min_delay_ms)?;
        let max_delay = ensure_finite("max_delay_ms", self.max_delay_ms)?;
        let min_pitch = ensure_finite("min_pitch_ratio", self.min_pitch_ratio)?;
        let max_pitch = ensure_finite("max_pitch_ratio", self.max_pitch_ratio)?;

        if smooth_ms < 0.0 {
            return Err(DopplerShiftDelayError::InvalidSmoothingTime { value: smooth_ms });
        }
        if max_rate <= 0.0 {
            return Err(DopplerShiftDelayError::InvalidRateLimit {
                field: "max_delay_rate_ms_per_sec",
                value: max_rate,
            });
        }
        if max_pitch_step <= 0.0 {
            return Err(DopplerShiftDelayError::InvalidRateLimit {
                field: "max_pitch_ratio_step_per_sec",
                value: max_pitch_step,
            });
        }
        if min_delay < 0.0 || max_delay < min_delay {
            return Err(DopplerShiftDelayError::InvalidDelayBounds {
                min_delay_ms: min_delay,
                max_delay_ms: max_delay,
            });
        }
        if min_pitch <= 0.0 || max_pitch < min_pitch {
            return Err(DopplerShiftDelayError::InvalidPitchRatioBounds {
                min_ratio: min_pitch,
                max_ratio: max_pitch,
            });
        }
        Ok(())
    }

    pub fn alpha_for_dt(&self, dt_s: f64) -> f64 {
        if self.smoothing_time_ms <= 0.0 || dt_s <= 0.0 {
            return 1.0;
        }
        let tau_s = self.smoothing_time_ms * 1.0e-3;
        sanitize_f64((1.0 - (-dt_s / tau_s).exp()).clamp(0.0, 1.0))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DopplerShiftDelayConfig {
    pub sample_rate_hz: f64,
    pub max_mach: f64,
    pub clamp_policy: MachClampPolicy,
    pub medium: AirMediumSpec,
    pub attenuation: DistanceAttenuationSpec,
    pub smoothing: DelaySmoothingSpec,
}

impl Default for DopplerShiftDelayConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            max_mach: DEFAULT_MAX_MACH,
            clamp_policy: MachClampPolicy::ClampSubsonic,
            medium: AirMediumSpec::default(),
            attenuation: DistanceAttenuationSpec::default(),
            smoothing: DelaySmoothingSpec::default(),
        }
    }
}

impl DopplerShiftDelayConfig {
    pub fn validate(&self) -> Result<(), DopplerShiftDelayError> {
        let sr = ensure_finite("sample_rate_hz", self.sample_rate_hz)?;
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sr) {
            return Err(DopplerShiftDelayError::InvalidSampleRate { value: sr });
        }
        let mach = ensure_finite("max_mach", self.max_mach)?;
        if mach <= 0.0 || mach > ABSOLUTE_MAX_MACH {
            return Err(DopplerShiftDelayError::InvalidMachLimit { value: mach });
        }
        self.medium.validate()?;
        self.attenuation.validate()?;
        self.smoothing.validate()?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TrajectoryKeyframe {
    pub time_s: f64,
    pub source_pos: Vec3,
    pub source_vel: Vec3,
    pub listener_pos: Vec3,
    pub listener_vel: Vec3,
}

impl TrajectoryKeyframe {
    pub fn validate(&self, index: usize) -> Result<(), DopplerShiftDelayError> {
        let t = ensure_finite("time_s", self.time_s)?;
        if t < 0.0 {
            return Err(DopplerShiftDelayError::NegativeTimestamp { index, time_s: t });
        }
        self.source_pos.validate("source_pos")?;
        self.source_vel.validate("source_vel")?;
        self.listener_pos.validate("listener_pos")?;
        self.listener_vel.validate("listener_vel")?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RadialProjection {
    pub distance_m: f64,
    pub unit_source_to_listener: Vec3,
    pub source_radial_mps: f64,
    pub listener_radial_mps: f64,
    pub closing_speed_mps: f64,
    pub raw_mach: f64,
    pub clamped_mach: f64,
    pub was_clamped: bool,
    pub regime: MotionRegime,
}

pub fn project_relative_radial_velocity(
    frame: &TrajectoryKeyframe,
    config: &DopplerShiftDelayConfig,
) -> Result<RadialProjection, DopplerShiftDelayError> {
    config.validate()?;
    frame.validate(0)?;
    let displacement = frame.listener_pos.sub(frame.source_pos);
    let distance_m = displacement.norm();
    let c = config.medium.speed_of_sound_mps;

    let Some(unit_dir) = displacement.normalized() else {
        return Ok(RadialProjection {
            distance_m: 0.0,
            unit_source_to_listener: Vec3::zero(),
            source_radial_mps: 0.0,
            listener_radial_mps: 0.0,
            closing_speed_mps: 0.0,
            raw_mach: 0.0,
            clamped_mach: 0.0,
            was_clamped: false,
            regime: MotionRegime::CoincidentFallback,
        });
    };

    let source_radial_mps = sanitize_f64(frame.source_vel.dot(unit_dir));
    let listener_radial_mps = sanitize_f64(frame.listener_vel.dot(unit_dir));
    let closing_speed_mps = sanitize_f64(source_radial_mps - listener_radial_mps);
    let raw_mach = sanitize_f64(closing_speed_mps / c);

    if raw_mach.abs() > config.max_mach && config.clamp_policy == MachClampPolicy::RejectSupersonic
    {
        return Err(DopplerShiftDelayError::SupersonicVelocityRejected {
            mach: raw_mach.abs(),
            limit: config.max_mach,
        });
    }

    let was_clamped = raw_mach.abs() > config.max_mach;
    let clamped_mach = sanitize_f64(raw_mach.clamp(-config.max_mach, config.max_mach));

    let regime = if was_clamped {
        MotionRegime::ClampedSubsonic
    } else if closing_speed_mps.abs() < 1.0e-4 {
        MotionRegime::Stationary
    } else if closing_speed_mps > 0.0 {
        MotionRegime::Approaching
    } else {
        MotionRegime::Receding
    };

    Ok(RadialProjection {
        distance_m,
        unit_source_to_listener: unit_dir,
        source_radial_mps,
        listener_radial_mps,
        closing_speed_mps,
        raw_mach,
        clamped_mach,
        was_clamped,
        regime,
    })
}

pub fn compute_doppler_pitch_ratio(
    source_radial_mps: f64,
    listener_radial_mps: f64,
    config: &DopplerShiftDelayConfig,
) -> Result<f64, DopplerShiftDelayError> {
    config.validate()?;
    let vs = ensure_finite("source_radial_mps", source_radial_mps)?;
    let vl = ensure_finite("listener_radial_mps", listener_radial_mps)?;
    let c = config.medium.speed_of_sound_mps;
    let max_speed = c * config.max_mach;
    let vs_clamped = vs.clamp(-max_speed, max_speed);
    let vl_clamped = vl.clamp(-max_speed, max_speed);
    let numerator = (c - vl_clamped).max(c * (1.0 - ABSOLUTE_MAX_MACH));
    let denominator = (c - vs_clamped).max(c * (1.0 - ABSOLUTE_MAX_MACH));
    let raw_ratio = numerator / denominator;
    Ok(sanitize_f64(raw_ratio.clamp(
        config.smoothing.min_pitch_ratio,
        config.smoothing.max_pitch_ratio,
    )))
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FractionalDelayPoint {
    pub time_s: f64,
    pub distance_m: f64,
    pub closing_speed_mps: f64,
    pub raw_delay_ms: f64,
    pub smoothed_delay_ms: f64,
    pub delay_samples: f64,
    pub delay_int_samples: usize,
    pub delay_frac_samples: f64,
    pub delay_rate_ms_per_sec: f64,
    pub rate_limited: bool,
    pub pitch_ratio: f64,
    pub smoothed_pitch_ratio: f64,
    pub distance_gain_linear: f64,
    pub air_absorption_db: f64,
    pub air_lowpass_hz: f64,
    pub regime: MotionRegime,
    pub mach_clamped: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DopplerTrajectoryReport {
    pub points: Vec<FractionalDelayPoint>,
    pub peak_pitch_ratio: f64,
    pub min_pitch_ratio: f64,
    pub max_delay_ms: f64,
    pub min_delay_ms: f64,
    pub rate_limited_count: usize,
    pub mach_clamped_count: usize,
    pub regime_counts: BTreeMap<MotionRegime, usize>,
    pub fingerprint_fnv1a64: u64,
}

pub fn fnv1a_64_update(mut hash: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    hash
}

fn compute_report_fingerprint(points: &[FractionalDelayPoint]) -> u64 {
    let mut hash = FNV1A_OFFSET_BASIS;
    hash = fnv1a_64_update(hash, &(points.len() as u64).to_le_bytes());
    for pt in points {
        hash = fnv1a_64_update(hash, &pt.time_s.to_bits().to_le_bytes());
        hash = fnv1a_64_update(hash, &pt.smoothed_delay_ms.to_bits().to_le_bytes());
        hash = fnv1a_64_update(hash, &pt.smoothed_pitch_ratio.to_bits().to_le_bytes());
        hash = fnv1a_64_update(hash, &pt.distance_gain_linear.to_bits().to_le_bytes());
    }
    hash
}

pub fn evaluate_doppler_delay_trajectory(
    keyframes: &[TrajectoryKeyframe],
    config: &DopplerShiftDelayConfig,
) -> Result<DopplerTrajectoryReport, DopplerShiftDelayError> {
    config.validate()?;
    if keyframes.is_empty() {
        return Err(DopplerShiftDelayError::EmptyTrajectory);
    }
    if keyframes.len() > MAX_FRAMES_LIMIT {
        return Err(DopplerShiftDelayError::TrajectoryTooLong {
            count: keyframes.len(),
            max_count: MAX_FRAMES_LIMIT,
        });
    }

    let mut previous_time_s = 0.0;
    for (idx, frame) in keyframes.iter().enumerate() {
        frame.validate(idx)?;
        if idx > 0 && frame.time_s <= previous_time_s {
            return Err(DopplerShiftDelayError::NonMonotonicTimestamp {
                index: idx,
                previous_s: previous_time_s,
                current_s: frame.time_s,
            });
        }
        previous_time_s = frame.time_s;
    }

    let c = config.medium.speed_of_sound_mps;
    let sr = config.sample_rate_hz;
    let mut points = Vec::with_capacity(keyframes.len());
    let mut regime_counts: BTreeMap<MotionRegime, usize> = BTreeMap::new();
    let mut rate_limited_count = 0usize;
    let mut mach_clamped_count = 0usize;

    let mut prev_time = keyframes[0].time_s;
    let mut prev_delay_ms = 0.0;
    let mut prev_pitch_ratio = 1.0;

    for (idx, frame) in keyframes.iter().enumerate() {
        let proj = project_relative_radial_velocity(frame, config)?;
        let raw_delay_ms = sanitize_f64((proj.distance_m / c) * 1000.0)
            .clamp(config.smoothing.min_delay_ms, config.smoothing.max_delay_ms);
        let pitch_ratio =
            compute_doppler_pitch_ratio(proj.source_radial_mps, proj.listener_radial_mps, config)?;

        let (smoothed_delay_ms, smoothed_pitch_ratio, delay_rate_ms_per_sec, rate_limited) =
            if idx == 0 {
                (raw_delay_ms, pitch_ratio, 0.0, false)
            } else {
                let dt_s = frame.time_s - prev_time;
                let alpha = config.smoothing.alpha_for_dt(dt_s);
                let ema_delay = prev_delay_ms + alpha * (raw_delay_ms - prev_delay_ms);
                let max_delta_delay = config.smoothing.max_delay_rate_ms_per_sec * dt_s;
                let raw_delta_delay = ema_delay - prev_delay_ms;
                let delay_was_limited = raw_delta_delay.abs() > max_delta_delay;
                let clamped_delay = (prev_delay_ms
                    + raw_delta_delay.clamp(-max_delta_delay, max_delta_delay))
                .clamp(config.smoothing.min_delay_ms, config.smoothing.max_delay_ms);

                let ema_pitch = prev_pitch_ratio + alpha * (pitch_ratio - prev_pitch_ratio);
                let max_delta_pitch = config.smoothing.max_pitch_ratio_step_per_sec * dt_s;
                let raw_delta_pitch = ema_pitch - prev_pitch_ratio;
                let pitch_was_limited = raw_delta_pitch.abs() > max_delta_pitch;
                let clamped_pitch = (prev_pitch_ratio
                    + raw_delta_pitch.clamp(-max_delta_pitch, max_delta_pitch))
                .clamp(
                    config.smoothing.min_pitch_ratio,
                    config.smoothing.max_pitch_ratio,
                );

                let rate_ms_s = sanitize_f64((clamped_delay - prev_delay_ms) / dt_s);
                (
                    sanitize_f64(clamped_delay),
                    sanitize_f64(clamped_pitch),
                    rate_ms_s,
                    delay_was_limited || pitch_was_limited,
                )
            };

        let delay_samples = sanitize_f64((smoothed_delay_ms * 1.0e-3) * sr).max(0.0);
        let delay_int_samples = delay_samples.floor() as usize;
        let delay_frac_samples = sanitize_f64(delay_samples - (delay_int_samples as f64));
        let distance_gain_linear = config.attenuation.evaluate_gain(proj.distance_m)?;
        let air_absorption_db = evaluate_air_absorption_db(
            &config.medium,
            proj.distance_m,
            config.medium.absorption_reference_hz,
        )?;
        let air_lowpass_hz = suggest_air_lowpass_cutoff_hz(&config.medium, proj.distance_m, sr)?;

        if rate_limited {
            rate_limited_count += 1;
        }
        if proj.was_clamped {
            mach_clamped_count += 1;
        }
        *regime_counts.entry(proj.regime).or_insert(0) += 1;

        points.push(FractionalDelayPoint {
            time_s: frame.time_s,
            distance_m: proj.distance_m,
            closing_speed_mps: proj.closing_speed_mps,
            raw_delay_ms,
            smoothed_delay_ms,
            delay_samples,
            delay_int_samples,
            delay_frac_samples,
            delay_rate_ms_per_sec,
            rate_limited,
            pitch_ratio,
            smoothed_pitch_ratio,
            distance_gain_linear,
            air_absorption_db,
            air_lowpass_hz,
            regime: proj.regime,
            mach_clamped: proj.was_clamped,
        });

        prev_time = frame.time_s;
        prev_delay_ms = smoothed_delay_ms;
        prev_pitch_ratio = smoothed_pitch_ratio;
    }

    let mut peak_pitch_ratio = f64::NEG_INFINITY;
    let mut min_pitch_ratio = f64::INFINITY;
    let mut max_delay_ms = f64::NEG_INFINITY;
    let mut min_delay_ms = f64::INFINITY;

    for pt in &points {
        peak_pitch_ratio = peak_pitch_ratio.max(pt.smoothed_pitch_ratio);
        min_pitch_ratio = min_pitch_ratio.min(pt.smoothed_pitch_ratio);
        max_delay_ms = max_delay_ms.max(pt.smoothed_delay_ms);
        min_delay_ms = min_delay_ms.min(pt.smoothed_delay_ms);
    }

    let fingerprint_fnv1a64 = compute_report_fingerprint(&points);

    Ok(DopplerTrajectoryReport {
        points,
        peak_pitch_ratio,
        min_pitch_ratio,
        max_delay_ms,
        min_delay_ms,
        rate_limited_count,
        mach_clamped_count,
        regime_counts,
        fingerprint_fnv1a64,
    })
}

pub fn interpolate_fractional_delay_sample(
    ring: &[f64],
    write_index: usize,
    delay_samples: f64,
) -> f64 {
    if ring.is_empty() {
        return 0.0;
    }
    let len = ring.len();
    let clamped = sanitize_f64(delay_samples).clamp(0.0, (len.saturating_sub(2)) as f64);
    let whole = clamped.floor() as usize;
    let frac = clamped - (whole as f64);
    let base = (write_index + len - (whole % len)) % len;
    let prev = (base + len - 1) % len;
    let a = sanitize_f64(ring[base]);
    let b = sanitize_f64(ring[prev]);
    sanitize_f64(a + (b - a) * frac)
}

#[cfg(test)]
mod tests;

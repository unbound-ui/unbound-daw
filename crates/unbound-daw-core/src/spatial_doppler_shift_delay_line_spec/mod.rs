use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

const FNV1A_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV1A_PRIME: u64 = 0x100000001b3;
const EPS_ZERO: f64 = 1.0e-12;
const DENORMAL_FLOOR: f64 = 1.0e-20;
const MAX_SEQUENCE_FRAMES: usize = 65_536;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_SOUND_SPEED_MPS: f64 = 100.0;
const MAX_SOUND_SPEED_MPS: f64 = 1_600.0;
const MAX_DELAY_MS_LIMIT: f64 = 10_000.0;
const MAX_RING_CAPACITY_SAMPLES: usize = 4_194_304;
const THIRAN_EPS: f64 = 1.0e-6;

#[derive(Debug, Clone, PartialEq)]
pub enum DopplerDelayLineError {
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
    NonFiniteValue {
        field: &'static str,
    },
    InvalidDistanceBounds {
        min_m: f64,
        max_m: f64,
    },
    InvalidMachLimit {
        value: f64,
    },
    InvalidPitchRatioBounds {
        min_ratio: f64,
        max_ratio: f64,
    },
    InvalidMaxDelayMs {
        value: f64,
    },
    InvalidGuardSamples {
        value: usize,
    },
    RingCapacityOverflow {
        required: usize,
    },
    InvalidSmoothingMs {
        value: f64,
    },
    InvalidSlewRate {
        value: f64,
    },
    SupersonicInputRejected {
        mach: f64,
        limit: f64,
    },
    InvalidSourceId,
    InvalidFractionalOffset {
        value: f64,
    },
    InsufficientSamplesForMode {
        mode_zh: &'static str,
        needed: usize,
        actual: usize,
    },
    ReadPositionOutOfBounds {
        read_pos: f64,
        len: usize,
    },
    InvalidTimeDeltaMs {
        value: f64,
    },
    EmptyFrameSequence,
    TooManyFrames {
        count: usize,
        limit: usize,
    },
    NonMonotonicTimestamp {
        prev_ms: f64,
        curr_ms: f64,
    },
}

impl DopplerDelayLineError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidSampleRate { value } => format!(
                "采样率无效：{value:.2} Hz，必须在 {MIN_SAMPLE_RATE_HZ:.0} 至 {MAX_SAMPLE_RATE_HZ:.0} Hz 之间"
            ),
            Self::InvalidSpeedOfSound { value } => format!(
                "声速参数无效：{value:.2} m/s，必须在 {MIN_SOUND_SPEED_MPS:.0} 至 {MAX_SOUND_SPEED_MPS:.0} m/s 之间"
            ),
            Self::InvalidTemperature { value } => {
                format!("环境温度无效：{value:.2} °C，必须在 -60.0 至 80.0 °C 之间")
            }
            Self::InvalidHumidity { value } => {
                format!("相对湿度无效：{value:.2}%，必须在 0.0% 至 100.0% 之间")
            }
            Self::NonFiniteValue { field } => {
                format!("字段 {field} 包含非有限数值（NaN 或无穷大）")
            }
            Self::InvalidDistanceBounds { min_m, max_m } => {
                format!("距离范围无效：最小距离 {min_m:.3} m，最大距离 {max_m:.3} m")
            }
            Self::InvalidMachLimit { value } => {
                format!("马赫数上限无效：{value:.3}，必须大于 0.0 且小于 1.0")
            }
            Self::InvalidPitchRatioBounds {
                min_ratio,
                max_ratio,
            } => format!("音高比范围无效：下限 {min_ratio:.3}，上限 {max_ratio:.3}"),
            Self::InvalidMaxDelayMs { value } => {
                format!(
                    "最大延迟时间无效：{value:.3} ms，必须在 (0, {MAX_DELAY_MS_LIMIT:.0}] ms 之间"
                )
            }
            Self::InvalidGuardSamples { value } => {
                format!("保护采样点数量无效：{value}，不能超过 1024")
            }
            Self::RingCapacityOverflow { required } => format!(
                "环形缓冲区容量超出上限：需要 {required} 采样点，上限为 {MAX_RING_CAPACITY_SAMPLES}"
            ),
            Self::InvalidSmoothingMs { value } => {
                format!("延迟平滑时间常数无效：{value:.3} ms，必须大于等于 0.0")
            }
            Self::InvalidSlewRate { value } => {
                format!("最大延迟变化斜率无效：{value:.6} 采样点/采样点，必须大于 0.0")
            }
            Self::SupersonicInputRejected { mach, limit } => {
                format!("检测到超音速相对运动：马赫数 {mach:.3} 超过安全上限 {limit:.3}")
            }
            Self::InvalidSourceId => "声源标识符不能为空或仅包含空白字符".to_string(),
            Self::InvalidFractionalOffset { value } => {
                format!("分数延迟偏移量无效：{value:.6}，必须在 [0.0, 1.0) 区间内")
            }
            Self::InsufficientSamplesForMode {
                mode_zh,
                needed,
                actual,
            } => format!("插值模式「{mode_zh}」需要至少 {needed} 个采样点，实际仅提供 {actual} 个"),
            Self::ReadPositionOutOfBounds { read_pos, len } => {
                format!("读取位置 {read_pos:.4} 超出样本缓冲区边界 [0, {len})")
            }
            Self::InvalidTimeDeltaMs { value } => {
                format!("时间步长无效：{value:.4} ms，必须为非负有限数值")
            }
            Self::EmptyFrameSequence => "多普勒帧序列不能为空".to_string(),
            Self::TooManyFrames { count, limit } => {
                format!("多普勒帧数量 {count} 超过上限 {limit}")
            }
            Self::NonMonotonicTimestamp { prev_ms, curr_ms } => {
                format!("时间戳未严格递增：前帧 {prev_ms:.4} ms，当前帧 {curr_ms:.4} ms")
            }
        }
    }
}

impl fmt::Display for DopplerDelayLineError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message_zh())
    }
}

impl Error for DopplerDelayLineError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MediumPreset {
    DryAir20C,
    DryAir0C,
    HumidStudio24C,
    ConcertHall22C,
    Custom,
}

impl MediumPreset {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::DryAir20C => "20°C 干燥空气",
            Self::DryAir0C => "0°C 干燥空气",
            Self::HumidStudio24C => "24°C 湿润棚内空气",
            Self::ConcertHall22C => "22°C 音乐厅空气",
            Self::Custom => "自定义介质",
        }
    }
}

impl fmt::Display for MediumPreset {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.label_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum InterpolationMode {
    Nearest,
    Linear,
    CubicHermite,
    Lagrange4,
    AllpassThiran,
}

impl InterpolationMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Nearest => "最近邻插值",
            Self::Linear => "线性插值",
            Self::CubicHermite => "三次埃尔米特插值",
            Self::Lagrange4 => "四点拉格朗日插值",
            Self::AllpassThiran => "一阶蒂朗全通插值",
        }
    }

    pub fn tap_count(self) -> usize {
        match self {
            Self::Nearest => 1,
            Self::Linear => 2,
            Self::CubicHermite => 4,
            Self::Lagrange4 => 4,
            Self::AllpassThiran => 2,
        }
    }

    pub fn min_guard_samples(self) -> usize {
        match self {
            Self::Nearest => 1,
            Self::Linear => 2,
            Self::CubicHermite => 4,
            Self::Lagrange4 => 4,
            Self::AllpassThiran => 2,
        }
    }
}

impl fmt::Display for InterpolationMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.label_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DopplerFormulaMode {
    Classical,
    ClampedRatio,
    SmoothSlewLimited,
}

impl DopplerFormulaMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Classical => "经典多普勒公式",
            Self::ClampedRatio => "限幅音高比模式",
            Self::SmoothSlewLimited => "斜率平滑限幅模式",
        }
    }
}

impl fmt::Display for DopplerFormulaMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.label_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SupersonicPolicy {
    ClampToSubsonic,
    Reject,
}

impl SupersonicPolicy {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::ClampToSubsonic => "钳位至亚音速",
            Self::Reject => "拒绝超音速输入",
        }
    }
}

impl fmt::Display for SupersonicPolicy {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.label_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vec3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl Vec3 {
    pub fn new(x: f64, y: f64, z: f64) -> Result<Self, DopplerDelayLineError> {
        let sx = sanitize_finite(x, "Vec3.x")?;
        let sy = sanitize_finite(y, "Vec3.y")?;
        let sz = sanitize_finite(z, "Vec3.z")?;
        Ok(Self {
            x: sx,
            y: sy,
            z: sz,
        })
    }

    pub fn zero() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            z: 0.0,
        }
    }

    pub fn sub(self, other: Self) -> Self {
        Self {
            x: sanitize_denormal(self.x - other.x),
            y: sanitize_denormal(self.y - other.y),
            z: sanitize_denormal(self.z - other.z),
        }
    }

    pub fn dot(self, other: Self) -> f64 {
        sanitize_denormal(self.x * other.x + self.y * other.y + self.z * other.z)
    }

    pub fn norm(self) -> f64 {
        let sq = self.dot(self);
        if sq <= 0.0 { 0.0 } else { sq.sqrt() }
    }

    pub fn distance_to(self, other: Self) -> f64 {
        self.sub(other).norm()
    }

    pub fn normalize_or_zero(self) -> Self {
        let len = self.norm();
        if len <= EPS_ZERO {
            Self::zero()
        } else {
            Self {
                x: sanitize_denormal(self.x / len),
                y: sanitize_denormal(self.y / len),
                z: sanitize_denormal(self.z / len),
            }
        }
    }

    pub fn validate(self, field: &'static str) -> Result<Self, DopplerDelayLineError> {
        if !self.x.is_finite() || !self.y.is_finite() || !self.z.is_finite() {
            return Err(DopplerDelayLineError::NonFiniteValue { field });
        }
        Ok(Self {
            x: sanitize_denormal(self.x),
            y: sanitize_denormal(self.y),
            z: sanitize_denormal(self.z),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AcousticMedium {
    pub preset: MediumPreset,
    pub speed_of_sound_mps: f64,
    pub temperature_c: f64,
    pub relative_humidity_pct: f64,
}

impl AcousticMedium {
    pub fn from_preset(preset: MediumPreset) -> Self {
        match preset {
            MediumPreset::DryAir20C => Self {
                preset,
                speed_of_sound_mps: 343.21,
                temperature_c: 20.0,
                relative_humidity_pct: 20.0,
            },
            MediumPreset::DryAir0C => Self {
                preset,
                speed_of_sound_mps: 331.30,
                temperature_c: 0.0,
                relative_humidity_pct: 0.0,
            },
            MediumPreset::HumidStudio24C => Self {
                preset,
                speed_of_sound_mps: 346.35,
                temperature_c: 24.0,
                relative_humidity_pct: 55.0,
            },
            MediumPreset::ConcertHall22C => Self {
                preset,
                speed_of_sound_mps: 344.95,
                temperature_c: 22.0,
                relative_humidity_pct: 45.0,
            },
            MediumPreset::Custom => Self {
                preset: MediumPreset::Custom,
                speed_of_sound_mps: 343.0,
                temperature_c: 20.0,
                relative_humidity_pct: 50.0,
            },
        }
    }

    pub fn from_temperature_and_humidity(
        temperature_c: f64,
        relative_humidity_pct: f64,
    ) -> Result<Self, DopplerDelayLineError> {
        let temp = sanitize_finite(temperature_c, "temperature_c")?;
        if !(-60.0..=80.0).contains(&temp) {
            return Err(DopplerDelayLineError::InvalidTemperature { value: temp });
        }
        let rh = sanitize_finite(relative_humidity_pct, "relative_humidity_pct")?;
        if !(0.0..=100.0).contains(&rh) {
            return Err(DopplerDelayLineError::InvalidHumidity { value: rh });
        }
        let speed = 331.30 + 0.606 * temp + 0.0124 * rh;
        Ok(Self {
            preset: MediumPreset::Custom,
            speed_of_sound_mps: sanitize_denormal(speed),
            temperature_c: temp,
            relative_humidity_pct: rh,
        })
    }

    pub fn custom_speed(speed_of_sound_mps: f64) -> Result<Self, DopplerDelayLineError> {
        let speed = sanitize_finite(speed_of_sound_mps, "speed_of_sound_mps")?;
        if !(MIN_SOUND_SPEED_MPS..=MAX_SOUND_SPEED_MPS).contains(&speed) {
            return Err(DopplerDelayLineError::InvalidSpeedOfSound { value: speed });
        }
        Ok(Self {
            preset: MediumPreset::Custom,
            speed_of_sound_mps: speed,
            temperature_c: 20.0,
            relative_humidity_pct: 50.0,
        })
    }

    pub fn validate(&self) -> Result<(), DopplerDelayLineError> {
        let speed = sanitize_finite(self.speed_of_sound_mps, "speed_of_sound_mps")?;
        if !(MIN_SOUND_SPEED_MPS..=MAX_SOUND_SPEED_MPS).contains(&speed) {
            return Err(DopplerDelayLineError::InvalidSpeedOfSound { value: speed });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DelayLineSpec {
    pub sample_rate_hz: f64,
    pub max_delay_ms: f64,
    pub interpolation: InterpolationMode,
    pub extra_guard_samples: usize,
    pub power_of_two_capacity: bool,
}

impl DelayLineSpec {
    pub fn validate(&self) -> Result<(), DopplerDelayLineError> {
        let sr = sanitize_finite(self.sample_rate_hz, "sample_rate_hz")?;
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sr) {
            return Err(DopplerDelayLineError::InvalidSampleRate { value: sr });
        }
        let max_ms = sanitize_finite(self.max_delay_ms, "max_delay_ms")?;
        if max_ms <= 0.0 || max_ms > MAX_DELAY_MS_LIMIT {
            return Err(DopplerDelayLineError::InvalidMaxDelayMs { value: max_ms });
        }
        if self.extra_guard_samples > 1024 {
            return Err(DopplerDelayLineError::InvalidGuardSamples {
                value: self.extra_guard_samples,
            });
        }
        let _cap = self.required_ring_samples()?;
        Ok(())
    }

    pub fn max_delay_samples_raw(&self) -> f64 {
        sanitize_denormal(self.max_delay_ms * 0.001 * self.sample_rate_hz)
    }

    pub fn min_safe_delay_samples(&self) -> f64 {
        match self.interpolation {
            InterpolationMode::Nearest => 0.0,
            InterpolationMode::Linear => 1.0,
            InterpolationMode::CubicHermite => 2.0,
            InterpolationMode::Lagrange4 => 2.0,
            InterpolationMode::AllpassThiran => 1.0,
        }
    }

    pub fn required_ring_samples(&self) -> Result<usize, DopplerDelayLineError> {
        let raw_max = self.max_delay_samples_raw().ceil() as usize;
        let guard = self
            .interpolation
            .min_guard_samples()
            .saturating_add(self.extra_guard_samples)
            .saturating_add(4);
        let needed = raw_max.saturating_add(guard);
        let capacity = if self.power_of_two_capacity {
            needed
                .checked_next_power_of_two()
                .ok_or(DopplerDelayLineError::RingCapacityOverflow { required: needed })?
        } else {
            needed
        };
        if capacity == 0 || capacity > MAX_RING_CAPACITY_SAMPLES {
            return Err(DopplerDelayLineError::RingCapacityOverflow { required: capacity });
        }
        Ok(capacity)
    }

    pub fn max_safe_delay_samples(&self) -> Result<f64, DopplerDelayLineError> {
        let cap = self.required_ring_samples()? as f64;
        let guard = (self.interpolation.min_guard_samples() + 2) as f64;
        let by_cap = (cap - guard).max(self.min_safe_delay_samples());
        Ok(self.max_delay_samples_raw().min(by_cap))
    }

    pub fn latency_samples(&self) -> usize {
        match self.interpolation {
            InterpolationMode::Nearest => 0,
            InterpolationMode::Linear => 1,
            InterpolationMode::CubicHermite => 2,
            InterpolationMode::Lagrange4 => 2,
            InterpolationMode::AllpassThiran => 1,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DopplerConfig {
    pub medium: AcousticMedium,
    pub formula_mode: DopplerFormulaMode,
    pub supersonic_policy: SupersonicPolicy,
    pub max_mach_ratio: f64,
    pub min_pitch_ratio: f64,
    pub max_pitch_ratio: f64,
    pub delay_smoothing_ms: f64,
    pub max_delay_slew_samples_per_sample: f64,
    pub min_distance_m: f64,
    pub max_distance_m: f64,
    pub delay_line: DelayLineSpec,
}

impl DopplerConfig {
    pub fn default_studio(sample_rate_hz: f64) -> Self {
        Self {
            medium: AcousticMedium::from_preset(MediumPreset::DryAir20C),
            formula_mode: DopplerFormulaMode::SmoothSlewLimited,
            supersonic_policy: SupersonicPolicy::ClampToSubsonic,
            max_mach_ratio: 0.90,
            min_pitch_ratio: 0.25,
            max_pitch_ratio: 4.00,
            delay_smoothing_ms: 8.0,
            max_delay_slew_samples_per_sample: 0.25,
            min_distance_m: 0.25,
            max_distance_m: 250.0,
            delay_line: DelayLineSpec {
                sample_rate_hz,
                max_delay_ms: 1_000.0,
                interpolation: InterpolationMode::Lagrange4,
                extra_guard_samples: 8,
                power_of_two_capacity: true,
            },
        }
    }

    pub fn validate(&self) -> Result<(), DopplerDelayLineError> {
        self.medium.validate()?;
        self.delay_line.validate()?;
        let mach = sanitize_finite(self.max_mach_ratio, "max_mach_ratio")?;
        if mach <= 0.0 || mach >= 1.0 {
            return Err(DopplerDelayLineError::InvalidMachLimit { value: mach });
        }
        let min_p = sanitize_finite(self.min_pitch_ratio, "min_pitch_ratio")?;
        let max_p = sanitize_finite(self.max_pitch_ratio, "max_pitch_ratio")?;
        if min_p <= 0.0 || max_p <= 0.0 || min_p > max_p {
            return Err(DopplerDelayLineError::InvalidPitchRatioBounds {
                min_ratio: min_p,
                max_ratio: max_p,
            });
        }
        let smooth = sanitize_finite(self.delay_smoothing_ms, "delay_smoothing_ms")?;
        if smooth < 0.0 {
            return Err(DopplerDelayLineError::InvalidSmoothingMs { value: smooth });
        }
        let slew = sanitize_finite(
            self.max_delay_slew_samples_per_sample,
            "max_delay_slew_samples_per_sample",
        )?;
        if slew <= 0.0 {
            return Err(DopplerDelayLineError::InvalidSlewRate { value: slew });
        }
        let min_d = sanitize_finite(self.min_distance_m, "min_distance_m")?;
        let max_d = sanitize_finite(self.max_distance_m, "max_distance_m")?;
        if min_d <= 0.0 || max_d <= 0.0 || min_d > max_d {
            return Err(DopplerDelayLineError::InvalidDistanceBounds {
                min_m: min_d,
                max_m: max_d,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SourceKinematics {
    pub source_id: String,
    pub position_m: Vec3,
    pub velocity_mps: Vec3,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ListenerKinematics {
    pub position_m: Vec3,
    pub velocity_mps: Vec3,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DopplerFrameInput {
    pub timestamp_ms: f64,
    pub source: SourceKinematics,
    pub listener: ListenerKinematics,
}

#[derive(Debug, Clone, PartialEq)]
pub struct InterpolationEvaluation {
    pub mode: InterpolationMode,
    pub tap_count: usize,
    pub weights: [f64; 4],
    pub thiran_allpass_coeff: f64,
    pub dc_gain: f64,
    pub passband_attenuation_db_estimate: f64,
    pub max_phase_error_deg_estimate: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DopplerFrameSpec {
    pub timestamp_ms: f64,
    pub source_id: String,
    pub distance_m: f64,
    pub relative_radial_velocity_mps: f64,
    pub source_radial_speed_mps: f64,
    pub listener_radial_speed_mps: f64,
    pub mach_ratio: f64,
    pub supersonic_clamped: bool,
    pub raw_pitch_ratio: f64,
    pub effective_pitch_ratio: f64,
    pub pitch_shift_semitones: f64,
    pub target_delay_ms: f64,
    pub target_delay_samples: f64,
    pub smoothed_delay_samples: f64,
    pub delay_slew_samples_per_sample: f64,
    pub slew_limited: bool,
    pub interpolation: InterpolationMode,
    pub tap_index_floor: usize,
    pub fractional_offset: f64,
    pub interpolation_weights: [f64; 4],
    pub thiran_allpass_coeff: f64,
    pub delay_line_capacity_samples: usize,
    pub buffer_overflow_clamped: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DopplerSequenceReport {
    pub frames: Vec<DopplerFrameSpec>,
    pub min_pitch_ratio: f64,
    pub max_pitch_ratio: f64,
    pub max_abs_semitones: f64,
    pub min_delay_samples: f64,
    pub max_delay_samples: f64,
    pub max_abs_slew: f64,
    pub clamped_frame_count: usize,
    pub slew_limited_frame_count: usize,
    pub overflow_clamped_frame_count: usize,
    pub mode_counts: BTreeMap<String, usize>,
    pub digest_fnv1a64: u64,
}

pub fn sanitize_denormal(value: f64) -> f64 {
    if value.abs() < DENORMAL_FLOOR {
        0.0
    } else if value == 0.0 {
        0.0
    } else {
        value
    }
}

pub fn sanitize_finite(value: f64, field: &'static str) -> Result<f64, DopplerDelayLineError> {
    if !value.is_finite() {
        return Err(DopplerDelayLineError::NonFiniteValue { field });
    }
    Ok(sanitize_denormal(value))
}

pub fn thiran_allpass_coeff(fractional_delay: f64) -> Result<f64, DopplerDelayLineError> {
    let frac = sanitize_finite(fractional_delay, "fractional_delay")?;
    if !(0.0..1.0).contains(&frac) {
        return Err(DopplerDelayLineError::InvalidFractionalOffset { value: frac });
    }
    let delta = if frac < THIRAN_EPS {
        THIRAN_EPS
    } else if frac > 1.0 - THIRAN_EPS {
        1.0 - THIRAN_EPS
    } else {
        frac
    };
    let coeff = (1.0 - delta) / (1.0 + delta);
    Ok(sanitize_denormal(coeff))
}

pub fn compute_interpolation_weights(
    mode: InterpolationMode,
    fractional_offset: f64,
) -> Result<InterpolationEvaluation, DopplerDelayLineError> {
    let f = sanitize_finite(fractional_offset, "fractional_offset")?;
    if !(0.0..1.0).contains(&f) {
        return Err(DopplerDelayLineError::InvalidFractionalOffset { value: f });
    }
    let (weights, thiran_coeff, passband_db, phase_deg) = match mode {
        InterpolationMode::Nearest => {
            let w = if f < 0.5 {
                [1.0, 0.0, 0.0, 0.0]
            } else {
                [0.0, 1.0, 0.0, 0.0]
            };
            (w, 0.0, -3.5, 45.0)
        }
        InterpolationMode::Linear => {
            let w = [sanitize_denormal(1.0 - f), sanitize_denormal(f), 0.0, 0.0];
            let att = -6.0 * (f * (1.0 - f)).min(0.25) * 4.0;
            (w, 0.0, sanitize_denormal(att), 8.0)
        }
        InterpolationMode::CubicHermite => {
            let f2 = f * f;
            let f3 = f2 * f;
            let w0 = -0.5 * f + f2 - 0.5 * f3;
            let w1 = 1.0 - 2.5 * f2 + 1.5 * f3;
            let w2 = 0.5 * f + 2.0 * f2 - 1.5 * f3;
            let w3 = -0.5 * f2 + 0.5 * f3;
            let w = [
                sanitize_denormal(w0),
                sanitize_denormal(w1),
                sanitize_denormal(w2),
                sanitize_denormal(w3),
            ];
            let att = -1.2 * (f * (1.0 - f)) * 4.0;
            (w, 0.0, sanitize_denormal(att), 2.5)
        }
        InterpolationMode::Lagrange4 => {
            let d = f + 1.0;
            let w0 = ((d - 1.0) * (d - 2.0) * (d - 3.0)) / (-6.0);
            let w1 = (d * (d - 2.0) * (d - 3.0)) / 2.0;
            let w2 = (d * (d - 1.0) * (d - 3.0)) / (-2.0);
            let w3 = (d * (d - 1.0) * (d - 2.0)) / 6.0;
            let w = [
                sanitize_denormal(w0),
                sanitize_denormal(w1),
                sanitize_denormal(w2),
                sanitize_denormal(w3),
            ];
            let att = -0.8 * (f * (1.0 - f)) * 4.0;
            (w, 0.0, sanitize_denormal(att), 1.6)
        }
        InterpolationMode::AllpassThiran => {
            let a = thiran_allpass_coeff(f)?;
            let w = [sanitize_denormal(a), sanitize_denormal(1.0 - a), 0.0, 0.0];
            (w, a, 0.0, 3.2)
        }
    };
    let dc_gain = sanitize_denormal(weights[0] + weights[1] + weights[2] + weights[3]);
    Ok(InterpolationEvaluation {
        mode,
        tap_count: mode.tap_count(),
        weights,
        thiran_allpass_coeff: thiran_coeff,
        dc_gain,
        passband_attenuation_db_estimate: passband_db,
        max_phase_error_deg_estimate: phase_deg,
    })
}

pub fn evaluate_fractional_delay(
    mode: InterpolationMode,
    samples: &[f64],
    read_pos: f64,
) -> Result<f64, DopplerDelayLineError> {
    let needed = mode.min_guard_samples();
    if samples.len() < needed {
        return Err(DopplerDelayLineError::InsufficientSamplesForMode {
            mode_zh: mode.label_zh(),
            needed,
            actual: samples.len(),
        });
    }
    let pos = sanitize_finite(read_pos, "read_pos")?;
    if pos < 0.0 || pos >= (samples.len() as f64) {
        return Err(DopplerDelayLineError::ReadPositionOutOfBounds {
            read_pos: pos,
            len: samples.len(),
        });
    }
    let floor_idx = pos.floor() as usize;
    let frac = sanitize_denormal(pos - floor_idx as f64);
    let eval = compute_interpolation_weights(mode, frac)?;
    let out = match mode {
        InterpolationMode::Nearest => {
            let idx = if frac < 0.5 {
                floor_idx
            } else {
                (floor_idx + 1).min(samples.len() - 1)
            };
            samples[idx]
        }
        InterpolationMode::Linear => {
            let next_idx = (floor_idx + 1).min(samples.len() - 1);
            eval.weights[0] * samples[floor_idx] + eval.weights[1] * samples[next_idx]
        }
        InterpolationMode::CubicHermite | InterpolationMode::Lagrange4 => {
            let max_i = samples.len() - 1;
            let i0 = floor_idx.saturating_sub(1);
            let i1 = floor_idx.min(max_i);
            let i2 = (floor_idx + 1).min(max_i);
            let i3 = (floor_idx + 2).min(max_i);
            eval.weights[0] * samples[i0]
                + eval.weights[1] * samples[i1]
                + eval.weights[2] * samples[i2]
                + eval.weights[3] * samples[i3]
        }
        InterpolationMode::AllpassThiran => {
            let next_idx = (floor_idx + 1).min(samples.len() - 1);
            eval.weights[0] * samples[floor_idx] + eval.weights[1] * samples[next_idx]
        }
    };
    Ok(sanitize_denormal(out))
}

pub fn evaluate_doppler_frame(
    config: &DopplerConfig,
    prev_delay_samples: Option<f64>,
    dt_ms: f64,
    input: &DopplerFrameInput,
) -> Result<DopplerFrameSpec, DopplerDelayLineError> {
    config.validate()?;
    let timestamp_ms = sanitize_finite(input.timestamp_ms, "timestamp_ms")?;
    let dt = sanitize_finite(dt_ms, "dt_ms")?;
    if dt < 0.0 {
        return Err(DopplerDelayLineError::InvalidTimeDeltaMs { value: dt });
    }
    if input.source.source_id.trim().is_empty() {
        return Err(DopplerDelayLineError::InvalidSourceId);
    }
    let src_pos = input.source.position_m.validate("source.position_m")?;
    let src_vel = input.source.velocity_mps.validate("source.velocity_mps")?;
    let lst_pos = input.listener.position_m.validate("listener.position_m")?;
    let lst_vel = input
        .listener
        .velocity_mps
        .validate("listener.velocity_mps")?;

    let diff = src_pos.sub(lst_pos);
    let raw_distance = diff.norm();
    let dir_lst_to_src = diff.normalize_or_zero();
    let distance_m = raw_distance.clamp(config.min_distance_m, config.max_distance_m);

    let speed_of_sound = config.medium.speed_of_sound_mps;
    let src_radial = sanitize_denormal(src_vel.dot(dir_lst_to_src));
    let lst_radial = sanitize_denormal(lst_vel.dot(dir_lst_to_src));
    let relative_radial = sanitize_denormal(src_radial - lst_radial);

    let max_speed = config.max_mach_ratio * speed_of_sound;
    let src_mach = (src_radial.abs() / speed_of_sound).abs();
    let lst_mach = (lst_radial.abs() / speed_of_sound).abs();
    let peak_mach = src_mach.max(lst_mach);

    let mut supersonic_clamped = false;
    let eff_src_radial = if src_radial.abs() > max_speed {
        if config.supersonic_policy == SupersonicPolicy::Reject {
            return Err(DopplerDelayLineError::SupersonicInputRejected {
                mach: src_mach,
                limit: config.max_mach_ratio,
            });
        }
        supersonic_clamped = true;
        src_radial.clamp(-max_speed, max_speed)
    } else {
        src_radial
    };
    let eff_lst_radial = if lst_radial.abs() > max_speed {
        if config.supersonic_policy == SupersonicPolicy::Reject {
            return Err(DopplerDelayLineError::SupersonicInputRejected {
                mach: lst_mach,
                limit: config.max_mach_ratio,
            });
        }
        supersonic_clamped = true;
        lst_radial.clamp(-max_speed, max_speed)
    } else {
        lst_radial
    };

    let denom =
        (speed_of_sound + eff_src_radial).max(speed_of_sound * (1.0 - config.max_mach_ratio));
    let numer =
        (speed_of_sound + eff_lst_radial).max(speed_of_sound * (1.0 - config.max_mach_ratio));
    let raw_pitch_ratio = sanitize_denormal(numer / denom);
    let effective_pitch_ratio = match config.formula_mode {
        DopplerFormulaMode::Classical => raw_pitch_ratio,
        DopplerFormulaMode::ClampedRatio | DopplerFormulaMode::SmoothSlewLimited => {
            raw_pitch_ratio.clamp(config.min_pitch_ratio, config.max_pitch_ratio)
        }
    };
    let pitch_shift_semitones =
        sanitize_denormal(12.0 * effective_pitch_ratio.max(EPS_ZERO).log2());

    let raw_delay_sec = distance_m / speed_of_sound;
    let target_delay_ms = sanitize_denormal(raw_delay_sec * 1_000.0);
    let raw_target_samples = sanitize_denormal(raw_delay_sec * config.delay_line.sample_rate_hz);

    let min_safe = config.delay_line.min_safe_delay_samples();
    let max_safe = config.delay_line.max_safe_delay_samples()?;
    let capacity = config.delay_line.required_ring_samples()?;

    let mut buffer_overflow_clamped = false;
    let target_delay_samples = if raw_target_samples < min_safe {
        min_safe
    } else if raw_target_samples > max_safe {
        buffer_overflow_clamped = true;
        max_safe
    } else {
        raw_target_samples
    };

    let (smoothed_delay_samples, slew_per_sample, slew_limited) = match prev_delay_samples {
        None => (target_delay_samples, 0.0, false),
        Some(prev_raw) => {
            let prev = sanitize_finite(prev_raw, "prev_delay_samples")?.clamp(min_safe, max_safe);
            let delta_samples = target_delay_samples - prev;
            if dt <= EPS_ZERO {
                (target_delay_samples, 0.0, false)
            } else {
                let block_samples = (dt * 0.001 * config.delay_line.sample_rate_hz).max(1.0);
                let after_smooth = if config.delay_smoothing_ms > EPS_ZERO
                    && config.formula_mode == DopplerFormulaMode::SmoothSlewLimited
                {
                    let alpha = 1.0 - (-dt / config.delay_smoothing_ms).exp();
                    prev + alpha.clamp(0.0, 1.0) * delta_samples
                } else {
                    target_delay_samples
                };
                let step = after_smooth - prev;
                let max_step = config.max_delay_slew_samples_per_sample * block_samples;
                let (clamped_next, limited) = if config.formula_mode
                    == DopplerFormulaMode::SmoothSlewLimited
                    && step.abs() > max_step
                {
                    (prev + step.signum() * max_step, true)
                } else {
                    (after_smooth, false)
                };
                let final_next = clamped_next.clamp(min_safe, max_safe);
                let slew = sanitize_denormal((final_next - prev) / block_samples);
                (sanitize_denormal(final_next), slew, limited)
            }
        }
    };

    let tap_index_floor = smoothed_delay_samples.floor() as usize;
    let fractional_offset = sanitize_denormal(
        (smoothed_delay_samples - tap_index_floor as f64).clamp(0.0, 1.0 - THIRAN_EPS),
    );
    let interp_eval =
        compute_interpolation_weights(config.delay_line.interpolation, fractional_offset)?;

    Ok(DopplerFrameSpec {
        timestamp_ms,
        source_id: input.source.source_id.clone(),
        distance_m: sanitize_denormal(distance_m),
        relative_radial_velocity_mps: relative_radial,
        source_radial_speed_mps: src_radial,
        listener_radial_speed_mps: lst_radial,
        mach_ratio: sanitize_denormal(peak_mach),
        supersonic_clamped,
        raw_pitch_ratio,
        effective_pitch_ratio: sanitize_denormal(effective_pitch_ratio),
        pitch_shift_semitones,
        target_delay_ms,
        target_delay_samples: sanitize_denormal(target_delay_samples),
        smoothed_delay_samples,
        delay_slew_samples_per_sample: slew_per_sample,
        slew_limited,
        interpolation: config.delay_line.interpolation,
        tap_index_floor,
        fractional_offset,
        interpolation_weights: interp_eval.weights,
        thiran_allpass_coeff: interp_eval.thiran_allpass_coeff,
        delay_line_capacity_samples: capacity,
        buffer_overflow_clamped,
    })
}

pub fn plan_doppler_sequence(
    config: &DopplerConfig,
    inputs: &[DopplerFrameInput],
) -> Result<DopplerSequenceReport, DopplerDelayLineError> {
    config.validate()?;
    if inputs.is_empty() {
        return Err(DopplerDelayLineError::EmptyFrameSequence);
    }
    if inputs.len() > MAX_SEQUENCE_FRAMES {
        return Err(DopplerDelayLineError::TooManyFrames {
            count: inputs.len(),
            limit: MAX_SEQUENCE_FRAMES,
        });
    }

    let mut frames = Vec::with_capacity(inputs.len());
    let mut mode_counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut prev_ts: Option<f64> = None;
    let mut prev_delay: Option<f64> = None;

    let mut min_pitch = f64::INFINITY;
    let mut max_pitch = f64::NEG_INFINITY;
    let mut max_abs_semitones = 0.0_f64;
    let mut min_delay = f64::INFINITY;
    let mut max_delay = f64::NEG_INFINITY;
    let mut max_abs_slew = 0.0_f64;
    let mut clamped_count = 0_usize;
    let mut slew_limited_count = 0_usize;
    let mut overflow_count = 0_usize;

    let mut hash = FNV1A_OFFSET_BASIS;
    hash = fnv1a_64_f64(hash, config.medium.speed_of_sound_mps);
    hash = fnv1a_64_f64(hash, config.delay_line.sample_rate_hz);
    hash = fnv1a_64_bytes(hash, config.delay_line.interpolation.label_zh().as_bytes());

    for input in inputs {
        let curr_ts = sanitize_finite(input.timestamp_ms, "timestamp_ms")?;
        let dt_ms = match prev_ts {
            None => 0.0,
            Some(prev) => {
                if curr_ts <= prev {
                    return Err(DopplerDelayLineError::NonMonotonicTimestamp {
                        prev_ms: prev,
                        curr_ms: curr_ts,
                    });
                }
                curr_ts - prev
            }
        };
        let frame = evaluate_doppler_frame(config, prev_delay, dt_ms, input)?;
        min_pitch = min_pitch.min(frame.effective_pitch_ratio);
        max_pitch = max_pitch.max(frame.effective_pitch_ratio);
        max_abs_semitones = max_abs_semitones.max(frame.pitch_shift_semitones.abs());
        min_delay = min_delay.min(frame.smoothed_delay_samples);
        max_delay = max_delay.max(frame.smoothed_delay_samples);
        max_abs_slew = max_abs_slew.max(frame.delay_slew_samples_per_sample.abs());
        if frame.supersonic_clamped {
            clamped_count += 1;
        }
        if frame.slew_limited {
            slew_limited_count += 1;
        }
        if frame.buffer_overflow_clamped {
            overflow_count += 1;
        }
        let key = frame.interpolation.label_zh().to_string();
        *mode_counts.entry(key).or_insert(0) += 1;

        hash = fnv1a_64_f64(hash, frame.timestamp_ms);
        hash = fnv1a_64_bytes(hash, frame.source_id.as_bytes());
        hash = fnv1a_64_f64(hash, frame.effective_pitch_ratio);
        hash = fnv1a_64_f64(hash, frame.smoothed_delay_samples);
        hash = fnv1a_64_f64(hash, frame.fractional_offset);

        prev_ts = Some(curr_ts);
        prev_delay = Some(frame.smoothed_delay_samples);
        frames.push(frame);
    }

    Ok(DopplerSequenceReport {
        frames,
        min_pitch_ratio: sanitize_denormal(min_pitch),
        max_pitch_ratio: sanitize_denormal(max_pitch),
        max_abs_semitones: sanitize_denormal(max_abs_semitones),
        min_delay_samples: sanitize_denormal(min_delay),
        max_delay_samples: sanitize_denormal(max_delay),
        max_abs_slew: sanitize_denormal(max_abs_slew),
        clamped_frame_count: clamped_count,
        slew_limited_frame_count: slew_limited_count,
        overflow_clamped_frame_count: overflow_count,
        mode_counts,
        digest_fnv1a64: hash,
    })
}

pub fn estimate_zipper_risk_zh(max_abs_slew: f64) -> &'static str {
    if !max_abs_slew.is_finite() || max_abs_slew >= 0.8 {
        "高风险（建议启用斜率限幅或更长平滑）"
    } else if max_abs_slew >= 0.25 {
        "中风险（建议采用四点拉格朗日或全通插值）"
    } else if max_abs_slew >= 0.05 {
        "低风险（常规动态多普勒可控）"
    } else {
        "极低风险（平滑稳定）"
    }
}

pub fn fnv1a_64_bytes(mut hash: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    hash
}

pub fn fnv1a_64_f64(hash: u64, value: f64) -> u64 {
    let normalized = sanitize_denormal(value);
    fnv1a_64_bytes(hash, &normalized.to_le_bytes())
}

#[cfg(test)]
mod tests;

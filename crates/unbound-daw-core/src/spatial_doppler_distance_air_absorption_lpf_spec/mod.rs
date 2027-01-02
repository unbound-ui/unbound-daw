use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const DEFAULT_SPEED_OF_SOUND_MPS: f64 = 343.0;
const MIN_SPEED_OF_SOUND_MPS: f64 = 300.0;
const MAX_SPEED_OF_SOUND_MPS: f64 = 380.0;
const DEFAULT_REFERENCE_DISTANCE_M: f64 = 1.0;
const MIN_DISTANCE_M: f64 = 0.05;
const MAX_DISTANCE_M: f64 = 500.0;
const MAX_RELATIVE_MACH_DEFAULT: f64 = 0.85;
const MIN_DOPPLER_PITCH_RATIO_DEFAULT: f64 = 0.25;
const MAX_DOPPLER_PITCH_RATIO_DEFAULT: f64 = 4.0;
const MIN_LPF_CUTOFF_HZ: f64 = 200.0;
const MAX_LPF_CUTOFF_HZ: f64 = 20_000.0;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_TEMPERATURE_C: f64 = -40.0;
const MAX_TEMPERATURE_C: f64 = 60.0;
const MIN_HUMIDITY_PCT: f64 = 0.0;
const MAX_HUMIDITY_PCT: f64 = 100.0;
const MIN_PRESSURE_KPA: f64 = 50.0;
const MAX_PRESSURE_KPA: f64 = 120.0;
const MAX_DELAY_SAMPLES: f64 = 192_000.0;
const MIN_ROLLOFF: f64 = 0.0;
const MAX_ROLLOFF: f64 = 8.0;
const MIN_SMOOTH_TIME_MS: f64 = 0.0;
const MAX_SMOOTH_TIME_MS: f64 = 500.0;
const MIN_DELAY_SLEW_SAMPLES: f64 = 0.1;
const MAX_DELAY_SLEW_SAMPLES: f64 = 256.0;
const MIN_BLOCK_FRAMES: usize = 16;
const MAX_BLOCK_FRAMES: usize = 4_096;
const MAX_ACTIVE_CHANNELS: usize = 128;
const DENORMAL_THRESHOLD: f64 = 1.0e-20;
const VECTOR_EPSILON: f64 = 1.0e-9;
const FNV1A_64_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_64_PRIME: u64 = 0x0000_0100_0000_01b3;
const STANDARD_BAND_FREQS_HZ: [f64; 7] = [
    500.0, 1_000.0, 2_000.0, 4_000.0, 8_000.0, 12_000.0, 16_000.0,
];

pub fn default_speed_of_sound_mps() -> f64 {
    DEFAULT_SPEED_OF_SOUND_MPS
}

pub fn default_reference_distance_m() -> f64 {
    DEFAULT_REFERENCE_DISTANCE_M
}

pub fn max_active_channels() -> usize {
    MAX_ACTIVE_CHANNELS
}

pub fn standard_band_freqs_hz() -> [f64; 7] {
    STANDARD_BAND_FREQS_HZ
}

pub fn sanitize_f64(value: f64) -> f64 {
    if !value.is_finite() {
        return 0.0;
    }
    if value.abs() < DENORMAL_THRESHOLD || value == 0.0 {
        return 0.0;
    }
    value
}

#[derive(Debug, Clone, PartialEq)]
pub enum DopplerAirAbsorptionError {
    NonFiniteValue {
        field: &'static str,
    },
    OutOfRange {
        field: &'static str,
        value: f64,
        min: f64,
        max: f64,
    },
    InvalidVector {
        field: &'static str,
    },
    InvalidBlockConfig {
        frames: usize,
    },
    EmptyChannelMap,
    ChannelLimitExceeded {
        count: usize,
        max: usize,
    },
    DuplicateChannelId {
        channel_id: u32,
    },
    UnknownChannelId {
        channel_id: u32,
    },
    UnstableFilter {
        cutoff_hz: f64,
        sample_rate_hz: f64,
    },
    RtBudgetExceeded {
        elapsed_us: u32,
        budget_us: u32,
    },
    UnsupportedRtPreset {
        sample_rate_hz: u32,
        block_frames: usize,
    },
}

impl DopplerAirAbsorptionError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::NonFiniteValue { field } => {
                format!("参数「{field}」包含非有限数值（空值或无穷大）")
            }
            Self::OutOfRange {
                field,
                value,
                min,
                max,
            } => {
                format!("参数「{field}」数值 {value:.4} 超出允许范围 [{min:.4}, {max:.4}]")
            }
            Self::InvalidVector { field } => {
                format!("向量「{field}」包含非法分量或长度为零")
            }
            Self::InvalidBlockConfig { frames } => {
                format!(
                    "处理块帧数 {frames} 非法，允许范围为 [{MIN_BLOCK_FRAMES}, {MAX_BLOCK_FRAMES}]"
                )
            }
            Self::EmptyChannelMap => "空间声道列表为空，至少需要一个活动声道".to_string(),
            Self::ChannelLimitExceeded { count, max } => {
                format!("活动声道数 {count} 超出全景声上限 {max}")
            }
            Self::DuplicateChannelId { channel_id } => {
                format!("声道编号 {channel_id} 重复注册")
            }
            Self::UnknownChannelId { channel_id } => {
                format!("未找到声道编号 {channel_id} 的运动配置")
            }
            Self::UnstableFilter {
                cutoff_hz,
                sample_rate_hz,
            } => {
                format!(
                    "空气吸收低通滤波器系数不稳定（截止频率 {cutoff_hz:.2} 赫兹，采样率 {sample_rate_hz:.0} 赫兹）"
                )
            }
            Self::RtBudgetExceeded {
                elapsed_us,
                budget_us,
            } => {
                format!("实时空间渲染耗时 {elapsed_us} 微秒超出预算上限 {budget_us} 微秒")
            }
            Self::UnsupportedRtPreset {
                sample_rate_hz,
                block_frames,
            } => {
                format!(
                    "不支持的实时预算档位：采样率 {sample_rate_hz} 赫兹 / 缓冲 {block_frames} 帧"
                )
            }
        }
    }
}

impl fmt::Display for DopplerAirAbsorptionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl std::error::Error for DopplerAirAbsorptionError {}

fn validate_range(
    field: &'static str,
    value: f64,
    min: f64,
    max: f64,
) -> Result<f64, DopplerAirAbsorptionError> {
    if !value.is_finite() {
        return Err(DopplerAirAbsorptionError::NonFiniteValue { field });
    }
    if value < min || value > max {
        return Err(DopplerAirAbsorptionError::OutOfRange {
            field,
            value,
            min,
            max,
        });
    }
    Ok(sanitize_f64(value))
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vec3M {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl Vec3M {
    pub fn new(x: f64, y: f64, z: f64) -> Self {
        Self { x, y, z }
    }

    pub fn zero() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            z: 0.0,
        }
    }

    pub fn validate(&self, field: &'static str) -> Result<Self, DopplerAirAbsorptionError> {
        if !self.x.is_finite() || !self.y.is_finite() || !self.z.is_finite() {
            return Err(DopplerAirAbsorptionError::InvalidVector { field });
        }
        Ok(Self {
            x: sanitize_f64(self.x),
            y: sanitize_f64(self.y),
            z: sanitize_f64(self.z),
        })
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

    pub fn length(self) -> f64 {
        let len_sq = self.dot(self);
        if len_sq <= 0.0 {
            return 0.0;
        }
        sanitize_f64(len_sq.sqrt())
    }

    pub fn distance_to(self, other: Self) -> f64 {
        self.sub(other).length()
    }

    pub fn normalize(&self, field: &'static str) -> Result<Self, DopplerAirAbsorptionError> {
        let checked = self.validate(field)?;
        let len = checked.length();
        if len < VECTOR_EPSILON {
            return Err(DopplerAirAbsorptionError::InvalidVector { field });
        }
        Ok(Self {
            x: sanitize_f64(checked.x / len),
            y: sanitize_f64(checked.y / len),
            z: sanitize_f64(checked.z / len),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AtmosphereCondition {
    pub temperature_c: f64,
    pub relative_humidity_pct: f64,
    pub pressure_kpa: f64,
}

impl AtmosphereCondition {
    pub fn standard() -> Self {
        Self {
            temperature_c: 20.0,
            relative_humidity_pct: 50.0,
            pressure_kpa: 101.325,
        }
    }

    pub fn validate(&self) -> Result<Self, DopplerAirAbsorptionError> {
        let temperature_c = validate_range(
            "温度",
            self.temperature_c,
            MIN_TEMPERATURE_C,
            MAX_TEMPERATURE_C,
        )?;
        let relative_humidity_pct = validate_range(
            "相对湿度",
            self.relative_humidity_pct,
            MIN_HUMIDITY_PCT,
            MAX_HUMIDITY_PCT,
        )?;
        let pressure_kpa = validate_range(
            "大气压强",
            self.pressure_kpa,
            MIN_PRESSURE_KPA,
            MAX_PRESSURE_KPA,
        )?;
        Ok(Self {
            temperature_c,
            relative_humidity_pct,
            pressure_kpa,
        })
    }
}

pub fn compute_speed_of_sound_mps(
    atmosphere: &AtmosphereCondition,
) -> Result<f64, DopplerAirAbsorptionError> {
    let checked = atmosphere.validate()?;
    let humidity_delta =
        0.0124 * checked.relative_humidity_pct * (checked.temperature_c / 20.0).clamp(-1.0, 2.0);
    let raw = 331.3 + 0.606 * checked.temperature_c + humidity_delta;
    Ok(sanitize_f64(
        raw.clamp(MIN_SPEED_OF_SOUND_MPS, MAX_SPEED_OF_SOUND_MPS),
    ))
}

pub fn compute_air_absorption_db_per_m(
    atmosphere: &AtmosphereCondition,
    freq_hz: f64,
) -> Result<f64, DopplerAirAbsorptionError> {
    let checked = atmosphere.validate()?;
    let f = validate_range("频率", freq_hz, 20.0, 24_000.0)?;
    let t_k = checked.temperature_c + 273.15;
    let t_ref = 293.15;
    let p_ratio = checked.pressure_kpa / 101.325;
    let t_ratio = t_k / t_ref;
    let c_sat = -6.8346 * (273.16 / t_k).powf(1.261) + 4.6151;
    let p_sat_ratio = 10.0_f64.powf(c_sat);
    let h = checked.relative_humidity_pct * p_sat_ratio / p_ratio;
    let fr_o = p_ratio * (24.0 + 4.04e4 * h * ((0.02 + h) / (0.391 + h)));
    let fr_n = p_ratio
        * t_ratio.powf(-0.5)
        * (9.0 + 280.0 * h * (-4.170 * (t_ratio.powf(-1.0 / 3.0) - 1.0)).exp());
    let f2 = f * f;
    let classical = 1.84e-11 * (1.0 / p_ratio) * t_ratio.sqrt();
    let oxy = 0.01275 * (-2239.1 / t_k).exp() / (fr_o + f2 / fr_o);
    let nit = 0.1068 * (-3352.0 / t_k).exp() / (fr_n + f2 / fr_n);
    let alpha = 8.686 * f2 * (classical + t_ratio.powf(-2.5) * (oxy + nit));
    Ok(sanitize_f64(alpha.max(0.0)))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DistanceAttenuationModel {
    InverseDistance,
    InverseDistanceClamped,
    Linear,
    Exponential,
}

impl DistanceAttenuationModel {
    pub fn compute_gain(
        self,
        distance_m: f64,
        ref_distance_m: f64,
        max_distance_m: f64,
        rolloff: f64,
    ) -> Result<f64, DopplerAirAbsorptionError> {
        let d_raw = validate_range("声源距离", distance_m, 0.0, MAX_DISTANCE_M * 10.0)?;
        let d_ref = validate_range("参考距离", ref_distance_m, MIN_DISTANCE_M, MAX_DISTANCE_M)?;
        let d_max = validate_range("最大距离", max_distance_m, d_ref, MAX_DISTANCE_M)?;
        let k = validate_range("衰减滚降系数", rolloff, MIN_ROLLOFF, MAX_ROLLOFF)?;
        let d = d_raw.max(MIN_DISTANCE_M);
        let gain = match self {
            Self::InverseDistance => d_ref / (d_ref + k * (d - d_ref).max(0.0)),
            Self::InverseDistanceClamped => {
                let d_clamped = d.clamp(d_ref, d_max);
                d_ref / (d_ref + k * (d_clamped - d_ref))
            }
            Self::Linear => {
                let span = (d_max - d_ref).max(VECTOR_EPSILON);
                let d_clamped = d.clamp(d_ref, d_max);
                (1.0 - k * (d_clamped - d_ref) / span).clamp(0.0, 1.0)
            }
            Self::Exponential => {
                let d_clamped = d.clamp(d_ref, d_max);
                (d_clamped / d_ref).powf(-k)
            }
        };
        Ok(sanitize_f64(gain.clamp(0.0, 1.0)))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AirAbsorptionLpfMode {
    Off,
    OnePole,
    CascadedTwoPole,
    BiquadButterworth,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BinauralDistanceTag {
    Off,
    Near,
    Mid,
    Far,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DopplerConfig {
    pub enabled: bool,
    pub doppler_factor: f64,
    pub max_relative_mach: f64,
    pub min_pitch_ratio: f64,
    pub max_pitch_ratio: f64,
    pub smooth_time_ms: f64,
    pub max_delay_slew_samples_per_block: f64,
}

impl DopplerConfig {
    pub fn default_music() -> Self {
        Self {
            enabled: true,
            doppler_factor: 1.0,
            max_relative_mach: MAX_RELATIVE_MACH_DEFAULT,
            min_pitch_ratio: MIN_DOPPLER_PITCH_RATIO_DEFAULT,
            max_pitch_ratio: MAX_DOPPLER_PITCH_RATIO_DEFAULT,
            smooth_time_ms: 15.0,
            max_delay_slew_samples_per_block: 64.0,
        }
    }

    pub fn validate(&self) -> Result<Self, DopplerAirAbsorptionError> {
        let doppler_factor = validate_range("多普勒强度系数", self.doppler_factor, 0.0, 2.0)?;
        let max_relative_mach =
            validate_range("最大相对马赫数", self.max_relative_mach, 0.05, 0.95)?;
        let min_pitch_ratio = validate_range("最小音高倍率", self.min_pitch_ratio, 0.1, 1.0)?;
        let max_pitch_ratio = validate_range("最大音高倍率", self.max_pitch_ratio, 1.0, 8.0)?;
        let smooth_time_ms = validate_range(
            "平滑时间",
            self.smooth_time_ms,
            MIN_SMOOTH_TIME_MS,
            MAX_SMOOTH_TIME_MS,
        )?;
        let max_delay_slew_samples_per_block = validate_range(
            "单块最大延迟摆率",
            self.max_delay_slew_samples_per_block,
            MIN_DELAY_SLEW_SAMPLES,
            MAX_DELAY_SLEW_SAMPLES,
        )?;
        Ok(Self {
            enabled: self.enabled,
            doppler_factor,
            max_relative_mach,
            min_pitch_ratio,
            max_pitch_ratio,
            smooth_time_ms,
            max_delay_slew_samples_per_block,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AirAbsorptionConfig {
    pub mode: AirAbsorptionLpfMode,
    pub reference_distance_m: f64,
    pub absorption_scale: f64,
    pub min_cutoff_hz: f64,
    pub max_cutoff_hz: f64,
}

impl AirAbsorptionConfig {
    pub fn default_natural() -> Self {
        Self {
            mode: AirAbsorptionLpfMode::BiquadButterworth,
            reference_distance_m: DEFAULT_REFERENCE_DISTANCE_M,
            absorption_scale: 1.0,
            min_cutoff_hz: MIN_LPF_CUTOFF_HZ,
            max_cutoff_hz: MAX_LPF_CUTOFF_HZ,
        }
    }

    pub fn validate(&self) -> Result<Self, DopplerAirAbsorptionError> {
        let reference_distance_m = validate_range(
            "空气吸收参考距离",
            self.reference_distance_m,
            MIN_DISTANCE_M,
            MAX_DISTANCE_M,
        )?;
        let absorption_scale = validate_range("空气吸收倍率", self.absorption_scale, 0.0, 4.0)?;
        let min_cutoff_hz = validate_range(
            "最小低通截止频率",
            self.min_cutoff_hz,
            MIN_LPF_CUTOFF_HZ,
            MAX_LPF_CUTOFF_HZ,
        )?;
        let max_cutoff_hz = validate_range(
            "最大低通截止频率",
            self.max_cutoff_hz,
            min_cutoff_hz,
            MAX_LPF_CUTOFF_HZ,
        )?;
        Ok(Self {
            mode: self.mode,
            reference_distance_m,
            absorption_scale,
            min_cutoff_hz,
            max_cutoff_hz,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SourceMotionState {
    pub position_m: Vec3M,
    pub velocity_mps: Vec3M,
    pub binaural_distance_tag: BinauralDistanceTag,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ListenerMotionState {
    pub position_m: Vec3M,
    pub velocity_mps: Vec3M,
    pub forward: Vec3M,
    pub up: Vec3M,
}

impl ListenerMotionState {
    pub fn at_origin() -> Self {
        Self {
            position_m: Vec3M::zero(),
            velocity_mps: Vec3M::zero(),
            forward: Vec3M::new(0.0, 1.0, 0.0),
            up: Vec3M::new(0.0, 0.0, 1.0),
        }
    }

    pub fn validate(&self) -> Result<Self, DopplerAirAbsorptionError> {
        Ok(Self {
            position_m: self.position_m.validate("听者位置")?,
            velocity_mps: self.velocity_mps.validate("听者速度")?,
            forward: self.forward.normalize("听者朝向")?,
            up: self.up.normalize("听者上方向")?,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BiquadLpfCoefficients {
    pub b0: f64,
    pub b1: f64,
    pub b2: f64,
    pub a1: f64,
    pub a2: f64,
}

impl BiquadLpfCoefficients {
    pub fn is_stable(&self) -> bool {
        if !self.b0.is_finite()
            || !self.b1.is_finite()
            || !self.b2.is_finite()
            || !self.a1.is_finite()
            || !self.a2.is_finite()
        {
            return false;
        }
        self.a2.abs() < 1.0 && (1.0 + self.a1 + self.a2) > 0.0 && (1.0 - self.a1 + self.a2) > 0.0
    }
}

pub fn compute_one_pole_lpf_coeff(
    cutoff_hz: f64,
    sample_rate_hz: f64,
) -> Result<f64, DopplerAirAbsorptionError> {
    let sr = validate_range(
        "采样率",
        sample_rate_hz,
        MIN_SAMPLE_RATE_HZ,
        MAX_SAMPLE_RATE_HZ,
    )?;
    let nyquist_safe = (sr * 0.49).min(MAX_LPF_CUTOFF_HZ);
    let fc = validate_range("低通截止频率", cutoff_hz, MIN_LPF_CUTOFF_HZ, nyquist_safe)?;
    let omega = 2.0 * core::f64::consts::PI * fc / sr;
    let coeff = (-omega).exp();
    Ok(sanitize_f64(coeff.clamp(0.0, 0.999_999)))
}

pub fn compute_biquad_butterworth_lpf(
    cutoff_hz: f64,
    sample_rate_hz: f64,
) -> Result<BiquadLpfCoefficients, DopplerAirAbsorptionError> {
    let sr = validate_range(
        "采样率",
        sample_rate_hz,
        MIN_SAMPLE_RATE_HZ,
        MAX_SAMPLE_RATE_HZ,
    )?;
    let nyquist_safe = (sr * 0.45).min(MAX_LPF_CUTOFF_HZ);
    let fc = validate_range("低通截止频率", cutoff_hz, MIN_LPF_CUTOFF_HZ, nyquist_safe)?;
    let omega = 2.0 * core::f64::consts::PI * fc / sr;
    let sin_w = omega.sin();
    let cos_w = omega.cos();
    let q = core::f64::consts::FRAC_1_SQRT_2;
    let alpha = sin_w / (2.0 * q);
    let a0 = 1.0 + alpha;
    if a0.abs() < VECTOR_EPSILON {
        return Err(DopplerAirAbsorptionError::UnstableFilter {
            cutoff_hz: fc,
            sample_rate_hz: sr,
        });
    }
    let coeffs = BiquadLpfCoefficients {
        b0: sanitize_f64(((1.0 - cos_w) * 0.5) / a0),
        b1: sanitize_f64((1.0 - cos_w) / a0),
        b2: sanitize_f64(((1.0 - cos_w) * 0.5) / a0),
        a1: sanitize_f64((-2.0 * cos_w) / a0),
        a2: sanitize_f64((1.0 - alpha) / a0),
    };
    if !coeffs.is_stable() {
        return Err(DopplerAirAbsorptionError::UnstableFilter {
            cutoff_hz: fc,
            sample_rate_hz: sr,
        });
    }
    Ok(coeffs)
}

pub fn estimate_biquad_magnitude_db(
    coeffs: &BiquadLpfCoefficients,
    freq_hz: f64,
    sample_rate_hz: f64,
) -> Result<f64, DopplerAirAbsorptionError> {
    let sr = validate_range(
        "采样率",
        sample_rate_hz,
        MIN_SAMPLE_RATE_HZ,
        MAX_SAMPLE_RATE_HZ,
    )?;
    let f = validate_range("测试频率", freq_hz, 0.0, sr * 0.499)?;
    let w = 2.0 * core::f64::consts::PI * f / sr;
    let c1 = w.cos();
    let s1 = w.sin();
    let c2 = (2.0 * w).cos();
    let s2 = (2.0 * w).sin();
    let num_re = coeffs.b0 + coeffs.b1 * c1 + coeffs.b2 * c2;
    let num_im = -(coeffs.b1 * s1 + coeffs.b2 * s2);
    let den_re = 1.0 + coeffs.a1 * c1 + coeffs.a2 * c2;
    let den_im = -(coeffs.a1 * s1 + coeffs.a2 * s2);
    let num_sq = num_re * num_re + num_im * num_im;
    let den_sq = (den_re * den_re + den_im * den_im).max(DENORMAL_THRESHOLD);
    let mag = (num_sq / den_sq).sqrt().max(1.0e-12);
    Ok(sanitize_f64(20.0 * mag.log10()))
}

pub fn compute_air_absorption_cutoff_hz(
    distance_m: f64,
    atmosphere: &AtmosphereCondition,
    config: &AirAbsorptionConfig,
    sample_rate_hz: f64,
) -> Result<f64, DopplerAirAbsorptionError> {
    let d = validate_range("声源距离", distance_m, 0.0, MAX_DISTANCE_M * 10.0)?;
    let atm = atmosphere.validate()?;
    let cfg = config.validate()?;
    let sr = validate_range(
        "采样率",
        sample_rate_hz,
        MIN_SAMPLE_RATE_HZ,
        MAX_SAMPLE_RATE_HZ,
    )?;
    let nyquist_cap = (sr * 0.45).min(cfg.max_cutoff_hz);
    if matches!(cfg.mode, AirAbsorptionLpfMode::Off) || cfg.absorption_scale == 0.0 {
        return Ok(sanitize_f64(nyquist_cap));
    }
    let excess_dist = (d - cfg.reference_distance_m).max(0.0);
    if excess_dist <= 0.0 {
        return Ok(sanitize_f64(nyquist_cap));
    }
    let target_loss_db = 3.0;
    let low_f = cfg.min_cutoff_hz;
    let high_f = nyquist_cap;
    let alpha_high = compute_air_absorption_db_per_m(&atm, high_f)? * cfg.absorption_scale;
    if alpha_high * excess_dist <= target_loss_db {
        return Ok(sanitize_f64(high_f));
    }
    let alpha_low = compute_air_absorption_db_per_m(&atm, low_f)? * cfg.absorption_scale;
    if alpha_low * excess_dist >= target_loss_db {
        return Ok(sanitize_f64(low_f));
    }
    let mut lo = low_f;
    let mut hi = high_f;
    for _ in 0..32 {
        let mid = 0.5 * (lo + hi);
        let loss = compute_air_absorption_db_per_m(&atm, mid)? * cfg.absorption_scale * excess_dist;
        if loss > target_loss_db {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    Ok(sanitize_f64(
        (0.5 * (lo + hi)).clamp(cfg.min_cutoff_hz, nyquist_cap),
    ))
}

pub fn compute_doppler_pitch_ratio(
    listener: &ListenerMotionState,
    source: &SourceMotionState,
    speed_of_sound_mps: f64,
    config: &DopplerConfig,
) -> Result<(f64, f64, f64, bool), DopplerAirAbsorptionError> {
    let lst = listener.validate()?;
    let src_pos = source.position_m.validate("声源位置")?;
    let src_vel = source.velocity_mps.validate("声源速度")?;
    let c = validate_range(
        "声速",
        speed_of_sound_mps,
        MIN_SPEED_OF_SOUND_MPS,
        MAX_SPEED_OF_SOUND_MPS,
    )?;
    let cfg = config.validate()?;
    let delta = src_pos.sub(lst.position_m);
    let dist = delta.length();
    if dist < VECTOR_EPSILON || !cfg.enabled || cfg.doppler_factor == 0.0 {
        return Ok((1.0, 0.0, 0.0, false));
    }
    let dir_l_to_s = Vec3M::new(delta.x / dist, delta.y / dist, delta.z / dist);
    let v_s_radial = sanitize_f64(src_vel.dot(dir_l_to_s));
    let v_l_radial = sanitize_f64(lst.velocity_mps.dot(dir_l_to_s));
    let max_speed = c * cfg.max_relative_mach;
    let vs = (v_s_radial * cfg.doppler_factor).clamp(-max_speed, max_speed);
    let vl = (v_l_radial * cfg.doppler_factor).clamp(-max_speed, max_speed);
    let raw_ratio = (c + vl) / (c + vs);
    let clamped_ratio = sanitize_f64(raw_ratio.clamp(cfg.min_pitch_ratio, cfg.max_pitch_ratio));
    let is_approaching = clamped_ratio > 1.000_001;
    Ok((clamped_ratio, v_s_radial, v_l_radial, is_approaching))
}

pub fn compute_propagation_delay(
    distance_m: f64,
    speed_of_sound_mps: f64,
    sample_rate_hz: f64,
    prev_delay_samples: Option<f64>,
    max_slew_samples_per_block: f64,
) -> Result<(f64, f64, f64), DopplerAirAbsorptionError> {
    let d = validate_range("声源距离", distance_m, 0.0, MAX_DISTANCE_M * 10.0)?;
    let c = validate_range(
        "声速",
        speed_of_sound_mps,
        MIN_SPEED_OF_SOUND_MPS,
        MAX_SPEED_OF_SOUND_MPS,
    )?;
    let sr = validate_range(
        "采样率",
        sample_rate_hz,
        MIN_SAMPLE_RATE_HZ,
        MAX_SAMPLE_RATE_HZ,
    )?;
    let slew = validate_range(
        "单块最大延迟摆率",
        max_slew_samples_per_block,
        MIN_DELAY_SLEW_SAMPLES,
        MAX_DELAY_SLEW_SAMPLES,
    )?;
    let delay_s = sanitize_f64(d / c);
    let target_samples = sanitize_f64((delay_s * sr).clamp(0.0, MAX_DELAY_SAMPLES));
    let clamped_samples = match prev_delay_samples {
        Some(prev) => {
            let p = validate_range("上一块延迟采样数", prev, 0.0, MAX_DELAY_SAMPLES)?;
            let step = (target_samples - p).clamp(-slew, slew);
            sanitize_f64((p + step).clamp(0.0, MAX_DELAY_SAMPLES))
        }
        None => target_samples,
    };
    Ok((delay_s, target_samples, clamped_samples))
}

#[derive(Debug, Clone, PartialEq)]
pub struct DopplerSampleResult {
    pub channel_id: u32,
    pub distance_m: f64,
    pub radial_velocity_source_mps: f64,
    pub radial_velocity_listener_mps: f64,
    pub pitch_ratio: f64,
    pub propagation_delay_s: f64,
    pub propagation_delay_samples: f64,
    pub clamped_delay_samples: f64,
    pub distance_gain_linear: f64,
    pub distance_gain_db: f64,
    pub air_cutoff_hz: f64,
    pub air_lpf_alpha: f64,
    pub biquad_lpf: Option<BiquadLpfCoefficients>,
    pub attenuation_by_band_db: BTreeMap<u32, f64>,
    pub is_approaching: bool,
    pub binaural_distance_tag: BinauralDistanceTag,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChannelDopplerSpec {
    pub channel_id: u32,
    pub source: SourceMotionState,
    pub prev_delay_samples: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpatialDopplerAirAbsorptionPlan {
    pub atmosphere: AtmosphereCondition,
    pub doppler: DopplerConfig,
    pub air_absorption: AirAbsorptionConfig,
    pub distance_model: DistanceAttenuationModel,
    pub rolloff: f64,
    pub ref_distance_m: f64,
    pub max_distance_m: f64,
    pub sample_rate_hz: f64,
    pub block_frames: usize,
    pub listener: ListenerMotionState,
    pub channels: BTreeMap<u32, ChannelDopplerSpec>,
    pub active_channel_ids: BTreeSet<u32>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpatialDopplerSnapshot {
    pub speed_of_sound_mps: f64,
    pub sample_rate_hz: f64,
    pub block_frames: usize,
    pub results: BTreeMap<u32, DopplerSampleResult>,
    pub fingerprint_fnv1a_64: u64,
}

pub fn evaluate_channel_doppler_air(
    spec: &ChannelDopplerSpec,
    plan: &SpatialDopplerAirAbsorptionPlan,
    speed_of_sound_mps: f64,
) -> Result<DopplerSampleResult, DopplerAirAbsorptionError> {
    let lst = plan.listener.validate()?;
    let src_pos = spec.source.position_m.validate("声源位置")?;
    let distance_m = sanitize_f64(src_pos.distance_to(lst.position_m));
    let (pitch_ratio, v_s_radial, v_l_radial, is_approaching) =
        compute_doppler_pitch_ratio(&lst, &spec.source, speed_of_sound_mps, &plan.doppler)?;
    let (delay_s, delay_samples, clamped_delay_samples) = compute_propagation_delay(
        distance_m,
        speed_of_sound_mps,
        plan.sample_rate_hz,
        spec.prev_delay_samples,
        plan.doppler.max_delay_slew_samples_per_block,
    )?;
    let distance_gain_linear = plan.distance_model.compute_gain(
        distance_m,
        plan.ref_distance_m,
        plan.max_distance_m,
        plan.rolloff,
    )?;
    let distance_gain_db = if distance_gain_linear <= 1.0e-6 {
        -120.0
    } else {
        sanitize_f64(20.0 * distance_gain_linear.log10())
    };
    let air_cutoff_hz = compute_air_absorption_cutoff_hz(
        distance_m,
        &plan.atmosphere,
        &plan.air_absorption,
        plan.sample_rate_hz,
    )?;
    let air_lpf_alpha = match plan.air_absorption.mode {
        AirAbsorptionLpfMode::Off => 0.0,
        AirAbsorptionLpfMode::OnePole | AirAbsorptionLpfMode::CascadedTwoPole => {
            compute_one_pole_lpf_coeff(air_cutoff_hz, plan.sample_rate_hz)?
        }
        AirAbsorptionLpfMode::BiquadButterworth => {
            compute_one_pole_lpf_coeff(air_cutoff_hz, plan.sample_rate_hz)?
        }
    };
    let biquad_lpf = match plan.air_absorption.mode {
        AirAbsorptionLpfMode::BiquadButterworth => Some(compute_biquad_butterworth_lpf(
            air_cutoff_hz,
            plan.sample_rate_hz,
        )?),
        AirAbsorptionLpfMode::Off
        | AirAbsorptionLpfMode::OnePole
        | AirAbsorptionLpfMode::CascadedTwoPole => None,
    };
    let excess_dist = (distance_m - plan.air_absorption.reference_distance_m).max(0.0);
    let mut attenuation_by_band_db = BTreeMap::new();
    for freq in STANDARD_BAND_FREQS_HZ {
        let loss_db = if matches!(plan.air_absorption.mode, AirAbsorptionLpfMode::Off) {
            0.0
        } else {
            let alpha = compute_air_absorption_db_per_m(&plan.atmosphere, freq)?;
            sanitize_f64(alpha * plan.air_absorption.absorption_scale * excess_dist)
        };
        attenuation_by_band_db.insert(freq as u32, loss_db);
    }
    Ok(DopplerSampleResult {
        channel_id: spec.channel_id,
        distance_m,
        radial_velocity_source_mps: v_s_radial,
        radial_velocity_listener_mps: v_l_radial,
        pitch_ratio,
        propagation_delay_s: delay_s,
        propagation_delay_samples: delay_samples,
        clamped_delay_samples,
        distance_gain_linear,
        distance_gain_db,
        air_cutoff_hz,
        air_lpf_alpha,
        biquad_lpf,
        attenuation_by_band_db,
        is_approaching,
        binaural_distance_tag: spec.source.binaural_distance_tag,
    })
}

fn hash_bytes(mut hash: u64, bytes: &[u8]) -> u64 {
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV1A_64_PRIME);
    }
    hash
}

fn hash_f64(hash: u64, value: f64) -> u64 {
    let normalized = sanitize_f64(value);
    hash_bytes(hash, &normalized.to_bits().to_le_bytes())
}

pub fn fnv1a_64_snapshot(
    speed_of_sound_mps: f64,
    results: &BTreeMap<u32, DopplerSampleResult>,
) -> u64 {
    let mut h = FNV1A_64_OFFSET;
    h = hash_f64(h, speed_of_sound_mps);
    for (channel_id, res) in results {
        h = hash_bytes(h, &channel_id.to_le_bytes());
        h = hash_f64(h, res.distance_m);
        h = hash_f64(h, res.pitch_ratio);
        h = hash_f64(h, res.clamped_delay_samples);
        h = hash_f64(h, res.distance_gain_linear);
        h = hash_f64(h, res.air_cutoff_hz);
        h = hash_f64(h, res.air_lpf_alpha);
        for (band, loss) in &res.attenuation_by_band_db {
            h = hash_bytes(h, &band.to_le_bytes());
            h = hash_f64(h, *loss);
        }
    }
    h
}

pub fn evaluate_plan(
    plan: &SpatialDopplerAirAbsorptionPlan,
) -> Result<SpatialDopplerSnapshot, DopplerAirAbsorptionError> {
    if plan.block_frames < MIN_BLOCK_FRAMES || plan.block_frames > MAX_BLOCK_FRAMES {
        return Err(DopplerAirAbsorptionError::InvalidBlockConfig {
            frames: plan.block_frames,
        });
    }
    let _ = validate_range(
        "采样率",
        plan.sample_rate_hz,
        MIN_SAMPLE_RATE_HZ,
        MAX_SAMPLE_RATE_HZ,
    )?;
    if plan.active_channel_ids.is_empty() {
        return Err(DopplerAirAbsorptionError::EmptyChannelMap);
    }
    if plan.active_channel_ids.len() > MAX_ACTIVE_CHANNELS {
        return Err(DopplerAirAbsorptionError::ChannelLimitExceeded {
            count: plan.active_channel_ids.len(),
            max: MAX_ACTIVE_CHANNELS,
        });
    }
    let speed_of_sound_mps = compute_speed_of_sound_mps(&plan.atmosphere)?;
    let _ = plan.doppler.validate()?;
    let _ = plan.air_absorption.validate()?;
    let _ = plan.listener.validate()?;
    let mut results = BTreeMap::new();
    for channel_id in &plan.active_channel_ids {
        let Some(spec) = plan.channels.get(channel_id) else {
            return Err(DopplerAirAbsorptionError::UnknownChannelId {
                channel_id: *channel_id,
            });
        };
        if results.contains_key(channel_id) {
            return Err(DopplerAirAbsorptionError::DuplicateChannelId {
                channel_id: *channel_id,
            });
        }
        let evaluated = evaluate_channel_doppler_air(spec, plan, speed_of_sound_mps)?;
        results.insert(*channel_id, evaluated);
    }
    let fingerprint_fnv1a_64 = fnv1a_64_snapshot(speed_of_sound_mps, &results);
    Ok(SpatialDopplerSnapshot {
        speed_of_sound_mps,
        sample_rate_hz: plan.sample_rate_hz,
        block_frames: plan.block_frames,
        results,
        fingerprint_fnv1a_64,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RtBudgetSpec {
    pub sample_rate_hz: u32,
    pub block_frames: usize,
    pub callback_period_us: u32,
    pub spatial_subsystem_budget_us: u32,
    pub doppler_air_budget_us: u32,
}

pub fn commercial_rt_budget_for(
    sample_rate_hz: u32,
    block_frames: usize,
) -> Result<RtBudgetSpec, DopplerAirAbsorptionError> {
    match (sample_rate_hz, block_frames) {
        (48_000, 128) => Ok(RtBudgetSpec {
            sample_rate_hz,
            block_frames,
            callback_period_us: 2_667,
            spatial_subsystem_budget_us: 933,
            doppler_air_budget_us: 203,
        }),
        (48_000, 64) => Ok(RtBudgetSpec {
            sample_rate_hz,
            block_frames,
            callback_period_us: 1_333,
            spatial_subsystem_budget_us: 466,
            doppler_air_budget_us: 101,
        }),
        (96_000, 128) => Ok(RtBudgetSpec {
            sample_rate_hz,
            block_frames,
            callback_period_us: 1_333,
            spatial_subsystem_budget_us: 466,
            doppler_air_budget_us: 101,
        }),
        (96_000, 64) => Ok(RtBudgetSpec {
            sample_rate_hz,
            block_frames,
            callback_period_us: 667,
            spatial_subsystem_budget_us: 233,
            doppler_air_budget_us: 50,
        }),
        _ => Err(DopplerAirAbsorptionError::UnsupportedRtPreset {
            sample_rate_hz,
            block_frames,
        }),
    }
}

pub fn validate_rt_budget(
    elapsed_us: u32,
    budget: &RtBudgetSpec,
) -> Result<(), DopplerAirAbsorptionError> {
    if elapsed_us > budget.doppler_air_budget_us {
        return Err(DopplerAirAbsorptionError::RtBudgetExceeded {
            elapsed_us,
            budget_us: budget.doppler_air_budget_us,
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests;

#![cfg_attr(not(test), no_std)]

use core::fmt;

const MAX_BBD_STAGES: usize = 4096;
const MAX_CHANNELS: usize = 2;
const PI_F64: f64 = core::f64::consts::PI;
const TAU_F64: f64 = core::f64::consts::TAU;
const LN2_F64: f64 = core::f64::consts::LN_2;
const INV_LN2_F64: f64 = 1.4426950408889634;
const EPS_DENORMAL_F64: f64 = 1.0e-18;
const EPS_DENORMAL_F32: f32 = 1.0e-18;
const MIN_SAMPLE_RATE_HZ: f64 = 8000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384000.0;
const MIN_STAGES: usize = 64;
const MIN_CLOCK_HZ: f64 = 2000.0;
const MAX_CLOCK_HZ: f64 = 400000.0;
const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BbdChipModel {
    Mn3004,
    Mn3007,
    Mn3207,
    Mn3005,
    Custom,
}

impl BbdChipModel {
    pub fn default_stages(self) -> usize {
        match self {
            Self::Mn3004 => 512,
            Self::Mn3007 => 1024,
            Self::Mn3207 => 1024,
            Self::Mn3005 => 4096,
            Self::Custom => 1024,
        }
    }

    pub fn display_name_zh(self) -> &'static str {
        match self {
            Self::Mn3004 => "MN3004（512 级）",
            Self::Mn3007 => "MN3007（1024 级）",
            Self::Mn3207 => "MN3207（1024 级低压）",
            Self::Mn3005 => "MN3005（4096 级长延迟）",
            Self::Custom => "自定义 BBD 级数",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BbdInterpolation {
    SampleHold,
    Linear,
    CubicHermite,
}

impl BbdInterpolation {
    pub fn display_name_zh(self) -> &'static str {
        match self {
            Self::SampleHold => "采样保持阶梯",
            Self::Linear => "线性时钟插值",
            Self::CubicHermite => "三次埃尔米特插值",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LfoWaveform {
    Sine,
    Triangle,
    JunoTriangle,
    DualPhase,
}

impl LfoWaveform {
    pub fn display_name_zh(self) -> &'static str {
        match self {
            Self::Sine => "正弦波",
            Self::Triangle => "三角波",
            Self::JunoTriangle => "柔和三角波",
            Self::DualPhase => "双相合成调制",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChorusMode {
    ClassicMono,
    StereoQuadrature,
    InvertStereo,
    DimensionEnsemble,
    VibratoWetOnly,
}

impl ChorusMode {
    pub fn display_name_zh(self) -> &'static str {
        match self {
            Self::ClassicMono => "经典单声道合唱",
            Self::StereoQuadrature => "立体声正交相位",
            Self::InvertStereo => "反相宽声场合唱",
            Self::DimensionEnsemble => "维度双线合奏",
            Self::VibratoWetOnly => "纯湿声颤音",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BbdChorusPreset {
    JunoWarm,
    Ce2Classic,
    DimensionWide,
    VibratoPitch,
    Mn3005Lush,
}

impl BbdChorusPreset {
    pub fn display_name_zh(self) -> &'static str {
        match self {
            Self::JunoWarm => "温暖模拟合唱",
            Self::Ce2Classic => "经典踏板合唱",
            Self::DimensionWide => "宽阔维度合奏",
            Self::VibratoPitch => "纯湿声模拟颤音",
            Self::Mn3005Lush => "长级数醇厚合唱",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BbdChorusError {
    InvalidSampleRate,
    InvalidStageCount,
    InvalidClockRange,
    InvalidBaseClock,
    InvalidClockDepth,
    InvalidLfoRate,
    InvalidFilterRatio,
    InvalidFeedback,
    InvalidMix,
    InvalidCompanderStrength,
    InvalidSaturationDrive,
    InvalidBiasTrim,
    InvalidNoiseFloor,
    InvalidTransferLoss,
    InvalidOutputGain,
    InvalidStereoSpread,
    InvalidChannelCount,
}

impl BbdChorusError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须在 8000 Hz 到 384000 Hz 之间且为有限值",
            Self::InvalidStageCount => "BBD 斗链级数必须在 64 到 4096 之间",
            Self::InvalidClockRange => "BBD 时钟频率上下限无效或超出 2000 Hz 至 400000 Hz",
            Self::InvalidBaseClock => "BBD 基准时钟频率必须位于时钟上下限之内",
            Self::InvalidClockDepth => "时钟调制深度必须在 0.0 到 0.92 之间",
            Self::InvalidLfoRate => "LFO 调制速率必须在 0.02 Hz 到 12.0 Hz 之间",
            Self::InvalidFilterRatio => "抗混叠滤波跟踪比必须在 0.15 到 0.48 之间",
            Self::InvalidFeedback => "反馈系数必须在 -0.95 到 0.95 之间",
            Self::InvalidMix => "干湿混合比必须在 0.0 到 1.0 之间",
            Self::InvalidCompanderStrength => "压扩降噪强度必须在 0.0 到 1.0 之间",
            Self::InvalidSaturationDrive => "输入驱动饱和度必须在 0.1 到 6.0 之间",
            Self::InvalidBiasTrim => "偏置微调量必须在 -0.5 到 0.5 之间",
            Self::InvalidNoiseFloor => "时钟漏噪底必须在 0.0 到 0.02 之间",
            Self::InvalidTransferLoss => "电荷转移损耗必须在 0.0 到 0.5 之间",
            Self::InvalidOutputGain => "输出增益必须在 0.0 到 4.0 之间",
            Self::InvalidStereoSpread => "立体声相位偏移必须在 0.0 到 360.0 度之间",
            Self::InvalidChannelCount => "输入输出声道数超出支持的范围（1 至 2 声道）",
        }
    }
}

impl fmt::Display for BbdChorusError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BbdChorusConfig {
    pub chip_model: BbdChipModel,
    pub mode: ChorusMode,
    pub waveform: LfoWaveform,
    pub interpolation: BbdInterpolation,
    pub stage_count: usize,
    pub min_clock_hz: f64,
    pub max_clock_hz: f64,
    pub base_clock_hz: f64,
    pub clock_mod_depth: f64,
    pub lfo_rate_hz: f64,
    pub secondary_lfo_ratio: f64,
    pub stereo_phase_deg: f64,
    pub aa_filter_clock_ratio: f64,
    pub feedback: f64,
    pub wet_mix: f64,
    pub compander_strength: f64,
    pub saturation_drive: f64,
    pub bias_trim: f64,
    pub noise_floor: f64,
    pub transfer_loss: f64,
    pub output_gain: f64,
    pub enable_dc_blocker: bool,
    pub enable_compander: bool,
}

impl BbdChorusConfig {
    pub fn default_config() -> Self {
        Self::from_preset(BbdChorusPreset::Ce2Classic)
    }

    pub fn from_preset(preset: BbdChorusPreset) -> Self {
        match preset {
            BbdChorusPreset::JunoWarm => Self {
                chip_model: BbdChipModel::Mn3004,
                mode: ChorusMode::InvertStereo,
                waveform: LfoWaveform::JunoTriangle,
                interpolation: BbdInterpolation::CubicHermite,
                stage_count: 512,
                min_clock_hz: 12000.0,
                max_clock_hz: 160000.0,
                base_clock_hz: 62000.0,
                clock_mod_depth: 0.42,
                lfo_rate_hz: 0.52,
                secondary_lfo_ratio: 1.618,
                stereo_phase_deg: 180.0,
                aa_filter_clock_ratio: 0.36,
                feedback: 0.08,
                wet_mix: 0.50,
                compander_strength: 0.65,
                saturation_drive: 1.18,
                bias_trim: 0.02,
                noise_floor: 0.00018,
                transfer_loss: 0.08,
                output_gain: 1.0,
                enable_dc_blocker: true,
                enable_compander: true,
            },
            BbdChorusPreset::Ce2Classic => Self {
                chip_model: BbdChipModel::Mn3007,
                mode: ChorusMode::StereoQuadrature,
                waveform: LfoWaveform::Triangle,
                interpolation: BbdInterpolation::Linear,
                stage_count: 1024,
                min_clock_hz: 18000.0,
                max_clock_hz: 180000.0,
                base_clock_hz: 78000.0,
                clock_mod_depth: 0.35,
                lfo_rate_hz: 0.85,
                secondary_lfo_ratio: 1.5,
                stereo_phase_deg: 90.0,
                aa_filter_clock_ratio: 0.34,
                feedback: 0.14,
                wet_mix: 0.50,
                compander_strength: 0.72,
                saturation_drive: 1.25,
                bias_trim: 0.015,
                noise_floor: 0.00012,
                transfer_loss: 0.10,
                output_gain: 1.0,
                enable_dc_blocker: true,
                enable_compander: true,
            },
            BbdChorusPreset::DimensionWide => Self {
                chip_model: BbdChipModel::Mn3207,
                mode: ChorusMode::DimensionEnsemble,
                waveform: LfoWaveform::DualPhase,
                interpolation: BbdInterpolation::CubicHermite,
                stage_count: 1024,
                min_clock_hz: 16000.0,
                max_clock_hz: 190000.0,
                base_clock_hz: 86000.0,
                clock_mod_depth: 0.28,
                lfo_rate_hz: 0.62,
                secondary_lfo_ratio: 0.37,
                stereo_phase_deg: 180.0,
                aa_filter_clock_ratio: 0.38,
                feedback: 0.12,
                wet_mix: 0.48,
                compander_strength: 0.78,
                saturation_drive: 1.12,
                bias_trim: 0.0,
                noise_floor: 0.00008,
                transfer_loss: 0.06,
                output_gain: 1.02,
                enable_dc_blocker: true,
                enable_compander: true,
            },
            BbdChorusPreset::VibratoPitch => Self {
                chip_model: BbdChipModel::Mn3004,
                mode: ChorusMode::VibratoWetOnly,
                waveform: LfoWaveform::Sine,
                interpolation: BbdInterpolation::CubicHermite,
                stage_count: 512,
                min_clock_hz: 14000.0,
                max_clock_hz: 180000.0,
                base_clock_hz: 58000.0,
                clock_mod_depth: 0.48,
                lfo_rate_hz: 4.8,
                secondary_lfo_ratio: 1.0,
                stereo_phase_deg: 90.0,
                aa_filter_clock_ratio: 0.37,
                feedback: 0.0,
                wet_mix: 1.0,
                compander_strength: 0.55,
                saturation_drive: 1.08,
                bias_trim: 0.01,
                noise_floor: 0.00010,
                transfer_loss: 0.05,
                output_gain: 1.0,
                enable_dc_blocker: true,
                enable_compander: true,
            },
            BbdChorusPreset::Mn3005Lush => Self {
                chip_model: BbdChipModel::Mn3005,
                mode: ChorusMode::StereoQuadrature,
                waveform: LfoWaveform::Sine,
                interpolation: BbdInterpolation::CubicHermite,
                stage_count: 2048,
                min_clock_hz: 12000.0,
                max_clock_hz: 160000.0,
                base_clock_hz: 68000.0,
                clock_mod_depth: 0.32,
                lfo_rate_hz: 0.38,
                secondary_lfo_ratio: 1.25,
                stereo_phase_deg: 120.0,
                aa_filter_clock_ratio: 0.33,
                feedback: 0.24,
                wet_mix: 0.46,
                compander_strength: 0.80,
                saturation_drive: 1.32,
                bias_trim: 0.025,
                noise_floor: 0.00016,
                transfer_loss: 0.14,
                output_gain: 1.0,
                enable_dc_blocker: true,
                enable_compander: true,
            },
        }
    }

    pub fn validate(&self) -> Result<(), BbdChorusError> {
        if self.stage_count < MIN_STAGES || self.stage_count > MAX_BBD_STAGES {
            return Err(BbdChorusError::InvalidStageCount);
        }
        if !self.min_clock_hz.is_finite()
            || !self.max_clock_hz.is_finite()
            || self.min_clock_hz < MIN_CLOCK_HZ
            || self.max_clock_hz > MAX_CLOCK_HZ
            || self.min_clock_hz >= self.max_clock_hz
        {
            return Err(BbdChorusError::InvalidClockRange);
        }
        if !self.base_clock_hz.is_finite()
            || self.base_clock_hz < self.min_clock_hz
            || self.base_clock_hz > self.max_clock_hz
        {
            return Err(BbdChorusError::InvalidBaseClock);
        }
        if !self.clock_mod_depth.is_finite()
            || self.clock_mod_depth < 0.0
            || self.clock_mod_depth > 0.92
        {
            return Err(BbdChorusError::InvalidClockDepth);
        }
        if !self.lfo_rate_hz.is_finite()
            || self.lfo_rate_hz < 0.02
            || self.lfo_rate_hz > 12.0
            || !self.secondary_lfo_ratio.is_finite()
            || self.secondary_lfo_ratio < 0.1
            || self.secondary_lfo_ratio > 8.0
        {
            return Err(BbdChorusError::InvalidLfoRate);
        }
        if !self.stereo_phase_deg.is_finite()
            || self.stereo_phase_deg < 0.0
            || self.stereo_phase_deg > 360.0
        {
            return Err(BbdChorusError::InvalidStereoSpread);
        }
        if !self.aa_filter_clock_ratio.is_finite()
            || self.aa_filter_clock_ratio < 0.15
            || self.aa_filter_clock_ratio > 0.48
        {
            return Err(BbdChorusError::InvalidFilterRatio);
        }
        if !self.feedback.is_finite() || self.feedback < -0.95 || self.feedback > 0.95 {
            return Err(BbdChorusError::InvalidFeedback);
        }
        if !self.wet_mix.is_finite() || self.wet_mix < 0.0 || self.wet_mix > 1.0 {
            return Err(BbdChorusError::InvalidMix);
        }
        if !self.compander_strength.is_finite()
            || self.compander_strength < 0.0
            || self.compander_strength > 1.0
        {
            return Err(BbdChorusError::InvalidCompanderStrength);
        }
        if !self.saturation_drive.is_finite()
            || self.saturation_drive < 0.1
            || self.saturation_drive > 6.0
        {
            return Err(BbdChorusError::InvalidSaturationDrive);
        }
        if !self.bias_trim.is_finite() || self.bias_trim < -0.5 || self.bias_trim > 0.5 {
            return Err(BbdChorusError::InvalidBiasTrim);
        }
        if !self.noise_floor.is_finite() || self.noise_floor < 0.0 || self.noise_floor > 0.02 {
            return Err(BbdChorusError::InvalidNoiseFloor);
        }
        if !self.transfer_loss.is_finite() || self.transfer_loss < 0.0 || self.transfer_loss > 0.5 {
            return Err(BbdChorusError::InvalidTransferLoss);
        }
        if !self.output_gain.is_finite() || self.output_gain < 0.0 || self.output_gain > 4.0 {
            return Err(BbdChorusError::InvalidOutputGain);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BbdConfigAudit {
    pub fingerprint: u64,
    pub min_delay_ms: f64,
    pub base_delay_ms: f64,
    pub max_delay_ms: f64,
    pub min_filter_cutoff_hz: f64,
    pub max_filter_cutoff_hz: f64,
    pub alias_margin_db: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BbdChorusTelemetry {
    pub current_clock_left_hz: f64,
    pub current_clock_right_hz: f64,
    pub current_delay_left_ms: f64,
    pub current_delay_right_ms: f64,
    pub lfo_phase: f64,
    pub compander_env_left: f64,
    pub compander_env_right: f64,
    pub peak_output: f32,
    pub clock_ticks_total: u64,
}

pub fn clock_to_delay_ms(stage_count: usize, clock_hz: f64) -> f64 {
    let clk = clamp_f64(sanitize_f64(clock_hz), MIN_CLOCK_HZ, MAX_CLOCK_HZ);
    let stages = stage_count.max(1) as f64;
    (stages / (2.0 * clk)) * 1000.0
}

pub fn delay_ms_to_clock_hz(stage_count: usize, delay_ms: f64) -> f64 {
    let d_sec = clamp_f64(sanitize_f64(delay_ms) * 0.001, 0.0001, 1.0);
    let stages = stage_count.max(1) as f64;
    clamp_f64(stages / (2.0 * d_sec), MIN_CLOCK_HZ, MAX_CLOCK_HZ)
}

pub fn audit_bbd_config(
    sample_rate_hz: f64,
    config: &BbdChorusConfig,
) -> Result<BbdConfigAudit, BbdChorusError> {
    validate_sample_rate(sample_rate_hz)?;
    config.validate()?;
    let lo_clk = clamp_f64(
        config.base_clock_hz * (1.0 - config.clock_mod_depth),
        config.min_clock_hz,
        config.max_clock_hz,
    );
    let hi_clk = clamp_f64(
        config.base_clock_hz * (1.0 + config.clock_mod_depth),
        config.min_clock_hz,
        config.max_clock_hz,
    );
    let min_delay_ms = clock_to_delay_ms(config.stage_count, hi_clk);
    let base_delay_ms = clock_to_delay_ms(config.stage_count, config.base_clock_hz);
    let max_delay_ms = clock_to_delay_ms(config.stage_count, lo_clk);
    let host_cap = sample_rate_hz * 0.45;
    let min_filter_cutoff_hz = clamp_f64(lo_clk * config.aa_filter_clock_ratio, 200.0, host_cap);
    let max_filter_cutoff_hz = clamp_f64(hi_clk * config.aa_filter_clock_ratio, 200.0, host_cap);
    let ratio = min_filter_cutoff_hz / (lo_clk * 0.5);
    let alias_margin_db = -20.0 * log10_f64(clamp_f64(ratio, 0.05, 1.0));
    let fingerprint = compute_config_fingerprint(sample_rate_hz, config);
    Ok(BbdConfigAudit {
        fingerprint,
        min_delay_ms,
        base_delay_ms,
        max_delay_ms,
        min_filter_cutoff_hz,
        max_filter_cutoff_hz,
        alias_margin_db,
    })
}

fn validate_sample_rate(sample_rate_hz: f64) -> Result<(), BbdChorusError> {
    if !sample_rate_hz.is_finite()
        || sample_rate_hz < MIN_SAMPLE_RATE_HZ
        || sample_rate_hz > MAX_SAMPLE_RATE_HZ
    {
        return Err(BbdChorusError::InvalidSampleRate);
    }
    Ok(())
}

fn sanitize_f64(x: f64) -> f64 {
    if !x.is_finite() {
        0.0
    } else if x.abs() < EPS_DENORMAL_F64 {
        0.0
    } else {
        x
    }
}

fn sanitize_f32(x: f32) -> f32 {
    if !x.is_finite() {
        0.0
    } else if x.abs() < EPS_DENORMAL_F32 {
        0.0
    } else {
        x
    }
}

fn clamp_f64(x: f64, lo: f64, hi: f64) -> f64 {
    if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

fn wrap_phase(phase: f64) -> f64 {
    if !phase.is_finite() {
        return 0.0;
    }
    let mut p = phase - floor_f64(phase);
    if p < 0.0 {
        p += 1.0;
    }
    if p >= 1.0 {
        p -= 1.0;
    }
    p
}

fn floor_f64(x: f64) -> f64 {
    let i = x as i64;
    let f = i as f64;
    if f > x { f - 1.0 } else { f }
}

fn sin_f64(x: f64) -> f64 {
    let x = sanitize_f64(x);
    let mut t = x % TAU_F64;
    if t > PI_F64 {
        t -= TAU_F64;
    } else if t < -PI_F64 {
        t += TAU_F64;
    }
    if t > PI_F64 * 0.5 {
        t = PI_F64 - t;
    } else if t < -PI_F64 * 0.5 {
        t = -PI_F64 - t;
    }
    let t2 = t * t;
    let mut term = t;
    let mut sum = t;
    let mut k = 1.0;
    while k <= 8.0 {
        term *= -t2 / ((2.0 * k) * (2.0 * k + 1.0));
        sum += term;
        k += 1.0;
    }
    sum
}

fn cos_f64(x: f64) -> f64 {
    sin_f64(x + PI_F64 * 0.5)
}

fn sqrt_f64(x: f64) -> f64 {
    let x = sanitize_f64(x);
    if x <= 0.0 {
        return 0.0;
    }
    let mut g = x;
    if g < 1.0 {
        g = 1.0;
    }
    let mut i = 0;
    while i < 16 {
        g = 0.5 * (g + x / g);
        i += 1;
    }
    g
}

fn exp_f64(x: f64) -> f64 {
    let x = clamp_f64(sanitize_f64(x), -40.0, 40.0);
    let k = floor_f64(x * INV_LN2_F64 + 0.5);
    let r = x - k * LN2_F64;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1.0;
    while n <= 12.0 {
        term *= r / n;
        sum += term;
        n += 1.0;
    }
    let ki = k as i32;
    let bits = (((ki + 1023) as i64) << 52) as u64;
    sum * f64::from_bits(bits)
}

fn ln_f64(x: f64) -> f64 {
    let x = sanitize_f64(x);
    if x <= 0.0 {
        return -40.0;
    }
    let bits = x.to_bits();
    let exp = (((bits >> 52) & 0x7ff) as i64) - 1023;
    let mant_bits = (bits & ((1u64 << 52) - 1)) | (1023u64 << 52);
    let m = f64::from_bits(mant_bits);
    let y = (m - 1.0) / (m + 1.0);
    let y2 = y * y;
    let mut term = y;
    let mut sum = y;
    let mut n = 1.0;
    while n <= 10.0 {
        term *= y2;
        sum += term / (2.0 * n + 1.0);
        n += 1.0;
    }
    2.0 * sum + (exp as f64) * LN2_F64
}

fn log10_f64(x: f64) -> f64 {
    ln_f64(x) / core::f64::consts::LN_10
}

fn tanh_approx_f64(x: f64) -> f64 {
    let c = clamp_f64(sanitize_f64(x), -4.5, 4.5);
    let x2 = c * c;
    c * (27.0 + x2) / (27.0 + 9.0 * x2)
}

fn fnv1a64_mix(mut hash: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        hash ^= b as u64;
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

fn compute_config_fingerprint(sample_rate_hz: f64, config: &BbdChorusConfig) -> u64 {
    let mut h = FNV_OFFSET_BASIS;
    h = fnv1a64_mix(h, &sample_rate_hz.to_bits().to_le_bytes());
    h = fnv1a64_mix(h, &(config.stage_count as u64).to_le_bytes());
    h = fnv1a64_mix(h, &(config.chip_model as u8).to_le_bytes());
    h = fnv1a64_mix(h, &(config.mode as u8).to_le_bytes());
    h = fnv1a64_mix(h, &(config.waveform as u8).to_le_bytes());
    h = fnv1a64_mix(h, &(config.interpolation as u8).to_le_bytes());
    h = fnv1a64_mix(h, &config.min_clock_hz.to_bits().to_le_bytes());
    h = fnv1a64_mix(h, &config.max_clock_hz.to_bits().to_le_bytes());
    h = fnv1a64_mix(h, &config.base_clock_hz.to_bits().to_le_bytes());
    h = fnv1a64_mix(h, &config.clock_mod_depth.to_bits().to_le_bytes());
    h = fnv1a64_mix(h, &config.lfo_rate_hz.to_bits().to_le_bytes());
    h = fnv1a64_mix(h, &config.secondary_lfo_ratio.to_bits().to_le_bytes());
    h = fnv1a64_mix(h, &config.stereo_phase_deg.to_bits().to_le_bytes());
    h = fnv1a64_mix(h, &config.aa_filter_clock_ratio.to_bits().to_le_bytes());
    h = fnv1a64_mix(h, &config.feedback.to_bits().to_le_bytes());
    h = fnv1a64_mix(h, &config.wet_mix.to_bits().to_le_bytes());
    h = fnv1a64_mix(h, &config.compander_strength.to_bits().to_le_bytes());
    h = fnv1a64_mix(h, &config.saturation_drive.to_bits().to_le_bytes());
    h = fnv1a64_mix(h, &config.bias_trim.to_bits().to_le_bytes());
    h = fnv1a64_mix(h, &config.noise_floor.to_bits().to_le_bytes());
    h = fnv1a64_mix(h, &config.transfer_loss.to_bits().to_le_bytes());
    h = fnv1a64_mix(h, &config.output_gain.to_bits().to_le_bytes());
    h = fnv1a64_mix(h, &[config.enable_dc_blocker as u8]);
    h = fnv1a64_mix(h, &[config.enable_compander as u8]);
    h
}

#[derive(Debug, Clone, Copy)]
struct BiquadLpf {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl BiquadLpf {
    fn new() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    fn set_cutoff(&mut self, sample_rate_hz: f64, cutoff_hz: f64, q: f64) {
        let fc = clamp_f64(cutoff_hz, 80.0, sample_rate_hz * 0.46);
        let w0 = TAU_F64 * fc / sample_rate_hz;
        let cos_w0 = cos_f64(w0);
        let sin_w0 = sin_f64(w0);
        let alpha = sin_w0 / (2.0 * clamp_f64(q, 0.25, 4.0));
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;
        self.b0 = ((1.0 - cos_w0) * 0.5) * inv_a0;
        self.b1 = (1.0 - cos_w0) * inv_a0;
        self.b2 = self.b0;
        self.a1 = (-2.0 * cos_w0) * inv_a0;
        self.a2 = (1.0 - alpha) * inv_a0;
    }

    fn process(&mut self, input: f64) -> f64 {
        let x = sanitize_f64(input);
        let y = self.b0 * x + self.z1;
        self.z1 = sanitize_f64(self.b1 * x - self.a1 * y + self.z2);
        self.z2 = sanitize_f64(self.b2 * x - self.a2 * y);
        sanitize_f64(y)
    }
}

#[derive(Debug, Clone, Copy)]
struct FourthOrderLpf {
    stage1: BiquadLpf,
    stage2: BiquadLpf,
    last_cutoff_hz: f64,
}

impl FourthOrderLpf {
    fn new() -> Self {
        Self {
            stage1: BiquadLpf::new(),
            stage2: BiquadLpf::new(),
            last_cutoff_hz: -1.0,
        }
    }

    fn reset(&mut self) {
        self.stage1.reset();
        self.stage2.reset();
        self.last_cutoff_hz = -1.0;
    }

    fn set_cutoff_if_needed(&mut self, sample_rate_hz: f64, cutoff_hz: f64) {
        let clamped = clamp_f64(cutoff_hz, 80.0, sample_rate_hz * 0.45);
        if (clamped - self.last_cutoff_hz).abs() > 15.0 || self.last_cutoff_hz < 0.0 {
            self.stage1.set_cutoff(sample_rate_hz, clamped, 0.5411961);
            self.stage2.set_cutoff(sample_rate_hz, clamped, 1.3065630);
            self.last_cutoff_hz = clamped;
        }
    }

    fn process(&mut self, input: f64) -> f64 {
        let mid = self.stage1.process(input);
        self.stage2.process(mid)
    }
}

#[derive(Debug, Clone, Copy)]
struct DcBlocker {
    prev_in: f64,
    prev_out: f64,
    coeff: f64,
}

impl DcBlocker {
    fn new(sample_rate_hz: f64) -> Self {
        let coeff = exp_f64(-TAU_F64 * 12.0 / sample_rate_hz);
        Self {
            prev_in: 0.0,
            prev_out: 0.0,
            coeff: clamp_f64(coeff, 0.90, 0.9999),
        }
    }

    fn set_sample_rate(&mut self, sample_rate_hz: f64) {
        self.coeff = clamp_f64(exp_f64(-TAU_F64 * 12.0 / sample_rate_hz), 0.90, 0.9999);
    }

    fn reset(&mut self) {
        self.prev_in = 0.0;
        self.prev_out = 0.0;
    }

    fn process(&mut self, x: f64) -> f64 {
        let clean = sanitize_f64(x);
        let y = sanitize_f64(clean - self.prev_in + self.coeff * self.prev_out);
        self.prev_in = clean;
        self.prev_out = y;
        y
    }
}

#[derive(Debug, Clone, Copy)]
struct CompanderChannel {
    env: f64,
    attack_coeff: f64,
    release_coeff: f64,
}

impl CompanderChannel {
    fn new(sample_rate_hz: f64) -> Self {
        let mut ch = Self {
            env: 0.01,
            attack_coeff: 0.0,
            release_coeff: 0.0,
        };
        ch.set_sample_rate(sample_rate_hz);
        ch
    }

    fn set_sample_rate(&mut self, sample_rate_hz: f64) {
        self.attack_coeff = exp_f64(-1.0 / (0.008 * sample_rate_hz));
        self.release_coeff = exp_f64(-1.0 / (0.085 * sample_rate_hz));
    }

    fn reset(&mut self) {
        self.env = 0.01;
    }

    fn compress(&mut self, x: f64, strength: f64, enabled: bool) -> (f64, f64) {
        if !enabled || strength <= 0.0 {
            return (x, 1.0);
        }
        let mag = sanitize_f64(x).abs();
        let coeff = if mag > self.env {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        self.env = clamp_f64(coeff * self.env + (1.0 - coeff) * mag, 0.002, 2.0);
        let gain_comp = 1.0 / sqrt_f64(self.env + 0.015);
        let blended = 1.0 + strength * (clamp_f64(gain_comp, 0.35, 3.5) - 1.0);
        (x * blended, blended)
    }

    fn expand(&self, x: f64, comp_gain: f64, enabled: bool) -> f64 {
        if !enabled {
            return x;
        }
        let inv = 1.0 / clamp_f64(comp_gain, 0.25, 4.0);
        x * inv
    }
}

#[derive(Debug, Clone, Copy)]
struct Xorshift64 {
    state: u64,
}

impl Xorshift64 {
    fn new(seed: u64) -> Self {
        let s = if seed == 0 { 0x9e3779b97f4a7c15 } else { seed };
        Self { state: s }
    }

    fn next_bipolar(&mut self) -> f64 {
        let mut x = self.state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.state = x;
        let norm = ((x >> 11) as f64) * (1.0 / 9007199254740992.0);
        norm * 2.0 - 1.0
    }
}

#[derive(Clone)]
struct BbdBucketLine {
    buckets: [f32; MAX_BBD_STAGES],
    write_idx: usize,
    stage_count: usize,
    clock_phase: f64,
    prev_sampled: f64,
    curr_sampled: f64,
    droop_state: f64,
    ticks: u64,
}

impl BbdBucketLine {
    fn new(stage_count: usize) -> Self {
        Self {
            buckets: [0.0; MAX_BBD_STAGES],
            write_idx: 0,
            stage_count: stage_count.clamp(MIN_STAGES, MAX_BBD_STAGES),
            clock_phase: 0.0,
            prev_sampled: 0.0,
            curr_sampled: 0.0,
            droop_state: 0.0,
            ticks: 0,
        }
    }

    fn set_stage_count(&mut self, stage_count: usize) {
        self.stage_count = stage_count.clamp(MIN_STAGES, MAX_BBD_STAGES);
        if self.write_idx >= self.stage_count {
            self.write_idx %= self.stage_count;
        }
    }

    fn reset(&mut self) {
        self.buckets = [0.0; MAX_BBD_STAGES];
        self.write_idx = 0;
        self.clock_phase = 0.0;
        self.prev_sampled = 0.0;
        self.curr_sampled = 0.0;
        self.droop_state = 0.0;
        self.ticks = 0;
    }

    fn read_relative(&self, back: usize) -> f64 {
        let idx =
            (self.write_idx + self.stage_count - (back % self.stage_count)) % self.stage_count;
        sanitize_f64(self.buckets[idx] as f64)
    }

    fn tick_and_read(
        &mut self,
        input: f64,
        clock_hz: f64,
        sample_rate_hz: f64,
        interpolation: BbdInterpolation,
        transfer_loss: f64,
    ) -> f64 {
        let effective_inc = clamp_f64((2.0 * clock_hz) / sample_rate_hz, 0.01, 16.0);
        let droop_alpha = clamp_f64(transfer_loss * 0.35, 0.0, 0.35);
        self.clock_phase += effective_inc;
        while self.clock_phase >= 1.0 {
            self.clock_phase -= 1.0;
            self.droop_state =
                sanitize_f64(input * (1.0 - droop_alpha) + self.droop_state * droop_alpha);
            self.write_idx += 1;
            if self.write_idx >= self.stage_count {
                self.write_idx = 0;
            }
            self.buckets[self.write_idx] = sanitize_f32(self.droop_state as f32);
            self.prev_sampled = self.curr_sampled;
            let read_idx = (self.write_idx + 1) % self.stage_count;
            self.curr_sampled = sanitize_f64(self.buckets[read_idx] as f64);
            self.ticks = self.ticks.wrapping_add(1);
        }
        let frac = clamp_f64(self.clock_phase, 0.0, 1.0);
        match interpolation {
            BbdInterpolation::SampleHold => self.curr_sampled,
            BbdInterpolation::Linear => {
                self.prev_sampled + frac * (self.curr_sampled - self.prev_sampled)
            }
            BbdInterpolation::CubicHermite => {
                let y0 = self.read_relative(2);
                let y1 = self.prev_sampled;
                let y2 = self.curr_sampled;
                let y3 = self.read_relative(0);
                let c0 = y1;
                let c1 = 0.5 * (y2 - y0);
                let c2 = y0 - 2.5 * y1 + 2.0 * y2 - 0.5 * y3;
                let c3 = 0.5 * (y3 - y0) + 1.5 * (y1 - y2);
                ((c3 * frac + c2) * frac + c1) * frac + c0
            }
        }
    }
}

fn eval_lfo(waveform: LfoWaveform, phase: f64, secondary_phase: f64) -> f64 {
    let p = wrap_phase(phase);
    match waveform {
        LfoWaveform::Sine => sin_f64(p * TAU_F64),
        LfoWaveform::Triangle => {
            if p < 0.25 {
                p * 4.0
            } else if p < 0.75 {
                2.0 - p * 4.0
            } else {
                p * 4.0 - 4.0
            }
        }
        LfoWaveform::JunoTriangle => {
            let tri = if p < 0.25 {
                p * 4.0
            } else if p < 0.75 {
                2.0 - p * 4.0
            } else {
                p * 4.0 - 4.0
            };
            0.78 * tri + 0.22 * sin_f64(p * TAU_F64)
        }
        LfoWaveform::DualPhase => {
            let p2 = wrap_phase(secondary_phase);
            0.65 * sin_f64(p * TAU_F64) + 0.35 * sin_f64(p2 * TAU_F64)
        }
    }
}

#[derive(Clone)]
pub struct BbdChorusProcessor {
    sample_rate_hz: f64,
    config: BbdChorusConfig,
    lines: [BbdBucketLine; MAX_CHANNELS],
    aa_filters: [FourthOrderLpf; MAX_CHANNELS],
    recon_filters: [FourthOrderLpf; MAX_CHANNELS],
    dc_blockers: [DcBlocker; MAX_CHANNELS],
    companders: [CompanderChannel; MAX_CHANNELS],
    rng: [Xorshift64; MAX_CHANNELS],
    feedback_state: [f64; MAX_CHANNELS],
    lfo_phase: f64,
    secondary_phase: f64,
    smooth_base_clock: f64,
    smooth_mod_depth: f64,
    smooth_wet_mix: f64,
    smooth_feedback: f64,
    last_clock_hz: [f64; MAX_CHANNELS],
    peak_output: f32,
}

impl BbdChorusProcessor {
    pub fn new(sample_rate_hz: f64, config: BbdChorusConfig) -> Result<Self, BbdChorusError> {
        validate_sample_rate(sample_rate_hz)?;
        config.validate()?;
        let lines = [
            BbdBucketLine::new(config.stage_count),
            BbdBucketLine::new(config.stage_count),
        ];
        let aa_filters = [FourthOrderLpf::new(), FourthOrderLpf::new()];
        let recon_filters = [FourthOrderLpf::new(), FourthOrderLpf::new()];
        let dc_blockers = [
            DcBlocker::new(sample_rate_hz),
            DcBlocker::new(sample_rate_hz),
        ];
        let companders = [
            CompanderChannel::new(sample_rate_hz),
            CompanderChannel::new(sample_rate_hz),
        ];
        let rng = [
            Xorshift64::new(0x13579bdf2468ace0),
            Xorshift64::new(0x2468ace13579bdf1),
        ];
        Ok(Self {
            sample_rate_hz,
            config,
            lines,
            aa_filters,
            recon_filters,
            dc_blockers,
            companders,
            rng,
            feedback_state: [0.0; MAX_CHANNELS],
            lfo_phase: 0.0,
            secondary_phase: 0.0,
            smooth_base_clock: config.base_clock_hz,
            smooth_mod_depth: config.clock_mod_depth,
            smooth_wet_mix: config.wet_mix,
            smooth_feedback: config.feedback,
            last_clock_hz: [config.base_clock_hz; MAX_CHANNELS],
            peak_output: 0.0,
        })
    }

    pub fn with_preset(
        sample_rate_hz: f64,
        preset: BbdChorusPreset,
    ) -> Result<Self, BbdChorusError> {
        Self::new(sample_rate_hz, BbdChorusConfig::from_preset(preset))
    }

    pub fn config(&self) -> &BbdChorusConfig {
        &self.config
    }

    pub fn set_config(&mut self, config: BbdChorusConfig) -> Result<(), BbdChorusError> {
        config.validate()?;
        self.config = config;
        for line in &mut self.lines {
            line.set_stage_count(config.stage_count);
        }
        Ok(())
    }

    pub fn set_sample_rate(&mut self, sample_rate_hz: f64) -> Result<(), BbdChorusError> {
        validate_sample_rate(sample_rate_hz)?;
        self.sample_rate_hz = sample_rate_hz;
        for ch in 0..MAX_CHANNELS {
            self.dc_blockers[ch].set_sample_rate(sample_rate_hz);
            self.companders[ch].set_sample_rate(sample_rate_hz);
            self.aa_filters[ch].reset();
            self.recon_filters[ch].reset();
        }
        Ok(())
    }

    pub fn reset(&mut self) {
        for ch in 0..MAX_CHANNELS {
            self.lines[ch].reset();
            self.aa_filters[ch].reset();
            self.recon_filters[ch].reset();
            self.dc_blockers[ch].reset();
            self.companders[ch].reset();
            self.feedback_state[ch] = 0.0;
            self.last_clock_hz[ch] = self.config.base_clock_hz;
        }
        self.lfo_phase = 0.0;
        self.secondary_phase = 0.0;
        self.smooth_base_clock = self.config.base_clock_hz;
        self.smooth_mod_depth = self.config.clock_mod_depth;
        self.smooth_wet_mix = self.config.wet_mix;
        self.smooth_feedback = self.config.feedback;
        self.peak_output = 0.0;
    }

    pub fn process_sample_mono(&mut self, input: f32) -> f32 {
        let (l, _) = self.process_frame_stereo(input, input);
        l
    }

    pub fn process_frame_stereo(&mut self, left: f32, right: f32) -> (f32, f32) {
        let smooth_alpha = 0.004;
        self.smooth_base_clock +=
            (self.config.base_clock_hz - self.smooth_base_clock) * smooth_alpha;
        self.smooth_mod_depth +=
            (self.config.clock_mod_depth - self.smooth_mod_depth) * smooth_alpha;
        self.smooth_wet_mix += (self.config.wet_mix - self.smooth_wet_mix) * smooth_alpha;
        self.smooth_feedback += (self.config.feedback - self.smooth_feedback) * smooth_alpha;

        let lfo_inc = self.config.lfo_rate_hz / self.sample_rate_hz;
        let sec_inc =
            (self.config.lfo_rate_hz * self.config.secondary_lfo_ratio) / self.sample_rate_hz;
        let phase_l = self.lfo_phase;
        let phase_offset = match self.config.mode {
            ChorusMode::ClassicMono => 0.0,
            ChorusMode::StereoQuadrature => 0.25,
            ChorusMode::InvertStereo => 0.5,
            ChorusMode::DimensionEnsemble => self.config.stereo_phase_deg / 360.0,
            ChorusMode::VibratoWetOnly => self.config.stereo_phase_deg / 360.0,
        };
        let phase_r = wrap_phase(self.lfo_phase + phase_offset);
        let lfo_l = eval_lfo(self.config.waveform, phase_l, self.secondary_phase);
        let lfo_r = eval_lfo(
            self.config.waveform,
            phase_r,
            wrap_phase(self.secondary_phase + phase_offset),
        );
        self.lfo_phase = wrap_phase(self.lfo_phase + lfo_inc);
        self.secondary_phase = wrap_phase(self.secondary_phase + sec_inc);

        let clk_l = clamp_f64(
            self.smooth_base_clock * (1.0 + lfo_l * self.smooth_mod_depth),
            self.config.min_clock_hz,
            self.config.max_clock_hz,
        );
        let clk_r = clamp_f64(
            self.smooth_base_clock * (1.0 + lfo_r * self.smooth_mod_depth),
            self.config.min_clock_hz,
            self.config.max_clock_hz,
        );
        self.last_clock_hz[0] = clk_l;
        self.last_clock_hz[1] = clk_r;

        let dry_l = sanitize_f32(left) as f64;
        let dry_r = sanitize_f32(right) as f64;

        let (fb_in_l, fb_in_r) = match self.config.mode {
            ChorusMode::DimensionEnsemble => (
                self.feedback_state[1] * self.smooth_feedback,
                self.feedback_state[0] * self.smooth_feedback,
            ),
            _ => (
                self.feedback_state[0] * self.smooth_feedback,
                self.feedback_state[1] * self.smooth_feedback,
            ),
        };

        let wet_l = self.process_single_channel(0, dry_l + fb_in_l, clk_l);
        let wet_r = self.process_single_channel(1, dry_r + fb_in_r, clk_r);

        self.feedback_state[0] = clamp_f64(wet_l, -1.5, 1.5);
        self.feedback_state[1] = clamp_f64(wet_r, -1.5, 1.5);

        let wet_gain = match self.config.mode {
            ChorusMode::VibratoWetOnly => 1.0,
            _ => self.smooth_wet_mix,
        };
        let dry_gain = 1.0 - wet_gain;
        let (out_l_f64, out_r_f64) = match self.config.mode {
            ChorusMode::ClassicMono => {
                let mono_wet = 0.5 * (wet_l + wet_r);
                let out_l = (dry_l * dry_gain + mono_wet * wet_gain) * self.config.output_gain;
                let out_r = (dry_r * dry_gain + mono_wet * wet_gain) * self.config.output_gain;
                (out_l, out_r)
            }
            ChorusMode::InvertStereo => {
                let out_l = (dry_l * dry_gain + wet_l * wet_gain) * self.config.output_gain;
                let out_r = (dry_r * dry_gain - wet_r * wet_gain) * self.config.output_gain;
                (out_l, out_r)
            }
            _ => {
                let out_l = (dry_l * dry_gain + wet_l * wet_gain) * self.config.output_gain;
                let out_r = (dry_r * dry_gain + wet_r * wet_gain) * self.config.output_gain;
                (out_l, out_r)
            }
        };

        let out_l = sanitize_f32(out_l_f64 as f32);
        let out_r = sanitize_f32(out_r_f64 as f32);
        let peak = out_l.abs().max(out_r.abs());
        if peak > self.peak_output {
            self.peak_output = peak;
        }
        (out_l, out_r)
    }

    pub fn process_block_stereo(
        &mut self,
        in_left: &[f32],
        in_right: &[f32],
        out_left: &mut [f32],
        out_right: &mut [f32],
    ) -> Result<(), BbdChorusError> {
        let len = in_left.len();
        if in_right.len() != len || out_left.len() != len || out_right.len() != len {
            return Err(BbdChorusError::InvalidChannelCount);
        }
        let mut i = 0;
        while i < len {
            let (l, r) = self.process_frame_stereo(in_left[i], in_right[i]);
            out_left[i] = l;
            out_right[i] = r;
            i += 1;
        }
        Ok(())
    }

    pub fn telemetry(&self) -> BbdChorusTelemetry {
        BbdChorusTelemetry {
            current_clock_left_hz: self.last_clock_hz[0],
            current_clock_right_hz: self.last_clock_hz[1],
            current_delay_left_ms: clock_to_delay_ms(
                self.config.stage_count,
                self.last_clock_hz[0],
            ),
            current_delay_right_ms: clock_to_delay_ms(
                self.config.stage_count,
                self.last_clock_hz[1],
            ),
            lfo_phase: self.lfo_phase,
            compander_env_left: self.companders[0].env,
            compander_env_right: self.companders[1].env,
            peak_output: self.peak_output,
            clock_ticks_total: self.lines[0].ticks.saturating_add(self.lines[1].ticks),
        }
    }

    fn process_single_channel(&mut self, ch: usize, raw_input: f64, clock_hz: f64) -> f64 {
        let cutoff = clamp_f64(
            clock_hz * self.config.aa_filter_clock_ratio,
            200.0,
            self.sample_rate_hz * 0.45,
        );
        self.aa_filters[ch].set_cutoff_if_needed(self.sample_rate_hz, cutoff);
        self.recon_filters[ch].set_cutoff_if_needed(self.sample_rate_hz, cutoff);

        let (compressed, comp_gain) = self.companders[ch].compress(
            raw_input,
            self.config.compander_strength,
            self.config.enable_compander,
        );
        let anti_aliased = self.aa_filters[ch].process(compressed);
        let drive = self.config.saturation_drive;
        let driven = tanh_approx_f64((anti_aliased + self.config.bias_trim) * drive)
            / tanh_approx_f64(drive);
        let bias_removed =
            driven - tanh_approx_f64(self.config.bias_trim * drive) / tanh_approx_f64(drive);
        let noise = if self.config.noise_floor > 0.0 {
            self.rng[ch].next_bipolar() * self.config.noise_floor
        } else {
            0.0
        };
        let bbd_out = self.lines[ch].tick_and_read(
            bias_removed + noise,
            clock_hz,
            self.sample_rate_hz,
            self.config.interpolation,
            self.config.transfer_loss,
        );
        let reconstructed = self.recon_filters[ch].process(bbd_out);
        let expanded =
            self.companders[ch].expand(reconstructed, comp_gain, self.config.enable_compander);
        if self.config.enable_dc_blocker {
            self.dc_blockers[ch].process(expanded)
        } else {
            expanded
        }
    }
}

#[cfg(test)]
mod tests;

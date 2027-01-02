#![cfg_attr(not(test), no_std)]

use core::error::Error;
use core::f64::consts::{FRAC_PI_2, LN_2, LN_10, PI};
use core::fmt;

const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const MIN_THRESHOLD_DB: f32 = -60.0;
const MAX_THRESHOLD_DB: f32 = 0.0;
const MIN_RATIO: f32 = 1.0;
const MAX_RATIO: f32 = 20.0;
const MIN_KNEE_WIDTH_DB: f32 = 0.0;
const MAX_KNEE_WIDTH_DB: f32 = 24.0;
const MIN_RMS_WINDOW_MS: f32 = 1.0;
const MAX_RMS_WINDOW_MS: f32 = 500.0;
const MIN_ATTACK_MS: f32 = 0.1;
const MAX_ATTACK_MS: f32 = 200.0;
const MIN_FAST_RELEASE_MS: f32 = 5.0;
const MAX_FAST_RELEASE_MS: f32 = 500.0;
const MIN_SLOW_RELEASE_MS: f32 = 50.0;
const MAX_SLOW_RELEASE_MS: f32 = 5_000.0;
const MIN_MEMORY_CHARGE_MS: f32 = 50.0;
const MAX_MEMORY_CHARGE_MS: f32 = 10_000.0;
const MIN_MEMORY_DECAY_MS: f32 = 100.0;
const MAX_MEMORY_DECAY_MS: f32 = 20_000.0;
const MIN_SC_HPF_HZ: f32 = 20.0;
const MAX_SC_HPF_HZ: f32 = 2_000.0;
const MIN_MAKEUP_DB: f32 = -24.0;
const MAX_MAKEUP_DB: f32 = 24.0;
const MIN_LEVEL_FLOOR_DB: f64 = -120.0;
const MIN_LINEAR_FLOOR: f64 = 1.0e-6;
const DENORMAL_THRESHOLD: f64 = 1.0e-20;
const EPSILON_F64: f64 = 1.0e-12;
const MAX_SC_HPF_RATIO: f32 = 0.45;
const LN_10_DIV_20: f64 = LN_10 / 20.0;
const INV_LN_10_MUL_20: f64 = 20.0 / LN_10;
const TAU: f64 = 2.0 * PI;
const HALF_SQRT2: f64 = 0.7071067811865476;
const SQRT2: f64 = 1.4142135623730951;
const EXP_MAX_ARG: f64 = 700.0;
const EXP_MIN_ARG: f64 = -700.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum OptoCompressorError {
    InvalidSampleRate { value: f32 },
    InvalidThresholdDb { value: f32 },
    InvalidRatio { value: f32 },
    InvalidKneeWidthDb { value: f32 },
    InvalidRmsWindowMs { value: f32 },
    InvalidAttackMs { value: f32 },
    InvalidFastReleaseMs { value: f32 },
    InvalidSlowReleaseMs { value: f32 },
    InvalidReleaseOrder { fast_ms: f32, slow_ms: f32 },
    InvalidMemoryBlend { value: f32 },
    InvalidMemoryChargeMs { value: f32 },
    InvalidMemoryDecayMs { value: f32 },
    InvalidMemoryGainDb { value: f32 },
    InvalidSidechainHpfHz { value: f32 },
    InvalidStereoLink { value: f32 },
    InvalidMakeupGainDb { value: f32 },
    InvalidMix { value: f32 },
    InvalidBlockLength { left: usize, right: usize },
}

impl fmt::Display for OptoCompressorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Self::InvalidSampleRate { value } => {
                write!(
                    f,
                    "采样率超出允许范围 [{MIN_SAMPLE_RATE_HZ}, {MAX_SAMPLE_RATE_HZ}] Hz，当前值: {value}"
                )
            }
            Self::InvalidThresholdDb { value } => {
                write!(
                    f,
                    "阈值超出允许范围 [{MIN_THRESHOLD_DB}, {MAX_THRESHOLD_DB}] dB，当前值: {value}"
                )
            }
            Self::InvalidRatio { value } => {
                write!(
                    f,
                    "压缩比超出允许范围 [{MIN_RATIO}, {MAX_RATIO}]，当前值: {value}"
                )
            }
            Self::InvalidKneeWidthDb { value } => {
                write!(
                    f,
                    "软拐点宽度超出允许范围 [{MIN_KNEE_WIDTH_DB}, {MAX_KNEE_WIDTH_DB}] dB，当前值: {value}"
                )
            }
            Self::InvalidRmsWindowMs { value } => {
                write!(
                    f,
                    "均方根窗口时间超出允许范围 [{MIN_RMS_WINDOW_MS}, {MAX_RMS_WINDOW_MS}] ms，当前值: {value}"
                )
            }
            Self::InvalidAttackMs { value } => {
                write!(
                    f,
                    "起振时间超出允许范围 [{MIN_ATTACK_MS}, {MAX_ATTACK_MS}] ms，当前值: {value}"
                )
            }
            Self::InvalidFastReleaseMs { value } => {
                write!(
                    f,
                    "快释放时间超出允许范围 [{MIN_FAST_RELEASE_MS}, {MAX_FAST_RELEASE_MS}] ms，当前值: {value}"
                )
            }
            Self::InvalidSlowReleaseMs { value } => {
                write!(
                    f,
                    "慢释放时间超出允许范围 [{MIN_SLOW_RELEASE_MS}, {MAX_SLOW_RELEASE_MS}] ms，当前值: {value}"
                )
            }
            Self::InvalidReleaseOrder { fast_ms, slow_ms } => {
                write!(
                    f,
                    "慢释放时间必须不小于快释放时间，当前快释放: {fast_ms} ms，慢释放: {slow_ms} ms"
                )
            }
            Self::InvalidMemoryBlend { value } => {
                write!(f, "记忆尾音混合比超出允许范围 [0.0, 1.0]，当前值: {value}")
            }
            Self::InvalidMemoryChargeMs { value } => {
                write!(
                    f,
                    "光敏记忆充电时间超出允许范围 [{MIN_MEMORY_CHARGE_MS}, {MAX_MEMORY_CHARGE_MS}] ms，当前值: {value}"
                )
            }
            Self::InvalidMemoryDecayMs { value } => {
                write!(
                    f,
                    "光敏记忆衰减时间超出允许范围 [{MIN_MEMORY_DECAY_MS}, {MAX_MEMORY_DECAY_MS}] ms，当前值: {value}"
                )
            }
            Self::InvalidMemoryGainDb { value } => {
                write!(
                    f,
                    "光敏记忆灵敏度参考增益超出允许范围 (0.0, 36.0] dB，当前值: {value}"
                )
            }
            Self::InvalidSidechainHpfHz { value } => {
                write!(
                    f,
                    "侧链高通截止频率超出允许范围 [{MIN_SC_HPF_HZ}, {MAX_SC_HPF_HZ}] Hz 或超过奈奎斯特安全上限，当前值: {value}"
                )
            }
            Self::InvalidStereoLink { value } => {
                write!(f, "立体声联控系数超出允许范围 [0.0, 1.0]，当前值: {value}")
            }
            Self::InvalidMakeupGainDb { value } => {
                write!(
                    f,
                    "补偿增益超出允许范围 [{MIN_MAKEUP_DB}, {MAX_MAKEUP_DB}] dB，当前值: {value}"
                )
            }
            Self::InvalidMix { value } => {
                write!(f, "干湿混合比超出允许范围 [0.0, 1.0]，当前值: {value}")
            }
            Self::InvalidBlockLength { left, right } => {
                write!(
                    f,
                    "立体声输入缓冲区长度不一致，左声道: {left}，右声道: {right}"
                )
            }
        }
    }
}

impl Error for OptoCompressorError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StereoLinkMode {
    DualMono,
    Max,
    Average,
    Linked,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OptoCompressorConfig {
    pub sample_rate_hz: f32,
    pub threshold_db: f32,
    pub ratio: f32,
    pub knee_width_db: f32,
    pub rms_window_ms: f32,
    pub attack_ms: f32,
    pub fast_release_ms: f32,
    pub slow_release_ms: f32,
    pub memory_blend: f32,
    pub memory_charge_ms: f32,
    pub memory_decay_ms: f32,
    pub memory_ref_gr_db: f32,
    pub sidechain_hpf_enabled: bool,
    pub sidechain_hpf_hz: f32,
    pub stereo_link_mode: StereoLinkMode,
    pub stereo_link_amount: f32,
    pub makeup_gain_db: f32,
    pub mix: f32,
    pub bypass: bool,
}

impl Default for OptoCompressorConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            threshold_db: -18.0,
            ratio: 3.0,
            knee_width_db: 6.0,
            rms_window_ms: 25.0,
            attack_ms: 10.0,
            fast_release_ms: 60.0,
            slow_release_ms: 650.0,
            memory_blend: 0.45,
            memory_charge_ms: 400.0,
            memory_decay_ms: 2_200.0,
            memory_ref_gr_db: 12.0,
            sidechain_hpf_enabled: true,
            sidechain_hpf_hz: 90.0,
            stereo_link_mode: StereoLinkMode::Linked,
            stereo_link_amount: 1.0,
            makeup_gain_db: 0.0,
            mix: 1.0,
            bypass: false,
        }
    }
}

impl OptoCompressorConfig {
    pub fn vocal_smooth(sample_rate_hz: f32) -> Self {
        Self {
            sample_rate_hz,
            threshold_db: -20.0,
            ratio: 3.2,
            knee_width_db: 8.0,
            rms_window_ms: 30.0,
            attack_ms: 12.0,
            fast_release_ms: 65.0,
            slow_release_ms: 800.0,
            memory_blend: 0.55,
            memory_charge_ms: 450.0,
            memory_decay_ms: 2_600.0,
            memory_ref_gr_db: 10.0,
            sidechain_hpf_enabled: true,
            sidechain_hpf_hz: 110.0,
            stereo_link_mode: StereoLinkMode::Linked,
            stereo_link_amount: 0.85,
            makeup_gain_db: 2.0,
            mix: 1.0,
            bypass: false,
        }
    }

    pub fn mix_bus_glue(sample_rate_hz: f32) -> Self {
        Self {
            sample_rate_hz,
            threshold_db: -16.0,
            ratio: 2.0,
            knee_width_db: 10.0,
            rms_window_ms: 40.0,
            attack_ms: 20.0,
            fast_release_ms: 80.0,
            slow_release_ms: 900.0,
            memory_blend: 0.4,
            memory_charge_ms: 600.0,
            memory_decay_ms: 3_000.0,
            memory_ref_gr_db: 8.0,
            sidechain_hpf_enabled: true,
            sidechain_hpf_hz: 80.0,
            stereo_link_mode: StereoLinkMode::Max,
            stereo_link_amount: 1.0,
            makeup_gain_db: 1.5,
            mix: 0.8,
            bypass: false,
        }
    }

    pub fn validate(&self) -> Result<(), OptoCompressorError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(OptoCompressorError::InvalidSampleRate {
                value: self.sample_rate_hz,
            });
        }
        if !self.threshold_db.is_finite()
            || self.threshold_db < MIN_THRESHOLD_DB
            || self.threshold_db > MAX_THRESHOLD_DB
        {
            return Err(OptoCompressorError::InvalidThresholdDb {
                value: self.threshold_db,
            });
        }
        if !self.ratio.is_finite() || self.ratio < MIN_RATIO || self.ratio > MAX_RATIO {
            return Err(OptoCompressorError::InvalidRatio { value: self.ratio });
        }
        if !self.knee_width_db.is_finite()
            || self.knee_width_db < MIN_KNEE_WIDTH_DB
            || self.knee_width_db > MAX_KNEE_WIDTH_DB
        {
            return Err(OptoCompressorError::InvalidKneeWidthDb {
                value: self.knee_width_db,
            });
        }
        if !self.rms_window_ms.is_finite()
            || self.rms_window_ms < MIN_RMS_WINDOW_MS
            || self.rms_window_ms > MAX_RMS_WINDOW_MS
        {
            return Err(OptoCompressorError::InvalidRmsWindowMs {
                value: self.rms_window_ms,
            });
        }
        if !self.attack_ms.is_finite()
            || self.attack_ms < MIN_ATTACK_MS
            || self.attack_ms > MAX_ATTACK_MS
        {
            return Err(OptoCompressorError::InvalidAttackMs {
                value: self.attack_ms,
            });
        }
        if !self.fast_release_ms.is_finite()
            || self.fast_release_ms < MIN_FAST_RELEASE_MS
            || self.fast_release_ms > MAX_FAST_RELEASE_MS
        {
            return Err(OptoCompressorError::InvalidFastReleaseMs {
                value: self.fast_release_ms,
            });
        }
        if !self.slow_release_ms.is_finite()
            || self.slow_release_ms < MIN_SLOW_RELEASE_MS
            || self.slow_release_ms > MAX_SLOW_RELEASE_MS
        {
            return Err(OptoCompressorError::InvalidSlowReleaseMs {
                value: self.slow_release_ms,
            });
        }
        if self.slow_release_ms < self.fast_release_ms {
            return Err(OptoCompressorError::InvalidReleaseOrder {
                fast_ms: self.fast_release_ms,
                slow_ms: self.slow_release_ms,
            });
        }
        if !self.memory_blend.is_finite() || self.memory_blend < 0.0 || self.memory_blend > 1.0 {
            return Err(OptoCompressorError::InvalidMemoryBlend {
                value: self.memory_blend,
            });
        }
        if !self.memory_charge_ms.is_finite()
            || self.memory_charge_ms < MIN_MEMORY_CHARGE_MS
            || self.memory_charge_ms > MAX_MEMORY_CHARGE_MS
        {
            return Err(OptoCompressorError::InvalidMemoryChargeMs {
                value: self.memory_charge_ms,
            });
        }
        if !self.memory_decay_ms.is_finite()
            || self.memory_decay_ms < MIN_MEMORY_DECAY_MS
            || self.memory_decay_ms > MAX_MEMORY_DECAY_MS
        {
            return Err(OptoCompressorError::InvalidMemoryDecayMs {
                value: self.memory_decay_ms,
            });
        }
        if !self.memory_ref_gr_db.is_finite()
            || self.memory_ref_gr_db <= 0.0
            || self.memory_ref_gr_db > 36.0
        {
            return Err(OptoCompressorError::InvalidMemoryGainDb {
                value: self.memory_ref_gr_db,
            });
        }
        let max_safe_hz = (self.sample_rate_hz * MAX_SC_HPF_RATIO).min(MAX_SC_HPF_HZ);
        if !self.sidechain_hpf_hz.is_finite()
            || self.sidechain_hpf_hz < MIN_SC_HPF_HZ
            || self.sidechain_hpf_hz > max_safe_hz
        {
            return Err(OptoCompressorError::InvalidSidechainHpfHz {
                value: self.sidechain_hpf_hz,
            });
        }
        if !self.stereo_link_amount.is_finite()
            || self.stereo_link_amount < 0.0
            || self.stereo_link_amount > 1.0
        {
            return Err(OptoCompressorError::InvalidStereoLink {
                value: self.stereo_link_amount,
            });
        }
        if !self.makeup_gain_db.is_finite()
            || self.makeup_gain_db < MIN_MAKEUP_DB
            || self.makeup_gain_db > MAX_MAKEUP_DB
        {
            return Err(OptoCompressorError::InvalidMakeupGainDb {
                value: self.makeup_gain_db,
            });
        }
        if !self.mix.is_finite() || self.mix < 0.0 || self.mix > 1.0 {
            return Err(OptoCompressorError::InvalidMix { value: self.mix });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OptoTelemetry {
    pub rms_level_db_left: f32,
    pub rms_level_db_right: f32,
    pub gain_reduction_db_left: f32,
    pub gain_reduction_db_right: f32,
    pub memory_charge_left: f32,
    pub memory_charge_right: f32,
    pub output_gain_linear_left: f32,
    pub output_gain_linear_right: f32,
}

#[derive(Debug, Clone, Copy)]
struct SidechainHighPass {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl SidechainHighPass {
    fn new(sample_rate_hz: f64, cutoff_hz: f64) -> Self {
        let mut filter = Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            z1: 0.0,
            z2: 0.0,
        };
        filter.update(sample_rate_hz, cutoff_hz);
        filter
    }

    fn update(&mut self, sample_rate_hz: f64, cutoff_hz: f64) {
        let omega = TAU * clamp_f64(cutoff_hz, MIN_SC_HPF_HZ as f64, sample_rate_hz * 0.45)
            / sample_rate_hz;
        let sin_w = sin_f64(omega);
        let cos_w = cos_f64(omega);
        let alpha = sin_w / SQRT2;
        let a0 = 1.0 + alpha;
        let inv_a0 = if a0.abs() > EPSILON_F64 {
            1.0 / a0
        } else {
            1.0
        };
        self.b0 = ((1.0 + cos_w) * 0.5) * inv_a0;
        self.b1 = -(1.0 + cos_w) * inv_a0;
        self.b2 = ((1.0 + cos_w) * 0.5) * inv_a0;
        self.a1 = (-2.0 * cos_w) * inv_a0;
        self.a2 = (1.0 - alpha) * inv_a0;
    }

    fn process(&mut self, input: f64) -> f64 {
        let output = self.b0 * input + self.z1;
        self.z1 = flush_denormal(self.b1 * input - self.a1 * output + self.z2);
        self.z2 = flush_denormal(self.b2 * input - self.a2 * output);
        flush_denormal(output)
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }
}

#[derive(Debug, Clone, Copy)]
struct RmsDetector {
    coeff: f64,
    mean_square: f64,
}

impl RmsDetector {
    fn new(sample_rate_hz: f64, window_ms: f64) -> Self {
        Self {
            coeff: tau_ms_to_coeff(window_ms, sample_rate_hz),
            mean_square: 0.0,
        }
    }

    fn set_window(&mut self, sample_rate_hz: f64, window_ms: f64) {
        self.coeff = tau_ms_to_coeff(window_ms, sample_rate_hz);
    }

    fn process_square(&mut self, input_sq: f64) -> f64 {
        let safe_sq = if input_sq.is_finite() && input_sq > 0.0 {
            input_sq
        } else {
            0.0
        };
        self.mean_square =
            flush_denormal(self.coeff * self.mean_square + (1.0 - self.coeff) * safe_sq);
        self.mean_square
    }

    fn reset(&mut self) {
        self.mean_square = 0.0;
    }
}

#[derive(Debug, Clone, Copy)]
struct OptoEnvelopeState {
    fast_gr_db: f64,
    slow_gr_db: f64,
    memory_charge: f64,
    last_gr_db: f64,
    last_rms_db: f64,
    last_gain_linear: f64,
}

impl OptoEnvelopeState {
    fn new() -> Self {
        Self {
            fast_gr_db: 0.0,
            slow_gr_db: 0.0,
            memory_charge: 0.0,
            last_gr_db: 0.0,
            last_rms_db: MIN_LEVEL_FLOOR_DB,
            last_gain_linear: 1.0,
        }
    }

    fn reset(&mut self) {
        self.fast_gr_db = 0.0;
        self.slow_gr_db = 0.0;
        self.memory_charge = 0.0;
        self.last_gr_db = 0.0;
        self.last_rms_db = MIN_LEVEL_FLOOR_DB;
        self.last_gain_linear = 1.0;
    }
}

#[derive(Debug, Clone, Copy)]
struct DerivedCoefficients {
    attack_coeff: f64,
    fast_release_coeff: f64,
    slow_release_coeff: f64,
    memory_charge_coeff: f64,
    memory_decay_coeff: f64,
    makeup_linear: f64,
    threshold_db: f64,
    ratio: f64,
    knee_width_db: f64,
    memory_blend: f64,
    memory_ref_gr_db: f64,
    stereo_link_amount: f64,
    mix: f64,
}

impl DerivedCoefficients {
    fn from_config(config: &OptoCompressorConfig) -> Self {
        let sr = config.sample_rate_hz as f64;
        Self {
            attack_coeff: tau_ms_to_coeff(config.attack_ms as f64, sr),
            fast_release_coeff: tau_ms_to_coeff(config.fast_release_ms as f64, sr),
            slow_release_coeff: tau_ms_to_coeff(config.slow_release_ms as f64, sr),
            memory_charge_coeff: tau_ms_to_coeff(config.memory_charge_ms as f64, sr),
            memory_decay_coeff: tau_ms_to_coeff(config.memory_decay_ms as f64, sr),
            makeup_linear: db_to_linear(config.makeup_gain_db as f64),
            threshold_db: config.threshold_db as f64,
            ratio: config.ratio as f64,
            knee_width_db: config.knee_width_db as f64,
            memory_blend: config.memory_blend as f64,
            memory_ref_gr_db: config.memory_ref_gr_db as f64,
            stereo_link_amount: config.stereo_link_amount as f64,
            mix: config.mix as f64,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct SoftKneeFeedforwardRmsOptoCompressor {
    config: OptoCompressorConfig,
    coeffs: DerivedCoefficients,
    sc_hpf_left: SidechainHighPass,
    sc_hpf_right: SidechainHighPass,
    rms_left: RmsDetector,
    rms_right: RmsDetector,
    env_left: OptoEnvelopeState,
    env_right: OptoEnvelopeState,
}

impl SoftKneeFeedforwardRmsOptoCompressor {
    pub fn new(config: OptoCompressorConfig) -> Result<Self, OptoCompressorError> {
        config.validate()?;
        let sr = config.sample_rate_hz as f64;
        let sc_hz = config.sidechain_hpf_hz as f64;
        let rms_ms = config.rms_window_ms as f64;
        Ok(Self {
            coeffs: DerivedCoefficients::from_config(&config),
            sc_hpf_left: SidechainHighPass::new(sr, sc_hz),
            sc_hpf_right: SidechainHighPass::new(sr, sc_hz),
            rms_left: RmsDetector::new(sr, rms_ms),
            rms_right: RmsDetector::new(sr, rms_ms),
            env_left: OptoEnvelopeState::new(),
            env_right: OptoEnvelopeState::new(),
            config,
        })
    }

    pub fn config(&self) -> &OptoCompressorConfig {
        &self.config
    }

    pub fn set_config(&mut self, config: OptoCompressorConfig) -> Result<(), OptoCompressorError> {
        config.validate()?;
        let sr = config.sample_rate_hz as f64;
        let sc_hz = config.sidechain_hpf_hz as f64;
        let rms_ms = config.rms_window_ms as f64;
        self.sc_hpf_left.update(sr, sc_hz);
        self.sc_hpf_right.update(sr, sc_hz);
        self.rms_left.set_window(sr, rms_ms);
        self.rms_right.set_window(sr, rms_ms);
        self.coeffs = DerivedCoefficients::from_config(&config);
        self.config = config;
        Ok(())
    }

    pub fn reset(&mut self) {
        self.sc_hpf_left.reset();
        self.sc_hpf_right.reset();
        self.rms_left.reset();
        self.rms_right.reset();
        self.env_left.reset();
        self.env_right.reset();
    }

    pub fn telemetry(&self) -> OptoTelemetry {
        OptoTelemetry {
            rms_level_db_left: self.env_left.last_rms_db as f32,
            rms_level_db_right: self.env_right.last_rms_db as f32,
            gain_reduction_db_left: self.env_left.last_gr_db as f32,
            gain_reduction_db_right: self.env_right.last_gr_db as f32,
            memory_charge_left: self.env_left.memory_charge as f32,
            memory_charge_right: self.env_right.memory_charge as f32,
            output_gain_linear_left: self.env_left.last_gain_linear as f32,
            output_gain_linear_right: self.env_right.last_gain_linear as f32,
        }
    }

    pub fn process_sample(&mut self, input: f32) -> f32 {
        let dry = sanitize_sample(input);
        if self.config.bypass {
            return dry;
        }
        let sc = if self.config.sidechain_hpf_enabled {
            self.sc_hpf_left.process(dry as f64)
        } else {
            dry as f64
        };
        let ms = self.rms_left.process_square(sc * sc);
        let rms_db = mean_square_to_db(ms);
        let gain_linear = self.update_envelope_left(rms_db);
        let wet = (dry as f64) * gain_linear;
        let out = (dry as f64) * (1.0 - self.coeffs.mix) + wet * self.coeffs.mix;
        sanitize_sample(out as f32)
    }

    pub fn process_stereo(&mut self, left: f32, right: f32) -> (f32, f32) {
        let dry_l = sanitize_sample(left);
        let dry_r = sanitize_sample(right);
        if self.config.bypass {
            return (dry_l, dry_r);
        }

        let sc_l = if self.config.sidechain_hpf_enabled {
            self.sc_hpf_left.process(dry_l as f64)
        } else {
            dry_l as f64
        };
        let sc_r = if self.config.sidechain_hpf_enabled {
            self.sc_hpf_right.process(dry_r as f64)
        } else {
            dry_r as f64
        };

        let (det_sq_l, det_sq_r) = self.link_sidechain_squares(sc_l * sc_l, sc_r * sc_r);
        let ms_l = self.rms_left.process_square(det_sq_l);
        let ms_r = self.rms_right.process_square(det_sq_r);
        let rms_db_l = mean_square_to_db(ms_l);
        let rms_db_r = mean_square_to_db(ms_r);

        let (gain_l, gain_r) = self.update_stereo_envelopes(rms_db_l, rms_db_r);
        let wet_l = (dry_l as f64) * gain_l;
        let wet_r = (dry_r as f64) * gain_r;
        let mix = self.coeffs.mix;
        let inv_mix = 1.0 - mix;
        let out_l = (dry_l as f64) * inv_mix + wet_l * mix;
        let out_r = (dry_r as f64) * inv_mix + wet_r * mix;
        (sanitize_sample(out_l as f32), sanitize_sample(out_r as f32))
    }

    pub fn process_block_stereo(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), OptoCompressorError> {
        if left.len() != right.len() {
            return Err(OptoCompressorError::InvalidBlockLength {
                left: left.len(),
                right: right.len(),
            });
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (out_l, out_r) = self.process_stereo(*l, *r);
            *l = out_l;
            *r = out_r;
        }
        Ok(())
    }

    pub fn static_gain_reduction_db(&self, input_rms_db: f32) -> f32 {
        compute_soft_knee_gr_db(
            input_rms_db as f64,
            self.coeffs.threshold_db,
            self.coeffs.ratio,
            self.coeffs.knee_width_db,
        ) as f32
    }

    fn link_sidechain_squares(&self, sq_l: f64, sq_r: f64) -> (f64, f64) {
        match self.config.stereo_link_mode {
            StereoLinkMode::DualMono => (sq_l, sq_r),
            StereoLinkMode::Max => {
                let m = max_f64(sq_l, sq_r);
                (m, m)
            }
            StereoLinkMode::Average => {
                let avg = 0.5 * (sq_l + sq_r);
                (avg, avg)
            }
            StereoLinkMode::Linked => {
                let common = max_f64(sq_l, sq_r);
                let amt = self.coeffs.stereo_link_amount;
                let inv = 1.0 - amt;
                (sq_l * inv + common * amt, sq_r * inv + common * amt)
            }
        }
    }

    fn update_envelope_left(&mut self, rms_db: f64) -> f64 {
        let target_gr_db = compute_soft_knee_gr_db(
            rms_db,
            self.coeffs.threshold_db,
            self.coeffs.ratio,
            self.coeffs.knee_width_db,
        );
        update_opto_state(&mut self.env_left, rms_db, target_gr_db, &self.coeffs)
    }

    fn update_stereo_envelopes(&mut self, rms_db_l: f64, rms_db_r: f64) -> (f64, f64) {
        let target_l = compute_soft_knee_gr_db(
            rms_db_l,
            self.coeffs.threshold_db,
            self.coeffs.ratio,
            self.coeffs.knee_width_db,
        );
        let target_r = compute_soft_knee_gr_db(
            rms_db_r,
            self.coeffs.threshold_db,
            self.coeffs.ratio,
            self.coeffs.knee_width_db,
        );
        let (eff_l, eff_r) = match self.config.stereo_link_mode {
            StereoLinkMode::DualMono => (target_l, target_r),
            StereoLinkMode::Max => {
                let m = max_f64(target_l, target_r);
                (m, m)
            }
            StereoLinkMode::Average => {
                let avg = 0.5 * (target_l + target_r);
                (avg, avg)
            }
            StereoLinkMode::Linked => {
                let common = max_f64(target_l, target_r);
                let amt = self.coeffs.stereo_link_amount;
                let inv = 1.0 - amt;
                (target_l * inv + common * amt, target_r * inv + common * amt)
            }
        };
        let gain_l = update_opto_state(&mut self.env_left, rms_db_l, eff_l, &self.coeffs);
        let gain_r = update_opto_state(&mut self.env_right, rms_db_r, eff_r, &self.coeffs);
        (gain_l, gain_r)
    }
}

fn update_opto_state(
    state: &mut OptoEnvelopeState,
    rms_db: f64,
    target_gr_db: f64,
    coeffs: &DerivedCoefficients,
) -> f64 {
    let target = max_f64(target_gr_db, 0.0);

    let normalized_gr = clamp_f64(target / coeffs.memory_ref_gr_db, 0.0, 1.0);
    if normalized_gr > state.memory_charge {
        state.memory_charge = flush_denormal(
            coeffs.memory_charge_coeff * state.memory_charge
                + (1.0 - coeffs.memory_charge_coeff) * normalized_gr,
        );
    } else {
        state.memory_charge = flush_denormal(
            coeffs.memory_decay_coeff * state.memory_charge
                + (1.0 - coeffs.memory_decay_coeff) * normalized_gr,
        );
    }
    state.memory_charge = clamp_f64(state.memory_charge, 0.0, 1.0);

    if target > state.fast_gr_db {
        state.fast_gr_db = flush_denormal(
            coeffs.attack_coeff * state.fast_gr_db + (1.0 - coeffs.attack_coeff) * target,
        );
    } else {
        state.fast_gr_db = flush_denormal(
            coeffs.fast_release_coeff * state.fast_gr_db
                + (1.0 - coeffs.fast_release_coeff) * target,
        );
    }

    if target > state.slow_gr_db {
        state.slow_gr_db = flush_denormal(
            coeffs.attack_coeff * state.slow_gr_db + (1.0 - coeffs.attack_coeff) * target,
        );
    } else {
        let memory_stretch = 0.5 + 0.5 * state.memory_charge;
        let dyn_slow_coeff = clamp_f64(
            1.0 - (1.0 - coeffs.slow_release_coeff) * (1.0 - 0.65 * memory_stretch),
            0.0,
            0.999_999,
        );
        state.slow_gr_db =
            flush_denormal(dyn_slow_coeff * state.slow_gr_db + (1.0 - dyn_slow_coeff) * target);
    }

    let slow_weight = clamp_f64(
        coeffs.memory_blend * (0.25 + 0.75 * state.memory_charge),
        0.0,
        1.0,
    );
    let combined_gr_db =
        flush_denormal((1.0 - slow_weight) * state.fast_gr_db + slow_weight * state.slow_gr_db);
    let gain_linear = db_to_linear(-combined_gr_db) * coeffs.makeup_linear;

    state.last_rms_db = rms_db;
    state.last_gr_db = combined_gr_db;
    state.last_gain_linear = gain_linear;
    gain_linear
}

fn compute_soft_knee_gr_db(
    input_db: f64,
    threshold_db: f64,
    ratio: f64,
    knee_width_db: f64,
) -> f64 {
    if !input_db.is_finite() || ratio <= 1.0 {
        return 0.0;
    }
    let overshoot = input_db - threshold_db;
    let slope_factor = 1.0 - 1.0 / ratio;
    if knee_width_db <= EPSILON_F64 {
        if overshoot > 0.0 {
            overshoot * slope_factor
        } else {
            0.0
        }
    } else {
        let half_knee = 0.5 * knee_width_db;
        if overshoot <= -half_knee {
            0.0
        } else if overshoot >= half_knee {
            overshoot * slope_factor
        } else {
            let x = overshoot + half_knee;
            (x * x * slope_factor) / (2.0 * knee_width_db)
        }
    }
}

fn mean_square_to_db(mean_square: f64) -> f64 {
    if !mean_square.is_finite() || mean_square <= MIN_LINEAR_FLOOR * MIN_LINEAR_FLOOR {
        return MIN_LEVEL_FLOOR_DB;
    }
    let rms = sqrt_f64(mean_square);
    let db = linear_to_db(rms);
    clamp_f64(db, MIN_LEVEL_FLOOR_DB, 24.0)
}

fn tau_ms_to_coeff(tau_ms: f64, sample_rate_hz: f64) -> f64 {
    let tau_sec = max_f64(tau_ms, 0.01) * 0.001;
    let sr = max_f64(sample_rate_hz, MIN_SAMPLE_RATE_HZ as f64);
    clamp_f64(exp_f64(-1.0 / (tau_sec * sr)), 0.0, 0.999_999)
}

fn db_to_linear(db: f64) -> f64 {
    if !db.is_finite() {
        return 1.0;
    }
    exp_f64(clamp_f64(db * LN_10_DIV_20, EXP_MIN_ARG, EXP_MAX_ARG))
}

fn linear_to_db(linear: f64) -> f64 {
    if !linear.is_finite() || linear <= MIN_LINEAR_FLOOR {
        return MIN_LEVEL_FLOOR_DB;
    }
    ln_f64(linear) * INV_LN_10_MUL_20
}

fn sanitize_sample(sample: f32) -> f32 {
    if sample.is_finite() {
        if (sample as f64).abs() < DENORMAL_THRESHOLD {
            0.0
        } else {
            sample
        }
    } else {
        0.0
    }
}

fn flush_denormal(value: f64) -> f64 {
    if !value.is_finite() || value.abs() < DENORMAL_THRESHOLD {
        0.0
    } else {
        value
    }
}

fn clamp_f64(value: f64, min_val: f64, max_val: f64) -> f64 {
    if value < min_val {
        min_val
    } else if value > max_val {
        max_val
    } else {
        value
    }
}

fn max_f64(a: f64, b: f64) -> f64 {
    if a >= b { a } else { b }
}

fn sqrt_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let mut y = f64::from_bits((x.to_bits() >> 1) + (0x3ff0_0000_0000_0000 >> 1));
    let mut i = 0;
    while i < 6 {
        y = 0.5 * (y + x / y);
        i += 1;
    }
    y
}

fn ln_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return MIN_LEVEL_FLOOR_DB * LN_10_DIV_20;
    }
    let bits = x.to_bits();
    let exp_raw = ((bits >> 52) & 0x7ff) as i64;
    let mut k = exp_raw - 1023;
    let mut m = f64::from_bits((bits & 0x000f_ffff_ffff_ffff) | 0x3ff0_0000_0000_0000);
    if m > SQRT2 {
        m *= 0.5;
        k += 1;
    } else if m < HALF_SQRT2 {
        m *= 2.0;
        k -= 1;
    }
    let u = (m - 1.0) / (m + 1.0);
    let u2 = u * u;
    let mut term = u;
    let mut sum = u;
    let mut n = 3.0;
    let mut i = 0;
    while i < 8 {
        term *= u2;
        sum += term / n;
        n += 2.0;
        i += 1;
    }
    2.0 * sum + (k as f64) * LN_2
}

fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return if x > 0.0 { f64::MAX } else { 0.0 };
    }
    let xc = clamp_f64(x, EXP_MIN_ARG, EXP_MAX_ARG);
    let kf = (xc / LN_2 + if xc >= 0.0 { 0.5 } else { -0.5 }) as i64;
    let r = xc - (kf as f64) * LN_2;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut i = 1;
    while i <= 14 {
        term *= r / (i as f64);
        sum += term;
        i += 1;
    }
    let mut k = kf;
    let mut scale = 1.0;
    while k > 100 {
        scale *= f64::from_bits(((100 + 1023) as u64) << 52);
        k -= 100;
    }
    while k < -100 {
        scale *= f64::from_bits(((-100 + 1023) as u64) << 52);
        k += 100;
    }
    let rem_pow2 = f64::from_bits(((k + 1023) as u64) << 52);
    sum * scale * rem_pow2
}

fn sin_f64(x: f64) -> f64 {
    let mut r = x;
    if r.abs() > TAU {
        let cycles = (r / TAU) as i64;
        r -= (cycles as f64) * TAU;
    }
    while r > PI {
        r -= TAU;
    }
    while r < -PI {
        r += TAU;
    }
    let mut sign = 1.0;
    if r > FRAC_PI_2 {
        r = PI - r;
    } else if r < -FRAC_PI_2 {
        r = -PI - r;
    }
    if r < 0.0 {
        r = -r;
        sign = -1.0;
    }
    let r2 = r * r;
    let mut term = r;
    let mut sum = r;
    let mut i = 1;
    while i <= 7 {
        let denom = ((2 * i) * (2 * i + 1)) as f64;
        term *= -r2 / denom;
        sum += term;
        i += 1;
    }
    sign * sum
}

fn cos_f64(x: f64) -> f64 {
    sin_f64(x + FRAC_PI_2)
}

#[cfg(test)]
mod tests;

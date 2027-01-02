#![cfg_attr(not(test), no_std)]

use core::error::Error;
use core::fmt;

const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_ATTACK_MS: f64 = 0.01;
const MAX_ATTACK_MS: f64 = 500.0;
const MIN_RELEASE_MS: f64 = 1.0;
const MAX_RELEASE_MS: f64 = 10_000.0;
const MIN_HOLD_MS: f64 = 0.0;
const MAX_HOLD_MS: f64 = 2_000.0;
const MIN_RMS_WINDOW_MS: f64 = 0.5;
const MAX_RMS_WINDOW_MS: f64 = 1_000.0;
const MIN_DENORMAL_THRESHOLD: f64 = 1.0e-30;
const MAX_DENORMAL_THRESHOLD: f64 = 1.0e-6;
const DEFAULT_DENORMAL_THRESHOLD: f64 = 1.0e-18;
const DEFAULT_FLOOR_DB: f64 = -120.0;
const LN_2: f64 = core::f64::consts::LN_2;
const LN_10: f64 = core::f64::consts::LN_10;
const INV_LN_2: f64 = core::f64::consts::LOG2_E;
const MIN_LINEAR_FOR_DB: f64 = 1.0e-12;
const MAX_DUAL_BLEND: f64 = 1.0;
const MIN_DUAL_BLEND: f64 = 0.0;
const MIN_CREST_SPAN_DB: f64 = 1.0;
const MAX_CREST_SPAN_DB: f64 = 40.0;
const MIN_PROGRAM_WEIGHT: f64 = 0.0;
const MAX_PROGRAM_WEIGHT: f64 = 1.0;
const DEFAULT_DUAL_SPLIT_RATIO: f64 = 0.35;
const DEFAULT_THRESHOLD_DB: f64 = -18.0;
const DEFAULT_RATIO: f64 = 4.0;
const DEFAULT_KNEE_DB: f64 = 6.0;
const MAX_RATIO: f64 = 100.0;
const MAX_KNEE_DB: f64 = 36.0;

#[inline]
fn abs_f64(value: f64) -> f64 {
    if value < 0.0 { -value } else { value }
}

#[inline]
fn max_f64(a: f64, b: f64) -> f64 {
    if a >= b { a } else { b }
}

#[inline]
fn clamp_f64(value: f64, lo: f64, hi: f64) -> f64 {
    if value < lo {
        lo
    } else if value > hi {
        hi
    } else {
        value
    }
}

#[inline]
fn round_to_u32(value: f64) -> u32 {
    if !value.is_finite() || value <= 0.0 {
        return 0;
    }
    let max_val = u32::MAX as f64;
    if value >= max_val {
        return u32::MAX;
    }
    (value + 0.5) as u32
}

#[inline]
fn sqrt_f64(value: f64) -> f64 {
    if value <= 0.0 || !value.is_finite() {
        return 0.0;
    }
    let bits = value.to_bits();
    let shifted = (bits >> 1) + 0x1ff8_0000_0000_0000;
    let mut estimate = f64::from_bits(shifted);
    if !estimate.is_finite() || estimate <= 0.0 {
        estimate = value;
    }
    let mut index = 0usize;
    while index < 6 {
        estimate = 0.5 * (estimate + value / estimate);
        index += 1;
    }
    estimate
}

fn exp_f64(value: f64) -> f64 {
    if value.is_nan() {
        return 0.0;
    }
    if value > 709.0 {
        return f64::from_bits(0x7fe0_0000_0000_0000);
    }
    if value < -745.0 {
        return 0.0;
    }
    let scaled = value * INV_LN_2;
    let mut k_i = scaled as i64;
    if (k_i as f64) > scaled {
        k_i -= 1;
    }
    let k_f = k_i as f64;
    let r = value - k_f * LN_2;
    let r2 = r * r;
    let r3 = r2 * r;
    let r4 = r3 * r;
    let r5 = r4 * r;
    let r6 = r5 * r;
    let r7 = r6 * r;
    let r8 = r7 * r;
    let poly = 1.0
        + r
        + r2 * 0.5
        + r3 * (1.0 / 6.0)
        + r4 * (1.0 / 24.0)
        + r5 * (1.0 / 120.0)
        + r6 * (1.0 / 720.0)
        + r7 * (1.0 / 5040.0)
        + r8 * (1.0 / 40_320.0);
    let biased = k_i + 1023;
    if biased <= 0 {
        let shift = 1 - biased;
        if shift >= 53 {
            return 0.0;
        }
        let scale = f64::from_bits(1u64 << 0);
        let mut factor = 1.0;
        let mut step = 0i64;
        while step < -k_i {
            factor *= 0.5;
            step += 1;
            if factor == 0.0 {
                return scale * 0.0;
            }
        }
        return poly * factor;
    }
    if biased >= 2047 {
        return f64::from_bits(0x7fe0_0000_0000_0000);
    }
    let scale = f64::from_bits((biased as u64) << 52);
    poly * scale
}

fn ln_f64(value: f64) -> f64 {
    if value <= 0.0 || !value.is_finite() {
        return -1000.0;
    }
    let mut x = value;
    let mut exp_adjust: i64 = 0;
    let bits = x.to_bits();
    let raw_exp = ((bits >> 52) & 0x7ff) as i64;
    if raw_exp == 0 {
        x *= 18_014_398_509_481_984.0;
        exp_adjust -= 54;
    }
    let norm_bits = x.to_bits();
    let norm_exp = ((norm_bits >> 52) & 0x7ff) as i64 - 1023;
    exp_adjust += norm_exp;
    let mantissa = f64::from_bits((norm_bits & 0x000f_ffff_ffff_ffff) | 0x3ff0_0000_0000_0000);
    let mut m = mantissa;
    let mut k = exp_adjust;
    if m > core::f64::consts::SQRT_2 {
        m *= 0.5;
        k += 1;
    }
    let t = (m - 1.0) / (m + 1.0);
    let t2 = t * t;
    let mut term = t;
    let mut sum = 0.0;
    let mut n = 1usize;
    while n <= 17 {
        sum += term / (n as f64);
        term *= t2;
        n += 2;
    }
    2.0 * sum + (k as f64) * LN_2
}

#[inline]
fn log10_f64(value: f64) -> f64 {
    ln_f64(value) / LN_10
}

#[inline]
fn pow10_f64(value: f64) -> f64 {
    exp_f64(value * LN_10)
}

#[inline]
pub fn linear_to_db(linear: f64) -> f64 {
    let safe = abs_f64(linear);
    if !safe.is_finite() || safe <= MIN_LINEAR_FOR_DB {
        return DEFAULT_FLOOR_DB;
    }
    max_f64(20.0 * log10_f64(safe), DEFAULT_FLOOR_DB)
}

#[inline]
pub fn db_to_linear(db: f64) -> f64 {
    if !db.is_finite() {
        return 0.0;
    }
    if db <= DEFAULT_FLOOR_DB {
        return 0.0;
    }
    pow10_f64(db / 20.0)
}

#[inline]
pub fn time_constant_ms_to_coeff(time_ms: f64, sample_rate_hz: f64) -> f64 {
    if !time_ms.is_finite()
        || time_ms <= 0.0
        || !sample_rate_hz.is_finite()
        || sample_rate_hz <= 0.0
    {
        return 0.0;
    }
    let tau_samples = (time_ms * 0.001) * sample_rate_hz;
    clamp_f64(exp_f64(-1.0 / tau_samples), 0.0, 0.999_999_9)
}

#[inline]
pub fn settling_time_ms_to_coeff(time_ms: f64, sample_rate_hz: f64) -> f64 {
    if !time_ms.is_finite()
        || time_ms <= 0.0
        || !sample_rate_hz.is_finite()
        || sample_rate_hz <= 0.0
    {
        return 0.0;
    }
    let tau_samples = (time_ms * 0.001) * sample_rate_hz;
    clamp_f64(exp_f64(-LN_10 / tau_samples), 0.0, 0.999_999_9)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BallisticsError {
    InvalidSampleRate,
    InvalidAttackMs,
    InvalidFastReleaseMs,
    InvalidSlowReleaseMs,
    ReleaseOrderMismatch,
    InvalidHoldMs,
    InvalidRmsWindowMs,
    InvalidBlendRatio,
    InvalidProgramWeight,
    InvalidCrestSpanDb,
    InvalidDenormalThreshold,
    InvalidThresholdDb,
    InvalidRatio,
    InvalidKneeDb,
    NonFiniteInputDetected,
    StereoBufferLengthMismatch,
}

impl fmt::Display for BallisticsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::InvalidSampleRate => "采样率无效，必须在 8000 Hz 至 384000 Hz 之间。",
            Self::InvalidAttackMs => "起音时间无效，必须在 0.01 ms 至 500 ms 之间。",
            Self::InvalidFastReleaseMs => "快释放时间无效，必须在 1 ms 至 10000 ms 之间。",
            Self::InvalidSlowReleaseMs => "慢释放时间无效，必须在 1 ms 至 10000 ms 之间。",
            Self::ReleaseOrderMismatch => "慢释放时间必须大于或等于快释放时间。",
            Self::InvalidHoldMs => "保持时间无效，必须在 0 ms 至 2000 ms 之间。",
            Self::InvalidRmsWindowMs => "均方根检测窗口无效，必须在 0.5 ms 至 1000 ms 之间。",
            Self::InvalidBlendRatio => "双释放混合权重无效，必须在 0.0 至 1.0 之间。",
            Self::InvalidProgramWeight => "程序自适应波峰因子权重无效，必须在 0.0 至 1.0 之间。",
            Self::InvalidCrestSpanDb => "波峰因子映射跨度无效，必须在 1 dB 至 40 dB 之间。",
            Self::InvalidDenormalThreshold => "反非规格化截断阈值无效，必须在 1e-30 至 1e-6 之间。",
            Self::InvalidThresholdDb => "压缩门限值必须为有限数值且不低于 -120 dB。",
            Self::InvalidRatio => "压缩比率无效，必须在 1.0 至 100.0 之间。",
            Self::InvalidKneeDb => "软拐点宽度无效，必须在 0.0 dB 至 36.0 dB 之间。",
            Self::NonFiniteInputDetected => "严格模式下检测到非有限输入采样值（NaN 或 Inf）。",
            Self::StereoBufferLengthMismatch => "立体声左右声道输入缓冲长度不一致。",
        };
        f.write_str(message)
    }
}

impl Error for BallisticsError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DetectionMode {
    Peak,
    AbsoluteMean,
    RootMeanSquare,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StereoLinkMode {
    MaxPeak,
    SumMean,
    RmsEnergy,
    LeftOnly,
    RightOnly,
    Independent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReleaseTopology {
    DecoupledParallel,
    CascadedDualStage,
    ProgramAdaptiveCrest,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NonFinitePolicy {
    SanitizeToZero,
    RejectWithError,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BallisticsPreset {
    VocalOpto,
    DrumBusTransient,
    MasterGlue,
    BroadcastPeak,
    BassLeveler,
    FastSidechain,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BallisticsConfig {
    sample_rate_hz: f64,
    attack_ms: f64,
    fast_release_ms: f64,
    slow_release_ms: f64,
    hold_ms: f64,
    rms_window_ms: f64,
    fast_branch_weight: f64,
    program_crest_weight: f64,
    crest_span_db: f64,
    denormal_threshold: f64,
    detection_mode: DetectionMode,
    stereo_link_mode: StereoLinkMode,
    release_topology: ReleaseTopology,
    non_finite_policy: NonFinitePolicy,
    use_settling_coeff: bool,
}

impl Default for BallisticsConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            attack_ms: 5.0,
            fast_release_ms: 35.0,
            slow_release_ms: 320.0,
            hold_ms: 4.0,
            rms_window_ms: 15.0,
            fast_branch_weight: DEFAULT_DUAL_SPLIT_RATIO,
            program_crest_weight: 0.45,
            crest_span_db: 12.0,
            denormal_threshold: DEFAULT_DENORMAL_THRESHOLD,
            detection_mode: DetectionMode::RootMeanSquare,
            stereo_link_mode: StereoLinkMode::MaxPeak,
            release_topology: ReleaseTopology::ProgramAdaptiveCrest,
            non_finite_policy: NonFinitePolicy::SanitizeToZero,
            use_settling_coeff: false,
        }
    }
}

impl BallisticsConfig {
    pub fn from_preset(
        preset: BallisticsPreset,
        sample_rate_hz: f64,
    ) -> Result<Self, BallisticsError> {
        let cfg = match preset {
            BallisticsPreset::VocalOpto => Self {
                sample_rate_hz,
                attack_ms: 10.0,
                fast_release_ms: 55.0,
                slow_release_ms: 680.0,
                hold_ms: 6.0,
                rms_window_ms: 25.0,
                fast_branch_weight: 0.40,
                program_crest_weight: 0.60,
                crest_span_db: 14.0,
                denormal_threshold: DEFAULT_DENORMAL_THRESHOLD,
                detection_mode: DetectionMode::RootMeanSquare,
                stereo_link_mode: StereoLinkMode::MaxPeak,
                release_topology: ReleaseTopology::ProgramAdaptiveCrest,
                non_finite_policy: NonFinitePolicy::SanitizeToZero,
                use_settling_coeff: false,
            },
            BallisticsPreset::DrumBusTransient => Self {
                sample_rate_hz,
                attack_ms: 0.8,
                fast_release_ms: 18.0,
                slow_release_ms: 180.0,
                hold_ms: 2.0,
                rms_window_ms: 5.0,
                fast_branch_weight: 0.65,
                program_crest_weight: 0.50,
                crest_span_db: 16.0,
                denormal_threshold: DEFAULT_DENORMAL_THRESHOLD,
                detection_mode: DetectionMode::Peak,
                stereo_link_mode: StereoLinkMode::MaxPeak,
                release_topology: ReleaseTopology::DecoupledParallel,
                non_finite_policy: NonFinitePolicy::SanitizeToZero,
                use_settling_coeff: false,
            },
            BallisticsPreset::MasterGlue => Self {
                sample_rate_hz,
                attack_ms: 15.0,
                fast_release_ms: 60.0,
                slow_release_ms: 520.0,
                hold_ms: 5.0,
                rms_window_ms: 30.0,
                fast_branch_weight: 0.35,
                program_crest_weight: 0.55,
                crest_span_db: 12.0,
                denormal_threshold: DEFAULT_DENORMAL_THRESHOLD,
                detection_mode: DetectionMode::RootMeanSquare,
                stereo_link_mode: StereoLinkMode::RmsEnergy,
                release_topology: ReleaseTopology::ProgramAdaptiveCrest,
                non_finite_policy: NonFinitePolicy::SanitizeToZero,
                use_settling_coeff: false,
            },
            BallisticsPreset::BroadcastPeak => Self {
                sample_rate_hz,
                attack_ms: 0.15,
                fast_release_ms: 25.0,
                slow_release_ms: 420.0,
                hold_ms: 12.0,
                rms_window_ms: 8.0,
                fast_branch_weight: 0.45,
                program_crest_weight: 0.30,
                crest_span_db: 10.0,
                denormal_threshold: DEFAULT_DENORMAL_THRESHOLD,
                detection_mode: DetectionMode::Peak,
                stereo_link_mode: StereoLinkMode::MaxPeak,
                release_topology: ReleaseTopology::CascadedDualStage,
                non_finite_policy: NonFinitePolicy::SanitizeToZero,
                use_settling_coeff: true,
            },
            BallisticsPreset::BassLeveler => Self {
                sample_rate_hz,
                attack_ms: 12.0,
                fast_release_ms: 45.0,
                slow_release_ms: 380.0,
                hold_ms: 8.0,
                rms_window_ms: 40.0,
                fast_branch_weight: 0.30,
                program_crest_weight: 0.40,
                crest_span_db: 10.0,
                denormal_threshold: DEFAULT_DENORMAL_THRESHOLD,
                detection_mode: DetectionMode::AbsoluteMean,
                stereo_link_mode: StereoLinkMode::SumMean,
                release_topology: ReleaseTopology::DecoupledParallel,
                non_finite_policy: NonFinitePolicy::SanitizeToZero,
                use_settling_coeff: false,
            },
            BallisticsPreset::FastSidechain => Self {
                sample_rate_hz,
                attack_ms: 0.25,
                fast_release_ms: 12.0,
                slow_release_ms: 140.0,
                hold_ms: 1.5,
                rms_window_ms: 3.0,
                fast_branch_weight: 0.70,
                program_crest_weight: 0.25,
                crest_span_db: 14.0,
                denormal_threshold: DEFAULT_DENORMAL_THRESHOLD,
                detection_mode: DetectionMode::Peak,
                stereo_link_mode: StereoLinkMode::MaxPeak,
                release_topology: ReleaseTopology::CascadedDualStage,
                non_finite_policy: NonFinitePolicy::SanitizeToZero,
                use_settling_coeff: true,
            },
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&self) -> Result<(), BallisticsError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(BallisticsError::InvalidSampleRate);
        }
        if !self.attack_ms.is_finite()
            || self.attack_ms < MIN_ATTACK_MS
            || self.attack_ms > MAX_ATTACK_MS
        {
            return Err(BallisticsError::InvalidAttackMs);
        }
        if !self.fast_release_ms.is_finite()
            || self.fast_release_ms < MIN_RELEASE_MS
            || self.fast_release_ms > MAX_RELEASE_MS
        {
            return Err(BallisticsError::InvalidFastReleaseMs);
        }
        if !self.slow_release_ms.is_finite()
            || self.slow_release_ms < MIN_RELEASE_MS
            || self.slow_release_ms > MAX_RELEASE_MS
        {
            return Err(BallisticsError::InvalidSlowReleaseMs);
        }
        if self.slow_release_ms < self.fast_release_ms {
            return Err(BallisticsError::ReleaseOrderMismatch);
        }
        if !self.hold_ms.is_finite() || self.hold_ms < MIN_HOLD_MS || self.hold_ms > MAX_HOLD_MS {
            return Err(BallisticsError::InvalidHoldMs);
        }
        if !self.rms_window_ms.is_finite()
            || self.rms_window_ms < MIN_RMS_WINDOW_MS
            || self.rms_window_ms > MAX_RMS_WINDOW_MS
        {
            return Err(BallisticsError::InvalidRmsWindowMs);
        }
        if !self.fast_branch_weight.is_finite()
            || self.fast_branch_weight < MIN_DUAL_BLEND
            || self.fast_branch_weight > MAX_DUAL_BLEND
        {
            return Err(BallisticsError::InvalidBlendRatio);
        }
        if !self.program_crest_weight.is_finite()
            || self.program_crest_weight < MIN_PROGRAM_WEIGHT
            || self.program_crest_weight > MAX_PROGRAM_WEIGHT
        {
            return Err(BallisticsError::InvalidProgramWeight);
        }
        if !self.crest_span_db.is_finite()
            || self.crest_span_db < MIN_CREST_SPAN_DB
            || self.crest_span_db > MAX_CREST_SPAN_DB
        {
            return Err(BallisticsError::InvalidCrestSpanDb);
        }
        if !self.denormal_threshold.is_finite()
            || self.denormal_threshold < MIN_DENORMAL_THRESHOLD
            || self.denormal_threshold > MAX_DENORMAL_THRESHOLD
        {
            return Err(BallisticsError::InvalidDenormalThreshold);
        }
        Ok(())
    }

    #[inline]
    pub fn sample_rate_hz(&self) -> f64 {
        self.sample_rate_hz
    }

    #[inline]
    pub fn attack_ms(&self) -> f64 {
        self.attack_ms
    }

    #[inline]
    pub fn fast_release_ms(&self) -> f64 {
        self.fast_release_ms
    }

    #[inline]
    pub fn slow_release_ms(&self) -> f64 {
        self.slow_release_ms
    }

    #[inline]
    pub fn hold_ms(&self) -> f64 {
        self.hold_ms
    }

    #[inline]
    pub fn rms_window_ms(&self) -> f64 {
        self.rms_window_ms
    }

    #[inline]
    pub fn fast_branch_weight(&self) -> f64 {
        self.fast_branch_weight
    }

    #[inline]
    pub fn program_crest_weight(&self) -> f64 {
        self.program_crest_weight
    }

    #[inline]
    pub fn crest_span_db(&self) -> f64 {
        self.crest_span_db
    }

    #[inline]
    pub fn denormal_threshold(&self) -> f64 {
        self.denormal_threshold
    }

    #[inline]
    pub fn detection_mode(&self) -> DetectionMode {
        self.detection_mode
    }

    #[inline]
    pub fn stereo_link_mode(&self) -> StereoLinkMode {
        self.stereo_link_mode
    }

    #[inline]
    pub fn release_topology(&self) -> ReleaseTopology {
        self.release_topology
    }

    #[inline]
    pub fn non_finite_policy(&self) -> NonFinitePolicy {
        self.non_finite_policy
    }

    #[inline]
    pub fn use_settling_coeff(&self) -> bool {
        self.use_settling_coeff
    }

    pub fn with_attack_ms(mut self, attack_ms: f64) -> Self {
        self.attack_ms = attack_ms;
        self
    }

    pub fn with_release_ms(mut self, fast_release_ms: f64, slow_release_ms: f64) -> Self {
        self.fast_release_ms = fast_release_ms;
        self.slow_release_ms = slow_release_ms;
        self
    }

    pub fn with_hold_ms(mut self, hold_ms: f64) -> Self {
        self.hold_ms = hold_ms;
        self
    }

    pub fn with_rms_window_ms(mut self, rms_window_ms: f64) -> Self {
        self.rms_window_ms = rms_window_ms;
        self
    }

    pub fn with_fast_branch_weight(mut self, weight: f64) -> Self {
        self.fast_branch_weight = weight;
        self
    }

    pub fn with_program_crest_weight(mut self, weight: f64) -> Self {
        self.program_crest_weight = weight;
        self
    }

    pub fn with_crest_span_db(mut self, span_db: f64) -> Self {
        self.crest_span_db = span_db;
        self
    }

    pub fn with_denormal_threshold(mut self, threshold: f64) -> Self {
        self.denormal_threshold = threshold;
        self
    }

    pub fn with_detection_mode(mut self, mode: DetectionMode) -> Self {
        self.detection_mode = mode;
        self
    }

    pub fn with_stereo_link_mode(mut self, mode: StereoLinkMode) -> Self {
        self.stereo_link_mode = mode;
        self
    }

    pub fn with_release_topology(mut self, topology: ReleaseTopology) -> Self {
        self.release_topology = topology;
        self
    }

    pub fn with_non_finite_policy(mut self, policy: NonFinitePolicy) -> Self {
        self.non_finite_policy = policy;
        self
    }

    pub fn with_use_settling_coeff(mut self, enabled: bool) -> Self {
        self.use_settling_coeff = enabled;
        self
    }

    pub fn hold_samples(&self) -> u32 {
        round_to_u32((self.hold_ms * 0.001) * self.sample_rate_hz)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BallisticsCoefficients {
    pub attack_coeff: f64,
    pub fast_release_coeff: f64,
    pub slow_release_coeff: f64,
    pub detector_coeff: f64,
    pub crest_smooth_coeff: f64,
    pub hold_samples: u32,
}

impl BallisticsCoefficients {
    pub fn from_config(config: &BallisticsConfig) -> Result<Self, BallisticsError> {
        config.validate()?;
        let sr = config.sample_rate_hz;
        let coeff_fn = if config.use_settling_coeff {
            settling_time_ms_to_coeff
        } else {
            time_constant_ms_to_coeff
        };
        Ok(Self {
            attack_coeff: coeff_fn(config.attack_ms, sr),
            fast_release_coeff: coeff_fn(config.fast_release_ms, sr),
            slow_release_coeff: coeff_fn(config.slow_release_ms, sr),
            detector_coeff: time_constant_ms_to_coeff(config.rms_window_ms, sr),
            crest_smooth_coeff: time_constant_ms_to_coeff(
                max_f64(config.rms_window_ms * 2.0, 20.0),
                sr,
            ),
            hold_samples: config.hold_samples(),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BallisticsTelemetry {
    pub envelope_linear: f64,
    pub envelope_db: f64,
    pub fast_branch_linear: f64,
    pub slow_branch_linear: f64,
    pub detector_level: f64,
    pub effective_fast_mix: f64,
    pub crest_factor_db: f64,
    pub hold_remaining_samples: u32,
    pub is_holding: bool,
    pub is_attacking: bool,
    pub denormal_flush_count: u64,
    pub non_finite_sanitized_count: u64,
    pub peak_latch_linear: f64,
    pub processed_samples: u64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct BallisticsChannelState {
    detector_mean_abs: f64,
    detector_mean_sq: f64,
    fast_env: f64,
    slow_env: f64,
    combined_env: f64,
    crest_peak_env: f64,
    crest_rms_sq: f64,
    peak_latch: f64,
    hold_counter: u32,
    last_effective_fast_mix: f64,
    last_crest_db: f64,
    last_detector_level: f64,
    last_attacking: bool,
    denormal_flush_count: u64,
    non_finite_sanitized_count: u64,
    processed_samples: u64,
}

impl Default for BallisticsChannelState {
    fn default() -> Self {
        Self {
            detector_mean_abs: 0.0,
            detector_mean_sq: 0.0,
            fast_env: 0.0,
            slow_env: 0.0,
            combined_env: 0.0,
            crest_peak_env: 0.0,
            crest_rms_sq: 0.0,
            peak_latch: 0.0,
            hold_counter: 0,
            last_effective_fast_mix: DEFAULT_DUAL_SPLIT_RATIO,
            last_crest_db: 0.0,
            last_detector_level: 0.0,
            last_attacking: false,
            denormal_flush_count: 0,
            non_finite_sanitized_count: 0,
            processed_samples: 0,
        }
    }
}

impl BallisticsChannelState {
    #[inline]
    fn reset(&mut self, default_fast_mix: f64) {
        *self = Self {
            last_effective_fast_mix: default_fast_mix,
            ..Self::default()
        };
    }

    #[inline]
    fn flush_value(&mut self, value: f64, threshold: f64) -> f64 {
        if !value.is_finite() {
            self.non_finite_sanitized_count = self.non_finite_sanitized_count.saturating_add(1);
            return 0.0;
        }
        if value != 0.0 && abs_f64(value) < threshold {
            self.denormal_flush_count = self.denormal_flush_count.saturating_add(1);
            return 0.0;
        }
        value
    }

    #[inline]
    fn sanitize_input(
        &mut self,
        sample: f64,
        policy: NonFinitePolicy,
    ) -> Result<f64, BallisticsError> {
        if !sample.is_finite() {
            self.non_finite_sanitized_count = self.non_finite_sanitized_count.saturating_add(1);
            return match policy {
                NonFinitePolicy::SanitizeToZero => Ok(0.0),
                NonFinitePolicy::RejectWithError => Err(BallisticsError::NonFiniteInputDetected),
            };
        }
        Ok(sample)
    }

    #[inline]
    fn detect_level(
        &mut self,
        abs_input: f64,
        config: &BallisticsConfig,
        coeffs: &BallisticsCoefficients,
    ) -> f64 {
        let thr = config.denormal_threshold;
        let sq = abs_input * abs_input;
        let det_c = coeffs.detector_coeff;

        self.detector_mean_abs = self.flush_value(
            det_c * self.detector_mean_abs + (1.0 - det_c) * abs_input,
            thr,
        );
        self.detector_mean_sq = self.flush_value(
            det_c * self.detector_mean_sq + (1.0 - det_c) * sq,
            thr * thr,
        );

        let cs = coeffs.crest_smooth_coeff;
        self.crest_rms_sq = self.flush_value(cs * self.crest_rms_sq + (1.0 - cs) * sq, thr * thr);
        if abs_input >= self.crest_peak_env {
            self.crest_peak_env = abs_input;
        } else {
            self.crest_peak_env =
                self.flush_value(cs * self.crest_peak_env + (1.0 - cs) * abs_input, thr);
        }

        let rms_ref = sqrt_f64(max_f64(self.crest_rms_sq, 0.0));
        let crest_db = if rms_ref > MIN_LINEAR_FOR_DB && self.crest_peak_env > rms_ref {
            clamp_f64(20.0 * log10_f64(self.crest_peak_env / rms_ref), 0.0, 48.0)
        } else {
            0.0
        };
        self.last_crest_db = crest_db;

        let level = match config.detection_mode {
            DetectionMode::Peak => abs_input,
            DetectionMode::AbsoluteMean => self.detector_mean_abs,
            DetectionMode::RootMeanSquare => sqrt_f64(max_f64(self.detector_mean_sq, 0.0)),
        };
        self.flush_value(level, thr)
    }

    #[inline]
    fn compute_effective_fast_mix(&self, config: &BallisticsConfig) -> f64 {
        match config.release_topology {
            ReleaseTopology::DecoupledParallel => config.fast_branch_weight,
            ReleaseTopology::CascadedDualStage => config.fast_branch_weight,
            ReleaseTopology::ProgramAdaptiveCrest => {
                let norm_crest = clamp_f64(self.last_crest_db / config.crest_span_db, 0.0, 1.0);
                let base = config.fast_branch_weight;
                let adaptive = base + config.program_crest_weight * (norm_crest - 0.5);
                clamp_f64(adaptive, 0.0, 1.0)
            }
        }
    }

    fn process_rectified(
        &mut self,
        abs_input: f64,
        config: &BallisticsConfig,
        coeffs: &BallisticsCoefficients,
    ) -> f64 {
        let thr = config.denormal_threshold;
        let det_level = self.detect_level(abs_input, config, coeffs);
        self.last_detector_level = det_level;

        if abs_input > self.peak_latch {
            self.peak_latch = abs_input;
        }

        let eff_fast_mix = self.compute_effective_fast_mix(config);
        self.last_effective_fast_mix = eff_fast_mix;

        let attacking = det_level > self.combined_env;
        self.last_attacking = attacking;

        if attacking {
            self.hold_counter = coeffs.hold_samples;
            let a = coeffs.attack_coeff;
            self.fast_env = self.flush_value(a * self.fast_env + (1.0 - a) * det_level, thr);
            self.slow_env = self.flush_value(a * self.slow_env + (1.0 - a) * det_level, thr);
            if det_level > self.fast_env {
                self.fast_env = self.flush_value(a * self.fast_env + (1.0 - a) * det_level, thr);
            }
            if self.fast_env > self.slow_env {
                self.slow_env = self.flush_value(max_f64(self.slow_env, self.fast_env), thr);
            }
            self.combined_env = match config.release_topology {
                ReleaseTopology::DecoupledParallel => {
                    eff_fast_mix * self.fast_env + (1.0 - eff_fast_mix) * self.slow_env
                }
                ReleaseTopology::CascadedDualStage => max_f64(self.fast_env, self.slow_env),
                ReleaseTopology::ProgramAdaptiveCrest => {
                    eff_fast_mix * self.fast_env + (1.0 - eff_fast_mix) * self.slow_env
                }
            };
        } else if self.hold_counter > 0 {
            self.hold_counter -= 1;
            self.fast_env = self.flush_value(self.fast_env, thr);
            self.slow_env = self.flush_value(self.slow_env, thr);
            self.combined_env = self.flush_value(self.combined_env, thr);
        } else {
            let rf = coeffs.fast_release_coeff;
            let rs = coeffs.slow_release_coeff;
            match config.release_topology {
                ReleaseTopology::DecoupledParallel | ReleaseTopology::ProgramAdaptiveCrest => {
                    self.fast_env =
                        self.flush_value(rf * self.fast_env + (1.0 - rf) * det_level, thr);
                    self.slow_env =
                        self.flush_value(rs * self.slow_env + (1.0 - rs) * det_level, thr);
                    self.combined_env =
                        eff_fast_mix * self.fast_env + (1.0 - eff_fast_mix) * self.slow_env;
                }
                ReleaseTopology::CascadedDualStage => {
                    let stage_one = rf * self.fast_env + (1.0 - rf) * det_level;
                    self.fast_env = self.flush_value(stage_one, thr);
                    let target = max_f64(det_level, self.fast_env);
                    self.slow_env = self.flush_value(rs * self.slow_env + (1.0 - rs) * target, thr);
                    self.combined_env =
                        eff_fast_mix * self.fast_env + (1.0 - eff_fast_mix) * self.slow_env;
                }
            }
        }

        self.combined_env = self.flush_value(self.combined_env, thr);
        self.processed_samples = self.processed_samples.saturating_add(1);
        self.combined_env
    }

    fn telemetry(&self) -> BallisticsTelemetry {
        BallisticsTelemetry {
            envelope_linear: self.combined_env,
            envelope_db: linear_to_db(self.combined_env),
            fast_branch_linear: self.fast_env,
            slow_branch_linear: self.slow_env,
            detector_level: self.last_detector_level,
            effective_fast_mix: self.last_effective_fast_mix,
            crest_factor_db: self.last_crest_db,
            hold_remaining_samples: self.hold_counter,
            is_holding: self.hold_counter > 0 && !self.last_attacking,
            is_attacking: self.last_attacking,
            denormal_flush_count: self.denormal_flush_count,
            non_finite_sanitized_count: self.non_finite_sanitized_count,
            peak_latch_linear: self.peak_latch,
            processed_samples: self.processed_samples,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DualReleaseEnvelopeFollower {
    config: BallisticsConfig,
    coeffs: BallisticsCoefficients,
    left: BallisticsChannelState,
    right: BallisticsChannelState,
}

impl DualReleaseEnvelopeFollower {
    pub fn new(config: BallisticsConfig) -> Result<Self, BallisticsError> {
        let coeffs = BallisticsCoefficients::from_config(&config)?;
        let default_mix = config.fast_branch_weight;
        Ok(Self {
            config,
            coeffs,
            left: BallisticsChannelState {
                last_effective_fast_mix: default_mix,
                ..BallisticsChannelState::default()
            },
            right: BallisticsChannelState {
                last_effective_fast_mix: default_mix,
                ..BallisticsChannelState::default()
            },
        })
    }

    pub fn from_preset(
        preset: BallisticsPreset,
        sample_rate_hz: f64,
    ) -> Result<Self, BallisticsError> {
        let config = BallisticsConfig::from_preset(preset, sample_rate_hz)?;
        Self::new(config)
    }

    pub fn config(&self) -> &BallisticsConfig {
        &self.config
    }

    pub fn coefficients(&self) -> &BallisticsCoefficients {
        &self.coeffs
    }

    pub fn update_config(&mut self, config: BallisticsConfig) -> Result<(), BallisticsError> {
        let coeffs = BallisticsCoefficients::from_config(&config)?;
        self.config = config;
        self.coeffs = coeffs;
        if self.left.hold_counter > coeffs.hold_samples {
            self.left.hold_counter = coeffs.hold_samples;
        }
        if self.right.hold_counter > coeffs.hold_samples {
            self.right.hold_counter = coeffs.hold_samples;
        }
        Ok(())
    }

    pub fn set_detection_mode(&mut self, mode: DetectionMode) {
        self.config.detection_mode = mode;
    }

    pub fn set_release_topology(&mut self, topology: ReleaseTopology) {
        self.config.release_topology = topology;
    }

    pub fn set_stereo_link_mode(&mut self, mode: StereoLinkMode) {
        self.config.stereo_link_mode = mode;
    }

    pub fn set_hold_ms(&mut self, hold_ms: f64) -> Result<(), BallisticsError> {
        if !hold_ms.is_finite() || hold_ms < MIN_HOLD_MS || hold_ms > MAX_HOLD_MS {
            return Err(BallisticsError::InvalidHoldMs);
        }
        self.config.hold_ms = hold_ms;
        self.coeffs.hold_samples = self.config.hold_samples();
        if self.left.hold_counter > self.coeffs.hold_samples {
            self.left.hold_counter = self.coeffs.hold_samples;
        }
        if self.right.hold_counter > self.coeffs.hold_samples {
            self.right.hold_counter = self.coeffs.hold_samples;
        }
        Ok(())
    }

    pub fn reset(&mut self) {
        let mix = self.config.fast_branch_weight;
        self.left.reset(mix);
        self.right.reset(mix);
    }

    pub fn clear_peak_latch(&mut self) {
        self.left.peak_latch = 0.0;
        self.right.peak_latch = 0.0;
    }

    pub fn process_mono_sample(&mut self, sample: f64) -> Result<f64, BallisticsError> {
        let clean = self
            .left
            .sanitize_input(sample, self.config.non_finite_policy)?;
        let env = self
            .left
            .process_rectified(abs_f64(clean), &self.config, &self.coeffs);
        Ok(env)
    }

    pub fn process_mono_sample_db(&mut self, sample: f64) -> Result<f64, BallisticsError> {
        let env = self.process_mono_sample(sample)?;
        Ok(linear_to_db(env))
    }

    pub fn process_stereo_frame(
        &mut self,
        left_sample: f64,
        right_sample: f64,
    ) -> Result<(f64, f64), BallisticsError> {
        let l_clean = self
            .left
            .sanitize_input(left_sample, self.config.non_finite_policy)?;
        let r_clean = self
            .right
            .sanitize_input(right_sample, self.config.non_finite_policy)?;
        let l_abs = abs_f64(l_clean);
        let r_abs = abs_f64(r_clean);

        if self.config.stereo_link_mode == StereoLinkMode::Independent {
            let l_env = self
                .left
                .process_rectified(l_abs, &self.config, &self.coeffs);
            let r_env = self
                .right
                .process_rectified(r_abs, &self.config, &self.coeffs);
            return Ok((l_env, r_env));
        }

        let linked = match self.config.stereo_link_mode {
            StereoLinkMode::MaxPeak => max_f64(l_abs, r_abs),
            StereoLinkMode::SumMean => 0.5 * (l_abs + r_abs),
            StereoLinkMode::RmsEnergy => sqrt_f64(0.5 * (l_abs * l_abs + r_abs * r_abs)),
            StereoLinkMode::LeftOnly => l_abs,
            StereoLinkMode::RightOnly => r_abs,
            StereoLinkMode::Independent => max_f64(l_abs, r_abs),
        };
        let env = self
            .left
            .process_rectified(linked, &self.config, &self.coeffs);
        self.right.fast_env = self.left.fast_env;
        self.right.slow_env = self.left.slow_env;
        self.right.combined_env = self.left.combined_env;
        self.right.hold_counter = self.left.hold_counter;
        self.right.last_effective_fast_mix = self.left.last_effective_fast_mix;
        self.right.last_crest_db = self.left.last_crest_db;
        self.right.last_detector_level = self.left.last_detector_level;
        self.right.last_attacking = self.left.last_attacking;
        self.right.peak_latch = self.left.peak_latch;
        self.right.processed_samples = self.left.processed_samples;
        Ok((env, env))
    }

    pub fn process_mono_block(
        &mut self,
        input: &[f64],
        output: &mut [f64],
    ) -> Result<usize, BallisticsError> {
        if input.len() != output.len() {
            return Err(BallisticsError::StereoBufferLengthMismatch);
        }
        let mut index = 0usize;
        while index < input.len() {
            output[index] = self.process_mono_sample(input[index])?;
            index += 1;
        }
        Ok(input.len())
    }

    pub fn process_stereo_block(
        &mut self,
        in_left: &[f64],
        in_right: &[f64],
        out_left: &mut [f64],
        out_right: &mut [f64],
    ) -> Result<usize, BallisticsError> {
        let len = in_left.len();
        if in_right.len() != len || out_left.len() != len || out_right.len() != len {
            return Err(BallisticsError::StereoBufferLengthMismatch);
        }
        let mut index = 0usize;
        while index < len {
            let (l_env, r_env) = self.process_stereo_frame(in_left[index], in_right[index])?;
            out_left[index] = l_env;
            out_right[index] = r_env;
            index += 1;
        }
        Ok(len)
    }

    pub fn telemetry_left(&self) -> BallisticsTelemetry {
        self.left.telemetry()
    }

    pub fn telemetry_right(&self) -> BallisticsTelemetry {
        self.right.telemetry()
    }

    pub fn telemetry_linked(&self) -> BallisticsTelemetry {
        self.left.telemetry()
    }

    pub fn total_denormal_flushes(&self) -> u64 {
        self.left
            .denormal_flush_count
            .saturating_add(self.right.denormal_flush_count)
    }

    pub fn total_non_finite_sanitized(&self) -> u64 {
        self.left
            .non_finite_sanitized_count
            .saturating_add(self.right.non_finite_sanitized_count)
    }

    pub fn fnv1a_state_fingerprint(&self) -> u64 {
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        let fields = [
            self.left.combined_env.to_bits(),
            self.left.fast_env.to_bits(),
            self.left.slow_env.to_bits(),
            self.right.combined_env.to_bits(),
            self.right.fast_env.to_bits(),
            self.right.slow_env.to_bits(),
            self.left.hold_counter as u64,
            self.right.hold_counter as u64,
            self.left.processed_samples,
            self.total_denormal_flushes(),
        ];
        let mut idx = 0usize;
        while idx < fields.len() {
            let bytes = fields[idx].to_le_bytes();
            let mut b = 0usize;
            while b < bytes.len() {
                hash ^= bytes[b] as u64;
                hash = hash.wrapping_mul(0x0100_0000_01b3);
                b += 1;
            }
            idx += 1;
        }
        hash
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GainComputerConfig {
    pub threshold_db: f64,
    pub ratio: f64,
    pub knee_db: f64,
}

impl Default for GainComputerConfig {
    fn default() -> Self {
        Self {
            threshold_db: DEFAULT_THRESHOLD_DB,
            ratio: DEFAULT_RATIO,
            knee_db: DEFAULT_KNEE_DB,
        }
    }
}

impl GainComputerConfig {
    pub fn validate(&self) -> Result<(), BallisticsError> {
        if !self.threshold_db.is_finite() || self.threshold_db < DEFAULT_FLOOR_DB {
            return Err(BallisticsError::InvalidThresholdDb);
        }
        if !self.ratio.is_finite() || self.ratio < 1.0 || self.ratio > MAX_RATIO {
            return Err(BallisticsError::InvalidRatio);
        }
        if !self.knee_db.is_finite() || self.knee_db < 0.0 || self.knee_db > MAX_KNEE_DB {
            return Err(BallisticsError::InvalidKneeDb);
        }
        Ok(())
    }
}

pub fn compute_gain_reduction_db(
    envelope_db: f64,
    config: &GainComputerConfig,
) -> Result<f64, BallisticsError> {
    config.validate()?;
    if !envelope_db.is_finite() || envelope_db <= DEFAULT_FLOOR_DB {
        return Ok(0.0);
    }
    let overshoot = envelope_db - config.threshold_db;
    let slope = 1.0 - 1.0 / config.ratio;
    let half_knee = 0.5 * config.knee_db;
    let gr_db = if config.knee_db <= 0.0 {
        if overshoot > 0.0 {
            overshoot * slope
        } else {
            0.0
        }
    } else if overshoot <= -half_knee {
        0.0
    } else if overshoot >= half_knee {
        overshoot * slope
    } else {
        let diff = overshoot + half_knee;
        (diff * diff) * slope / (2.0 * config.knee_db)
    };
    Ok(max_f64(gr_db, 0.0))
}

#[derive(Debug, Clone, PartialEq)]
pub struct BallisticsGainTracker {
    follower: DualReleaseEnvelopeFollower,
    computer: GainComputerConfig,
}

impl BallisticsGainTracker {
    pub fn new(
        ballistics_config: BallisticsConfig,
        computer_config: GainComputerConfig,
    ) -> Result<Self, BallisticsError> {
        computer_config.validate()?;
        let follower = DualReleaseEnvelopeFollower::new(ballistics_config)?;
        Ok(Self {
            follower,
            computer: computer_config,
        })
    }

    pub fn follower(&self) -> &DualReleaseEnvelopeFollower {
        &self.follower
    }

    pub fn follower_mut(&mut self) -> &mut DualReleaseEnvelopeFollower {
        &mut self.follower
    }

    pub fn computer_config(&self) -> &GainComputerConfig {
        &self.computer
    }

    pub fn reset(&mut self) {
        self.follower.reset();
    }

    pub fn process_sidechain_gain_reduction_db(
        &mut self,
        left_sc: f64,
        right_sc: f64,
    ) -> Result<f64, BallisticsError> {
        let (l_env, r_env) = self.follower.process_stereo_frame(left_sc, right_sc)?;
        let env = max_f64(l_env, r_env);
        compute_gain_reduction_db(linear_to_db(env), &self.computer)
    }

    pub fn process_sidechain_linear_gain(
        &mut self,
        left_sc: f64,
        right_sc: f64,
    ) -> Result<f64, BallisticsError> {
        let gr_db = self.process_sidechain_gain_reduction_db(left_sc, right_sc)?;
        Ok(db_to_linear(-gr_db))
    }
}

#[cfg(test)]
mod tests;

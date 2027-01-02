#![cfg_attr(not(test), no_std)]

use core::error::Error;
use core::fmt;

const MATH_PI: f64 = core::f64::consts::PI;
const MATH_TAU: f64 = core::f64::consts::TAU;
const MATH_LN2: f64 = core::f64::consts::LN_2;
const MATH_LN10: f64 = core::f64::consts::LN_10;
const MIN_LINEAR_LEVEL: f64 = 1.0e-12;
const MIN_DB_LEVEL: f32 = -120.0;
const MAX_LOOKAHEAD_SAMPLES: usize = 4096;
const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const DENORMAL_FLOOR: f64 = 1.0e-24;
const DEFAULT_SHELF_SLOPE: f64 = 0.85;
const DEFAULT_BAND_Q: f64 = 0.7071067811865476;
const MAX_DETECT_DB: f32 = 24.0;
const MIN_DETECT_HZ: f32 = 20.0;
const HOLD_RELEASE_THRESHOLD_DB: f32 = 0.05;
const ACTIVE_THRESHOLD_DB: f32 = 0.25;
const EVENT_REARM_DB: f32 = 0.5;
const EVENT_TRIGGER_DB: f32 = 2.0;

#[inline]
fn abs_f32(x: f32) -> f32 {
    if x < 0.0 { -x } else { x }
}

#[inline]
fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

#[inline]
fn max_f32(a: f32, b: f32) -> f32 {
    if a > b { a } else { b }
}

#[inline]
fn max_f64(a: f64, b: f64) -> f64 {
    if a > b { a } else { b }
}

#[inline]
fn clamp_f32(x: f32, lo: f32, hi: f32) -> f32 {
    if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

#[inline]
fn clamp_f64(x: f64, lo: f64, hi: f64) -> f64 {
    if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

#[inline]
fn sanitize_f32(x: f32) -> f32 {
    if x.is_finite() { x } else { 0.0 }
}

#[inline]
fn sanitize_f64(x: f64) -> f64 {
    if !x.is_finite() || abs_f64(x) < DENORMAL_FLOOR {
        0.0
    } else {
        x
    }
}

#[inline]
fn floor_f64(x: f64) -> f64 {
    let i = x as i64;
    let f = i as f64;
    if f > x { f - 1.0 } else { f }
}

fn sqrt_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return 0.0;
    }
    let mut y = f64::from_bits((x.to_bits() >> 1) + 0x1ff8_0000_0000_0000);
    let mut iter = 0;
    while iter < 6 {
        y = 0.5 * (y + x / y);
        iter += 1;
    }
    y
}

fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return if x.is_sign_positive() {
            f64::INFINITY
        } else {
            0.0
        };
    }
    if x <= -700.0 {
        return 0.0;
    }
    if x >= 700.0 {
        return f64::INFINITY;
    }
    let k = floor_f64(x / MATH_LN2 + 0.5) as i64;
    let r = x - (k as f64) * MATH_LN2;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1;
    while n <= 16 {
        term *= r / (n as f64);
        sum += term;
        if abs_f64(term) < 1.0e-15 {
            break;
        }
        n += 1;
    }
    let mut scale = 1.0;
    let mut rem = if k >= 0 { k } else { -k };
    let mut base = if k >= 0 { 2.0 } else { 0.5 };
    while rem > 0 {
        if (rem & 1) == 1 {
            scale *= base;
        }
        base *= base;
        rem >>= 1;
    }
    sum * scale
}

fn ln_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return -700.0;
    }
    let bits = x.to_bits();
    let raw_exp = ((bits >> 52) & 0x7ff) as i64 - 1023;
    let mant_bits = (bits & 0x000f_ffff_ffff_ffff) | 0x3ff0_0000_0000_0000;
    let m = f64::from_bits(mant_bits);
    let t = (m - 1.0) / (m + 1.0);
    let t2 = t * t;
    let mut pow_t = t;
    let mut sum = t;
    let mut n = 1;
    while n <= 14 {
        pow_t *= t2;
        sum += pow_t / ((2 * n + 1) as f64);
        if abs_f64(pow_t) < 1.0e-15 {
            break;
        }
        n += 1;
    }
    2.0 * sum + (raw_exp as f64) * MATH_LN2
}

#[inline]
fn log10_f64(x: f64) -> f64 {
    ln_f64(x) / MATH_LN10
}

#[inline]
fn pow10_f64(x: f64) -> f64 {
    exp_f64(x * MATH_LN10)
}

fn wrap_angle_pi(angle: f64) -> f64 {
    if !angle.is_finite() {
        return 0.0;
    }
    let turns = floor_f64((angle + MATH_PI) / MATH_TAU);
    angle - turns * MATH_TAU
}

fn sin_cos_f64(angle: f64) -> (f64, f64) {
    let mut x = wrap_angle_pi(angle);
    let mut cos_sign = 1.0;
    if x > 0.5 * MATH_PI {
        x = MATH_PI - x;
        cos_sign = -1.0;
    } else if x < -0.5 * MATH_PI {
        x = -MATH_PI - x;
        cos_sign = -1.0;
    }
    let x2 = x * x;
    let sin_val = x
        * (1.0
            + x2 * (-1.0 / 6.0
                + x2 * (1.0 / 120.0
                    + x2 * (-1.0 / 5_040.0
                        + x2 * (1.0 / 362_880.0
                            + x2 * (-1.0 / 39_916_800.0 + x2 / 6_227_020_800.0))))));
    let cos_val = cos_sign
        * (1.0
            + x2 * (-0.5
                + x2 * (1.0 / 24.0
                    + x2 * (-1.0 / 720.0
                        + x2 * (1.0 / 40_320.0
                            + x2 * (-1.0 / 3_628_800.0 + x2 / 479_001_600.0))))));
    (sin_val, cos_val)
}

#[inline]
fn db_to_linear_f32(db: f32) -> f32 {
    if db <= MIN_DB_LEVEL {
        0.0
    } else {
        pow10_f64((db as f64) / 20.0) as f32
    }
}

#[inline]
fn linear_to_db_f32(linear: f32) -> f32 {
    let mag = max_f64(abs_f32(linear) as f64, MIN_LINEAR_LEVEL);
    (20.0 * log10_f64(mag)) as f32
}

#[inline]
fn one_pole_coeff_from_ms(time_ms: f32, sample_rate_hz: f32) -> f32 {
    if time_ms <= 0.0 || sample_rate_hz <= 0.0 {
        return 1.0;
    }
    let samples = (time_ms as f64) * 0.001 * (sample_rate_hz as f64);
    (1.0 - exp_f64(-1.0 / max_f64(samples, 1.0))) as f32
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DePlosiveError {
    InvalidSampleRate,
    InvalidPlosiveBand,
    InvalidReferenceBand,
    InvalidThreshold,
    InvalidRatioDelta,
    InvalidCompressionRatio,
    InvalidKneeWidth,
    InvalidMaxDuckDb,
    InvalidAttackTime,
    InvalidHoldTime,
    InvalidReleaseTime,
    InvalidLookaheadTime,
    InvalidSensitivity,
    InvalidTransientWeight,
    InvalidMix,
    InvalidOutputTrim,
    BufferLengthMismatch,
}

impl DePlosiveError {
    pub fn message(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效，必须在 8000 Hz 至 384000 Hz 之间。",
            Self::InvalidPlosiveBand => {
                "喷麦检测频段无效，须满足 20 Hz <= 下限 < 上限 <= 奈奎斯特频率的 0.45 倍。"
            }
            Self::InvalidReferenceBand => {
                "人声参考频段无效，须高于喷麦检测频段上限且低于奈奎斯特频率的 0.45 倍。"
            }
            Self::InvalidThreshold => "触发阈值无效，必须在 -60 dB 至 0 dB 之间。",
            Self::InvalidRatioDelta => "低中频能量差阈值无效，必须在 0 dB 至 36 dB 之间。",
            Self::InvalidCompressionRatio => "压限比无效，必须在 1.0 至 20.0 之间。",
            Self::InvalidKneeWidth => "软拐点宽度无效，必须在 0 dB 至 18 dB 之间。",
            Self::InvalidMaxDuckDb => "最大闪避抑制深度无效，必须在 0 dB 至 30 dB 之间。",
            Self::InvalidAttackTime => "启动时间无效，必须在 0.1 ms 至 50 ms 之间。",
            Self::InvalidHoldTime => "保持时间无效，必须在 0 ms 至 200 ms 之间。",
            Self::InvalidReleaseTime => "释放时间无效，必须在 5 ms 至 500 ms 之间。",
            Self::InvalidLookaheadTime => "前瞻延迟时间无效，必须在 0 ms 至 10 ms 之间。",
            Self::InvalidSensitivity => "灵敏度参数无效，必须在 0.0 至 1.0 之间。",
            Self::InvalidTransientWeight => "瞬态冲击权重无效，必须在 0.0 至 1.0 之间。",
            Self::InvalidMix => "干湿混合比无效，必须在 0.0 至 1.0 之间。",
            Self::InvalidOutputTrim => "输出微调增益无效，必须在 -12 dB 至 12 dB 之间。",
            Self::BufferLengthMismatch => "声道缓冲区长度不一致，无法完成处理。",
        }
    }
}

impl fmt::Display for DePlosiveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

impl Error for DePlosiveError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DePlosiveMode {
    TransparentVocal,
    AggressivePlosive,
    BroadcastSpeech,
    SubtleMastering,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DuckingFilterMode {
    DynamicLowShelf,
    DynamicHighPass,
    SplitBandLowGain,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DePlosiveConfig {
    pub sample_rate_hz: f32,
    pub plosive_band_low_hz: f32,
    pub plosive_band_high_hz: f32,
    pub reference_mid_low_hz: f32,
    pub reference_mid_high_hz: f32,
    pub threshold_db: f32,
    pub ratio_db_delta: f32,
    pub compression_ratio: f32,
    pub knee_width_db: f32,
    pub max_duck_db: f32,
    pub attack_ms: f32,
    pub hold_ms: f32,
    pub release_ms: f32,
    pub lookahead_ms: f32,
    pub sensitivity: f32,
    pub transient_weight: f32,
    pub mix: f32,
    pub output_trim_db: f32,
    pub ducking_mode: DuckingFilterMode,
    pub listen_delta: bool,
    pub bypass: bool,
}

impl DePlosiveConfig {
    pub fn mode_preset(mode: DePlosiveMode, sample_rate_hz: f32) -> Result<Self, DePlosiveError> {
        let cfg = match mode {
            DePlosiveMode::TransparentVocal => Self {
                sample_rate_hz,
                plosive_band_low_hz: 38.0,
                plosive_band_high_hz: 165.0,
                reference_mid_low_hz: 500.0,
                reference_mid_high_hz: 3_000.0,
                threshold_db: -20.0,
                ratio_db_delta: 4.0,
                compression_ratio: 6.0,
                knee_width_db: 4.0,
                max_duck_db: 18.0,
                attack_ms: 1.0,
                hold_ms: 18.0,
                release_ms: 70.0,
                lookahead_ms: 3.0,
                sensitivity: 0.72,
                transient_weight: 0.55,
                mix: 1.0,
                output_trim_db: 0.0,
                ducking_mode: DuckingFilterMode::DynamicLowShelf,
                listen_delta: false,
                bypass: false,
            },
            DePlosiveMode::AggressivePlosive => Self {
                sample_rate_hz,
                plosive_band_low_hz: 30.0,
                plosive_band_high_hz: 210.0,
                reference_mid_low_hz: 550.0,
                reference_mid_high_hz: 3_200.0,
                threshold_db: -24.0,
                ratio_db_delta: 2.0,
                compression_ratio: 10.0,
                knee_width_db: 3.0,
                max_duck_db: 24.0,
                attack_ms: 0.6,
                hold_ms: 28.0,
                release_ms: 95.0,
                lookahead_ms: 4.0,
                sensitivity: 0.9,
                transient_weight: 0.7,
                mix: 1.0,
                output_trim_db: 0.0,
                ducking_mode: DuckingFilterMode::SplitBandLowGain,
                listen_delta: false,
                bypass: false,
            },
            DePlosiveMode::BroadcastSpeech => Self {
                sample_rate_hz,
                plosive_band_low_hz: 45.0,
                plosive_band_high_hz: 190.0,
                reference_mid_low_hz: 450.0,
                reference_mid_high_hz: 2_800.0,
                threshold_db: -18.0,
                ratio_db_delta: 3.5,
                compression_ratio: 8.0,
                knee_width_db: 4.5,
                max_duck_db: 20.0,
                attack_ms: 0.8,
                hold_ms: 22.0,
                release_ms: 85.0,
                lookahead_ms: 3.5,
                sensitivity: 0.8,
                transient_weight: 0.6,
                mix: 1.0,
                output_trim_db: 0.0,
                ducking_mode: DuckingFilterMode::DynamicHighPass,
                listen_delta: false,
                bypass: false,
            },
            DePlosiveMode::SubtleMastering => Self {
                sample_rate_hz,
                plosive_band_low_hz: 35.0,
                plosive_band_high_hz: 140.0,
                reference_mid_low_hz: 480.0,
                reference_mid_high_hz: 2_600.0,
                threshold_db: -14.0,
                ratio_db_delta: 7.0,
                compression_ratio: 3.5,
                knee_width_db: 6.0,
                max_duck_db: 9.0,
                attack_ms: 1.8,
                hold_ms: 14.0,
                release_ms: 60.0,
                lookahead_ms: 2.5,
                sensitivity: 0.5,
                transient_weight: 0.4,
                mix: 1.0,
                output_trim_db: 0.0,
                ducking_mode: DuckingFilterMode::DynamicLowShelf,
                listen_delta: false,
                bypass: false,
            },
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&self) -> Result<(), DePlosiveError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(DePlosiveError::InvalidSampleRate);
        }
        let max_freq = self.sample_rate_hz * 0.45;
        if !self.plosive_band_low_hz.is_finite()
            || !self.plosive_band_high_hz.is_finite()
            || self.plosive_band_low_hz < MIN_DETECT_HZ
            || self.plosive_band_low_hz >= self.plosive_band_high_hz
            || self.plosive_band_high_hz > max_freq
        {
            return Err(DePlosiveError::InvalidPlosiveBand);
        }
        if !self.reference_mid_low_hz.is_finite()
            || !self.reference_mid_high_hz.is_finite()
            || self.reference_mid_low_hz <= self.plosive_band_high_hz
            || self.reference_mid_low_hz >= self.reference_mid_high_hz
            || self.reference_mid_high_hz > max_freq
        {
            return Err(DePlosiveError::InvalidReferenceBand);
        }
        if !self.threshold_db.is_finite() || self.threshold_db < -60.0 || self.threshold_db > 0.0 {
            return Err(DePlosiveError::InvalidThreshold);
        }
        if !self.ratio_db_delta.is_finite()
            || self.ratio_db_delta < 0.0
            || self.ratio_db_delta > 36.0
        {
            return Err(DePlosiveError::InvalidRatioDelta);
        }
        if !self.compression_ratio.is_finite()
            || self.compression_ratio < 1.0
            || self.compression_ratio > 20.0
        {
            return Err(DePlosiveError::InvalidCompressionRatio);
        }
        if !self.knee_width_db.is_finite() || self.knee_width_db < 0.0 || self.knee_width_db > 18.0
        {
            return Err(DePlosiveError::InvalidKneeWidth);
        }
        if !self.max_duck_db.is_finite() || self.max_duck_db < 0.0 || self.max_duck_db > 30.0 {
            return Err(DePlosiveError::InvalidMaxDuckDb);
        }
        if !self.attack_ms.is_finite() || self.attack_ms < 0.1 || self.attack_ms > 50.0 {
            return Err(DePlosiveError::InvalidAttackTime);
        }
        if !self.hold_ms.is_finite() || self.hold_ms < 0.0 || self.hold_ms > 200.0 {
            return Err(DePlosiveError::InvalidHoldTime);
        }
        if !self.release_ms.is_finite() || self.release_ms < 5.0 || self.release_ms > 500.0 {
            return Err(DePlosiveError::InvalidReleaseTime);
        }
        if !self.lookahead_ms.is_finite() || self.lookahead_ms < 0.0 || self.lookahead_ms > 10.0 {
            return Err(DePlosiveError::InvalidLookaheadTime);
        }
        if !self.sensitivity.is_finite() || self.sensitivity < 0.0 || self.sensitivity > 1.0 {
            return Err(DePlosiveError::InvalidSensitivity);
        }
        if !self.transient_weight.is_finite()
            || self.transient_weight < 0.0
            || self.transient_weight > 1.0
        {
            return Err(DePlosiveError::InvalidTransientWeight);
        }
        if !self.mix.is_finite() || self.mix < 0.0 || self.mix > 1.0 {
            return Err(DePlosiveError::InvalidMix);
        }
        if !self.output_trim_db.is_finite()
            || self.output_trim_db < -12.0
            || self.output_trim_db > 12.0
        {
            return Err(DePlosiveError::InvalidOutputTrim);
        }
        Ok(())
    }

    fn lookahead_samples(&self) -> usize {
        let raw =
            ((self.lookahead_ms as f64) * 0.001 * (self.sample_rate_hz as f64) + 0.5) as usize;
        if raw >= MAX_LOOKAHEAD_SAMPLES {
            MAX_LOOKAHEAD_SAMPLES - 1
        } else {
            raw
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DePlosiveMeterSnapshot {
    pub gain_reduction_db: f32,
    pub peak_gain_reduction_db: f32,
    pub low_band_level_db: f32,
    pub mid_band_level_db: f32,
    pub excess_ratio_db: f32,
    pub transient_surge_db: f32,
    pub detector_active: bool,
    pub plosive_event_count: u64,
    pub latency_samples: usize,
}

#[derive(Clone, Copy)]
struct BiquadCoeffs {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
}

impl BiquadCoeffs {
    fn unity() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
        }
    }

    fn lowpass(sample_rate_hz: f64, freq_hz: f64, q: f64) -> Self {
        let safe_f = clamp_f64(freq_hz, 10.0, sample_rate_hz * 0.48);
        let safe_q = max_f64(q, 0.1);
        let w0 = MATH_TAU * safe_f / sample_rate_hz;
        let (sin_w0, cos_w0) = sin_cos_f64(w0);
        let alpha = sin_w0 / (2.0 * safe_q);
        let a0_inv = 1.0 / (1.0 + alpha);
        let b1 = (1.0 - cos_w0) * a0_inv;
        Self {
            b0: 0.5 * b1,
            b1,
            b2: 0.5 * b1,
            a1: -2.0 * cos_w0 * a0_inv,
            a2: (1.0 - alpha) * a0_inv,
        }
    }

    fn highpass(sample_rate_hz: f64, freq_hz: f64, q: f64) -> Self {
        let safe_f = clamp_f64(freq_hz, 10.0, sample_rate_hz * 0.48);
        let safe_q = max_f64(q, 0.1);
        let w0 = MATH_TAU * safe_f / sample_rate_hz;
        let (sin_w0, cos_w0) = sin_cos_f64(w0);
        let alpha = sin_w0 / (2.0 * safe_q);
        let a0_inv = 1.0 / (1.0 + alpha);
        let b0 = 0.5 * (1.0 + cos_w0) * a0_inv;
        Self {
            b0,
            b1: -2.0 * b0,
            b2: b0,
            a1: -2.0 * cos_w0 * a0_inv,
            a2: (1.0 - alpha) * a0_inv,
        }
    }

    fn low_shelf(sample_rate_hz: f64, freq_hz: f64, gain_db: f64, slope: f64) -> Self {
        if abs_f64(gain_db) < 1.0e-4 {
            return Self::unity();
        }
        let safe_f = clamp_f64(freq_hz, 10.0, sample_rate_hz * 0.48);
        let safe_s = clamp_f64(slope, 0.2, 2.0);
        let a = pow10_f64(gain_db / 40.0);
        let w0 = MATH_TAU * safe_f / sample_rate_hz;
        let (sin_w0, cos_w0) = sin_cos_f64(w0);
        let radicand = max_f64((a + 1.0 / a) * (1.0 / safe_s - 1.0) + 2.0, 0.0);
        let alpha = 0.5 * sin_w0 * sqrt_f64(radicand);
        let two_sqrt_a_alpha = 2.0 * sqrt_f64(a) * alpha;
        let a_plus_1 = a + 1.0;
        let a_minus_1 = a - 1.0;
        let a0_inv = 1.0 / (a_plus_1 + a_minus_1 * cos_w0 + two_sqrt_a_alpha);
        Self {
            b0: a * (a_plus_1 - a_minus_1 * cos_w0 + two_sqrt_a_alpha) * a0_inv,
            b1: 2.0 * a * (a_minus_1 - a_plus_1 * cos_w0) * a0_inv,
            b2: a * (a_plus_1 - a_minus_1 * cos_w0 - two_sqrt_a_alpha) * a0_inv,
            a1: -2.0 * (a_minus_1 + a_plus_1 * cos_w0) * a0_inv,
            a2: (a_plus_1 + a_minus_1 * cos_w0 - two_sqrt_a_alpha) * a0_inv,
        }
    }
}

#[derive(Clone, Copy)]
struct BiquadState {
    coeffs: BiquadCoeffs,
    z1: f64,
    z2: f64,
}

impl BiquadState {
    fn new(coeffs: BiquadCoeffs) -> Self {
        Self {
            coeffs,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn set_coeffs(&mut self, coeffs: BiquadCoeffs) {
        self.coeffs = coeffs;
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    #[inline]
    fn process(&mut self, input: f64) -> f64 {
        let out = self.coeffs.b0 * input + self.z1;
        self.z1 = sanitize_f64(self.coeffs.b1 * input - self.coeffs.a1 * out + self.z2);
        self.z2 = sanitize_f64(self.coeffs.b2 * input - self.coeffs.a2 * out);
        sanitize_f64(out)
    }
}

#[derive(Clone)]
struct FixedDelayLine {
    buffer: [f32; MAX_LOOKAHEAD_SAMPLES],
    write_pos: usize,
    delay_samples: usize,
}

impl FixedDelayLine {
    fn new(delay_samples: usize) -> Self {
        let clamped = if delay_samples >= MAX_LOOKAHEAD_SAMPLES {
            MAX_LOOKAHEAD_SAMPLES - 1
        } else {
            delay_samples
        };
        Self {
            buffer: [0.0; MAX_LOOKAHEAD_SAMPLES],
            write_pos: 0,
            delay_samples: clamped,
        }
    }

    fn set_delay(&mut self, delay_samples: usize) {
        self.delay_samples = if delay_samples >= MAX_LOOKAHEAD_SAMPLES {
            MAX_LOOKAHEAD_SAMPLES - 1
        } else {
            delay_samples
        };
    }

    fn reset(&mut self) {
        let mut i = 0;
        while i < MAX_LOOKAHEAD_SAMPLES {
            self.buffer[i] = 0.0;
            i += 1;
        }
        self.write_pos = 0;
    }

    #[inline]
    fn push_and_pop(&mut self, input: f32) -> f32 {
        if self.delay_samples == 0 {
            return input;
        }
        self.buffer[self.write_pos] = input;
        let read_pos = (self.write_pos + MAX_LOOKAHEAD_SAMPLES - self.delay_samples)
            & (MAX_LOOKAHEAD_SAMPLES - 1);
        self.write_pos = (self.write_pos + 1) & (MAX_LOOKAHEAD_SAMPLES - 1);
        self.buffer[read_pos]
    }
}

#[derive(Clone, Copy)]
struct BandSplitter {
    lp_stage1: BiquadState,
    lp_stage2: BiquadState,
    hp_stage1: BiquadState,
    hp_stage2: BiquadState,
}

impl BandSplitter {
    fn new(sample_rate_hz: f64, crossover_hz: f64) -> Self {
        let lp = BiquadCoeffs::lowpass(sample_rate_hz, crossover_hz, DEFAULT_BAND_Q);
        let hp = BiquadCoeffs::highpass(sample_rate_hz, crossover_hz, DEFAULT_BAND_Q);
        Self {
            lp_stage1: BiquadState::new(lp),
            lp_stage2: BiquadState::new(lp),
            hp_stage1: BiquadState::new(hp),
            hp_stage2: BiquadState::new(hp),
        }
    }

    fn update(&mut self, sample_rate_hz: f64, crossover_hz: f64) {
        let lp = BiquadCoeffs::lowpass(sample_rate_hz, crossover_hz, DEFAULT_BAND_Q);
        let hp = BiquadCoeffs::highpass(sample_rate_hz, crossover_hz, DEFAULT_BAND_Q);
        self.lp_stage1.set_coeffs(lp);
        self.lp_stage2.set_coeffs(lp);
        self.hp_stage1.set_coeffs(hp);
        self.hp_stage2.set_coeffs(hp);
    }

    fn reset(&mut self) {
        self.lp_stage1.reset();
        self.lp_stage2.reset();
        self.hp_stage1.reset();
        self.hp_stage2.reset();
    }

    #[inline]
    fn split(&mut self, input: f64) -> (f64, f64) {
        let low = self.lp_stage2.process(self.lp_stage1.process(input));
        let high = self.hp_stage2.process(self.hp_stage1.process(input));
        (low, high)
    }
}

#[derive(Clone, Copy)]
struct PlosiveDetector {
    low_hp: BiquadState,
    low_lp: BiquadState,
    mid_hp: BiquadState,
    mid_lp: BiquadState,
    low_fast_sq: f32,
    low_slow_sq: f32,
    mid_fast_sq: f32,
    fast_coeff: f32,
    slow_coeff: f32,
    mid_coeff: f32,
    attack_coeff: f32,
    release_coeff: f32,
    hold_samples: usize,
    hold_counter: usize,
    current_gr_db: f32,
    peak_gr_db: f32,
    low_level_db: f32,
    mid_level_db: f32,
    excess_ratio_db: f32,
    transient_surge_db: f32,
    event_armed: bool,
    event_count: u64,
}

impl PlosiveDetector {
    fn new(config: &DePlosiveConfig) -> Self {
        let sr = config.sample_rate_hz as f64;
        let low_hp = BiquadState::new(BiquadCoeffs::highpass(
            sr,
            config.plosive_band_low_hz as f64,
            DEFAULT_BAND_Q,
        ));
        let low_lp = BiquadState::new(BiquadCoeffs::lowpass(
            sr,
            config.plosive_band_high_hz as f64,
            DEFAULT_BAND_Q,
        ));
        let mid_hp = BiquadState::new(BiquadCoeffs::highpass(
            sr,
            config.reference_mid_low_hz as f64,
            DEFAULT_BAND_Q,
        ));
        let mid_lp = BiquadState::new(BiquadCoeffs::lowpass(
            sr,
            config.reference_mid_high_hz as f64,
            DEFAULT_BAND_Q,
        ));
        let mut detector = Self {
            low_hp,
            low_lp,
            mid_hp,
            mid_lp,
            low_fast_sq: 0.0,
            low_slow_sq: 0.0,
            mid_fast_sq: 0.0,
            fast_coeff: 0.0,
            slow_coeff: 0.0,
            mid_coeff: 0.0,
            attack_coeff: 0.0,
            release_coeff: 0.0,
            hold_samples: 0,
            hold_counter: 0,
            current_gr_db: 0.0,
            peak_gr_db: 0.0,
            low_level_db: MIN_DB_LEVEL,
            mid_level_db: MIN_DB_LEVEL,
            excess_ratio_db: 0.0,
            transient_surge_db: 0.0,
            event_armed: true,
            event_count: 0,
        };
        detector.update_params(config);
        detector
    }

    fn update_params(&mut self, config: &DePlosiveConfig) {
        let sr = config.sample_rate_hz as f64;
        self.low_hp.set_coeffs(BiquadCoeffs::highpass(
            sr,
            config.plosive_band_low_hz as f64,
            DEFAULT_BAND_Q,
        ));
        self.low_lp.set_coeffs(BiquadCoeffs::lowpass(
            sr,
            config.plosive_band_high_hz as f64,
            DEFAULT_BAND_Q,
        ));
        self.mid_hp.set_coeffs(BiquadCoeffs::highpass(
            sr,
            config.reference_mid_low_hz as f64,
            DEFAULT_BAND_Q,
        ));
        self.mid_lp.set_coeffs(BiquadCoeffs::lowpass(
            sr,
            config.reference_mid_high_hz as f64,
            DEFAULT_BAND_Q,
        ));
        self.fast_coeff = one_pole_coeff_from_ms(2.5, config.sample_rate_hz);
        self.slow_coeff = one_pole_coeff_from_ms(140.0, config.sample_rate_hz);
        self.mid_coeff = one_pole_coeff_from_ms(6.0, config.sample_rate_hz);
        self.attack_coeff = one_pole_coeff_from_ms(config.attack_ms, config.sample_rate_hz);
        self.release_coeff = one_pole_coeff_from_ms(config.release_ms, config.sample_rate_hz);
        self.hold_samples =
            ((config.hold_ms as f64) * 0.001 * (config.sample_rate_hz as f64) + 0.5) as usize;
    }

    fn reset(&mut self) {
        self.low_hp.reset();
        self.low_lp.reset();
        self.mid_hp.reset();
        self.mid_lp.reset();
        self.low_fast_sq = 0.0;
        self.low_slow_sq = 0.0;
        self.mid_fast_sq = 0.0;
        self.hold_counter = 0;
        self.current_gr_db = 0.0;
        self.peak_gr_db = 0.0;
        self.low_level_db = MIN_DB_LEVEL;
        self.mid_level_db = MIN_DB_LEVEL;
        self.excess_ratio_db = 0.0;
        self.transient_surge_db = 0.0;
        self.event_armed = true;
        self.event_count = 0;
    }

    fn reset_meters(&mut self) {
        self.peak_gr_db = 0.0;
        self.event_count = 0;
    }

    fn compute_soft_knee_gr(&self, over_db: f32, ratio: f32, knee_db: f32) -> f32 {
        if ratio <= 1.0 {
            return 0.0;
        }
        let slope = 1.0 - 1.0 / ratio;
        if knee_db <= 0.0 {
            return if over_db > 0.0 { over_db * slope } else { 0.0 };
        }
        let half_knee = 0.5 * knee_db;
        if over_db <= -half_knee {
            0.0
        } else if over_db >= half_knee {
            over_db * slope
        } else {
            let x = over_db + half_knee;
            (x * x) / (2.0 * knee_db) * slope
        }
    }

    #[inline]
    fn analyze(&mut self, detector_input: f32, config: &DePlosiveConfig) -> f32 {
        let x = sanitize_f32(detector_input) as f64;
        let low_sig = self.low_lp.process(self.low_hp.process(x)) as f32;
        let mid_sig = self.mid_lp.process(self.mid_hp.process(x)) as f32;
        let low_sq = low_sig * low_sig;
        let mid_sq = mid_sig * mid_sig;

        self.low_fast_sq += self.fast_coeff * (low_sq - self.low_fast_sq);
        if low_sq > self.low_slow_sq {
            self.low_slow_sq += (self.slow_coeff * 0.25) * (low_sq - self.low_slow_sq);
        } else {
            self.low_slow_sq += self.slow_coeff * (low_sq - self.low_slow_sq);
        }
        self.mid_fast_sq += self.mid_coeff * (mid_sq - self.mid_fast_sq);

        let low_rms = sqrt_f64(max_f64(self.low_fast_sq as f64, MIN_LINEAR_LEVEL)) as f32;
        let slow_rms = sqrt_f64(max_f64(self.low_slow_sq as f64, MIN_LINEAR_LEVEL)) as f32;
        let mid_rms = sqrt_f64(max_f64(self.mid_fast_sq as f64, MIN_LINEAR_LEVEL)) as f32;

        let low_db = clamp_f32(linear_to_db_f32(low_rms), MIN_DB_LEVEL, MAX_DETECT_DB);
        let slow_db = clamp_f32(linear_to_db_f32(slow_rms), MIN_DB_LEVEL, MAX_DETECT_DB);
        let mid_db = clamp_f32(linear_to_db_f32(mid_rms), MIN_DB_LEVEL, MAX_DETECT_DB);

        self.low_level_db = low_db;
        self.mid_level_db = mid_db;

        let ratio_excess = low_db - mid_db - config.ratio_db_delta;
        let surge_db = max_f32(low_db - slow_db, 0.0);
        self.excess_ratio_db = ratio_excess;
        self.transient_surge_db = surge_db;

        let ratio_gate = clamp_f32((ratio_excess + 6.0) / 12.0, 0.0, 1.0);
        let surge_gate = clamp_f32(surge_db / 10.0, 0.0, 1.0);
        let sens_boost = 0.35 + 1.15 * config.sensitivity;
        let combined_likelihood = clamp_f32(
            ((1.0 - config.transient_weight) * ratio_gate + config.transient_weight * surge_gate)
                * sens_boost,
            0.0,
            1.0,
        );

        let over_db = low_db - config.threshold_db;
        let base_gr =
            self.compute_soft_knee_gr(over_db, config.compression_ratio, config.knee_width_db);
        let target_gr = clamp_f32(base_gr * combined_likelihood, 0.0, config.max_duck_db);

        if target_gr > self.current_gr_db {
            self.current_gr_db += self.attack_coeff * (target_gr - self.current_gr_db);
            self.hold_counter = self.hold_samples;
        } else if self.hold_counter > 0 && self.current_gr_db > HOLD_RELEASE_THRESHOLD_DB {
            self.hold_counter -= 1;
        } else {
            self.current_gr_db += self.release_coeff * (target_gr - self.current_gr_db);
        }

        if self.current_gr_db < 0.0 {
            self.current_gr_db = 0.0;
        }
        if self.current_gr_db > self.peak_gr_db {
            self.peak_gr_db = self.current_gr_db;
        }
        if self.event_armed && self.current_gr_db >= EVENT_TRIGGER_DB {
            self.event_count = self.event_count.saturating_add(1);
            self.event_armed = false;
        } else if !self.event_armed && self.current_gr_db <= EVENT_REARM_DB {
            self.event_armed = true;
        }
        self.current_gr_db
    }
}

#[derive(Clone)]
pub struct DynamicDePlosiveProcessor {
    config: DePlosiveConfig,
    detector: PlosiveDetector,
    delay_l: FixedDelayLine,
    delay_r: FixedDelayLine,
    shelf_l: BiquadState,
    shelf_r: BiquadState,
    hpf_l: BiquadState,
    hpf_r: BiquadState,
    split_l: BandSplitter,
    split_r: BandSplitter,
    last_applied_gr_db: f32,
    trim_linear: f32,
}

impl DynamicDePlosiveProcessor {
    pub fn new(config: DePlosiveConfig) -> Result<Self, DePlosiveError> {
        config.validate()?;
        let sr = config.sample_rate_hz as f64;
        let crossover = config.plosive_band_high_hz as f64;
        let latency = config.lookahead_samples();
        let unity = BiquadCoeffs::unity();
        Ok(Self {
            detector: PlosiveDetector::new(&config),
            delay_l: FixedDelayLine::new(latency),
            delay_r: FixedDelayLine::new(latency),
            shelf_l: BiquadState::new(unity),
            shelf_r: BiquadState::new(unity),
            hpf_l: BiquadState::new(BiquadCoeffs::highpass(sr, 20.0, DEFAULT_BAND_Q)),
            hpf_r: BiquadState::new(BiquadCoeffs::highpass(sr, 20.0, DEFAULT_BAND_Q)),
            split_l: BandSplitter::new(sr, crossover),
            split_r: BandSplitter::new(sr, crossover),
            last_applied_gr_db: -1.0,
            trim_linear: db_to_linear_f32(config.output_trim_db),
            config,
        })
    }

    pub fn config(&self) -> &DePlosiveConfig {
        &self.config
    }

    pub fn set_config(&mut self, config: DePlosiveConfig) -> Result<(), DePlosiveError> {
        config.validate()?;
        let sr = config.sample_rate_hz as f64;
        let crossover = config.plosive_band_high_hz as f64;
        self.detector.update_params(&config);
        self.delay_l.set_delay(config.lookahead_samples());
        self.delay_r.set_delay(config.lookahead_samples());
        self.split_l.update(sr, crossover);
        self.split_r.update(sr, crossover);
        self.trim_linear = db_to_linear_f32(config.output_trim_db);
        self.last_applied_gr_db = -1.0;
        self.config = config;
        Ok(())
    }

    pub fn reset(&mut self) {
        self.detector.reset();
        self.delay_l.reset();
        self.delay_r.reset();
        self.shelf_l.reset();
        self.shelf_r.reset();
        self.hpf_l.reset();
        self.hpf_r.reset();
        self.split_l.reset();
        self.split_r.reset();
        self.last_applied_gr_db = -1.0;
    }

    pub fn reset_meters(&mut self) {
        self.detector.reset_meters();
    }

    pub fn latency_samples(&self) -> usize {
        self.config.lookahead_samples()
    }

    pub fn meter_snapshot(&self) -> DePlosiveMeterSnapshot {
        DePlosiveMeterSnapshot {
            gain_reduction_db: self.detector.current_gr_db,
            peak_gain_reduction_db: self.detector.peak_gr_db,
            low_band_level_db: self.detector.low_level_db,
            mid_band_level_db: self.detector.mid_level_db,
            excess_ratio_db: self.detector.excess_ratio_db,
            transient_surge_db: self.detector.transient_surge_db,
            detector_active: self.detector.current_gr_db >= ACTIVE_THRESHOLD_DB,
            plosive_event_count: self.detector.event_count,
            latency_samples: self.latency_samples(),
        }
    }

    fn update_dynamic_filters(&mut self, gr_db: f32) {
        if abs_f32(gr_db - self.last_applied_gr_db) < 0.02 {
            return;
        }
        self.last_applied_gr_db = gr_db;
        let sr = self.config.sample_rate_hz as f64;
        match self.config.ducking_mode {
            DuckingFilterMode::DynamicLowShelf => {
                let shelf_coeffs = BiquadCoeffs::low_shelf(
                    sr,
                    self.config.plosive_band_high_hz as f64,
                    -(gr_db as f64),
                    DEFAULT_SHELF_SLOPE,
                );
                self.shelf_l.set_coeffs(shelf_coeffs);
                self.shelf_r.set_coeffs(shelf_coeffs);
            }
            DuckingFilterMode::DynamicHighPass => {
                let norm = if self.config.max_duck_db > 0.0 {
                    clamp_f32(gr_db / self.config.max_duck_db, 0.0, 1.0)
                } else {
                    0.0
                };
                let min_hz = self.config.plosive_band_low_hz as f64;
                let max_hz = (self.config.plosive_band_high_hz * 1.45) as f64;
                let target_hz = min_hz + (max_hz - min_hz) * (norm as f64);
                let hpf_coeffs = BiquadCoeffs::highpass(sr, target_hz, DEFAULT_BAND_Q);
                self.hpf_l.set_coeffs(hpf_coeffs);
                self.hpf_r.set_coeffs(hpf_coeffs);
            }
            DuckingFilterMode::SplitBandLowGain => {}
        }
    }

    #[inline]
    fn apply_channel_filter(
        sample: f32,
        gr_db: f32,
        mode: DuckingFilterMode,
        shelf: &mut BiquadState,
        hpf: &mut BiquadState,
        splitter: &mut BandSplitter,
    ) -> f32 {
        let x = sample as f64;
        match mode {
            DuckingFilterMode::DynamicLowShelf => shelf.process(x) as f32,
            DuckingFilterMode::DynamicHighPass => {
                if gr_db < 0.05 {
                    sample
                } else {
                    hpf.process(x) as f32
                }
            }
            DuckingFilterMode::SplitBandLowGain => {
                let (low, high) = splitter.split(x);
                let low_gain = db_to_linear_f32(-gr_db) as f64;
                (low * low_gain + high) as f32
            }
        }
    }

    #[inline]
    fn blend_output(&self, dry: f32, wet: f32) -> f32 {
        let raw = if self.config.listen_delta {
            dry - wet
        } else {
            dry + self.config.mix * (wet - dry)
        };
        sanitize_f32(raw * self.trim_linear)
    }

    pub fn process_sample_mono(&mut self, input: f32) -> f32 {
        let clean_in = sanitize_f32(input);
        let delayed = self.delay_l.push_and_pop(clean_in);
        if self.config.bypass {
            return delayed;
        }
        let gr_db = self.detector.analyze(clean_in, &self.config);
        self.update_dynamic_filters(gr_db);
        let wet = Self::apply_channel_filter(
            delayed,
            gr_db,
            self.config.ducking_mode,
            &mut self.shelf_l,
            &mut self.hpf_l,
            &mut self.split_l,
        );
        self.blend_output(delayed, wet)
    }

    pub fn process_frame_stereo(&mut self, left: f32, right: f32) -> (f32, f32) {
        self.process_frame_stereo_sc(left, right, 0.5 * (left + right))
    }

    fn process_frame_stereo_sc(&mut self, left: f32, right: f32, sidechain: f32) -> (f32, f32) {
        let clean_l = sanitize_f32(left);
        let clean_r = sanitize_f32(right);
        let clean_sc = sanitize_f32(sidechain);
        let delayed_l = self.delay_l.push_and_pop(clean_l);
        let delayed_r = self.delay_r.push_and_pop(clean_r);
        if self.config.bypass {
            return (delayed_l, delayed_r);
        }
        let gr_db = self.detector.analyze(clean_sc, &self.config);
        self.update_dynamic_filters(gr_db);
        let wet_l = Self::apply_channel_filter(
            delayed_l,
            gr_db,
            self.config.ducking_mode,
            &mut self.shelf_l,
            &mut self.hpf_l,
            &mut self.split_l,
        );
        let wet_r = Self::apply_channel_filter(
            delayed_r,
            gr_db,
            self.config.ducking_mode,
            &mut self.shelf_r,
            &mut self.hpf_r,
            &mut self.split_r,
        );
        (
            self.blend_output(delayed_l, wet_l),
            self.blend_output(delayed_r, wet_r),
        )
    }

    pub fn process_block_mono(&mut self, buffer: &mut [f32]) {
        let mut i = 0;
        while i < buffer.len() {
            buffer[i] = self.process_sample_mono(buffer[i]);
            i += 1;
        }
    }

    pub fn process_block_stereo(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), DePlosiveError> {
        if left.len() != right.len() {
            return Err(DePlosiveError::BufferLengthMismatch);
        }
        let mut i = 0;
        while i < left.len() {
            let (out_l, out_r) = self.process_frame_stereo(left[i], right[i]);
            left[i] = out_l;
            right[i] = out_r;
            i += 1;
        }
        Ok(())
    }

    pub fn process_block_stereo_with_sidechain(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
        sidechain: &[f32],
    ) -> Result<(), DePlosiveError> {
        if left.len() != right.len() || left.len() != sidechain.len() {
            return Err(DePlosiveError::BufferLengthMismatch);
        }
        let mut i = 0;
        while i < left.len() {
            let (out_l, out_r) = self.process_frame_stereo_sc(left[i], right[i], sidechain[i]);
            left[i] = out_l;
            right[i] = out_r;
            i += 1;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;

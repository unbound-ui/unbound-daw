#![cfg_attr(not(test), no_std)]

use core::error::Error;
use core::fmt;

const MAX_BANDS: usize = 4;
const MAX_CHANNELS: usize = 2;
const MAX_LOOKAHEAD_SAMPLES: usize = 512;
const MIN_SAMPLE_RATE: f32 = 8_000.0;
const MAX_SAMPLE_RATE: f32 = 384_000.0;
const MIN_CROSSOVER_HZ: f32 = 20.0;
const MAX_CROSSOVER_HZ: f32 = 20_000.0;
const MIN_GAIN_DB: f32 = -24.0;
const MAX_GAIN_DB: f32 = 24.0;
const MIN_THRESHOLD_DB: f32 = -60.0;
const MAX_THRESHOLD_DB: f32 = 0.0;
const MIN_ATTACK_SPEED_MS: f32 = 0.1;
const MAX_ATTACK_SPEED_MS: f32 = 200.0;
const MIN_SUSTAIN_SPEED_MS: f32 = 5.0;
const MAX_SUSTAIN_SPEED_MS: f32 = 2_000.0;
const MIN_RELEASE_MS: f32 = 5.0;
const MAX_RELEASE_MS: f32 = 2_000.0;
const MIN_SENSITIVITY: f32 = 0.1;
const MAX_SENSITIVITY: f32 = 4.0;
const DENORMAL_EPS: f32 = 1.0e-20;
const ENV_DIV_EPS: f32 = 1.0e-6;
const PI_F64: f64 = 3.141_592_653_589_793_238_46;
const TAU_F64: f64 = 6.283_185_307_179_586_476_92;
const HALF_PI_F64: f64 = 1.570_796_326_794_896_619_23;
const LN2_F64: f64 = 0.693_147_180_559_945_309_42;
const INV_LN2_F64: f64 = 1.442_695_040_888_963_407_36;
const LN10_F64: f64 = 2.302_585_092_994_045_684_02;
const SQRT2_F64: f64 = 1.414_213_562_373_095_048_80;
const DB_FLOOR: f32 = -120.0;

#[inline]
fn abs_f32(x: f32) -> f32 {
    if x < 0.0 { -x } else { x }
}

#[inline]
fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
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
fn max_f32(a: f32, b: f32) -> f32 {
    if a > b { a } else { b }
}

#[inline]
fn sanitize_f32(x: f32) -> f32 {
    if !x.is_finite() || abs_f32(x) < DENORMAL_EPS {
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

fn exp_f64(x: f64) -> f64 {
    if x.is_nan() {
        return 1.0;
    }
    let clamped = clamp_f64(x, -700.0, 700.0);
    let k_f = floor_f64(clamped * INV_LN2_F64 + 0.5);
    let k = k_f as i32;
    let r = clamped - k_f * LN2_F64;
    let r2 = r * r;
    let r3 = r2 * r;
    let r4 = r2 * r2;
    let r5 = r4 * r;
    let r6 = r3 * r3;
    let r7 = r6 * r;
    let r8 = r4 * r4;
    let poly = 1.0
        + r
        + r2 * 0.5
        + r3 * (1.0 / 6.0)
        + r4 * (1.0 / 24.0)
        + r5 * (1.0 / 120.0)
        + r6 * (1.0 / 720.0)
        + r7 * (1.0 / 5_040.0)
        + r8 * (1.0 / 40_320.0);
    let scale = f64::from_bits(((k + 1023) as u64) << 52);
    poly * scale
}

fn ln_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return -700.0;
    }
    let bits = x.to_bits();
    let exp_raw = ((bits >> 52) & 0x7ff) as i64;
    let mant_bits = (bits & 0x000f_ffff_ffff_ffff) | 0x3ff0_0000_0000_0000;
    let mut m = f64::from_bits(mant_bits);
    let mut e = exp_raw - 1023;
    if m > SQRT2_F64 {
        m *= 0.5;
        e += 1;
    }
    let t = (m - 1.0) / (m + 1.0);
    let t2 = t * t;
    let mut sum = t;
    let mut term = t;
    for i in 1..12 {
        term *= t2;
        sum += term / ((2 * i + 1) as f64);
    }
    2.0 * sum + (e as f64) * LN2_F64
}

fn sqrt_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let mut g = if x > 1.0 { x * 0.5 } else { 1.0 };
    for _ in 0..20 {
        let next = 0.5 * (g + x / g);
        if abs_f64(next - g) <= 1.0e-15 * g {
            return next;
        }
        g = next;
    }
    g
}

fn sin_cos_f64(angle: f64) -> (f64, f64) {
    let mut x = angle - floor_f64(angle / TAU_F64 + 0.5) * TAU_F64;
    let mut sign_c = 1.0;
    if x > HALF_PI_F64 {
        x = PI_F64 - x;
        sign_c = -1.0;
    } else if x < -HALF_PI_F64 {
        x = -PI_F64 - x;
        sign_c = -1.0;
    }
    let x2 = x * x;
    let s = x
        * (1.0
            - x2 / 6.0
                * (1.0 - x2 / 20.0 * (1.0 - x2 / 42.0 * (1.0 - x2 / 72.0 * (1.0 - x2 / 110.0)))));
    let c_mag = 1.0
        - x2 * 0.5 * (1.0 - x2 / 12.0 * (1.0 - x2 / 30.0 * (1.0 - x2 / 56.0 * (1.0 - x2 / 90.0))));
    (s, sign_c * c_mag)
}

#[inline]
fn tan_f64(angle: f64) -> f64 {
    let (s, c) = sin_cos_f64(angle);
    if abs_f64(c) < 1.0e-12 {
        if s >= 0.0 { 1.0e12 } else { -1.0e12 }
    } else {
        s / c
    }
}

#[inline]
fn tanh_f32(x: f32) -> f32 {
    if !x.is_finite() {
        return 0.0;
    }
    let clamped = clamp_f32(x, -10.0, 10.0);
    let x2 = clamped * clamped;
    let num = clamped * (135_135.0 + x2 * (17_325.0 + x2 * (378.0 + x2)));
    let den = 135_135.0 + x2 * (62_370.0 + x2 * (3_150.0 + x2 * 28.0));
    clamp_f32(num / den, -1.0, 1.0)
}

#[inline]
fn db_to_linear(db: f32) -> f32 {
    if db <= DB_FLOOR {
        0.0
    } else {
        exp_f64((db as f64) * LN10_F64 * 0.05) as f32
    }
}

#[inline]
fn linear_to_db(lin: f32) -> f32 {
    let a = abs_f32(lin);
    if a <= 1.0e-6 {
        DB_FLOOR
    } else {
        clamp_f32((20.0 * ln_f64(a as f64) / LN10_F64) as f32, DB_FLOOR, 96.0)
    }
}

#[inline]
fn time_ms_to_coeff(ms: f32, sample_rate: f32) -> f32 {
    let samples = max_f32(ms * 0.001 * sample_rate, 1.0);
    exp_f64(-1.0 / (samples as f64)) as f32
}

#[inline]
fn soft_limit_f32(x: f32) -> f32 {
    let a = abs_f32(x);
    if a <= 0.9 {
        x
    } else {
        let sign = if x < 0.0 { -1.0 } else { 1.0 };
        let excess = a - 0.9;
        sign * (0.9 + 0.1 * tanh_f32(excess * 10.0))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransientSplitError {
    InvalidSampleRate,
    InvalidCrossoverOrder,
    InvalidCrossoverFrequency,
    InvalidEnvelopeTiming,
    InvalidGainDb,
    InvalidStereoLink,
    InvalidMix,
    InvalidThresholdDb,
    InvalidSensitivity,
    InvalidLookahead,
    InvalidOutputTrimDb,
    NonFiniteParameter,
    BufferLengthMismatch,
    BandIndexOutOfRange,
}

impl fmt::Display for TransientSplitError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let msg = match self {
            Self::InvalidSampleRate => "采样率超出允许范围（8000 至 384000 赫兹）",
            Self::InvalidCrossoverOrder => "分频点频率必须严格递增",
            Self::InvalidCrossoverFrequency => "分频点频率超出允许范围或高于奈奎斯特频率",
            Self::InvalidEnvelopeTiming => "包络时间参数超出允许范围",
            Self::InvalidGainDb => "瞬态或延音增益超出允许范围（-24 至 +24 分贝）",
            Self::InvalidStereoLink => "立体声联动系数必须在 0.0 至 1.0 之间",
            Self::InvalidMix => "干湿混合或分量混合系数必须在 0.0 至 1.0 之间",
            Self::InvalidThresholdDb => "检测阈值超出允许范围（-60 至 0 分贝）",
            Self::InvalidSensitivity => "瞬态检测灵敏度超出允许范围（0.1 至 4.0）",
            Self::InvalidLookahead => "前瞻缓冲采样数超出上限（0 至 512）",
            Self::InvalidOutputTrimDb => "输出微调增益超出允许范围（-24 至 +24 分贝）",
            Self::NonFiniteParameter => "配置参数包含非有限浮点值",
            Self::BufferLengthMismatch => "左右声道缓冲区长度不一致",
            Self::BandIndexOutOfRange => "频段索引超出有效范围",
        };
        f.write_str(msg)
    }
}

impl Error for TransientSplitError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BandCountMode {
    Single,
    TwoBand,
    ThreeBand,
    FourBand,
}

impl BandCountMode {
    pub fn count(self) -> usize {
        match self {
            Self::Single => 1,
            Self::TwoBand => 2,
            Self::ThreeBand => 3,
            Self::FourBand => 4,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DetectorMode {
    Peak,
    Rms,
    Hybrid,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SplitOutputMode {
    Combined,
    TransientOnly,
    SustainOnly,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CrossoverSlope {
    Lr12,
    Lr24,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BandConfig {
    pub enabled: bool,
    pub solo: bool,
    pub mute: bool,
    pub attack_gain_db: f32,
    pub sustain_gain_db: f32,
    pub attack_speed_ms: f32,
    pub sustain_speed_ms: f32,
    pub release_ms: f32,
    pub sensitivity: f32,
    pub threshold_db: f32,
    pub band_trim_db: f32,
    pub transient_mix: f32,
    pub sustain_mix: f32,
}

impl Default for BandConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            solo: false,
            mute: false,
            attack_gain_db: 0.0,
            sustain_gain_db: 0.0,
            attack_speed_ms: 2.0,
            sustain_speed_ms: 35.0,
            release_ms: 120.0,
            sensitivity: 1.5,
            threshold_db: -42.0,
            band_trim_db: 0.0,
            transient_mix: 1.0,
            sustain_mix: 1.0,
        }
    }
}

impl BandConfig {
    pub fn validate(&self) -> Result<(), TransientSplitError> {
        let vals = [
            self.attack_gain_db,
            self.sustain_gain_db,
            self.attack_speed_ms,
            self.sustain_speed_ms,
            self.release_ms,
            self.sensitivity,
            self.threshold_db,
            self.band_trim_db,
            self.transient_mix,
            self.sustain_mix,
        ];
        for v in vals {
            if !v.is_finite() {
                return Err(TransientSplitError::NonFiniteParameter);
            }
        }
        if self.attack_gain_db < MIN_GAIN_DB
            || self.attack_gain_db > MAX_GAIN_DB
            || self.sustain_gain_db < MIN_GAIN_DB
            || self.sustain_gain_db > MAX_GAIN_DB
            || self.band_trim_db < MIN_GAIN_DB
            || self.band_trim_db > MAX_GAIN_DB
        {
            return Err(TransientSplitError::InvalidGainDb);
        }
        if self.attack_speed_ms < MIN_ATTACK_SPEED_MS
            || self.attack_speed_ms > MAX_ATTACK_SPEED_MS
            || self.sustain_speed_ms < MIN_SUSTAIN_SPEED_MS
            || self.sustain_speed_ms > MAX_SUSTAIN_SPEED_MS
            || self.release_ms < MIN_RELEASE_MS
            || self.release_ms > MAX_RELEASE_MS
            || self.sustain_speed_ms <= self.attack_speed_ms
        {
            return Err(TransientSplitError::InvalidEnvelopeTiming);
        }
        if self.sensitivity < MIN_SENSITIVITY || self.sensitivity > MAX_SENSITIVITY {
            return Err(TransientSplitError::InvalidSensitivity);
        }
        if self.threshold_db < MIN_THRESHOLD_DB || self.threshold_db > MAX_THRESHOLD_DB {
            return Err(TransientSplitError::InvalidThresholdDb);
        }
        if self.transient_mix < 0.0
            || self.transient_mix > 1.0
            || self.sustain_mix < 0.0
            || self.sustain_mix > 1.0
        {
            return Err(TransientSplitError::InvalidMix);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TransientSplitConfig {
    pub sample_rate: f32,
    pub band_count: BandCountMode,
    pub crossover_hz: [f32; 3],
    pub crossover_slope: CrossoverSlope,
    pub detector_mode: DetectorMode,
    pub output_mode: SplitOutputMode,
    pub stereo_link: f32,
    pub lookahead_samples: usize,
    pub dry_wet_mix: f32,
    pub output_trim_db: f32,
    pub soft_clip: bool,
    pub bands: [BandConfig; MAX_BANDS],
}

impl Default for TransientSplitConfig {
    fn default() -> Self {
        Self {
            sample_rate: 48_000.0,
            band_count: BandCountMode::ThreeBand,
            crossover_hz: [180.0, 2_200.0, 8_000.0],
            crossover_slope: CrossoverSlope::Lr24,
            detector_mode: DetectorMode::Hybrid,
            output_mode: SplitOutputMode::Combined,
            stereo_link: 0.75,
            lookahead_samples: 0,
            dry_wet_mix: 1.0,
            output_trim_db: 0.0,
            soft_clip: true,
            bands: [BandConfig::default(); MAX_BANDS],
        }
    }
}

impl TransientSplitConfig {
    pub fn drum_bus_punch(sample_rate: f32) -> Self {
        let mut cfg = Self {
            sample_rate,
            band_count: BandCountMode::FourBand,
            crossover_hz: [120.0, 900.0, 4_500.0],
            crossover_slope: CrossoverSlope::Lr24,
            detector_mode: DetectorMode::Peak,
            stereo_link: 0.85,
            lookahead_samples: 32,
            ..Self::default()
        };
        cfg.bands[0].attack_gain_db = 4.5;
        cfg.bands[0].sustain_gain_db = -2.0;
        cfg.bands[0].attack_speed_ms = 1.5;
        cfg.bands[0].sustain_speed_ms = 40.0;
        cfg.bands[1].attack_gain_db = 3.0;
        cfg.bands[1].sustain_gain_db = -3.0;
        cfg.bands[2].attack_gain_db = 5.0;
        cfg.bands[2].sustain_gain_db = -1.5;
        cfg.bands[3].attack_gain_db = 2.5;
        cfg.bands[3].sustain_gain_db = 1.0;
        cfg
    }

    pub fn vocal_de_harsh(sample_rate: f32) -> Self {
        let mut cfg = Self {
            sample_rate,
            band_count: BandCountMode::ThreeBand,
            crossover_hz: [220.0, 3_000.0, 9_000.0],
            crossover_slope: CrossoverSlope::Lr24,
            detector_mode: DetectorMode::Rms,
            stereo_link: 1.0,
            lookahead_samples: 24,
            ..Self::default()
        };
        cfg.bands[0].attack_gain_db = 0.0;
        cfg.bands[0].sustain_gain_db = 1.5;
        cfg.bands[1].attack_gain_db = -3.5;
        cfg.bands[1].sustain_gain_db = 2.0;
        cfg.bands[2].attack_gain_db = -4.0;
        cfg.bands[2].sustain_gain_db = 1.0;
        cfg
    }

    pub fn master_glue_polish(sample_rate: f32) -> Self {
        let mut cfg = Self {
            sample_rate,
            band_count: BandCountMode::FourBand,
            crossover_hz: [100.0, 800.0, 5_000.0],
            crossover_slope: CrossoverSlope::Lr24,
            detector_mode: DetectorMode::Hybrid,
            stereo_link: 0.9,
            dry_wet_mix: 0.6,
            lookahead_samples: 16,
            ..Self::default()
        };
        cfg.bands[0].attack_gain_db = 1.5;
        cfg.bands[0].sustain_gain_db = 0.5;
        cfg.bands[1].attack_gain_db = 0.5;
        cfg.bands[1].sustain_gain_db = 1.0;
        cfg.bands[2].attack_gain_db = 1.0;
        cfg.bands[2].sustain_gain_db = 0.5;
        cfg.bands[3].attack_gain_db = -0.5;
        cfg.bands[3].sustain_gain_db = 1.5;
        cfg
    }

    pub fn transient_extractor(sample_rate: f32) -> Self {
        let mut cfg = Self {
            sample_rate,
            band_count: BandCountMode::TwoBand,
            crossover_hz: [250.0, 2_000.0, 8_000.0],
            crossover_slope: CrossoverSlope::Lr24,
            detector_mode: DetectorMode::Peak,
            output_mode: SplitOutputMode::TransientOnly,
            stereo_link: 0.7,
            lookahead_samples: 0,
            ..Self::default()
        };
        cfg.bands[0].sensitivity = 2.2;
        cfg.bands[1].sensitivity = 2.5;
        cfg
    }

    pub fn validate(&self) -> Result<(), TransientSplitError> {
        if !self.sample_rate.is_finite()
            || !self.stereo_link.is_finite()
            || !self.dry_wet_mix.is_finite()
            || !self.output_trim_db.is_finite()
        {
            return Err(TransientSplitError::NonFiniteParameter);
        }
        for f in self.crossover_hz {
            if !f.is_finite() {
                return Err(TransientSplitError::NonFiniteParameter);
            }
        }
        if self.sample_rate < MIN_SAMPLE_RATE || self.sample_rate > MAX_SAMPLE_RATE {
            return Err(TransientSplitError::InvalidSampleRate);
        }
        let nyquist = self.sample_rate * 0.49;
        let needed = self.band_count.count().saturating_sub(1);
        for i in 0..needed {
            let hz = self.crossover_hz[i];
            if hz < MIN_CROSSOVER_HZ || hz > MAX_CROSSOVER_HZ || hz >= nyquist {
                return Err(TransientSplitError::InvalidCrossoverFrequency);
            }
            if i > 0 && hz <= self.crossover_hz[i - 1] {
                return Err(TransientSplitError::InvalidCrossoverOrder);
            }
        }
        if self.stereo_link < 0.0 || self.stereo_link > 1.0 {
            return Err(TransientSplitError::InvalidStereoLink);
        }
        if self.dry_wet_mix < 0.0 || self.dry_wet_mix > 1.0 {
            return Err(TransientSplitError::InvalidMix);
        }
        if self.lookahead_samples > MAX_LOOKAHEAD_SAMPLES {
            return Err(TransientSplitError::InvalidLookahead);
        }
        if self.output_trim_db < MIN_GAIN_DB || self.output_trim_db > MAX_GAIN_DB {
            return Err(TransientSplitError::InvalidOutputTrimDb);
        }
        for band in &self.bands {
            band.validate()?;
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug)]
struct Biquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

impl Biquad {
    fn passthrough() -> Self {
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

    #[inline]
    fn process(&mut self, x: f32) -> f32 {
        let inp = sanitize_f32(x);
        let y = self.b0 * inp + self.z1;
        self.z1 = sanitize_f32(self.b1 * inp - self.a1 * y + self.z2);
        self.z2 = sanitize_f32(self.b2 * inp - self.a2 * y);
        sanitize_f32(y)
    }

    fn set_first_order_lowpass(&mut self, freq_hz: f32, sample_rate: f32) {
        let w = tan_f64(PI_F64 * (freq_hz as f64) / (sample_rate as f64));
        let k = 1.0 / (1.0 + w);
        self.b0 = (w * k) as f32;
        self.b1 = (w * k) as f32;
        self.b2 = 0.0;
        self.a1 = ((w - 1.0) * k) as f32;
        self.a2 = 0.0;
    }

    fn set_first_order_highpass(&mut self, freq_hz: f32, sample_rate: f32) {
        let w = tan_f64(PI_F64 * (freq_hz as f64) / (sample_rate as f64));
        let k = 1.0 / (1.0 + w);
        self.b0 = k as f32;
        self.b1 = (-k) as f32;
        self.b2 = 0.0;
        self.a1 = ((w - 1.0) * k) as f32;
        self.a2 = 0.0;
    }

    fn set_first_order_allpass(&mut self, freq_hz: f32, sample_rate: f32) {
        let w = tan_f64(PI_F64 * (freq_hz as f64) / (sample_rate as f64));
        let a = (w - 1.0) / (w + 1.0);
        self.b0 = a as f32;
        self.b1 = 1.0;
        self.b2 = 0.0;
        self.a1 = a as f32;
        self.a2 = 0.0;
    }

    fn set_butterworth_lowpass(&mut self, freq_hz: f32, sample_rate: f32) {
        let k = tan_f64(PI_F64 * (freq_hz as f64) / (sample_rate as f64));
        let k2 = k * k;
        let norm = 1.0 / (1.0 + SQRT2_F64 * k + k2);
        self.b0 = (k2 * norm) as f32;
        self.b1 = (2.0 * k2 * norm) as f32;
        self.b2 = (k2 * norm) as f32;
        self.a1 = (2.0 * (k2 - 1.0) * norm) as f32;
        self.a2 = ((1.0 - SQRT2_F64 * k + k2) * norm) as f32;
    }

    fn set_butterworth_highpass(&mut self, freq_hz: f32, sample_rate: f32) {
        let k = tan_f64(PI_F64 * (freq_hz as f64) / (sample_rate as f64));
        let k2 = k * k;
        let norm = 1.0 / (1.0 + SQRT2_F64 * k + k2);
        self.b0 = norm as f32;
        self.b1 = (-2.0 * norm) as f32;
        self.b2 = norm as f32;
        self.a1 = (2.0 * (k2 - 1.0) * norm) as f32;
        self.a2 = ((1.0 - SQRT2_F64 * k + k2) * norm) as f32;
    }

    fn set_lr24_allpass(&mut self, freq_hz: f32, sample_rate: f32) {
        let k = tan_f64(PI_F64 * (freq_hz as f64) / (sample_rate as f64));
        let k2 = k * k;
        let norm = 1.0 / (1.0 + SQRT2_F64 * k + k2);
        let a1 = 2.0 * (k2 - 1.0) * norm;
        let a2 = (1.0 - SQRT2_F64 * k + k2) * norm;
        self.b0 = a2 as f32;
        self.b1 = a1 as f32;
        self.b2 = 1.0;
        self.a1 = a1 as f32;
        self.a2 = a2 as f32;
    }
}

#[derive(Clone, Copy, Debug)]
struct CrossoverPair {
    lp1: Biquad,
    lp2: Biquad,
    hp1: Biquad,
    hp2: Biquad,
    is_lr24: bool,
}

impl CrossoverPair {
    fn new() -> Self {
        Self {
            lp1: Biquad::passthrough(),
            lp2: Biquad::passthrough(),
            hp1: Biquad::passthrough(),
            hp2: Biquad::passthrough(),
            is_lr24: true,
        }
    }

    fn configure(&mut self, freq_hz: f32, sample_rate: f32, slope: CrossoverSlope) {
        match slope {
            CrossoverSlope::Lr12 => {
                self.is_lr24 = false;
                self.lp1.set_first_order_lowpass(freq_hz, sample_rate);
                self.lp2.set_first_order_lowpass(freq_hz, sample_rate);
                self.hp1.set_first_order_highpass(freq_hz, sample_rate);
                self.hp2.set_first_order_highpass(freq_hz, sample_rate);
            }
            CrossoverSlope::Lr24 => {
                self.is_lr24 = true;
                self.lp1.set_butterworth_lowpass(freq_hz, sample_rate);
                self.lp2.set_butterworth_lowpass(freq_hz, sample_rate);
                self.hp1.set_butterworth_highpass(freq_hz, sample_rate);
                self.hp2.set_butterworth_highpass(freq_hz, sample_rate);
            }
        }
    }

    fn reset(&mut self) {
        self.lp1.reset();
        self.lp2.reset();
        self.hp1.reset();
        self.hp2.reset();
    }

    #[inline]
    fn split(&mut self, x: f32) -> (f32, f32) {
        let lp = self.lp2.process(self.lp1.process(x));
        let hp_raw = self.hp2.process(self.hp1.process(x));
        let hp = if self.is_lr24 { hp_raw } else { -hp_raw };
        (lp, hp)
    }
}

#[derive(Clone, Copy, Debug)]
struct AllpassAligner {
    stage: Biquad,
}

impl AllpassAligner {
    fn new() -> Self {
        Self {
            stage: Biquad::passthrough(),
        }
    }

    fn configure(&mut self, freq_hz: f32, sample_rate: f32, slope: CrossoverSlope) {
        match slope {
            CrossoverSlope::Lr12 => self.stage.set_first_order_allpass(freq_hz, sample_rate),
            CrossoverSlope::Lr24 => self.stage.set_lr24_allpass(freq_hz, sample_rate),
        }
    }

    fn reset(&mut self) {
        self.stage.reset();
    }

    #[inline]
    fn process(&mut self, x: f32) -> f32 {
        self.stage.process(x)
    }
}

#[derive(Clone, Copy, Debug)]
struct ChannelFilterBank {
    xover: [CrossoverPair; 3],
    ap_b0_for_x1: AllpassAligner,
    ap_b0_for_x2: AllpassAligner,
    ap_b1_for_x2: AllpassAligner,
}

impl ChannelFilterBank {
    fn new() -> Self {
        Self {
            xover: [CrossoverPair::new(); 3],
            ap_b0_for_x1: AllpassAligner::new(),
            ap_b0_for_x2: AllpassAligner::new(),
            ap_b1_for_x2: AllpassAligner::new(),
        }
    }

    fn configure(&mut self, cfg: &TransientSplitConfig) {
        let sr = cfg.sample_rate;
        let slope = cfg.crossover_slope;
        self.xover[0].configure(cfg.crossover_hz[0], sr, slope);
        self.xover[1].configure(cfg.crossover_hz[1], sr, slope);
        self.xover[2].configure(cfg.crossover_hz[2], sr, slope);
        self.ap_b0_for_x1.configure(cfg.crossover_hz[1], sr, slope);
        self.ap_b0_for_x2.configure(cfg.crossover_hz[2], sr, slope);
        self.ap_b1_for_x2.configure(cfg.crossover_hz[2], sr, slope);
    }

    fn reset(&mut self) {
        for x in &mut self.xover {
            x.reset();
        }
        self.ap_b0_for_x1.reset();
        self.ap_b0_for_x2.reset();
        self.ap_b1_for_x2.reset();
    }

    #[inline]
    fn split(&mut self, x: f32, mode: BandCountMode) -> [f32; MAX_BANDS] {
        match mode {
            BandCountMode::Single => [x, 0.0, 0.0, 0.0],
            BandCountMode::TwoBand => {
                let (lo, hi) = self.xover[0].split(x);
                [lo, hi, 0.0, 0.0]
            }
            BandCountMode::ThreeBand => {
                let (lo_raw, mid_hi) = self.xover[0].split(x);
                let lo = self.ap_b0_for_x1.process(lo_raw);
                let (mid, hi) = self.xover[1].split(mid_hi);
                [lo, mid, hi, 0.0]
            }
            BandCountMode::FourBand => {
                let (lo_raw, rest1) = self.xover[0].split(x);
                let lo_mid_ap = self.ap_b0_for_x1.process(lo_raw);
                let lo = self.ap_b0_for_x2.process(lo_mid_ap);
                let (mid_low_raw, rest2) = self.xover[1].split(rest1);
                let mid_low = self.ap_b1_for_x2.process(mid_low_raw);
                let (mid_high, hi) = self.xover[2].split(rest2);
                [lo, mid_low, mid_high, hi]
            }
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct BandEnvelopeCoeffs {
    fast_attack: f32,
    slow_attack: f32,
    release: f32,
    rms_coeff: f32,
    threshold_lin: f32,
    attack_lin: f32,
    sustain_lin: f32,
    trim_lin: f32,
}

impl BandEnvelopeCoeffs {
    fn from_config(band: &BandConfig, sample_rate: f32) -> Self {
        Self {
            fast_attack: time_ms_to_coeff(band.attack_speed_ms, sample_rate),
            slow_attack: time_ms_to_coeff(band.sustain_speed_ms, sample_rate),
            release: time_ms_to_coeff(band.release_ms, sample_rate),
            rms_coeff: time_ms_to_coeff(5.0, sample_rate),
            threshold_lin: db_to_linear(band.threshold_db),
            attack_lin: db_to_linear(band.attack_gain_db),
            sustain_lin: db_to_linear(band.sustain_gain_db),
            trim_lin: db_to_linear(band.band_trim_db),
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct BandEnvelopeState {
    env_fast: f32,
    env_slow: f32,
    rms_sq: f32,
    last_transient_prob: f32,
    last_sustain_prob: f32,
    last_gain_db: f32,
}

impl BandEnvelopeState {
    fn new() -> Self {
        Self {
            env_fast: 0.0,
            env_slow: 0.0,
            rms_sq: 0.0,
            last_transient_prob: 0.0,
            last_sustain_prob: 1.0,
            last_gain_db: 0.0,
        }
    }

    fn reset(&mut self) {
        self.env_fast = 0.0;
        self.env_slow = 0.0;
        self.rms_sq = 0.0;
        self.last_transient_prob = 0.0;
        self.last_sustain_prob = 1.0;
        self.last_gain_db = 0.0;
    }

    #[inline]
    fn detect_level(&mut self, sample: f32, mode: DetectorMode, rms_coeff: f32) -> f32 {
        let peak = abs_f32(sample);
        let sq = peak * peak;
        self.rms_sq = sanitize_f32(rms_coeff * self.rms_sq + (1.0 - rms_coeff) * sq);
        let rms = sqrt_f64(self.rms_sq as f64) as f32;
        match mode {
            DetectorMode::Peak => peak,
            DetectorMode::Rms => rms,
            DetectorMode::Hybrid => 0.55 * peak + 0.45 * rms,
        }
    }

    #[inline]
    fn update_mask(
        &mut self,
        level: f32,
        band: &BandConfig,
        coeffs: &BandEnvelopeCoeffs,
    ) -> (f32, f32) {
        let fast_c = if level > self.env_fast {
            coeffs.fast_attack
        } else {
            coeffs.release
        };
        let slow_c = if level > self.env_slow {
            coeffs.slow_attack
        } else {
            coeffs.release
        };
        self.env_fast = sanitize_f32(fast_c * self.env_fast + (1.0 - fast_c) * level);
        self.env_slow = sanitize_f32(slow_c * self.env_slow + (1.0 - slow_c) * level);

        let diff = self.env_fast - self.env_slow;
        let transient_prob = if level > coeffs.threshold_lin && diff > 0.0 {
            let denom = max_f32(self.env_slow, coeffs.threshold_lin) + ENV_DIV_EPS;
            clamp_f32((diff / denom) * band.sensitivity, 0.0, 1.0)
        } else {
            0.0
        };
        let sustain_prob = 1.0 - transient_prob;
        self.last_transient_prob = transient_prob;
        self.last_sustain_prob = sustain_prob;
        (transient_prob, sustain_prob)
    }
}

#[derive(Clone, Copy, Debug)]
struct LookaheadDelay {
    buffer: [[f32; MAX_LOOKAHEAD_SAMPLES]; MAX_CHANNELS],
    write_pos: usize,
    delay_samples: usize,
}

impl LookaheadDelay {
    fn new(delay_samples: usize) -> Self {
        Self {
            buffer: [[0.0; MAX_LOOKAHEAD_SAMPLES]; MAX_CHANNELS],
            write_pos: 0,
            delay_samples: if delay_samples > MAX_LOOKAHEAD_SAMPLES {
                MAX_LOOKAHEAD_SAMPLES
            } else {
                delay_samples
            },
        }
    }

    fn set_delay(&mut self, delay_samples: usize) {
        self.delay_samples = if delay_samples > MAX_LOOKAHEAD_SAMPLES {
            MAX_LOOKAHEAD_SAMPLES
        } else {
            delay_samples
        };
    }

    fn reset(&mut self) {
        for ch in &mut self.buffer {
            for s in ch.iter_mut() {
                *s = 0.0;
            }
        }
        self.write_pos = 0;
    }

    #[inline]
    fn push_and_read(&mut self, left: f32, right: f32) -> (f32, f32) {
        if self.delay_samples == 0 {
            return (left, right);
        }
        let read_pos =
            (self.write_pos + MAX_LOOKAHEAD_SAMPLES - self.delay_samples) % MAX_LOOKAHEAD_SAMPLES;
        let out_l = self.buffer[0][read_pos];
        let out_r = self.buffer[1][read_pos];
        self.buffer[0][self.write_pos] = left;
        self.buffer[1][self.write_pos] = right;
        self.write_pos = (self.write_pos + 1) % MAX_LOOKAHEAD_SAMPLES;
        (out_l, out_r)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BandTelemetry {
    pub peak_transient_mask: f32,
    pub peak_sustain_mask: f32,
    pub peak_gain_delta_db: f32,
    pub last_transient_mask: f32,
    pub last_sustain_mask: f32,
}

impl Default for BandTelemetry {
    fn default() -> Self {
        Self {
            peak_transient_mask: 0.0,
            peak_sustain_mask: 0.0,
            peak_gain_delta_db: 0.0,
            last_transient_mask: 0.0,
            last_sustain_mask: 1.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TransientSplitTelemetry {
    pub active_bands: usize,
    pub processed_samples: u64,
    pub clamped_samples: u64,
    pub input_peak_db: f32,
    pub output_peak_db: f32,
    pub transient_stem_peak_db: f32,
    pub sustain_stem_peak_db: f32,
    pub bands: [BandTelemetry; MAX_BANDS],
}

impl Default for TransientSplitTelemetry {
    fn default() -> Self {
        Self {
            active_bands: 3,
            processed_samples: 0,
            clamped_samples: 0,
            input_peak_db: DB_FLOOR,
            output_peak_db: DB_FLOOR,
            transient_stem_peak_db: DB_FLOOR,
            sustain_stem_peak_db: DB_FLOOR,
            bands: [BandTelemetry::default(); MAX_BANDS],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SplitFrame {
    pub output: (f32, f32),
    pub transient: (f32, f32),
    pub sustain: (f32, f32),
    pub band_transient_mask: [f32; MAX_BANDS],
}

#[derive(Clone, Copy, Debug)]
pub struct MultibandTransientSplitDsp {
    config: TransientSplitConfig,
    detect_banks: [ChannelFilterBank; MAX_CHANNELS],
    audio_banks: [ChannelFilterBank; MAX_CHANNELS],
    envelopes: [[BandEnvelopeState; MAX_BANDS]; MAX_CHANNELS],
    coeffs: [BandEnvelopeCoeffs; MAX_BANDS],
    lookahead: LookaheadDelay,
    output_trim_lin: f32,
    telemetry: TransientSplitTelemetry,
}

impl MultibandTransientSplitDsp {
    pub fn new(config: TransientSplitConfig) -> Result<Self, TransientSplitError> {
        config.validate()?;
        let mut detect_banks = [ChannelFilterBank::new(); MAX_CHANNELS];
        let mut audio_banks = [ChannelFilterBank::new(); MAX_CHANNELS];
        for ch in 0..MAX_CHANNELS {
            detect_banks[ch].configure(&config);
            audio_banks[ch].configure(&config);
        }
        let mut coeffs =
            [BandEnvelopeCoeffs::from_config(&config.bands[0], config.sample_rate); MAX_BANDS];
        for b in 0..MAX_BANDS {
            coeffs[b] = BandEnvelopeCoeffs::from_config(&config.bands[b], config.sample_rate);
        }
        let mut telemetry = TransientSplitTelemetry::default();
        telemetry.active_bands = config.band_count.count();
        Ok(Self {
            output_trim_lin: db_to_linear(config.output_trim_db),
            lookahead: LookaheadDelay::new(config.lookahead_samples),
            config,
            detect_banks,
            audio_banks,
            envelopes: [[BandEnvelopeState::new(); MAX_BANDS]; MAX_CHANNELS],
            coeffs,
            telemetry,
        })
    }

    pub fn config(&self) -> &TransientSplitConfig {
        &self.config
    }

    pub fn set_config(&mut self, config: TransientSplitConfig) -> Result<(), TransientSplitError> {
        config.validate()?;
        let reset_delay = config.lookahead_samples != self.config.lookahead_samples;
        self.config = config;
        for ch in 0..MAX_CHANNELS {
            self.detect_banks[ch].configure(&self.config);
            self.audio_banks[ch].configure(&self.config);
        }
        for b in 0..MAX_BANDS {
            self.coeffs[b] =
                BandEnvelopeCoeffs::from_config(&self.config.bands[b], self.config.sample_rate);
        }
        self.output_trim_lin = db_to_linear(self.config.output_trim_db);
        self.lookahead.set_delay(self.config.lookahead_samples);
        if reset_delay {
            self.lookahead.reset();
        }
        self.telemetry.active_bands = self.config.band_count.count();
        Ok(())
    }

    pub fn set_band_config(
        &mut self,
        band_idx: usize,
        band: BandConfig,
    ) -> Result<(), TransientSplitError> {
        if band_idx >= MAX_BANDS {
            return Err(TransientSplitError::BandIndexOutOfRange);
        }
        band.validate()?;
        self.config.bands[band_idx] = band;
        self.coeffs[band_idx] = BandEnvelopeCoeffs::from_config(&band, self.config.sample_rate);
        Ok(())
    }

    pub fn reset(&mut self) {
        for ch in 0..MAX_CHANNELS {
            self.detect_banks[ch].reset();
            self.audio_banks[ch].reset();
            for b in 0..MAX_BANDS {
                self.envelopes[ch][b].reset();
            }
        }
        self.lookahead.reset();
        self.telemetry = TransientSplitTelemetry::default();
        self.telemetry.active_bands = self.config.band_count.count();
    }

    pub fn latency_samples(&self) -> usize {
        self.config.lookahead_samples
    }

    pub fn telemetry(&self) -> TransientSplitTelemetry {
        self.telemetry
    }

    #[inline]
    pub fn process_sample(&mut self, left: f32, right: f32) -> (f32, f32) {
        self.process_split_frame(left, right).output
    }

    pub fn process_block(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), TransientSplitError> {
        if left.len() != right.len() {
            return Err(TransientSplitError::BufferLengthMismatch);
        }
        for i in 0..left.len() {
            let (out_l, out_r) = self.process_sample(left[i], right[i]);
            left[i] = out_l;
            right[i] = out_r;
        }
        Ok(())
    }

    pub fn process_split_frame(&mut self, left: f32, right: f32) -> SplitFrame {
        let in_l = sanitize_f32(left);
        let in_r = sanitize_f32(right);
        let in_peak = max_f32(abs_f32(in_l), abs_f32(in_r));
        let in_peak_db = linear_to_db(in_peak);
        if in_peak_db > self.telemetry.input_peak_db {
            self.telemetry.input_peak_db = in_peak_db;
        }

        let mode = self.config.band_count;
        let active_bands = mode.count();
        let det_l = self.detect_banks[0].split(in_l, mode);
        let det_r = self.detect_banks[1].split(in_r, mode);

        let (delayed_l, delayed_r) = self.lookahead.push_and_read(in_l, in_r);
        let audio_l = self.audio_banks[0].split(delayed_l, mode);
        let audio_r = self.audio_banks[1].split(delayed_r, mode);

        let mut any_solo = false;
        for b in 0..active_bands {
            if self.config.bands[b].solo {
                any_solo = true;
                break;
            }
        }

        let mut sum_l = 0.0f32;
        let mut sum_r = 0.0f32;
        let mut trans_sum_l = 0.0f32;
        let mut trans_sum_r = 0.0f32;
        let mut sust_sum_l = 0.0f32;
        let mut sust_sum_r = 0.0f32;
        let mut band_masks = [0.0f32; MAX_BANDS];

        let link = self.config.stereo_link;
        let det_mode = self.config.detector_mode;

        for b in 0..active_bands {
            let band = &self.config.bands[b];
            let coeff = &self.coeffs[b];
            let aud_l = audio_l[b];
            let aud_r = audio_r[b];

            if band.mute || (any_solo && !band.solo) {
                continue;
            }

            if !band.enabled {
                sum_l += aud_l;
                sum_r += aud_r;
                sust_sum_l += aud_l;
                sust_sum_r += aud_r;
                continue;
            }

            let raw_lvl_l = self.envelopes[0][b].detect_level(det_l[b], det_mode, coeff.rms_coeff);
            let raw_lvl_r = self.envelopes[1][b].detect_level(det_r[b], det_mode, coeff.rms_coeff);
            let linked_lvl = max_f32(raw_lvl_l, raw_lvl_r);
            let lvl_l = raw_lvl_l * (1.0 - link) + linked_lvl * link;
            let lvl_r = raw_lvl_r * (1.0 - link) + linked_lvl * link;

            let (t_l, s_l) = self.envelopes[0][b].update_mask(lvl_l, band, coeff);
            let (t_r, s_r) = self.envelopes[1][b].update_mask(lvl_r, band, coeff);

            let t_part_l = aud_l * t_l * band.transient_mix * coeff.attack_lin * coeff.trim_lin;
            let s_part_l = aud_l * s_l * band.sustain_mix * coeff.sustain_lin * coeff.trim_lin;
            let t_part_r = aud_r * t_r * band.transient_mix * coeff.attack_lin * coeff.trim_lin;
            let s_part_r = aud_r * s_r * band.sustain_mix * coeff.sustain_lin * coeff.trim_lin;

            trans_sum_l += t_part_l;
            trans_sum_r += t_part_r;
            sust_sum_l += s_part_l;
            sust_sum_r += s_part_r;

            match self.config.output_mode {
                SplitOutputMode::Combined => {
                    sum_l += t_part_l + s_part_l;
                    sum_r += t_part_r + s_part_r;
                }
                SplitOutputMode::TransientOnly => {
                    sum_l += t_part_l;
                    sum_r += t_part_r;
                }
                SplitOutputMode::SustainOnly => {
                    sum_l += s_part_l;
                    sum_r += s_part_r;
                }
            }

            let max_t = max_f32(t_l, t_r);
            let max_s = max_f32(s_l, s_r);
            let eff_gain_l = t_l * band.transient_mix * coeff.attack_lin
                + s_l * band.sustain_mix * coeff.sustain_lin;
            let gain_delta_db = linear_to_db(max_f32(eff_gain_l, 1.0e-6));
            self.envelopes[0][b].last_gain_db = gain_delta_db;
            self.envelopes[1][b].last_gain_db = gain_delta_db;
            band_masks[b] = max_t;

            let bt = &mut self.telemetry.bands[b];
            bt.last_transient_mask = max_t;
            bt.last_sustain_mask = max_s;
            if max_t > bt.peak_transient_mask {
                bt.peak_transient_mask = max_t;
            }
            if max_s > bt.peak_sustain_mask {
                bt.peak_sustain_mask = max_s;
            }
            if abs_f32(gain_delta_db) > abs_f32(bt.peak_gain_delta_db) {
                bt.peak_gain_delta_db = gain_delta_db;
            }
        }

        let mix = self.config.dry_wet_mix;
        let wet_l = sum_l * self.output_trim_lin;
        let wet_r = sum_r * self.output_trim_lin;
        let mut out_l = delayed_l * (1.0 - mix) + wet_l * mix;
        let mut out_r = delayed_r * (1.0 - mix) + wet_r * mix;

        if self.config.soft_clip {
            if abs_f32(out_l) > 0.9 || abs_f32(out_r) > 0.9 {
                self.telemetry.clamped_samples = self.telemetry.clamped_samples.saturating_add(1);
            }
            out_l = soft_limit_f32(out_l);
            out_r = soft_limit_f32(out_r);
        }

        out_l = sanitize_f32(out_l);
        out_r = sanitize_f32(out_r);
        let t_out_l = sanitize_f32(trans_sum_l * self.output_trim_lin);
        let t_out_r = sanitize_f32(trans_sum_r * self.output_trim_lin);
        let s_out_l = sanitize_f32(sust_sum_l * self.output_trim_lin);
        let s_out_r = sanitize_f32(sust_sum_r * self.output_trim_lin);

        let out_peak_db = linear_to_db(max_f32(abs_f32(out_l), abs_f32(out_r)));
        if out_peak_db > self.telemetry.output_peak_db {
            self.telemetry.output_peak_db = out_peak_db;
        }
        let t_peak_db = linear_to_db(max_f32(abs_f32(t_out_l), abs_f32(t_out_r)));
        if t_peak_db > self.telemetry.transient_stem_peak_db {
            self.telemetry.transient_stem_peak_db = t_peak_db;
        }
        let s_peak_db = linear_to_db(max_f32(abs_f32(s_out_l), abs_f32(s_out_r)));
        if s_peak_db > self.telemetry.sustain_stem_peak_db {
            self.telemetry.sustain_stem_peak_db = s_peak_db;
        }
        self.telemetry.processed_samples = self.telemetry.processed_samples.saturating_add(1);

        SplitFrame {
            output: (out_l, out_r),
            transient: (t_out_l, t_out_r),
            sustain: (s_out_l, s_out_r),
            band_transient_mask: band_masks,
        }
    }
}

#[cfg(test)]
mod tests;

#![cfg_attr(not(test), no_std)]

use core::error::Error;
use core::fmt;

const PI: f64 = 3.14159265358979323846;
const TAU: f64 = 6.28318530717958647692;
const HALF_PI: f64 = 1.57079632679489661923;
const LN_2: f64 = 0.69314718055994530942;
const LN_10: f64 = 2.30258509299404568402;
const INV_LN_2: f64 = 1.44269504088896340736;
const MIN_SAMPLE_RATE: f64 = 8000.0;
const MAX_SAMPLE_RATE: f64 = 384000.0;
const MIN_CUTOFF_HZ: f64 = 1000.0;
const MAX_NYQUIST_RATIO: f64 = 0.45;
const MIN_SHELF_GAIN_DB: f64 = -12.0;
const MAX_SHELF_GAIN_DB: f64 = 18.0;
const MIN_SHELF_Q: f64 = 0.2;
const MAX_SHELF_Q: f64 = 4.0;
const MIN_TRIM_DB: f64 = -24.0;
const MAX_TRIM_DB: f64 = 12.0;
const DC_BLOCK_HZ: f64 = 18.0;
const SMOOTH_TIME_MS: f64 = 5.0;
const EPSILON: f64 = 1e-12;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExciterError {
    NonFiniteParameter,
    InvalidSampleRate,
    InvalidCutoffHz,
    InvalidShelfGainDb,
    InvalidShelfQ,
    InvalidDrive,
    InvalidHarmonicBalance,
    InvalidMix,
    InvalidOutputTrimDb,
    InvalidTiltBias,
    BufferLengthMismatch,
}

impl fmt::Display for ExciterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::NonFiniteParameter => "参数值必须为有限实数",
            Self::InvalidSampleRate => "采样率必须在 8000 Hz 至 384000 Hz 之间",
            Self::InvalidCutoffHz => "分频频率必须在 1000 Hz 至奈奎斯特频率的 0.45 倍之间",
            Self::InvalidShelfGainDb => "搁架增益必须在 -12.0 dB 至 +18.0 dB 之间",
            Self::InvalidShelfQ => "搁架品质因数 Q 必须在 0.2 至 4.0 之间",
            Self::InvalidDrive => "激励驱动量必须在 0.0 至 1.0 之间",
            Self::InvalidHarmonicBalance => "奇偶次谐波平衡必须在 0.0 至 1.0 之间",
            Self::InvalidMix => "干湿混合比必须在 0.0 至 1.0 之间",
            Self::InvalidOutputTrimDb => "输出修剪增益必须在 -24.0 dB 至 +12.0 dB 之间",
            Self::InvalidTiltBias => "音色倾斜偏置必须在 -1.0 至 +1.0 之间",
            Self::BufferLengthMismatch => "立体声左右声道缓冲区长度不一致",
        };
        f.write_str(message)
    }
}

impl Error for ExciterError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExciterMode {
    Air,
    Tube,
    Tape,
    Transformer,
    SoftClip,
}

impl ExciterMode {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Air => "air",
            Self::Tube => "tube",
            Self::Tape => "tape",
            Self::Transformer => "transformer",
            Self::SoftClip => "soft_clip",
        }
    }

    pub fn display_name(&self) -> &'static str {
        match self {
            Self::Air => "空气感激励",
            Self::Tube => "电子管偶次",
            Self::Tape => "磁带饱和",
            Self::Transformer => "变压器染色",
            Self::SoftClip => "柔和削波",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OversamplingFactor {
    X1,
    X2,
    X4,
}

impl OversamplingFactor {
    pub fn multiplier(&self) -> usize {
        match self {
            Self::X1 => 1,
            Self::X2 => 2,
            Self::X4 => 4,
        }
    }

    pub fn latency_samples(&self) -> usize {
        match self {
            Self::X1 => 0,
            Self::X2 => 2,
            Self::X4 => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShelfSlopeMode {
    Gentle,
    Standard,
    Steep,
}

impl ShelfSlopeMode {
    pub fn q_scale(&self) -> f64 {
        match self {
            Self::Gentle => 0.72,
            Self::Standard => 1.0,
            Self::Steep => 1.45,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HighShelfExciterConfig {
    pub sample_rate: f64,
    pub cutoff_hz: f64,
    pub shelf_gain_db: f64,
    pub shelf_q: f64,
    pub drive: f64,
    pub even_odd_balance: f64,
    pub harmonic_blend: f64,
    pub output_trim_db: f64,
    pub tilt_bias: f64,
    pub mode: ExciterMode,
    pub oversampling: OversamplingFactor,
    pub slope_mode: ShelfSlopeMode,
    pub auto_gain_compensate: bool,
    pub dc_block_enabled: bool,
    pub bypass: bool,
}

impl Default for HighShelfExciterConfig {
    fn default() -> Self {
        Self {
            sample_rate: 48000.0,
            cutoff_hz: 6000.0,
            shelf_gain_db: 3.0,
            shelf_q: 0.707,
            drive: 0.35,
            even_odd_balance: 0.45,
            harmonic_blend: 0.35,
            output_trim_db: 0.0,
            tilt_bias: 0.0,
            mode: ExciterMode::Air,
            oversampling: OversamplingFactor::X2,
            slope_mode: ShelfSlopeMode::Standard,
            auto_gain_compensate: true,
            dc_block_enabled: true,
            bypass: false,
        }
    }
}

impl HighShelfExciterConfig {
    pub fn validate(&self) -> Result<(), ExciterError> {
        let params = [
            self.sample_rate,
            self.cutoff_hz,
            self.shelf_gain_db,
            self.shelf_q,
            self.drive,
            self.even_odd_balance,
            self.harmonic_blend,
            self.output_trim_db,
            self.tilt_bias,
        ];
        for v in params {
            if !v.is_finite() {
                return Err(ExciterError::NonFiniteParameter);
            }
        }
        if self.sample_rate < MIN_SAMPLE_RATE || self.sample_rate > MAX_SAMPLE_RATE {
            return Err(ExciterError::InvalidSampleRate);
        }
        let max_cutoff = self.sample_rate * MAX_NYQUIST_RATIO;
        if self.cutoff_hz < MIN_CUTOFF_HZ || self.cutoff_hz > max_cutoff {
            return Err(ExciterError::InvalidCutoffHz);
        }
        if self.shelf_gain_db < MIN_SHELF_GAIN_DB || self.shelf_gain_db > MAX_SHELF_GAIN_DB {
            return Err(ExciterError::InvalidShelfGainDb);
        }
        if self.shelf_q < MIN_SHELF_Q || self.shelf_q > MAX_SHELF_Q {
            return Err(ExciterError::InvalidShelfQ);
        }
        if self.drive < 0.0 || self.drive > 1.0 {
            return Err(ExciterError::InvalidDrive);
        }
        if self.even_odd_balance < 0.0 || self.even_odd_balance > 1.0 {
            return Err(ExciterError::InvalidHarmonicBalance);
        }
        if self.harmonic_blend < 0.0 || self.harmonic_blend > 1.0 {
            return Err(ExciterError::InvalidMix);
        }
        if self.output_trim_db < MIN_TRIM_DB || self.output_trim_db > MAX_TRIM_DB {
            return Err(ExciterError::InvalidOutputTrimDb);
        }
        if self.tilt_bias < -1.0 || self.tilt_bias > 1.0 {
            return Err(ExciterError::InvalidTiltBias);
        }
        Ok(())
    }

    pub fn vocal_air(sample_rate: f64) -> Self {
        Self {
            sample_rate,
            cutoff_hz: 7500.0,
            shelf_gain_db: 2.5,
            shelf_q: 0.707,
            drive: 0.32,
            even_odd_balance: 0.35,
            harmonic_blend: 0.28,
            output_trim_db: -0.5,
            tilt_bias: 0.08,
            mode: ExciterMode::Air,
            oversampling: OversamplingFactor::X2,
            slope_mode: ShelfSlopeMode::Gentle,
            auto_gain_compensate: true,
            dc_block_enabled: true,
            bypass: false,
        }
    }

    pub fn master_sparkle(sample_rate: f64) -> Self {
        Self {
            sample_rate,
            cutoff_hz: 9000.0,
            shelf_gain_db: 1.5,
            shelf_q: 0.65,
            drive: 0.22,
            even_odd_balance: 0.5,
            harmonic_blend: 0.2,
            output_trim_db: -0.2,
            tilt_bias: 0.0,
            mode: ExciterMode::Transformer,
            oversampling: OversamplingFactor::X4,
            slope_mode: ShelfSlopeMode::Gentle,
            auto_gain_compensate: true,
            dc_block_enabled: true,
            bypass: false,
        }
    }

    pub fn drum_bus_sheen(sample_rate: f64) -> Self {
        Self {
            sample_rate,
            cutoff_hz: 4500.0,
            shelf_gain_db: 3.5,
            shelf_q: 0.8,
            drive: 0.5,
            even_odd_balance: 0.6,
            harmonic_blend: 0.4,
            output_trim_db: -1.0,
            tilt_bias: -0.05,
            mode: ExciterMode::Tape,
            oversampling: OversamplingFactor::X2,
            slope_mode: ShelfSlopeMode::Standard,
            auto_gain_compensate: true,
            dc_block_enabled: true,
            bypass: false,
        }
    }

    pub fn tube_brightness(sample_rate: f64) -> Self {
        Self {
            sample_rate,
            cutoff_hz: 5500.0,
            shelf_gain_db: 4.0,
            shelf_q: 0.75,
            drive: 0.45,
            even_odd_balance: 0.22,
            harmonic_blend: 0.38,
            output_trim_db: -0.8,
            tilt_bias: 0.12,
            mode: ExciterMode::Tube,
            oversampling: OversamplingFactor::X4,
            slope_mode: ShelfSlopeMode::Steep,
            auto_gain_compensate: true,
            dc_block_enabled: true,
            bypass: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ExciterMetrics {
    pub peak_in: f64,
    pub peak_out: f64,
    pub rms_out: f64,
    pub harmonic_rms_est: f64,
    pub crest_factor_db: f64,
    pub processed_frames: u64,
}

impl Default for ExciterMetrics {
    fn default() -> Self {
        Self {
            peak_in: 0.0,
            peak_out: 0.0,
            rms_out: 0.0,
            harmonic_rms_est: 0.0,
            crest_factor_db: 0.0,
            processed_frames: 0,
        }
    }
}

#[inline]
fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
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
fn sanitize_sample(x: f64) -> f64 {
    if x.is_finite() { x } else { 0.0 }
}

#[inline]
fn max_f64(a: f64, b: f64) -> f64 {
    if a >= b { a } else { b }
}

fn floor_f64(x: f64) -> f64 {
    let i = x as i64;
    let f = i as f64;
    if f > x { f - 1.0 } else { f }
}

fn sqrt_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return 0.0;
    }
    let mut g = if x >= 1.0 { x * 0.5 } else { 1.0 };
    for _ in 0..24 {
        let next = 0.5 * (g + x / g);
        if abs_f64(next - g) <= 1e-15 * next {
            return next;
        }
        g = next;
    }
    g
}

fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return if x.is_sign_negative() { 0.0 } else { 1e30 };
    }
    let clamped = clamp_f64(x, -700.0, 700.0);
    let k = floor_f64(clamped * INV_LN_2 + 0.5);
    let r = clamped - k * LN_2;
    let mut term = 1.0;
    let mut sum = 1.0;
    for n in 1..20 {
        term *= r / (n as f64);
        sum += term;
    }
    scale_pow2(sum, k as i32)
}

fn scale_pow2(mut val: f64, mut exp: i32) -> f64 {
    while exp > 0 {
        let step = if exp > 30 { 30 } else { exp };
        let factor = (1u64 << (step as u32)) as f64;
        val *= factor;
        exp -= step;
    }
    while exp < 0 {
        let step = if exp < -30 { 30 } else { -exp };
        let factor = (1u64 << (step as u32)) as f64;
        val /= factor;
        exp += step;
    }
    val
}

fn ln_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return -100.0;
    }
    let mut m = x;
    let mut k = 0i32;
    while m >= 2.0 {
        m *= 0.5;
        k += 1;
    }
    while m < 1.0 {
        m *= 2.0;
        k -= 1;
    }
    let y = (m - 1.0) / (m + 1.0);
    let y2 = y * y;
    let mut term = y;
    let mut sum = y;
    for n in 1..16 {
        term *= y2;
        sum += term / ((2 * n + 1) as f64);
    }
    2.0 * sum + (k as f64) * LN_2
}

#[inline]
fn pow10_f64(x: f64) -> f64 {
    exp_f64(x * LN_10)
}

#[inline]
pub fn db_to_linear(db: f64) -> f64 {
    pow10_f64(clamp_f64(db, -144.0, 48.0) * 0.05)
}

#[inline]
pub fn linear_to_db(lin: f64) -> f64 {
    let safe = max_f64(abs_f64(sanitize_sample(lin)), EPSILON);
    20.0 * ln_f64(safe) / LN_10
}

fn sin_cos_f64(x: f64) -> (f64, f64) {
    let turns = floor_f64((x + PI) / TAU);
    let mut r = x - turns * TAU;
    let mut sign_cos = 1.0;
    if r > HALF_PI {
        r = PI - r;
        sign_cos = -1.0;
    } else if r < -HALF_PI {
        r = -PI - r;
        sign_cos = -1.0;
    }
    let r2 = r * r;
    let s = r
        * (1.0
            + r2 * (-1.0 / 6.0
                + r2 * (1.0 / 120.0
                    + r2 * (-1.0 / 5040.0 + r2 * (1.0 / 362880.0 - r2 / 39916800.0)))));
    let c_mag = 1.0
        + r2 * (-0.5
            + r2 * (1.0 / 24.0 + r2 * (-1.0 / 720.0 + r2 * (1.0 / 40320.0 - r2 / 3628800.0))));
    (s, sign_cos * c_mag)
}

#[inline]
fn tanh_f64(x: f64) -> f64 {
    let c = clamp_f64(x, -18.0, 18.0);
    if abs_f64(c) < 1e-4 {
        return c - (c * c * c) / 3.0;
    }
    let e2 = exp_f64(2.0 * c);
    (e2 - 1.0) / (e2 + 1.0)
}

#[derive(Debug, Clone, Copy)]
struct OnePoleSmoother {
    current: f64,
    coeff: f64,
}

impl OnePoleSmoother {
    fn new(initial: f64, sample_rate: f64, time_ms: f64) -> Self {
        let tau = max_f64(time_ms * 0.001, 1e-4);
        let coeff = 1.0 - exp_f64(-1.0 / (tau * sample_rate));
        Self {
            current: initial,
            coeff: clamp_f64(coeff, 1e-5, 1.0),
        }
    }

    fn update_rate(&mut self, sample_rate: f64, time_ms: f64) {
        let tau = max_f64(time_ms * 0.001, 1e-4);
        self.coeff = clamp_f64(1.0 - exp_f64(-1.0 / (tau * sample_rate)), 1e-5, 1.0);
    }

    #[inline]
    fn next(&mut self, target: f64) -> f64 {
        self.current += self.coeff * (target - self.current);
        self.current
    }

    fn reset(&mut self, value: f64) {
        self.current = value;
    }
}

#[derive(Debug, Clone, Copy)]
struct DcBlocker {
    r: f64,
    x_prev: f64,
    y_prev: f64,
}

impl DcBlocker {
    fn new(sample_rate: f64, cutoff_hz: f64) -> Self {
        let r = clamp_f64(1.0 - (TAU * cutoff_hz / sample_rate), 0.9, 0.9999);
        Self {
            r,
            x_prev: 0.0,
            y_prev: 0.0,
        }
    }

    fn set_sample_rate(&mut self, sample_rate: f64, cutoff_hz: f64) {
        self.r = clamp_f64(1.0 - (TAU * cutoff_hz / sample_rate), 0.9, 0.9999);
    }

    #[inline]
    fn process(&mut self, x: f64) -> f64 {
        let y = x - self.x_prev + self.r * self.y_prev;
        self.x_prev = x;
        self.y_prev = sanitize_sample(y);
        self.y_prev
    }

    fn reset(&mut self) {
        self.x_prev = 0.0;
        self.y_prev = 0.0;
    }
}

#[derive(Debug, Clone, Copy)]
struct BiquadState {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl BiquadState {
    fn identity() -> Self {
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

    fn set_high_shelf(&mut self, sample_rate: f64, freq_hz: f64, gain_db: f64, q: f64) {
        let a = pow10_f64(gain_db * 0.025);
        let w0 = TAU * clamp_f64(freq_hz, 20.0, sample_rate * 0.48) / sample_rate;
        let (sin_w, cos_w) = sin_cos_f64(w0);
        let alpha = sin_w / (2.0 * max_f64(q, 0.1));
        let two_sqrt_a_alpha = 2.0 * sqrt_f64(a) * alpha;

        let b0 = a * ((a + 1.0) + (a - 1.0) * cos_w + two_sqrt_a_alpha);
        let b1 = -2.0 * a * ((a - 1.0) + (a + 1.0) * cos_w);
        let b2 = a * ((a + 1.0) + (a - 1.0) * cos_w - two_sqrt_a_alpha);
        let a0 = (a + 1.0) - (a - 1.0) * cos_w + two_sqrt_a_alpha;
        let a1 = 2.0 * ((a - 1.0) - (a + 1.0) * cos_w);
        let a2 = (a + 1.0) - (a - 1.0) * cos_w - two_sqrt_a_alpha;

        let inv_a0 = 1.0 / max_f64(abs_f64(a0), EPSILON);
        let sign = if a0 < 0.0 { -1.0 } else { 1.0 };
        let scale = sign * inv_a0;
        self.b0 = b0 * scale;
        self.b1 = b1 * scale;
        self.b2 = b2 * scale;
        self.a1 = a1 * scale;
        self.a2 = a2 * scale;
    }

    fn set_high_pass(&mut self, sample_rate: f64, freq_hz: f64, q: f64) {
        let w0 = TAU * clamp_f64(freq_hz, 20.0, sample_rate * 0.48) / sample_rate;
        let (sin_w, cos_w) = sin_cos_f64(w0);
        let alpha = sin_w / (2.0 * max_f64(q, 0.1));
        let half = (1.0 + cos_w) * 0.5;
        let b0 = half;
        let b1 = -(1.0 + cos_w);
        let b2 = half;
        let a0 = 1.0 + alpha;
        let a1 = -2.0 * cos_w;
        let a2 = 1.0 - alpha;

        let inv_a0 = 1.0 / max_f64(a0, EPSILON);
        self.b0 = b0 * inv_a0;
        self.b1 = b1 * inv_a0;
        self.b2 = b2 * inv_a0;
        self.a1 = a1 * inv_a0;
        self.a2 = a2 * inv_a0;
    }

    fn set_low_pass(&mut self, sample_rate: f64, freq_hz: f64, q: f64) {
        let w0 = TAU * clamp_f64(freq_hz, 20.0, sample_rate * 0.48) / sample_rate;
        let (sin_w, cos_w) = sin_cos_f64(w0);
        let alpha = sin_w / (2.0 * max_f64(q, 0.1));
        let half = (1.0 - cos_w) * 0.5;
        let b0 = half;
        let b1 = 1.0 - cos_w;
        let b2 = half;
        let a0 = 1.0 + alpha;
        let a1 = -2.0 * cos_w;
        let a2 = 1.0 - alpha;

        let inv_a0 = 1.0 / max_f64(a0, EPSILON);
        self.b0 = b0 * inv_a0;
        self.b1 = b1 * inv_a0;
        self.b2 = b2 * inv_a0;
        self.a1 = a1 * inv_a0;
        self.a2 = a2 * inv_a0;
    }

    #[inline]
    fn process(&mut self, x: f64) -> f64 {
        let s = sanitize_sample(x);
        let y = self.b0 * s + self.z1;
        self.z1 = self.b1 * s - self.a1 * y + self.z2;
        self.z2 = self.b2 * s - self.a2 * y;
        sanitize_sample(y)
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }
}

#[inline]
fn shape_harmonics(
    x: f64,
    drive_gain: f64,
    balance: f64,
    tilt_bias: f64,
    mode: ExciterMode,
) -> f64 {
    let driven = x * drive_gain;
    let biased = driven + tilt_bias * 0.25;
    let base_bias = tanh_f64(tilt_bias * 0.25);

    let (even_raw, odd_raw) = match mode {
        ExciterMode::Air => {
            let odd = tanh_f64(driven);
            let sq = driven * abs_f64(driven);
            let even = tanh_f64(driven + 0.38 * sq) - 0.15 * tanh_f64(0.38 * driven * driven);
            (even, odd)
        }
        ExciterMode::Tube => {
            let odd = tanh_f64(driven * 0.9);
            let pos = if biased > 0.0 {
                tanh_f64(biased * 1.15)
            } else {
                tanh_f64(biased * 0.72)
            };
            (pos - base_bias, odd)
        }
        ExciterMode::Tape => {
            let odd = driven / (1.0 + abs_f64(driven) * 0.65);
            let soft = tanh_f64(biased * 1.05) - base_bias;
            let even = 0.7 * soft + 0.3 * (odd * (1.0 + 0.25 * tanh_f64(driven)));
            (even, odd)
        }
        ExciterMode::Transformer => {
            let t = tanh_f64(driven * 1.1);
            let odd = t - 0.12 * t * t * t;
            let even = tanh_f64(biased * 1.15) - base_bias + 0.14 * t * t;
            (even, odd)
        }
        ExciterMode::SoftClip => {
            let c = clamp_f64(driven, -1.5, 1.5);
            let odd = c - (c * c * c) * (4.0 / 27.0);
            let even = tanh_f64(biased) - base_bias;
            (even, odd)
        }
    };

    let mixed = even_raw * (1.0 - balance) + odd_raw * balance;
    clamp_f64(sanitize_sample(mixed), -1.5, 1.5)
}

#[inline]
fn drive_to_gain(drive: f64) -> f64 {
    1.0 + drive * 7.0
}

#[inline]
fn auto_comp_gain(drive: f64) -> f64 {
    1.0 / sqrt_f64(1.0 + drive * 2.2)
}

#[derive(Debug, Clone, Copy)]
struct ExciterChannel {
    sidechain_hp: BiquadState,
    post_shelf: BiquadState,
    aa_lp_up: BiquadState,
    aa_lp_down: BiquadState,
    dc_block: DcBlocker,
    prev_hp_sample: f64,
    smooth_drive: OnePoleSmoother,
    smooth_blend: OnePoleSmoother,
    smooth_trim: OnePoleSmoother,
}

impl ExciterChannel {
    fn new(config: &HighShelfExciterConfig) -> Self {
        let mut ch = Self {
            sidechain_hp: BiquadState::identity(),
            post_shelf: BiquadState::identity(),
            aa_lp_up: BiquadState::identity(),
            aa_lp_down: BiquadState::identity(),
            dc_block: DcBlocker::new(config.sample_rate, DC_BLOCK_HZ),
            prev_hp_sample: 0.0,
            smooth_drive: OnePoleSmoother::new(config.drive, config.sample_rate, SMOOTH_TIME_MS),
            smooth_blend: OnePoleSmoother::new(
                config.harmonic_blend,
                config.sample_rate,
                SMOOTH_TIME_MS,
            ),
            smooth_trim: OnePoleSmoother::new(
                db_to_linear(config.output_trim_db),
                config.sample_rate,
                SMOOTH_TIME_MS,
            ),
        };
        ch.update_filters(config);
        ch
    }

    fn update_filters(&mut self, config: &HighShelfExciterConfig) {
        let effective_q = clamp_f64(config.shelf_q * config.slope_mode.q_scale(), 0.15, 6.0);
        self.sidechain_hp
            .set_high_pass(config.sample_rate, config.cutoff_hz, 0.707);
        self.post_shelf.set_high_shelf(
            config.sample_rate,
            config.cutoff_hz,
            config.shelf_gain_db,
            effective_q,
        );

        let os_rate = config.sample_rate * (config.oversampling.multiplier() as f64);
        let aa_cutoff = config.sample_rate * 0.42;
        self.aa_lp_up.set_low_pass(os_rate, aa_cutoff, 0.707);
        self.aa_lp_down.set_low_pass(os_rate, aa_cutoff, 0.707);

        self.dc_block
            .set_sample_rate(config.sample_rate, DC_BLOCK_HZ);
        self.smooth_drive
            .update_rate(config.sample_rate, SMOOTH_TIME_MS);
        self.smooth_blend
            .update_rate(config.sample_rate, SMOOTH_TIME_MS);
        self.smooth_trim
            .update_rate(config.sample_rate, SMOOTH_TIME_MS);
    }

    fn reset(&mut self) {
        self.sidechain_hp.reset();
        self.post_shelf.reset();
        self.aa_lp_up.reset();
        self.aa_lp_down.reset();
        self.dc_block.reset();
        self.prev_hp_sample = 0.0;
    }

    fn snap_smoothers(&mut self, config: &HighShelfExciterConfig) {
        self.smooth_drive.reset(config.drive);
        self.smooth_blend.reset(config.harmonic_blend);
        self.smooth_trim.reset(db_to_linear(config.output_trim_db));
    }

    #[inline]
    fn process_sample(&mut self, input: f64, config: &HighShelfExciterConfig) -> (f64, f64) {
        let dry = sanitize_sample(input);
        let drive = self.smooth_drive.next(config.drive);
        let blend = self.smooth_blend.next(config.harmonic_blend);
        let trim = self.smooth_trim.next(db_to_linear(config.output_trim_db));

        let hp = self.sidechain_hp.process(dry);
        let drive_gain = drive_to_gain(drive);
        let comp = if config.auto_gain_compensate {
            auto_comp_gain(drive)
        } else {
            1.0
        };

        let os = config.oversampling.multiplier();
        let excited_raw = if os == 1 {
            shape_harmonics(
                hp,
                drive_gain,
                config.even_odd_balance,
                config.tilt_bias,
                config.mode,
            )
        } else {
            let mut acc = 0.0;
            let inv_os = 1.0 / (os as f64);
            for step in 1..=os {
                let frac = (step as f64) * inv_os;
                let interp = self.prev_hp_sample + frac * (hp - self.prev_hp_sample);
                let up = self.aa_lp_up.process(interp);
                let shaped = shape_harmonics(
                    up,
                    drive_gain,
                    config.even_odd_balance,
                    config.tilt_bias,
                    config.mode,
                );
                acc = self.aa_lp_down.process(shaped);
            }
            acc
        };
        self.prev_hp_sample = hp;

        let harmonics_only = (excited_raw - hp * comp) * comp;
        let dc_clean = if config.dc_block_enabled {
            self.dc_block.process(harmonics_only)
        } else {
            harmonics_only
        };

        let shelved = self.post_shelf.process(dry);
        let blended = dry * (1.0 - blend) + (shelved + dc_clean) * blend;
        let out = clamp_f64(sanitize_sample(blended * trim), -4.0, 4.0);
        (out, dc_clean)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct StereoHighShelfExciter {
    config: HighShelfExciterConfig,
    left: ExciterChannel,
    right: ExciterChannel,
    peak_in: f64,
    peak_out: f64,
    sum_sq_out: f64,
    sum_sq_harm: f64,
    processed_frames: u64,
}

impl StereoHighShelfExciter {
    pub fn new(config: HighShelfExciterConfig) -> Result<Self, ExciterError> {
        config.validate()?;
        Ok(Self {
            left: ExciterChannel::new(&config),
            right: ExciterChannel::new(&config),
            config,
            peak_in: 0.0,
            peak_out: 0.0,
            sum_sq_out: 0.0,
            sum_sq_harm: 0.0,
            processed_frames: 0,
        })
    }

    pub fn config(&self) -> HighShelfExciterConfig {
        self.config
    }

    pub fn set_config(&mut self, config: HighShelfExciterConfig) -> Result<(), ExciterError> {
        config.validate()?;
        self.config = config;
        self.left.update_filters(&self.config);
        self.right.update_filters(&self.config);
        Ok(())
    }

    pub fn snap_parameters(&mut self) {
        self.left.snap_smoothers(&self.config);
        self.right.snap_smoothers(&self.config);
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
        self.reset_metrics();
    }

    pub fn reset_metrics(&mut self) {
        self.peak_in = 0.0;
        self.peak_out = 0.0;
        self.sum_sq_out = 0.0;
        self.sum_sq_harm = 0.0;
        self.processed_frames = 0;
    }

    pub fn latency_samples(&self) -> usize {
        self.config.oversampling.latency_samples()
    }

    #[inline]
    pub fn process_sample_mono(&mut self, input: f64) -> f64 {
        let s = sanitize_sample(input);
        if self.config.bypass {
            self.record_mono_metrics(s, s, 0.0);
            return s;
        }
        let (out, harm) = self.left.process_sample(s, &self.config);
        self.record_mono_metrics(s, out, harm);
        out
    }

    #[inline]
    pub fn process_frame(&mut self, left_in: f64, right_in: f64) -> (f64, f64) {
        let l = sanitize_sample(left_in);
        let r = sanitize_sample(right_in);
        if self.config.bypass {
            self.record_stereo_metrics(l, r, l, r, 0.0, 0.0);
            return (l, r);
        }
        let (l_out, l_harm) = self.left.process_sample(l, &self.config);
        let (r_out, r_harm) = self.right.process_sample(r, &self.config);
        self.record_stereo_metrics(l, r, l_out, r_out, l_harm, r_harm);
        (l_out, r_out)
    }

    pub fn process_block_mono(&mut self, buffer: &mut [f64]) {
        for sample in buffer.iter_mut() {
            *sample = self.process_sample_mono(*sample);
        }
    }

    pub fn process_block_stereo(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
    ) -> Result<(), ExciterError> {
        if left.len() != right.len() {
            return Err(ExciterError::BufferLengthMismatch);
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (lo, ro) = self.process_frame(*l, *r);
            *l = lo;
            *r = ro;
        }
        Ok(())
    }

    pub fn metrics(&self) -> ExciterMetrics {
        if self.processed_frames == 0 {
            return ExciterMetrics::default();
        }
        let inv = 1.0 / (self.processed_frames as f64);
        let rms_out = sqrt_f64(self.sum_sq_out * inv);
        let harmonic_rms_est = sqrt_f64(self.sum_sq_harm * inv);
        let crest_factor_db = if rms_out > EPSILON {
            linear_to_db(self.peak_out / rms_out)
        } else {
            0.0
        };
        ExciterMetrics {
            peak_in: self.peak_in,
            peak_out: self.peak_out,
            rms_out,
            harmonic_rms_est,
            crest_factor_db,
            processed_frames: self.processed_frames,
        }
    }

    #[inline]
    fn record_mono_metrics(&mut self, input: f64, output: f64, harm: f64) {
        self.peak_in = max_f64(self.peak_in, abs_f64(input));
        self.peak_out = max_f64(self.peak_out, abs_f64(output));
        self.sum_sq_out += output * output;
        self.sum_sq_harm += harm * harm;
        self.processed_frames = self.processed_frames.saturating_add(1);
    }

    #[inline]
    fn record_stereo_metrics(
        &mut self,
        l_in: f64,
        r_in: f64,
        l_out: f64,
        r_out: f64,
        l_harm: f64,
        r_harm: f64,
    ) {
        self.peak_in = max_f64(self.peak_in, max_f64(abs_f64(l_in), abs_f64(r_in)));
        self.peak_out = max_f64(self.peak_out, max_f64(abs_f64(l_out), abs_f64(r_out)));
        self.sum_sq_out += 0.5 * (l_out * l_out + r_out * r_out);
        self.sum_sq_harm += 0.5 * (l_harm * l_harm + r_harm * r_harm);
        self.processed_frames = self.processed_frames.saturating_add(1);
    }
}

#[cfg(test)]
mod tests;

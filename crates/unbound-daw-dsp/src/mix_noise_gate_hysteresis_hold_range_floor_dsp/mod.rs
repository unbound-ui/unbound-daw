#![cfg_attr(not(test), no_std)]

use core::error::Error;
use core::fmt::{Display, Formatter, Result as FmtResult};

const PI: f64 = core::f64::consts::PI;
const TAU: f64 = core::f64::consts::TAU;
const LN_2: f64 = core::f64::consts::LN_2;
const LN_10: f64 = core::f64::consts::LN_10;
const DENORMAL_FLOOR: f64 = 1.0e-30;
const MIN_LINEAR_LEVEL: f64 = 1.0e-12;
const OPEN_SNAP_EPS: f64 = 1.0e-4;
const CLOSE_SNAP_EPS: f64 = 1.0e-5;
const MIN_SAMPLE_RATE_HZ: f64 = 8000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384000.0;
const MIN_THRESHOLD_DB: f64 = -100.0;
const MAX_THRESHOLD_DB: f64 = 0.0;
const MIN_RANGE_FLOOR_DB: f64 = -96.0;
const MAX_RANGE_FLOOR_DB: f64 = 0.0;
const MIN_ATTACK_MS: f64 = 0.01;
const MAX_ATTACK_MS: f64 = 500.0;
const MIN_HOLD_MS: f64 = 0.0;
const MAX_HOLD_MS: f64 = 5000.0;
const MIN_RELEASE_MS: f64 = 1.0;
const MAX_RELEASE_MS: f64 = 10000.0;
const MIN_DETECTOR_MS: f64 = 1.0;
const MAX_DETECTOR_MS: f64 = 250.0;
const MIN_SIDECHAIN_FREQ_HZ: f64 = 20.0;
const MIN_SIDECHAIN_Q: f64 = 0.2;
const MAX_SIDECHAIN_Q: f64 = 12.0;
const MIN_SIDECHAIN_TRIM_DB: f64 = -24.0;
const MAX_SIDECHAIN_TRIM_DB: f64 = 24.0;

#[inline]
fn abs_f64(value: f64) -> f64 {
    if value < 0.0 { -value } else { value }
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
fn min_f64(a: f64, b: f64) -> f64 {
    if a < b { a } else { b }
}

#[inline]
fn max_f64(a: f64, b: f64) -> f64 {
    if a > b { a } else { b }
}

#[inline]
fn sanitize_sample(value: f64) -> f64 {
    if value.is_finite() {
        flush_denormal(value)
    } else {
        0.0
    }
}

#[inline]
fn flush_denormal(value: f64) -> f64 {
    if abs_f64(value) < DENORMAL_FLOOR {
        0.0
    } else {
        value
    }
}

fn floor_f64(value: f64) -> f64 {
    if !value.is_finite() {
        return value;
    }
    let truncated = value as i64;
    let tf = truncated as f64;
    if value < tf { tf - 1.0 } else { tf }
}

fn sqrt_f64(value: f64) -> f64 {
    if value <= 0.0 || !value.is_finite() {
        return 0.0;
    }
    let mut guess = if value >= 1.0 { value } else { 1.0 };
    let mut iter = 0;
    while iter < 32 {
        let next = 0.5 * (guess + value / guess);
        if abs_f64(next - guess) <= 1.0e-15 * max_f64(1.0, next) {
            return next;
        }
        guess = next;
        iter += 1;
    }
    guess
}

fn sin_cos_f64(angle: f64) -> (f64, f64) {
    let wrapped = angle - TAU * floor_f64((angle + PI) / TAU);
    let mut x = wrapped;
    let mut sign_sin = 1.0;
    let mut sign_cos = 1.0;
    if x > PI * 0.5 {
        x = PI - x;
        sign_cos = -1.0;
    } else if x < -PI * 0.5 {
        x = -PI - x;
        sign_cos = -1.0;
    }
    if x < 0.0 {
        x = -x;
        sign_sin = -1.0;
    }
    let x2 = x * x;
    let mut sin_term = x;
    let mut sin_sum = x;
    let mut cos_term = 1.0;
    let mut cos_sum = 1.0;
    let mut k = 1;
    while k <= 10 {
        let fk = k as f64;
        sin_term *= -x2 / ((2.0 * fk) * (2.0 * fk + 1.0));
        sin_sum += sin_term;
        cos_term *= -x2 / ((2.0 * fk - 1.0) * (2.0 * fk));
        cos_sum += cos_term;
        k += 1;
    }
    (sign_sin * sin_sum, sign_cos * cos_sum)
}

fn exp_f64(value: f64) -> f64 {
    if value <= -700.0 {
        return 0.0;
    }
    if value >= 700.0 {
        return f64::INFINITY;
    }
    let k = floor_f64(value / LN_2 + 0.5) as i32;
    let r = value - (k as f64) * LN_2;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1;
    while n <= 16 {
        term *= r / (n as f64);
        sum += term;
        n += 1;
    }
    let mut scale = sum;
    if k >= 0 {
        let mut i = 0;
        while i < k {
            scale *= 2.0;
            i += 1;
        }
    } else {
        let mut i = 0;
        let limit = -k;
        while i < limit {
            scale *= 0.5;
            i += 1;
        }
    }
    scale
}

fn ln_f64(value: f64) -> f64 {
    if value <= 0.0 {
        return f64::NEG_INFINITY;
    }
    if !value.is_finite() {
        return f64::INFINITY;
    }
    let mut mantissa = value;
    let mut exponent: i32 = 0;
    while mantissa >= 2.0 {
        mantissa *= 0.5;
        exponent += 1;
    }
    while mantissa < 1.0 {
        mantissa *= 2.0;
        exponent -= 1;
    }
    let y = (mantissa - 1.0) / (mantissa + 1.0);
    let y2 = y * y;
    let mut term = y;
    let mut sum = y;
    let mut k = 1;
    while k <= 24 {
        term *= y2;
        sum += term / ((2 * k + 1) as f64);
        k += 1;
    }
    2.0 * sum + (exponent as f64) * LN_2
}

#[inline]
fn pow10_f64(value: f64) -> f64 {
    exp_f64(value * LN_10)
}

#[inline]
fn log10_f64(value: f64) -> f64 {
    ln_f64(value) / LN_10
}

#[inline]
fn db_to_linear(db: f64) -> f64 {
    pow10_f64(db * 0.05)
}

#[inline]
fn linear_to_db(linear: f64) -> f64 {
    let safe = max_f64(linear, MIN_LINEAR_LEVEL);
    20.0 * log10_f64(safe)
}

fn time_ms_to_coeff(time_ms: f64, sample_rate_hz: f64) -> f64 {
    let seconds = max_f64(time_ms, 0.001) * 0.001;
    let tau_samples = max_f64(seconds * sample_rate_hz, 1.0);
    exp_f64(-1.0 / tau_samples)
}

fn time_ms_to_samples(time_ms: f64, sample_rate_hz: f64) -> u64 {
    if time_ms <= 0.0 {
        return 0;
    }
    let raw = time_ms * 0.001 * sample_rate_hz;
    if raw <= 0.0 {
        0
    } else {
        floor_f64(raw + 0.5) as u64
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum GateDspError {
    InvalidSampleRate { value: f64 },
    InvalidOpenThreshold { value_db: f64 },
    InvalidCloseThreshold { value_db: f64 },
    HysteresisOrderViolation { open_db: f64, close_db: f64 },
    InvalidRangeFloor { value_db: f64 },
    InvalidAttackMs { value_ms: f64 },
    InvalidHoldMs { value_ms: f64 },
    InvalidReleaseMs { value_ms: f64 },
    InvalidDetectorMs { value_ms: f64 },
    InvalidSidechainCutoff { freq_hz: f64, nyquist_hz: f64 },
    InvalidSidechainOrder { hpf_hz: f64, lpf_hz: f64 },
    InvalidSidechainQ { value: f64 },
    InvalidSidechainTrimDb { value_db: f64 },
    InvalidMix { value: f64 },
    InvalidStereoLink { value: f64 },
}

impl Display for GateDspError {
    fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
        match *self {
            Self::InvalidSampleRate { value } => {
                write!(
                    f,
                    "采样率超出允许范围（8000 Hz 至 384000 Hz）：{value:.2} Hz"
                )
            }
            Self::InvalidOpenThreshold { value_db } => {
                write!(
                    f,
                    "开门阈值超出允许范围（-100.0 dB 至 0.0 dB）：{value_db:.2} dB"
                )
            }
            Self::InvalidCloseThreshold { value_db } => {
                write!(
                    f,
                    "关门阈值超出允许范围（-100.0 dB 至 0.0 dB）：{value_db:.2} dB"
                )
            }
            Self::HysteresisOrderViolation { open_db, close_db } => {
                write!(
                    f,
                    "迟滞阈值顺序无效：关门阈值（{close_db:.2} dB）必须小于或等于开门阈值（{open_db:.2} dB）"
                )
            }
            Self::InvalidRangeFloor { value_db } => {
                write!(
                    f,
                    "最小衰减下限超出允许范围（-96.0 dB 至 0.0 dB）：{value_db:.2} dB"
                )
            }
            Self::InvalidAttackMs { value_ms } => {
                write!(
                    f,
                    "启动时间超出允许范围（0.01 ms 至 500.0 ms）：{value_ms:.3} ms"
                )
            }
            Self::InvalidHoldMs { value_ms } => {
                write!(
                    f,
                    "保持时间超出允许范围（0.0 ms 至 5000.0 ms）：{value_ms:.2} ms"
                )
            }
            Self::InvalidReleaseMs { value_ms } => {
                write!(
                    f,
                    "释放时间超出允许范围（1.0 ms 至 10000.0 ms）：{value_ms:.2} ms"
                )
            }
            Self::InvalidDetectorMs { value_ms } => {
                write!(
                    f,
                    "检波窗口超出允许范围（1.0 ms 至 250.0 ms）：{value_ms:.2} ms"
                )
            }
            Self::InvalidSidechainCutoff {
                freq_hz,
                nyquist_hz,
            } => {
                write!(
                    f,
                    "侧链滤波截止频率超出允许范围（20.0 Hz 至 {:.2} Hz）：{freq_hz:.2} Hz",
                    nyquist_hz * 0.96
                )
            }
            Self::InvalidSidechainOrder { hpf_hz, lpf_hz } => {
                write!(
                    f,
                    "侧链带通频率顺序无效：高通截止频率（{hpf_hz:.2} Hz）必须低于低通截止频率（{lpf_hz:.2} Hz）"
                )
            }
            Self::InvalidSidechainQ { value } => {
                write!(
                    f,
                    "侧链滤波器品质因数超出允许范围（0.2 至 12.0）：{value:.3}"
                )
            }
            Self::InvalidSidechainTrimDb { value_db } => {
                write!(
                    f,
                    "侧链增益微调超出允许范围（-24.0 dB 至 24.0 dB）：{value_db:.2} dB"
                )
            }
            Self::InvalidMix { value } => {
                write!(f, "干湿混合比例超出允许范围（0.0 至 1.0）：{value:.3}")
            }
            Self::InvalidStereoLink { value } => {
                write!(f, "立体声联动系数超出允许范围（0.0 至 1.0）：{value:.3}")
            }
        }
    }
}

impl Error for GateDspError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GateState {
    Closed,
    Opening,
    Open,
    Holding,
    Closing,
}

impl GateState {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Closed => "关闭",
            Self::Opening => "开启中",
            Self::Open => "开启",
            Self::Holding => "保持中",
            Self::Closing => "关闭中",
        }
    }

    pub fn is_open_or_holding(self) -> bool {
        matches!(self, Self::Open | Self::Holding)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DetectionMode {
    Peak,
    Rms,
    Hybrid,
}

impl DetectionMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Peak => "峰值检波",
            Self::Rms => "有效值检波",
            Self::Hybrid => "混合检波",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SidechainSource {
    Internal,
    External,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StereoLinkMode {
    Max,
    Average,
    WeightedLink,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SidechainFilterConfig {
    pub hpf_enabled: bool,
    pub hpf_freq_hz: f64,
    pub hpf_q: f64,
    pub lpf_enabled: bool,
    pub lpf_freq_hz: f64,
    pub lpf_q: f64,
    pub trim_db: f64,
}

impl SidechainFilterConfig {
    pub fn bypassed() -> Self {
        Self {
            hpf_enabled: false,
            hpf_freq_hz: 80.0,
            hpf_q: 0.707_106_781_186_547_6,
            lpf_enabled: false,
            lpf_freq_hz: 8000.0,
            lpf_q: 0.707_106_781_186_547_6,
            trim_db: 0.0,
        }
    }

    pub fn bandpass(hpf_freq_hz: f64, lpf_freq_hz: f64) -> Self {
        Self {
            hpf_enabled: true,
            hpf_freq_hz,
            hpf_q: 0.707_106_781_186_547_6,
            lpf_enabled: true,
            lpf_freq_hz,
            lpf_q: 0.707_106_781_186_547_6,
            trim_db: 0.0,
        }
    }

    pub fn validate(&self, sample_rate_hz: f64) -> Result<(), GateDspError> {
        let nyquist = sample_rate_hz * 0.5;
        let max_cutoff = nyquist * 0.96;
        if !self.hpf_q.is_finite() || self.hpf_q < MIN_SIDECHAIN_Q || self.hpf_q > MAX_SIDECHAIN_Q {
            return Err(GateDspError::InvalidSidechainQ { value: self.hpf_q });
        }
        if !self.lpf_q.is_finite() || self.lpf_q < MIN_SIDECHAIN_Q || self.lpf_q > MAX_SIDECHAIN_Q {
            return Err(GateDspError::InvalidSidechainQ { value: self.lpf_q });
        }
        if !self.trim_db.is_finite()
            || self.trim_db < MIN_SIDECHAIN_TRIM_DB
            || self.trim_db > MAX_SIDECHAIN_TRIM_DB
        {
            return Err(GateDspError::InvalidSidechainTrimDb {
                value_db: self.trim_db,
            });
        }
        if self.hpf_enabled
            && (!self.hpf_freq_hz.is_finite()
                || self.hpf_freq_hz < MIN_SIDECHAIN_FREQ_HZ
                || self.hpf_freq_hz > max_cutoff)
        {
            return Err(GateDspError::InvalidSidechainCutoff {
                freq_hz: self.hpf_freq_hz,
                nyquist_hz: nyquist,
            });
        }
        if self.lpf_enabled
            && (!self.lpf_freq_hz.is_finite()
                || self.lpf_freq_hz < MIN_SIDECHAIN_FREQ_HZ
                || self.lpf_freq_hz > max_cutoff)
        {
            return Err(GateDspError::InvalidSidechainCutoff {
                freq_hz: self.lpf_freq_hz,
                nyquist_hz: nyquist,
            });
        }
        if self.hpf_enabled && self.lpf_enabled && self.hpf_freq_hz >= self.lpf_freq_hz {
            return Err(GateDspError::InvalidSidechainOrder {
                hpf_hz: self.hpf_freq_hz,
                lpf_hz: self.lpf_freq_hz,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct BiquadCoeffs {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
}

impl BiquadCoeffs {
    fn identity() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
        }
    }

    fn highpass(freq_hz: f64, q: f64, sample_rate_hz: f64) -> Self {
        let omega = TAU * freq_hz / sample_rate_hz;
        let (sin_w, cos_w) = sin_cos_f64(omega);
        let alpha = sin_w / (2.0 * q);
        let inv_a0 = 1.0 / (1.0 + alpha);
        let half = (1.0 + cos_w) * 0.5;
        Self {
            b0: half * inv_a0,
            b1: -(1.0 + cos_w) * inv_a0,
            b2: half * inv_a0,
            a1: (-2.0 * cos_w) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
        }
    }

    fn lowpass(freq_hz: f64, q: f64, sample_rate_hz: f64) -> Self {
        let omega = TAU * freq_hz / sample_rate_hz;
        let (sin_w, cos_w) = sin_cos_f64(omega);
        let alpha = sin_w / (2.0 * q);
        let inv_a0 = 1.0 / (1.0 + alpha);
        let half = (1.0 - cos_w) * 0.5;
        Self {
            b0: half * inv_a0,
            b1: (1.0 - cos_w) * inv_a0,
            b2: half * inv_a0,
            a1: (-2.0 * cos_w) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
        }
    }

    fn magnitude_at(&self, freq_hz: f64, sample_rate_hz: f64) -> f64 {
        let w = TAU * freq_hz / sample_rate_hz;
        let (sin1, cos1) = sin_cos_f64(w);
        let (sin2, cos2) = sin_cos_f64(2.0 * w);
        let num_re = self.b0 + self.b1 * cos1 + self.b2 * cos2;
        let num_im = -(self.b1 * sin1 + self.b2 * sin2);
        let den_re = 1.0 + self.a1 * cos1 + self.a2 * cos2;
        let den_im = -(self.a1 * sin1 + self.a2 * sin2);
        let num_sq = num_re * num_re + num_im * num_im;
        let den_sq = max_f64(den_re * den_re + den_im * den_im, DENORMAL_FLOOR);
        sqrt_f64(num_sq / den_sq)
    }
}

#[derive(Debug, Clone, Copy)]
struct BiquadState {
    z1: f64,
    z2: f64,
}

impl BiquadState {
    fn zeroed() -> Self {
        Self { z1: 0.0, z2: 0.0 }
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    #[inline]
    fn process(&mut self, coeffs: &BiquadCoeffs, input: f64) -> f64 {
        let out = flush_denormal(coeffs.b0 * input + self.z1);
        self.z1 = flush_denormal(coeffs.b1 * input - coeffs.a1 * out + self.z2);
        self.z2 = flush_denormal(coeffs.b2 * input - coeffs.a2 * out);
        out
    }
}

#[derive(Debug, Clone, Copy)]
pub struct SidechainFilter {
    hpf_enabled: bool,
    lpf_enabled: bool,
    hpf_coeffs: BiquadCoeffs,
    lpf_coeffs: BiquadCoeffs,
    trim_linear: f64,
    hpf_left: BiquadState,
    hpf_right: BiquadState,
    lpf_left: BiquadState,
    lpf_right: BiquadState,
}

impl SidechainFilter {
    pub fn from_config(
        config: &SidechainFilterConfig,
        sample_rate_hz: f64,
    ) -> Result<Self, GateDspError> {
        if !sample_rate_hz.is_finite()
            || sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(GateDspError::InvalidSampleRate {
                value: sample_rate_hz,
            });
        }
        config.validate(sample_rate_hz)?;
        let hpf_coeffs = if config.hpf_enabled {
            BiquadCoeffs::highpass(config.hpf_freq_hz, config.hpf_q, sample_rate_hz)
        } else {
            BiquadCoeffs::identity()
        };
        let lpf_coeffs = if config.lpf_enabled {
            BiquadCoeffs::lowpass(config.lpf_freq_hz, config.lpf_q, sample_rate_hz)
        } else {
            BiquadCoeffs::identity()
        };
        Ok(Self {
            hpf_enabled: config.hpf_enabled,
            lpf_enabled: config.lpf_enabled,
            hpf_coeffs,
            lpf_coeffs,
            trim_linear: db_to_linear(config.trim_db),
            hpf_left: BiquadState::zeroed(),
            hpf_right: BiquadState::zeroed(),
            lpf_left: BiquadState::zeroed(),
            lpf_right: BiquadState::zeroed(),
        })
    }

    pub fn update_coeffs(&mut self, config: &SidechainFilterConfig, sample_rate_hz: f64) {
        self.hpf_enabled = config.hpf_enabled;
        self.lpf_enabled = config.lpf_enabled;
        self.hpf_coeffs = if config.hpf_enabled {
            BiquadCoeffs::highpass(config.hpf_freq_hz, config.hpf_q, sample_rate_hz)
        } else {
            BiquadCoeffs::identity()
        };
        self.lpf_coeffs = if config.lpf_enabled {
            BiquadCoeffs::lowpass(config.lpf_freq_hz, config.lpf_q, sample_rate_hz)
        } else {
            BiquadCoeffs::identity()
        };
        self.trim_linear = db_to_linear(config.trim_db);
    }

    pub fn reset(&mut self) {
        self.hpf_left.reset();
        self.hpf_right.reset();
        self.lpf_left.reset();
        self.lpf_right.reset();
    }

    #[inline]
    pub fn process_left(&mut self, input: f64) -> f64 {
        let mut x = sanitize_sample(input);
        if self.hpf_enabled {
            x = self.hpf_left.process(&self.hpf_coeffs, x);
        }
        if self.lpf_enabled {
            x = self.lpf_left.process(&self.lpf_coeffs, x);
        }
        flush_denormal(x * self.trim_linear)
    }

    #[inline]
    pub fn process_right(&mut self, input: f64) -> f64 {
        let mut x = sanitize_sample(input);
        if self.hpf_enabled {
            x = self.hpf_right.process(&self.hpf_coeffs, x);
        }
        if self.lpf_enabled {
            x = self.lpf_right.process(&self.lpf_coeffs, x);
        }
        flush_denormal(x * self.trim_linear)
    }

    pub fn magnitude_response_linear(&self, freq_hz: f64, sample_rate_hz: f64) -> f64 {
        let mut mag = self.trim_linear;
        if self.hpf_enabled {
            mag *= self.hpf_coeffs.magnitude_at(freq_hz, sample_rate_hz);
        }
        if self.lpf_enabled {
            mag *= self.lpf_coeffs.magnitude_at(freq_hz, sample_rate_hz);
        }
        mag
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NoiseGateConfig {
    pub sample_rate_hz: f64,
    pub open_threshold_db: f64,
    pub close_threshold_db: f64,
    pub range_floor_db: f64,
    pub attack_ms: f64,
    pub hold_ms: f64,
    pub release_ms: f64,
    pub detection_mode: DetectionMode,
    pub rms_window_ms: f64,
    pub sidechain_source: SidechainSource,
    pub sidechain_filter: SidechainFilterConfig,
    pub sidechain_listen: bool,
    pub stereo_link_mode: StereoLinkMode,
    pub stereo_link_amount: f64,
    pub dry_wet_mix: f64,
}

impl NoiseGateConfig {
    pub fn new_default(sample_rate_hz: f64) -> Self {
        Self {
            sample_rate_hz,
            open_threshold_db: -30.0,
            close_threshold_db: -36.0,
            range_floor_db: -48.0,
            attack_ms: 0.5,
            hold_ms: 40.0,
            release_ms: 120.0,
            detection_mode: DetectionMode::Peak,
            rms_window_ms: 10.0,
            sidechain_source: SidechainSource::Internal,
            sidechain_filter: SidechainFilterConfig::bypassed(),
            sidechain_listen: false,
            stereo_link_mode: StereoLinkMode::Max,
            stereo_link_amount: 1.0,
            dry_wet_mix: 1.0,
        }
    }

    pub fn validate(&self) -> Result<(), GateDspError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(GateDspError::InvalidSampleRate {
                value: self.sample_rate_hz,
            });
        }
        if !self.open_threshold_db.is_finite()
            || self.open_threshold_db < MIN_THRESHOLD_DB
            || self.open_threshold_db > MAX_THRESHOLD_DB
        {
            return Err(GateDspError::InvalidOpenThreshold {
                value_db: self.open_threshold_db,
            });
        }
        if !self.close_threshold_db.is_finite()
            || self.close_threshold_db < MIN_THRESHOLD_DB
            || self.close_threshold_db > MAX_THRESHOLD_DB
        {
            return Err(GateDspError::InvalidCloseThreshold {
                value_db: self.close_threshold_db,
            });
        }
        if self.close_threshold_db > self.open_threshold_db {
            return Err(GateDspError::HysteresisOrderViolation {
                open_db: self.open_threshold_db,
                close_db: self.close_threshold_db,
            });
        }
        if !self.range_floor_db.is_finite()
            || self.range_floor_db < MIN_RANGE_FLOOR_DB
            || self.range_floor_db > MAX_RANGE_FLOOR_DB
        {
            return Err(GateDspError::InvalidRangeFloor {
                value_db: self.range_floor_db,
            });
        }
        if !self.attack_ms.is_finite()
            || self.attack_ms < MIN_ATTACK_MS
            || self.attack_ms > MAX_ATTACK_MS
        {
            return Err(GateDspError::InvalidAttackMs {
                value_ms: self.attack_ms,
            });
        }
        if !self.hold_ms.is_finite() || self.hold_ms < MIN_HOLD_MS || self.hold_ms > MAX_HOLD_MS {
            return Err(GateDspError::InvalidHoldMs {
                value_ms: self.hold_ms,
            });
        }
        if !self.release_ms.is_finite()
            || self.release_ms < MIN_RELEASE_MS
            || self.release_ms > MAX_RELEASE_MS
        {
            return Err(GateDspError::InvalidReleaseMs {
                value_ms: self.release_ms,
            });
        }
        if !self.rms_window_ms.is_finite()
            || self.rms_window_ms < MIN_DETECTOR_MS
            || self.rms_window_ms > MAX_DETECTOR_MS
        {
            return Err(GateDspError::InvalidDetectorMs {
                value_ms: self.rms_window_ms,
            });
        }
        if !self.stereo_link_amount.is_finite()
            || self.stereo_link_amount < 0.0
            || self.stereo_link_amount > 1.0
        {
            return Err(GateDspError::InvalidStereoLink {
                value: self.stereo_link_amount,
            });
        }
        if !self.dry_wet_mix.is_finite() || self.dry_wet_mix < 0.0 || self.dry_wet_mix > 1.0 {
            return Err(GateDspError::InvalidMix {
                value: self.dry_wet_mix,
            });
        }
        self.sidechain_filter.validate(self.sample_rate_hz)?;
        Ok(())
    }

    pub fn hysteresis_width_db(&self) -> f64 {
        self.open_threshold_db - self.close_threshold_db
    }

    pub fn open_threshold_linear(&self) -> f64 {
        db_to_linear(self.open_threshold_db)
    }

    pub fn close_threshold_linear(&self) -> f64 {
        db_to_linear(self.close_threshold_db)
    }

    pub fn range_floor_linear(&self) -> f64 {
        db_to_linear(self.range_floor_db)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GateTelemetry {
    pub state: GateState,
    pub detector_level_db: f64,
    pub gain_linear: f64,
    pub gain_reduction_db: f64,
    pub hold_remaining_samples: u64,
    pub open_transitions: u64,
    pub close_transitions: u64,
}

#[derive(Debug, Clone, Copy)]
struct EnvelopeDetector {
    peak_level: f64,
    rms_squared: f64,
    rms_coeff: f64,
    peak_release_coeff: f64,
}

impl EnvelopeDetector {
    fn new(rms_window_ms: f64, sample_rate_hz: f64) -> Self {
        Self {
            peak_level: 0.0,
            rms_squared: 0.0,
            rms_coeff: time_ms_to_coeff(rms_window_ms, sample_rate_hz),
            peak_release_coeff: time_ms_to_coeff(max_f64(rms_window_ms, 5.0), sample_rate_hz),
        }
    }

    fn update_timing(&mut self, rms_window_ms: f64, sample_rate_hz: f64) {
        self.rms_coeff = time_ms_to_coeff(rms_window_ms, sample_rate_hz);
        self.peak_release_coeff = time_ms_to_coeff(max_f64(rms_window_ms, 5.0), sample_rate_hz);
    }

    fn reset(&mut self) {
        self.peak_level = 0.0;
        self.rms_squared = 0.0;
    }

    #[inline]
    fn tick(&mut self, sample: f64, mode: DetectionMode) -> f64 {
        let rectified = abs_f64(sanitize_sample(sample));
        if rectified >= self.peak_level {
            self.peak_level = rectified;
        } else {
            self.peak_level = flush_denormal(
                self.peak_release_coeff * self.peak_level
                    + (1.0 - self.peak_release_coeff) * rectified,
            );
        }
        let sq = rectified * rectified;
        self.rms_squared =
            flush_denormal(self.rms_coeff * self.rms_squared + (1.0 - self.rms_coeff) * sq);
        let rms = sqrt_f64(self.rms_squared);
        match mode {
            DetectionMode::Peak => self.peak_level,
            DetectionMode::Rms => rms,
            DetectionMode::Hybrid => max_f64(self.peak_level * 0.65, rms),
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct GateChannelCore {
    state: GateState,
    gain_linear: f64,
    hold_remaining: u64,
    last_detector_db: f64,
    open_transitions: u64,
    close_transitions: u64,
}

impl GateChannelCore {
    fn new(floor_linear: f64) -> Self {
        Self {
            state: GateState::Closed,
            gain_linear: floor_linear,
            hold_remaining: 0,
            last_detector_db: MIN_THRESHOLD_DB,
            open_transitions: 0,
            close_transitions: 0,
        }
    }

    fn reset(&mut self, floor_linear: f64) {
        self.state = GateState::Closed;
        self.gain_linear = floor_linear;
        self.hold_remaining = 0;
        self.last_detector_db = MIN_THRESHOLD_DB;
        self.open_transitions = 0;
        self.close_transitions = 0;
    }

    #[inline]
    fn step(
        &mut self,
        detector_level: f64,
        open_db: f64,
        close_db: f64,
        floor_linear: f64,
        attack_coeff: f64,
        release_coeff: f64,
        hold_samples: u64,
    ) -> f64 {
        let level_db = linear_to_db(detector_level);
        self.last_detector_db = level_db;

        match self.state {
            GateState::Closed => {
                if level_db >= open_db {
                    self.state = GateState::Opening;
                    self.open_transitions = self.open_transitions.saturating_add(1);
                }
            }
            GateState::Opening => {
                if self.gain_linear >= 1.0 - OPEN_SNAP_EPS {
                    self.gain_linear = 1.0;
                    self.state = GateState::Open;
                    self.hold_remaining = hold_samples;
                }
            }
            GateState::Open => {
                if level_db >= close_db {
                    self.hold_remaining = hold_samples;
                } else if hold_samples > 0 {
                    self.state = GateState::Holding;
                    self.hold_remaining = hold_samples.saturating_sub(1);
                } else {
                    self.state = GateState::Closing;
                    self.close_transitions = self.close_transitions.saturating_add(1);
                }
            }
            GateState::Holding => {
                if level_db >= close_db {
                    self.state = GateState::Open;
                    self.hold_remaining = hold_samples;
                } else if self.hold_remaining == 0 {
                    self.state = GateState::Closing;
                    self.close_transitions = self.close_transitions.saturating_add(1);
                } else {
                    self.hold_remaining = self.hold_remaining.saturating_sub(1);
                }
            }
            GateState::Closing => {
                if level_db >= open_db {
                    self.state = GateState::Opening;
                    self.open_transitions = self.open_transitions.saturating_add(1);
                } else if self.gain_linear <= floor_linear + CLOSE_SNAP_EPS {
                    self.gain_linear = floor_linear;
                    self.state = GateState::Closed;
                }
            }
        }

        let target = match self.state {
            GateState::Opening | GateState::Open | GateState::Holding => 1.0,
            GateState::Closing | GateState::Closed => floor_linear,
        };

        let coeff = if target > self.gain_linear {
            attack_coeff
        } else {
            release_coeff
        };

        self.gain_linear = coeff * self.gain_linear + (1.0 - coeff) * target;
        if self.state == GateState::Opening && self.gain_linear >= 1.0 - OPEN_SNAP_EPS {
            self.gain_linear = 1.0;
            self.state = GateState::Open;
            self.hold_remaining = hold_samples;
        } else if self.state == GateState::Closing
            && self.gain_linear <= floor_linear + CLOSE_SNAP_EPS
        {
            self.gain_linear = floor_linear;
            self.state = GateState::Closed;
        } else if self.state == GateState::Closed {
            self.gain_linear = floor_linear;
        } else if matches!(self.state, GateState::Open | GateState::Holding) {
            self.gain_linear = 1.0;
        }

        self.gain_linear = clamp_f64(self.gain_linear, floor_linear, 1.0);
        self.gain_linear
    }
}

#[derive(Debug, Clone, Copy)]
pub struct NoiseGateProcessor {
    config: NoiseGateConfig,
    sidechain_filter: SidechainFilter,
    detector_left: EnvelopeDetector,
    detector_right: EnvelopeDetector,
    core_left: GateChannelCore,
    core_right: GateChannelCore,
    attack_coeff: f64,
    release_coeff: f64,
    hold_samples: u64,
    floor_linear: f64,
}

impl NoiseGateProcessor {
    pub fn new(config: NoiseGateConfig) -> Result<Self, GateDspError> {
        config.validate()?;
        let sidechain_filter =
            SidechainFilter::from_config(&config.sidechain_filter, config.sample_rate_hz)?;
        let floor_linear = config.range_floor_linear();
        Ok(Self {
            config,
            sidechain_filter,
            detector_left: EnvelopeDetector::new(config.rms_window_ms, config.sample_rate_hz),
            detector_right: EnvelopeDetector::new(config.rms_window_ms, config.sample_rate_hz),
            core_left: GateChannelCore::new(floor_linear),
            core_right: GateChannelCore::new(floor_linear),
            attack_coeff: time_ms_to_coeff(config.attack_ms, config.sample_rate_hz),
            release_coeff: time_ms_to_coeff(config.release_ms, config.sample_rate_hz),
            hold_samples: time_ms_to_samples(config.hold_ms, config.sample_rate_hz),
            floor_linear,
        })
    }

    pub fn config(&self) -> &NoiseGateConfig {
        &self.config
    }

    pub fn update_config(&mut self, config: NoiseGateConfig) -> Result<(), GateDspError> {
        config.validate()?;
        self.config = config;
        self.sidechain_filter
            .update_coeffs(&config.sidechain_filter, config.sample_rate_hz);
        self.detector_left
            .update_timing(config.rms_window_ms, config.sample_rate_hz);
        self.detector_right
            .update_timing(config.rms_window_ms, config.sample_rate_hz);
        self.attack_coeff = time_ms_to_coeff(config.attack_ms, config.sample_rate_hz);
        self.release_coeff = time_ms_to_coeff(config.release_ms, config.sample_rate_hz);
        self.hold_samples = time_ms_to_samples(config.hold_ms, config.sample_rate_hz);
        self.floor_linear = config.range_floor_linear();
        self.core_left.gain_linear = clamp_f64(self.core_left.gain_linear, self.floor_linear, 1.0);
        self.core_right.gain_linear =
            clamp_f64(self.core_right.gain_linear, self.floor_linear, 1.0);
        Ok(())
    }

    pub fn reset(&mut self) {
        self.sidechain_filter.reset();
        self.detector_left.reset();
        self.detector_right.reset();
        self.core_left.reset(self.floor_linear);
        self.core_right.reset(self.floor_linear);
    }

    pub fn telemetry(&self) -> GateTelemetry {
        let gain_linear = self.core_left.gain_linear;
        GateTelemetry {
            state: self.core_left.state,
            detector_level_db: self.core_left.last_detector_db,
            gain_linear,
            gain_reduction_db: clamp_f64(
                linear_to_db(gain_linear),
                self.config.range_floor_db,
                0.0,
            ),
            hold_remaining_samples: self.core_left.hold_remaining,
            open_transitions: self.core_left.open_transitions,
            close_transitions: self.core_left.close_transitions,
        }
    }

    pub fn telemetry_right(&self) -> GateTelemetry {
        let gain_linear = self.core_right.gain_linear;
        GateTelemetry {
            state: self.core_right.state,
            detector_level_db: self.core_right.last_detector_db,
            gain_linear,
            gain_reduction_db: clamp_f64(
                linear_to_db(gain_linear),
                self.config.range_floor_db,
                0.0,
            ),
            hold_remaining_samples: self.core_right.hold_remaining,
            open_transitions: self.core_right.open_transitions,
            close_transitions: self.core_right.close_transitions,
        }
    }

    pub fn sidechain_magnitude_linear(&self, freq_hz: f64) -> f64 {
        self.sidechain_filter
            .magnitude_response_linear(freq_hz, self.config.sample_rate_hz)
    }

    #[inline]
    pub fn process_sample(&mut self, input: f64, external_sidechain: Option<f64>) -> f64 {
        let clean_in = sanitize_sample(input);
        let raw_sc = match self.config.sidechain_source {
            SidechainSource::Internal => clean_in,
            SidechainSource::External => match external_sidechain {
                Some(ext) => sanitize_sample(ext),
                None => 0.0,
            },
        };
        let filtered_sc = self.sidechain_filter.process_left(raw_sc);
        let det = self
            .detector_left
            .tick(filtered_sc, self.config.detection_mode);
        let gain = self.core_left.step(
            det,
            self.config.open_threshold_db,
            self.config.close_threshold_db,
            self.floor_linear,
            self.attack_coeff,
            self.release_coeff,
            self.hold_samples,
        );
        if self.config.sidechain_listen {
            return filtered_sc;
        }
        let wet = clean_in * gain;
        let mix = self.config.dry_wet_mix;
        flush_denormal(clean_in * (1.0 - mix) + wet * mix)
    }

    #[inline]
    pub fn process_stereo_frame(
        &mut self,
        left: f64,
        right: f64,
        ext_left: Option<f64>,
        ext_right: Option<f64>,
    ) -> (f64, f64) {
        let clean_l = sanitize_sample(left);
        let clean_r = sanitize_sample(right);
        let raw_sc_l = match self.config.sidechain_source {
            SidechainSource::Internal => clean_l,
            SidechainSource::External => match ext_left {
                Some(ext) => sanitize_sample(ext),
                None => 0.0,
            },
        };
        let raw_sc_r = match self.config.sidechain_source {
            SidechainSource::Internal => clean_r,
            SidechainSource::External => match ext_right {
                Some(ext) => sanitize_sample(ext),
                None => 0.0,
            },
        };
        let sc_l = self.sidechain_filter.process_left(raw_sc_l);
        let sc_r = self.sidechain_filter.process_right(raw_sc_r);
        let det_l = self.detector_left.tick(sc_l, self.config.detection_mode);
        let det_r = self.detector_right.tick(sc_r, self.config.detection_mode);

        let linked_det = match self.config.stereo_link_mode {
            StereoLinkMode::Max => max_f64(det_l, det_r),
            StereoLinkMode::Average => 0.5 * (det_l + det_r),
            StereoLinkMode::WeightedLink => {
                max_f64(det_l, det_r) * 0.7 + 0.3 * min_f64(det_l, det_r)
            }
        };
        let link = self.config.stereo_link_amount;
        let eff_l = det_l * (1.0 - link) + linked_det * link;
        let eff_r = det_r * (1.0 - link) + linked_det * link;

        let gain_l = self.core_left.step(
            eff_l,
            self.config.open_threshold_db,
            self.config.close_threshold_db,
            self.floor_linear,
            self.attack_coeff,
            self.release_coeff,
            self.hold_samples,
        );
        let gain_r = self.core_right.step(
            eff_r,
            self.config.open_threshold_db,
            self.config.close_threshold_db,
            self.floor_linear,
            self.attack_coeff,
            self.release_coeff,
            self.hold_samples,
        );

        if self.config.sidechain_listen {
            return (sc_l, sc_r);
        }
        let mix = self.config.dry_wet_mix;
        let out_l = flush_denormal(clean_l * (1.0 - mix) + (clean_l * gain_l) * mix);
        let out_r = flush_denormal(clean_r * (1.0 - mix) + (clean_r * gain_r) * mix);
        (out_l, out_r)
    }

    pub fn process_mono_block(&mut self, buffer: &mut [f64], external: Option<&[f64]>) {
        for (idx, sample) in buffer.iter_mut().enumerate() {
            let ext = match external {
                Some(slice) => slice.get(idx).copied(),
                None => None,
            };
            *sample = self.process_sample(*sample, ext);
        }
    }

    pub fn process_stereo_block(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
        ext_left: Option<&[f64]>,
        ext_right: Option<&[f64]>,
    ) {
        let len = if left.len() < right.len() {
            left.len()
        } else {
            right.len()
        };
        let mut idx = 0;
        while idx < len {
            let el = match ext_left {
                Some(slice) => slice.get(idx).copied(),
                None => None,
            };
            let er = match ext_right {
                Some(slice) => slice.get(idx).copied(),
                None => None,
            };
            let (out_l, out_r) = self.process_stereo_frame(left[idx], right[idx], el, er);
            left[idx] = out_l;
            right[idx] = out_r;
            idx += 1;
        }
    }
}

#[cfg(test)]
mod tests;

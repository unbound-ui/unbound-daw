#![cfg_attr(not(test), no_std)]

use core::fmt;

const PI_F64: f64 = core::f64::consts::PI;
const TAU_F64: f64 = core::f64::consts::TAU;
const FRAC_PI_2_F64: f64 = core::f64::consts::FRAC_PI_2;
const FRAC_PI_4_F64: f64 = core::f64::consts::FRAC_PI_4;
const LN_2_F64: f64 = core::f64::consts::LN_2;
const LN_10_F64: f64 = core::f64::consts::LN_10;
const MIN_SAMPLE_RATE: f64 = 8_000.0;
const MAX_SAMPLE_RATE: f64 = 768_000.0;
const MIN_CUTOFF_HZ: f64 = 10.0;
const MAX_RESONANCE: f64 = 3.8;
const MAX_DRIVE: f64 = 24.0;
const MIN_OUTPUT_GAIN_DB: f64 = -48.0;
const MAX_OUTPUT_GAIN_DB: f64 = 24.0;
const MIN_SMOOTH_MS: f64 = 0.0;
const MAX_SMOOTH_MS: f64 = 500.0;
const MAX_NR_ITERS: usize = 8;
const NR_TOL: f64 = 1.0e-8;
const DENORMAL_FLOOR: f64 = 1.0e-30;
const MAX_BANK_CHANNELS: usize = 8;

#[inline]
fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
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
fn sanitize_f64(x: f64, sanitized_count: &mut u64) -> f64 {
    if !x.is_finite() {
        *sanitized_count = sanitized_count.saturating_add(1);
        0.0
    } else if abs_f64(x) < DENORMAL_FLOOR {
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

#[inline]
fn round_f64(x: f64) -> f64 {
    if x >= 0.0 {
        floor_f64(x + 0.5)
    } else {
        -floor_f64(-x + 0.5)
    }
}

fn sqrt_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return 0.0;
    }
    let mut y = x;
    if y < 1.0 {
        y = 1.0;
    }
    let bits = x.to_bits();
    let approx = f64::from_bits((bits >> 1) + 0x1ff8_0000_0000_0000);
    if approx.is_finite() && approx > 0.0 {
        y = approx;
    }
    let mut i = 0;
    while i < 6 {
        y = 0.5 * (y + x / y);
        i += 1;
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
    if x > 709.0 {
        return f64::MAX;
    }
    if x < -709.0 {
        return 0.0;
    }
    let k_f = round_f64(x / LN_2_F64);
    let r = x - k_f * LN_2_F64;
    let r2 = r * r;
    let r3 = r2 * r;
    let r4 = r2 * r2;
    let r5 = r4 * r;
    let r6 = r4 * r2;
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
    let k = k_f as i64;
    let shifted_exp = (k + 1023) as u64;
    if shifted_exp == 0 || shifted_exp >= 2047 {
        if k >= 1024 {
            return f64::MAX;
        }
        return 0.0;
    }
    let scale = f64::from_bits(shifted_exp << 52);
    poly * scale
}

fn ln_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return f64::NEG_INFINITY;
    }
    let bits = x.to_bits();
    let exp_bits = ((bits >> 52) & 0x7ff) as i64;
    let e = exp_bits - 1023;
    let mant_bits = (bits & 0x000f_ffff_ffff_ffff) | (1023_u64 << 52);
    let mut m = f64::from_bits(mant_bits);
    let mut e_adj = e;
    if m > core::f64::consts::SQRT_2 {
        m *= 0.5;
        e_adj += 1;
    }
    let t = (m - 1.0) / (m + 1.0);
    let t2 = t * t;
    let mut term = t;
    let mut sum = t;
    let mut n = 1;
    while n < 12 {
        term *= t2;
        sum += term / (2 * n + 1) as f64;
        n += 1;
    }
    2.0 * sum + (e_adj as f64) * LN_2_F64
}

#[inline]
fn log10_f64(x: f64) -> f64 {
    ln_f64(x) / LN_10_F64
}

#[inline]
fn pow10_f64(x: f64) -> f64 {
    exp_f64(x * LN_10_F64)
}

#[inline]
pub fn db_to_linear(db: f64) -> f64 {
    pow10_f64(db / 20.0)
}

#[inline]
pub fn linear_to_db(gain: f64) -> f64 {
    let g = max_f64(abs_f64(gain), 1.0e-12);
    20.0 * log10_f64(g)
}

#[inline]
fn tanh_f64(x: f64) -> f64 {
    if x > 18.0 {
        return 1.0;
    }
    if x < -18.0 {
        return -1.0;
    }
    let e2x = exp_f64(2.0 * x);
    (e2x - 1.0) / (e2x + 1.0)
}

#[inline]
fn sech2_f64(x: f64) -> f64 {
    if abs_f64(x) > 18.0 {
        return 0.0;
    }
    let t = tanh_f64(x);
    1.0 - t * t
}

fn sin_cos_reduced(r: f64) -> (f64, f64) {
    let r2 = r * r;
    let r4 = r2 * r2;
    let r6 = r4 * r2;
    let r8 = r4 * r4;
    let r10 = r8 * r2;
    let r12 = r8 * r4;
    let s = r
        * (1.0 - r2 * (1.0 / 6.0) + r4 * (1.0 / 120.0) - r6 * (1.0 / 5_040.0)
            + r8 * (1.0 / 362_880.0)
            - r10 * (1.0 / 39_916_800.0)
            + r12 * (1.0 / 6_227_020_800.0));
    let c = 1.0 - r2 * 0.5 + r4 * (1.0 / 24.0) - r6 * (1.0 / 720.0) + r8 * (1.0 / 40_320.0)
        - r10 * (1.0 / 3_628_800.0)
        + r12 * (1.0 / 479_001_600.0);
    (s, c)
}

fn tan_f64(x: f64) -> f64 {
    let xc = clamp_f64(x, 1.0e-5, FRAC_PI_2_F64 - 1.0e-4);
    if xc <= FRAC_PI_4_F64 {
        let (s, c) = sin_cos_reduced(xc);
        s / c
    } else {
        let (s, c) = sin_cos_reduced(FRAC_PI_2_F64 - xc);
        c / s
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ms20FilterError {
    InvalidSampleRate,
    InvalidCutoffHz,
    InvalidResonance,
    InvalidDrive,
    InvalidOutputGainDb,
    InvalidDryWet,
    InvalidSmoothMs,
    InvalidDiodeThreshold,
    InvalidAsymmetry,
    InvalidChannelCount,
    InvalidStereoSpread,
    BufferLengthMismatch,
}

impl fmt::Display for Ms20FilterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate => {
                write!(f, "采样率无效，必须为 8000 到 768000 Hz 之间的有限正数")
            }
            Self::InvalidCutoffHz => {
                write!(f, "截止频率无效，必须大于等于 10 Hz 且低于奈奎斯特频率")
            }
            Self::InvalidResonance => write!(f, "共振系数无效，必须在 0.0 到 3.8 之间"),
            Self::InvalidDrive => write!(f, "驱动增益无效，必须在 0.1 到 24.0 之间"),
            Self::InvalidOutputGainDb => {
                write!(f, "输出增益无效，必须在 -48.0 dB 到 +24.0 dB 之间")
            }
            Self::InvalidDryWet => write!(f, "干湿比无效，必须在 0.0 到 1.0 之间"),
            Self::InvalidSmoothMs => write!(f, "参数平滑时间无效，必须在 0.0 到 500.0 ms 之间"),
            Self::InvalidDiodeThreshold => write!(f, "二极管导通阈值无效，必须在 0.05 到 4.0 之间"),
            Self::InvalidAsymmetry => write!(f, "二极管非对称度无效，必须在 0.0 到 0.6 之间"),
            Self::InvalidChannelCount => write!(f, "通道数无效，必须在 1 到 8 之间"),
            Self::InvalidStereoSpread => {
                write!(f, "立体声频率偏移无效，必须在 -24.0 到 +24.0 半音之间")
            }
            Self::BufferLengthMismatch => write!(f, "输入与输出缓冲区长度不一致"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FilterMode {
    LowPass,
    HighPass,
    BandPass,
    DualSeriesHpLp,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiodeClipModel {
    SymmetricSilicon,
    AsymmetricGermanium,
    SoftKneeTanh,
    AlgebraicSoftClip,
    CleanLinear,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OversamplingFactor {
    X1,
    X2,
    X4,
    X8,
}

impl OversamplingFactor {
    #[inline]
    pub fn as_usize(self) -> usize {
        match self {
            Self::X1 => 1,
            Self::X2 => 2,
            Self::X4 => 4,
            Self::X8 => 8,
        }
    }

    #[inline]
    pub fn as_f64(self) -> f64 {
        self.as_usize() as f64
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DiodeClipParams {
    pub model: DiodeClipModel,
    pub threshold: f64,
    pub asymmetry: f64,
}

impl DiodeClipParams {
    pub fn new(
        model: DiodeClipModel,
        threshold: f64,
        asymmetry: f64,
    ) -> Result<Self, Ms20FilterError> {
        if !threshold.is_finite() || !(0.05..=4.0).contains(&threshold) {
            return Err(Ms20FilterError::InvalidDiodeThreshold);
        }
        if !asymmetry.is_finite() || !(0.0..=0.6).contains(&asymmetry) {
            return Err(Ms20FilterError::InvalidAsymmetry);
        }
        Ok(Self {
            model,
            threshold,
            asymmetry,
        })
    }

    #[inline]
    pub fn eval_and_deriv(self, x: f64) -> (f64, f64) {
        let vt = self.threshold;
        match self.model {
            DiodeClipModel::CleanLinear => (x, 1.0),
            DiodeClipModel::SoftKneeTanh => {
                let u = x / vt;
                (vt * tanh_f64(u), sech2_f64(u))
            }
            DiodeClipModel::SymmetricSilicon => {
                let u = x / vt;
                let t = tanh_f64(u);
                let s2 = 1.0 - t * t;
                let blend = 0.85 * vt * t + 0.15 * (x / sqrt_f64(1.0 + u * u));
                let inv_r = 1.0 / sqrt_f64(1.0 + u * u);
                let d_alg = inv_r * inv_r * inv_r;
                let d = 0.85 * s2 + 0.15 * d_alg;
                (blend, d)
            }
            DiodeClipModel::AsymmetricGermanium => {
                let pos_vt = vt * (1.0 + self.asymmetry);
                let neg_vt = vt * (1.0 - 0.5 * self.asymmetry);
                if x >= 0.0 {
                    let u = x / pos_vt;
                    (pos_vt * tanh_f64(u), sech2_f64(u))
                } else {
                    let u = x / neg_vt;
                    (neg_vt * tanh_f64(u), sech2_f64(u))
                }
            }
            DiodeClipModel::AlgebraicSoftClip => {
                let u = x / vt;
                let denom = sqrt_f64(1.0 + u * u);
                let y = x / denom;
                let d = 1.0 / (denom * (1.0 + u * u));
                (y, d)
            }
        }
    }

    #[inline]
    pub fn eval(self, x: f64) -> f64 {
        self.eval_and_deriv(x).0
    }
}

impl Default for DiodeClipParams {
    fn default() -> Self {
        Self {
            model: DiodeClipModel::SymmetricSilicon,
            threshold: 0.7,
            asymmetry: 0.15,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ms20FilterConfig {
    pub sample_rate: f64,
    pub mode: FilterMode,
    pub cutoff_hz: f64,
    pub resonance: f64,
    pub hpf_cutoff_hz: f64,
    pub hpf_resonance: f64,
    pub drive: f64,
    pub output_gain_db: f64,
    pub dry_wet: f64,
    pub smooth_ms: f64,
    pub oversampling: OversamplingFactor,
    pub diode: DiodeClipParams,
    pub dc_block_enabled: bool,
}

impl Ms20FilterConfig {
    pub fn new(sample_rate: f64) -> Result<Self, Ms20FilterError> {
        let cfg = Self {
            sample_rate,
            mode: FilterMode::LowPass,
            cutoff_hz: 1_200.0,
            resonance: 0.85,
            hpf_cutoff_hz: 80.0,
            hpf_resonance: 0.4,
            drive: 1.5,
            output_gain_db: 0.0,
            dry_wet: 1.0,
            smooth_ms: 8.0,
            oversampling: OversamplingFactor::X2,
            diode: DiodeClipParams::default(),
            dc_block_enabled: true,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&self) -> Result<(), Ms20FilterError> {
        if !self.sample_rate.is_finite()
            || !(MIN_SAMPLE_RATE..=MAX_SAMPLE_RATE).contains(&self.sample_rate)
        {
            return Err(Ms20FilterError::InvalidSampleRate);
        }
        let max_fc = self.sample_rate * 0.49;
        if !self.cutoff_hz.is_finite() || self.cutoff_hz < MIN_CUTOFF_HZ || self.cutoff_hz > max_fc
        {
            return Err(Ms20FilterError::InvalidCutoffHz);
        }
        if !self.hpf_cutoff_hz.is_finite()
            || self.hpf_cutoff_hz < MIN_CUTOFF_HZ
            || self.hpf_cutoff_hz > max_fc
        {
            return Err(Ms20FilterError::InvalidCutoffHz);
        }
        if !self.resonance.is_finite() || !(0.0..=MAX_RESONANCE).contains(&self.resonance) {
            return Err(Ms20FilterError::InvalidResonance);
        }
        if !self.hpf_resonance.is_finite() || !(0.0..=MAX_RESONANCE).contains(&self.hpf_resonance) {
            return Err(Ms20FilterError::InvalidResonance);
        }
        if !self.drive.is_finite() || !(0.1..=MAX_DRIVE).contains(&self.drive) {
            return Err(Ms20FilterError::InvalidDrive);
        }
        if !self.output_gain_db.is_finite()
            || !(MIN_OUTPUT_GAIN_DB..=MAX_OUTPUT_GAIN_DB).contains(&self.output_gain_db)
        {
            return Err(Ms20FilterError::InvalidOutputGainDb);
        }
        if !self.dry_wet.is_finite() || !(0.0..=1.0).contains(&self.dry_wet) {
            return Err(Ms20FilterError::InvalidDryWet);
        }
        if !self.smooth_ms.is_finite() || !(MIN_SMOOTH_MS..=MAX_SMOOTH_MS).contains(&self.smooth_ms)
        {
            return Err(Ms20FilterError::InvalidSmoothMs);
        }
        DiodeClipParams::new(self.diode.model, self.diode.threshold, self.diode.asymmetry)?;
        Ok(())
    }

    pub fn acid_squelch(sample_rate: f64) -> Result<Self, Ms20FilterError> {
        let mut cfg = Self::new(sample_rate)?;
        cfg.mode = FilterMode::LowPass;
        cfg.cutoff_hz = min_f64(650.0, sample_rate * 0.4);
        cfg.resonance = 1.92;
        cfg.drive = 4.0;
        cfg.oversampling = OversamplingFactor::X4;
        cfg.diode = DiodeClipParams::new(DiodeClipModel::SymmetricSilicon, 0.55, 0.0)?;
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn aggressive_hp_scream(sample_rate: f64) -> Result<Self, Ms20FilterError> {
        let mut cfg = Self::new(sample_rate)?;
        cfg.mode = FilterMode::HighPass;
        cfg.cutoff_hz = min_f64(1_800.0, sample_rate * 0.4);
        cfg.resonance = 1.88;
        cfg.drive = 3.5;
        cfg.oversampling = OversamplingFactor::X4;
        cfg.diode = DiodeClipParams::new(DiodeClipModel::AsymmetricGermanium, 0.5, 0.3)?;
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn dual_band_formant(sample_rate: f64) -> Result<Self, Ms20FilterError> {
        let mut cfg = Self::new(sample_rate)?;
        cfg.mode = FilterMode::DualSeriesHpLp;
        cfg.hpf_cutoff_hz = min_f64(320.0, sample_rate * 0.35);
        cfg.hpf_resonance = 1.35;
        cfg.cutoff_hz = min_f64(2_400.0, sample_rate * 0.42);
        cfg.resonance = 1.45;
        cfg.drive = 2.2;
        cfg.oversampling = OversamplingFactor::X4;
        cfg.diode = DiodeClipParams::new(DiodeClipModel::AsymmetricGermanium, 0.75, 0.2)?;
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn clean_butterworth_lp(sample_rate: f64) -> Result<Self, Ms20FilterError> {
        let mut cfg = Self::new(sample_rate)?;
        cfg.mode = FilterMode::LowPass;
        cfg.cutoff_hz = min_f64(1_000.0, sample_rate * 0.4);
        cfg.resonance = 2.0 - core::f64::consts::SQRT_2;
        cfg.drive = 1.0;
        cfg.oversampling = OversamplingFactor::X1;
        cfg.diode = DiodeClipParams::new(DiodeClipModel::CleanLinear, 1.0, 0.0)?;
        cfg.dc_block_enabled = false;
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn warm_bass_lp(sample_rate: f64) -> Result<Self, Ms20FilterError> {
        let mut cfg = Self::new(sample_rate)?;
        cfg.mode = FilterMode::LowPass;
        cfg.cutoff_hz = min_f64(420.0, sample_rate * 0.4);
        cfg.resonance = 1.15;
        cfg.drive = 2.8;
        cfg.output_gain_db = 1.5;
        cfg.oversampling = OversamplingFactor::X2;
        cfg.diode = DiodeClipParams::new(DiodeClipModel::SoftKneeTanh, 0.85, 0.0)?;
        cfg.validate()?;
        Ok(cfg)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FilterTelemetry {
    pub peak_input: f64,
    pub peak_output: f64,
    pub max_feedback_abs: f64,
    pub max_nr_iterations: usize,
    pub sanitized_samples: u64,
    pub processed_samples: u64,
}

impl FilterTelemetry {
    pub fn zero() -> Self {
        Self {
            peak_input: 0.0,
            peak_output: 0.0,
            max_feedback_abs: 0.0,
            max_nr_iterations: 0,
            sanitized_samples: 0,
            processed_samples: 0,
        }
    }

    pub fn reset(&mut self) {
        *self = Self::zero();
    }
}

#[derive(Clone, Copy, Debug)]
struct OnePoleSmoother {
    current: f64,
    target: f64,
    coeff: f64,
}

impl OnePoleSmoother {
    fn new(initial: f64, sample_rate: f64, smooth_ms: f64) -> Self {
        let coeff = if smooth_ms <= 0.0 {
            1.0
        } else {
            let tau_s = smooth_ms * 0.001;
            1.0 - exp_f64(-1.0 / (tau_s * sample_rate))
        };
        Self {
            current: initial,
            target: initial,
            coeff,
        }
    }

    fn set_target(&mut self, target: f64) {
        self.target = target;
    }

    fn snap(&mut self, value: f64) {
        self.current = value;
        self.target = value;
    }

    fn set_time(&mut self, sample_rate: f64, smooth_ms: f64) {
        self.coeff = if smooth_ms <= 0.0 {
            1.0
        } else {
            let tau_s = smooth_ms * 0.001;
            1.0 - exp_f64(-1.0 / (tau_s * sample_rate))
        };
    }

    #[inline]
    fn next(&mut self) -> f64 {
        self.current += self.coeff * (self.target - self.current);
        if abs_f64(self.target - self.current) < 1.0e-9 {
            self.current = self.target;
        }
        self.current
    }
}

#[derive(Clone, Copy, Debug)]
struct DcBlocker {
    x1: f64,
    y1: f64,
    pole: f64,
}

impl DcBlocker {
    fn new(sample_rate: f64) -> Self {
        let pole = exp_f64(-TAU_F64 * 10.0 / sample_rate);
        Self {
            x1: 0.0,
            y1: 0.0,
            pole: clamp_f64(pole, 0.9, 0.9999),
        }
    }

    fn set_sample_rate(&mut self, sample_rate: f64) {
        self.pole = clamp_f64(exp_f64(-TAU_F64 * 10.0 / sample_rate), 0.9, 0.9999);
    }

    fn reset(&mut self) {
        self.x1 = 0.0;
        self.y1 = 0.0;
    }

    #[inline]
    fn process(&mut self, x: f64) -> f64 {
        let y = x - self.x1 + self.pole * self.y1;
        self.x1 = x;
        self.y1 = if abs_f64(y) < DENORMAL_FLOOR { 0.0 } else { y };
        self.y1
    }
}

#[derive(Clone, Copy, Debug)]
struct SallenKeyCell {
    s1: f64,
    s2: f64,
    v_bp_prev: f64,
}

impl SallenKeyCell {
    fn new() -> Self {
        Self {
            s1: 0.0,
            s2: 0.0,
            v_bp_prev: 0.0,
        }
    }

    fn reset(&mut self) {
        self.s1 = 0.0;
        self.s2 = 0.0;
        self.v_bp_prev = 0.0;
    }

    #[inline]
    fn tick(
        &mut self,
        x: f64,
        g: f64,
        k: f64,
        diode: DiodeClipParams,
        telemetry: &mut FilterTelemetry,
    ) -> (f64, f64, f64) {
        let cap_g = g / (1.0 + g);
        let one_minus_g = 1.0 - cap_g;
        let alpha = cap_g * one_minus_g;
        let beta = one_minus_g * (one_minus_g * self.s1 - self.s2);

        let mut v_bp = if diode.model == DiodeClipModel::CleanLinear {
            let denom = 1.0 - alpha * k;
            let safe_denom = if abs_f64(denom) < 1.0e-5 {
                if denom >= 0.0 { 1.0e-5 } else { -1.0e-5 }
            } else {
                denom
            };
            (beta + alpha * x) / safe_denom
        } else {
            let mut v = self.v_bp_prev;
            let mut iter = 0;
            while iter < MAX_NR_ITERS {
                let (c_val, c_der) = diode.eval_and_deriv(v);
                let res = v - beta - alpha * (x + k * c_val);
                let jac = 1.0 - alpha * k * c_der;
                let safe_jac = if abs_f64(jac) < 1.0e-4 {
                    if jac >= 0.0 { 1.0e-4 } else { -1.0e-4 }
                } else {
                    jac
                };
                let step = clamp_f64(res / safe_jac, -4.0, 4.0);
                v -= step;
                iter += 1;
                if abs_f64(step) < NR_TOL {
                    break;
                }
            }
            if iter > telemetry.max_nr_iterations {
                telemetry.max_nr_iterations = iter;
            }
            v
        };

        if !v_bp.is_finite() {
            v_bp = 0.0;
        }
        let fb = diode.eval(v_bp);
        let fb_abs = abs_f64(fb);
        if fb_abs > telemetry.max_feedback_abs {
            telemetry.max_feedback_abs = fb_abs;
        }

        let u = x + k * fb;
        let v1 = cap_g * (u - self.s1) + self.s1;
        let v2 = cap_g * (v1 - self.s2) + self.s2;

        let next_s1 = 2.0 * v1 - self.s1;
        let next_s2 = 2.0 * v2 - self.s2;

        self.s1 = if next_s1.is_finite() && abs_f64(next_s1) >= DENORMAL_FLOOR {
            clamp_f64(next_s1, -1.0e4, 1.0e4)
        } else {
            0.0
        };
        self.s2 = if next_s2.is_finite() && abs_f64(next_s2) >= DENORMAL_FLOOR {
            clamp_f64(next_s2, -1.0e4, 1.0e4)
        } else {
            0.0
        };
        self.v_bp_prev = clamp_f64(v_bp, -1.0e2, 1.0e2);

        let lp = v2;
        let bp = v1 - v2;
        let hp = u - 2.0 * v1 + v2;
        (lp, bp, hp)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Ms20SallenKeyFilter {
    config: Ms20FilterConfig,
    lpf_cell: SallenKeyCell,
    hpf_cell: SallenKeyCell,
    cutoff_smoother: OnePoleSmoother,
    res_smoother: OnePoleSmoother,
    hpf_cutoff_smoother: OnePoleSmoother,
    hpf_res_smoother: OnePoleSmoother,
    drive_smoother: OnePoleSmoother,
    gain_smoother: OnePoleSmoother,
    mix_smoother: OnePoleSmoother,
    dc_blocker: DcBlocker,
    prev_input: f64,
    telemetry: FilterTelemetry,
}

impl Ms20SallenKeyFilter {
    pub fn new(config: Ms20FilterConfig) -> Result<Self, Ms20FilterError> {
        config.validate()?;
        let sr = config.sample_rate;
        let sm = config.smooth_ms;
        Ok(Self {
            config,
            lpf_cell: SallenKeyCell::new(),
            hpf_cell: SallenKeyCell::new(),
            cutoff_smoother: OnePoleSmoother::new(config.cutoff_hz, sr, sm),
            res_smoother: OnePoleSmoother::new(config.resonance, sr, sm),
            hpf_cutoff_smoother: OnePoleSmoother::new(config.hpf_cutoff_hz, sr, sm),
            hpf_res_smoother: OnePoleSmoother::new(config.hpf_resonance, sr, sm),
            drive_smoother: OnePoleSmoother::new(config.drive, sr, sm),
            gain_smoother: OnePoleSmoother::new(db_to_linear(config.output_gain_db), sr, sm),
            mix_smoother: OnePoleSmoother::new(config.dry_wet, sr, sm),
            dc_blocker: DcBlocker::new(sr),
            prev_input: 0.0,
            telemetry: FilterTelemetry::zero(),
        })
    }

    pub fn config(&self) -> Ms20FilterConfig {
        self.config
    }

    pub fn telemetry(&self) -> FilterTelemetry {
        self.telemetry
    }

    pub fn reset_telemetry(&mut self) {
        self.telemetry.reset();
    }

    pub fn reset(&mut self) {
        self.lpf_cell.reset();
        self.hpf_cell.reset();
        self.dc_blocker.reset();
        self.prev_input = 0.0;
        self.cutoff_smoother.snap(self.config.cutoff_hz);
        self.res_smoother.snap(self.config.resonance);
        self.hpf_cutoff_smoother.snap(self.config.hpf_cutoff_hz);
        self.hpf_res_smoother.snap(self.config.hpf_resonance);
        self.drive_smoother.snap(self.config.drive);
        self.gain_smoother
            .snap(db_to_linear(self.config.output_gain_db));
        self.mix_smoother.snap(self.config.dry_wet);
    }

    pub fn set_sample_rate(&mut self, sample_rate: f64) -> Result<(), Ms20FilterError> {
        let mut next = self.config;
        next.sample_rate = sample_rate;
        let max_fc = sample_rate * 0.49;
        if next.cutoff_hz > max_fc {
            next.cutoff_hz = max_fc;
        }
        if next.hpf_cutoff_hz > max_fc {
            next.hpf_cutoff_hz = max_fc;
        }
        next.validate()?;
        self.config = next;
        self.cutoff_smoother
            .set_time(sample_rate, self.config.smooth_ms);
        self.res_smoother
            .set_time(sample_rate, self.config.smooth_ms);
        self.hpf_cutoff_smoother
            .set_time(sample_rate, self.config.smooth_ms);
        self.hpf_res_smoother
            .set_time(sample_rate, self.config.smooth_ms);
        self.drive_smoother
            .set_time(sample_rate, self.config.smooth_ms);
        self.gain_smoother
            .set_time(sample_rate, self.config.smooth_ms);
        self.mix_smoother
            .set_time(sample_rate, self.config.smooth_ms);
        self.dc_blocker.set_sample_rate(sample_rate);
        self.reset();
        Ok(())
    }

    pub fn set_cutoff_hz(&mut self, cutoff_hz: f64) -> Result<(), Ms20FilterError> {
        let max_fc = self.config.sample_rate * 0.49;
        if !cutoff_hz.is_finite() || cutoff_hz < MIN_CUTOFF_HZ || cutoff_hz > max_fc {
            return Err(Ms20FilterError::InvalidCutoffHz);
        }
        self.config.cutoff_hz = cutoff_hz;
        self.cutoff_smoother.set_target(cutoff_hz);
        Ok(())
    }

    pub fn set_resonance(&mut self, resonance: f64) -> Result<(), Ms20FilterError> {
        if !resonance.is_finite() || !(0.0..=MAX_RESONANCE).contains(&resonance) {
            return Err(Ms20FilterError::InvalidResonance);
        }
        self.config.resonance = resonance;
        self.res_smoother.set_target(resonance);
        Ok(())
    }

    pub fn set_hpf_cutoff_hz(&mut self, hpf_cutoff_hz: f64) -> Result<(), Ms20FilterError> {
        let max_fc = self.config.sample_rate * 0.49;
        if !hpf_cutoff_hz.is_finite() || hpf_cutoff_hz < MIN_CUTOFF_HZ || hpf_cutoff_hz > max_fc {
            return Err(Ms20FilterError::InvalidCutoffHz);
        }
        self.config.hpf_cutoff_hz = hpf_cutoff_hz;
        self.hpf_cutoff_smoother.set_target(hpf_cutoff_hz);
        Ok(())
    }

    pub fn set_hpf_resonance(&mut self, hpf_resonance: f64) -> Result<(), Ms20FilterError> {
        if !hpf_resonance.is_finite() || !(0.0..=MAX_RESONANCE).contains(&hpf_resonance) {
            return Err(Ms20FilterError::InvalidResonance);
        }
        self.config.hpf_resonance = hpf_resonance;
        self.hpf_res_smoother.set_target(hpf_resonance);
        Ok(())
    }

    pub fn set_drive(&mut self, drive: f64) -> Result<(), Ms20FilterError> {
        if !drive.is_finite() || !(0.1..=MAX_DRIVE).contains(&drive) {
            return Err(Ms20FilterError::InvalidDrive);
        }
        self.config.drive = drive;
        self.drive_smoother.set_target(drive);
        Ok(())
    }

    pub fn set_output_gain_db(&mut self, gain_db: f64) -> Result<(), Ms20FilterError> {
        if !gain_db.is_finite() || !(MIN_OUTPUT_GAIN_DB..=MAX_OUTPUT_GAIN_DB).contains(&gain_db) {
            return Err(Ms20FilterError::InvalidOutputGainDb);
        }
        self.config.output_gain_db = gain_db;
        self.gain_smoother.set_target(db_to_linear(gain_db));
        Ok(())
    }

    pub fn set_dry_wet(&mut self, dry_wet: f64) -> Result<(), Ms20FilterError> {
        if !dry_wet.is_finite() || !(0.0..=1.0).contains(&dry_wet) {
            return Err(Ms20FilterError::InvalidDryWet);
        }
        self.config.dry_wet = dry_wet;
        self.mix_smoother.set_target(dry_wet);
        Ok(())
    }

    pub fn set_mode(&mut self, mode: FilterMode) {
        self.config.mode = mode;
    }

    pub fn set_diode_params(&mut self, diode: DiodeClipParams) -> Result<(), Ms20FilterError> {
        DiodeClipParams::new(diode.model, diode.threshold, diode.asymmetry)?;
        self.config.diode = diode;
        Ok(())
    }

    pub fn set_oversampling(&mut self, oversampling: OversamplingFactor) {
        self.config.oversampling = oversampling;
    }

    pub fn set_dc_block_enabled(&mut self, enabled: bool) {
        self.config.dc_block_enabled = enabled;
    }

    pub fn snap_parameters(&mut self) {
        self.cutoff_smoother.snap(self.config.cutoff_hz);
        self.res_smoother.snap(self.config.resonance);
        self.hpf_cutoff_smoother.snap(self.config.hpf_cutoff_hz);
        self.hpf_res_smoother.snap(self.config.hpf_resonance);
        self.drive_smoother.snap(self.config.drive);
        self.gain_smoother
            .snap(db_to_linear(self.config.output_gain_db));
        self.mix_smoother.snap(self.config.dry_wet);
    }

    #[inline]
    pub fn process_sample(&mut self, input: f64) -> f64 {
        let dry = sanitize_f64(input, &mut self.telemetry.sanitized_samples);
        let in_abs = abs_f64(dry);
        if in_abs > self.telemetry.peak_input {
            self.telemetry.peak_input = in_abs;
        }

        let fc = self.cutoff_smoother.next();
        let res = self.res_smoother.next();
        let hpf_fc = self.hpf_cutoff_smoother.next();
        let hpf_res = self.hpf_res_smoother.next();
        let drive = self.drive_smoother.next();
        let out_gain = self.gain_smoother.next();
        let mix = self.mix_smoother.next();

        let os = self.config.oversampling.as_usize();
        let fs_os = self.config.sample_rate * (os as f64);
        let g_main = tan_f64(PI_F64 * fc / fs_os);
        let g_hpf = tan_f64(PI_F64 * hpf_fc / fs_os);
        let diode = self.config.diode;
        let inv_os = 1.0 / (os as f64);

        let mut acc = 0.0;
        let mut s = 0;
        while s < os {
            let t = (s + 1) as f64 * inv_os;
            let interp = self.prev_input + (dry - self.prev_input) * t;
            let driven = interp * drive;
            let y_os = match self.config.mode {
                FilterMode::LowPass => {
                    let (lp, _bp, _hp) =
                        self.lpf_cell
                            .tick(driven, g_main, res, diode, &mut self.telemetry);
                    lp
                }
                FilterMode::HighPass => {
                    let (_lp, _bp, hp) =
                        self.hpf_cell
                            .tick(driven, g_main, res, diode, &mut self.telemetry);
                    hp
                }
                FilterMode::BandPass => {
                    let (_lp, bp, _hp) =
                        self.lpf_cell
                            .tick(driven, g_main, res, diode, &mut self.telemetry);
                    bp
                }
                FilterMode::DualSeriesHpLp => {
                    let (_lp1, _bp1, hp1) =
                        self.hpf_cell
                            .tick(driven, g_hpf, hpf_res, diode, &mut self.telemetry);
                    let (lp2, _bp2, _hp2) =
                        self.lpf_cell
                            .tick(hp1, g_main, res, diode, &mut self.telemetry);
                    lp2
                }
            };
            acc += y_os;
            s += 1;
        }
        self.prev_input = dry;

        let wet_raw = acc * inv_os;
        let wet_dc = if self.config.dc_block_enabled {
            self.dc_blocker.process(wet_raw)
        } else {
            wet_raw
        };
        let wet_scaled = wet_dc * out_gain;
        let out = dry * (1.0 - mix) + wet_scaled * mix;
        let out_clean = sanitize_f64(out, &mut self.telemetry.sanitized_samples);
        let out_abs = abs_f64(out_clean);
        if out_abs > self.telemetry.peak_output {
            self.telemetry.peak_output = out_abs;
        }
        self.telemetry.processed_samples = self.telemetry.processed_samples.saturating_add(1);
        out_clean
    }

    pub fn process_sample_f32(&mut self, input: f32) -> f32 {
        self.process_sample(input as f64) as f32
    }

    pub fn process_block(&mut self, samples: &mut [f64]) {
        for sample in samples.iter_mut() {
            *sample = self.process_sample(*sample);
        }
    }

    pub fn process_block_f32(&mut self, samples: &mut [f32]) {
        for sample in samples.iter_mut() {
            *sample = self.process_sample(*sample as f64) as f32;
        }
    }

    pub fn process_block_into(
        &mut self,
        input: &[f64],
        output: &mut [f64],
    ) -> Result<(), Ms20FilterError> {
        if input.len() != output.len() {
            return Err(Ms20FilterError::BufferLengthMismatch);
        }
        let mut i = 0;
        while i < input.len() {
            output[i] = self.process_sample(input[i]);
            i += 1;
        }
        Ok(())
    }

    pub fn linear_magnitude_response(&self, freq_hz: f64) -> f64 {
        let fc = max_f64(self.config.cutoff_hz, MIN_CUTOFF_HZ);
        let k = min_f64(self.config.resonance, 1.9999);
        let w = freq_hz / fc;
        let w2 = w * w;
        let re = 1.0 - w2;
        let im = (2.0 - k) * w;
        let denom = sqrt_f64(re * re + im * im);
        if denom < 1.0e-12 {
            return 1.0e6;
        }
        match self.config.mode {
            FilterMode::LowPass => 1.0 / denom,
            FilterMode::HighPass => w2 / denom,
            FilterMode::BandPass => w / denom,
            FilterMode::DualSeriesHpLp => {
                let hfc = max_f64(self.config.hpf_cutoff_hz, MIN_CUTOFF_HZ);
                let hk = min_f64(self.config.hpf_resonance, 1.9999);
                let wh = freq_hz / hfc;
                let wh2 = wh * wh;
                let hre = 1.0 - wh2;
                let him = (2.0 - hk) * wh;
                let hdenom = sqrt_f64(hre * hre + him * him);
                let h_mag = if hdenom < 1.0e-12 {
                    1.0e6
                } else {
                    wh2 / hdenom
                };
                h_mag * (1.0 / denom)
            }
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct StereoMs20Filter {
    left: Ms20SallenKeyFilter,
    right: Ms20SallenKeyFilter,
    spread_semitones: f64,
}

impl StereoMs20Filter {
    pub fn new(config: Ms20FilterConfig, spread_semitones: f64) -> Result<Self, Ms20FilterError> {
        if !spread_semitones.is_finite() || !(-24.0..=24.0).contains(&spread_semitones) {
            return Err(Ms20FilterError::InvalidStereoSpread);
        }
        let mut right_cfg = config;
        let factor = exp_f64((spread_semitones / 12.0) * LN_2_F64);
        let max_fc = config.sample_rate * 0.49;
        right_cfg.cutoff_hz = clamp_f64(config.cutoff_hz * factor, MIN_CUTOFF_HZ, max_fc);
        let left = Ms20SallenKeyFilter::new(config)?;
        let right = Ms20SallenKeyFilter::new(right_cfg)?;
        Ok(Self {
            left,
            right,
            spread_semitones,
        })
    }

    pub fn spread_semitones(&self) -> f64 {
        self.spread_semitones
    }

    pub fn set_cutoff_hz(&mut self, cutoff_hz: f64) -> Result<(), Ms20FilterError> {
        self.left.set_cutoff_hz(cutoff_hz)?;
        let factor = exp_f64((self.spread_semitones / 12.0) * LN_2_F64);
        let max_fc = self.left.config.sample_rate * 0.49;
        let r_fc = clamp_f64(cutoff_hz * factor, MIN_CUTOFF_HZ, max_fc);
        self.right.set_cutoff_hz(r_fc)
    }

    pub fn set_resonance(&mut self, resonance: f64) -> Result<(), Ms20FilterError> {
        self.left.set_resonance(resonance)?;
        self.right.set_resonance(resonance)
    }

    pub fn set_drive(&mut self, drive: f64) -> Result<(), Ms20FilterError> {
        self.left.set_drive(drive)?;
        self.right.set_drive(drive)
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
    }

    #[inline]
    pub fn process_frame(&mut self, left_in: f64, right_in: f64) -> (f64, f64) {
        (
            self.left.process_sample(left_in),
            self.right.process_sample(right_in),
        )
    }

    pub fn process_stereo_blocks(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
    ) -> Result<(), Ms20FilterError> {
        if left.len() != right.len() {
            return Err(Ms20FilterError::BufferLengthMismatch);
        }
        let mut i = 0;
        while i < left.len() {
            let (l, r) = self.process_frame(left[i], right[i]);
            left[i] = l;
            right[i] = r;
            i += 1;
        }
        Ok(())
    }

    pub fn combined_telemetry(&self) -> FilterTelemetry {
        let lt = self.left.telemetry();
        let rt = self.right.telemetry();
        FilterTelemetry {
            peak_input: max_f64(lt.peak_input, rt.peak_input),
            peak_output: max_f64(lt.peak_output, rt.peak_output),
            max_feedback_abs: max_f64(lt.max_feedback_abs, rt.max_feedback_abs),
            max_nr_iterations: if lt.max_nr_iterations > rt.max_nr_iterations {
                lt.max_nr_iterations
            } else {
                rt.max_nr_iterations
            },
            sanitized_samples: lt.sanitized_samples.saturating_add(rt.sanitized_samples),
            processed_samples: lt.processed_samples.saturating_add(rt.processed_samples),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct MultiChannelMs20Filter {
    channels: [Ms20SallenKeyFilter; MAX_BANK_CHANNELS],
    active_channels: usize,
}

impl MultiChannelMs20Filter {
    pub fn new(config: Ms20FilterConfig, channel_count: usize) -> Result<Self, Ms20FilterError> {
        if channel_count == 0 || channel_count > MAX_BANK_CHANNELS {
            return Err(Ms20FilterError::InvalidChannelCount);
        }
        let proto = Ms20SallenKeyFilter::new(config)?;
        Ok(Self {
            channels: [proto; MAX_BANK_CHANNELS],
            active_channels: channel_count,
        })
    }

    pub fn channel_count(&self) -> usize {
        self.active_channels
    }

    pub fn reset(&mut self) {
        let mut i = 0;
        while i < self.active_channels {
            self.channels[i].reset();
            i += 1;
        }
    }

    pub fn process_interleaved(&mut self, buffer: &mut [f64]) -> Result<(), Ms20FilterError> {
        if buffer.len() % self.active_channels != 0 {
            return Err(Ms20FilterError::BufferLengthMismatch);
        }
        let mut i = 0;
        while i < buffer.len() {
            let ch = i % self.active_channels;
            buffer[i] = self.channels[ch].process_sample(buffer[i]);
            i += 1;
        }
        Ok(())
    }

    pub fn channel(&self, index: usize) -> Option<&Ms20SallenKeyFilter> {
        if index < self.active_channels {
            Some(&self.channels[index])
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests;

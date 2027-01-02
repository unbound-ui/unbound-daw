#![cfg_attr(not(test), no_std)]

use core::error::Error;
use core::fmt;

const PI: f64 = core::f64::consts::PI;
const TAU: f64 = core::f64::consts::TAU;
const FRAC_PI_2: f64 = core::f64::consts::FRAC_PI_2;
const FRAC_PI_4: f64 = core::f64::consts::FRAC_PI_4;
const LN_2: f64 = core::f64::consts::LN_2;
const LN_10: f64 = core::f64::consts::LN_10;
const INV_SQRT_2: f64 = core::f64::consts::FRAC_1_SQRT_2;
const MAX_CHANNELS: usize = 8;
const MIN_LINEAR_EPS: f64 = 1.0e-12;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkwitzError {
    InvalidSampleRate,
    InvalidNaturalFrequency,
    InvalidTargetFrequency,
    InvalidQualityFactor,
    InvalidGainDb,
    InvalidExcursionLimit,
    InvalidSubsonicFrequency,
    InvalidDriveLevel,
    InvalidChannelCount,
    InvalidTimeConstant,
    BufferLengthMismatch,
    NonFiniteSample,
    UnstableFilter,
}

impl fmt::Display for LinkwitzError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let msg = match self {
            Self::InvalidSampleRate => "采样率无效，必须为正有限数",
            Self::InvalidNaturalFrequency => {
                "固有谐振频率 f0 无效，必须为正有限数且低于奈奎斯特频率"
            }
            Self::InvalidTargetFrequency => {
                "目标谐振频率 fp 无效，必须为正有限数且低于奈奎斯特频率"
            }
            Self::InvalidQualityFactor => "品质因数 Q 无效，必须为正有限数",
            Self::InvalidGainDb => "增益参数无效，必须为有限数",
            Self::InvalidExcursionLimit => "最大冲程保护参数无效，必须为正有限数",
            Self::InvalidSubsonicFrequency => {
                "次声高通截止频率无效，必须为正有限数且低于奈奎斯特频率"
            }
            Self::InvalidDriveLevel => "驱动电平或灵敏度参数无效，必须为正有限数",
            Self::InvalidChannelCount => "通道数无效，必须在 1 至 8 之间",
            Self::InvalidTimeConstant => "包络时间常数无效，必须为正有限数",
            Self::BufferLengthMismatch => "输入输出缓冲区长度不一致",
            Self::NonFiniteSample => "音频采样包含非有限数值",
            Self::UnstableFilter => "滤波器极点超出单位圆，系数不稳定",
        };
        f.write_str(msg)
    }
}

impl Error for LinkwitzError {}

pub(crate) fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

pub(crate) fn clamp_f64(x: f64, lo: f64, hi: f64) -> f64 {
    if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

pub(crate) fn floor_f64(x: f64) -> f64 {
    let i = x as i64;
    let f = i as f64;
    if f > x { f - 1.0 } else { f }
}

pub(crate) fn round_f64(x: f64) -> f64 {
    if x >= 0.0 {
        floor_f64(x + 0.5)
    } else {
        -floor_f64(-x + 0.5)
    }
}

pub(crate) fn sqrt_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return 0.0;
    }
    let mut g = x;
    if x > 1.0 {
        g = x * 0.5;
    } else if x < 1.0e-12 {
        g = 1.0e-6;
    }
    let mut i = 0;
    while i < 16 {
        let next = 0.5 * (g + x / g);
        if abs_f64(next - g) <= 1.0e-15 * abs_f64(next) {
            return next;
        }
        g = next;
        i += 1;
    }
    g
}

fn sin_poly(r: f64) -> f64 {
    let r2 = r * r;
    let r4 = r2 * r2;
    let r6 = r4 * r2;
    let r8 = r4 * r4;
    let r10 = r8 * r2;
    let r12 = r6 * r6;
    let r14 = r8 * r6;
    r * (1.0 - r2 / 6.0 + r4 / 120.0 - r6 / 5040.0 + r8 / 362880.0 - r10 / 39916800.0
        + r12 / 6227020800.0
        - r14 / 1307674368000.0)
}

fn cos_poly(r: f64) -> f64 {
    let r2 = r * r;
    let r4 = r2 * r2;
    let r6 = r4 * r2;
    let r8 = r4 * r4;
    let r10 = r8 * r2;
    let r12 = r6 * r6;
    let r14 = r8 * r6;
    1.0 - r2 / 2.0 + r4 / 24.0 - r6 / 720.0 + r8 / 40320.0 - r10 / 3628800.0 + r12 / 479001600.0
        - r14 / 87178291200.0
}

fn reduce_pi(x: f64) -> f64 {
    let k = round_f64(x / TAU);
    x - k * TAU
}

pub(crate) fn sin_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    let mut r = reduce_pi(x);
    let mut sign = 1.0;
    if r < 0.0 {
        r = -r;
        sign = -1.0;
    }
    if r > FRAC_PI_2 {
        r = PI - r;
    }
    let val = if r <= FRAC_PI_4 {
        sin_poly(r)
    } else {
        cos_poly(FRAC_PI_2 - r)
    };
    sign * val
}

pub(crate) fn cos_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return 1.0;
    }
    let mut r = reduce_pi(x);
    if r < 0.0 {
        r = -r;
    }
    let mut sign = 1.0;
    if r > FRAC_PI_2 {
        r = PI - r;
        sign = -1.0;
    }
    let val = if r <= FRAC_PI_4 {
        cos_poly(r)
    } else {
        sin_poly(FRAC_PI_2 - r)
    };
    sign * val
}

pub(crate) fn tan_f64(x: f64) -> f64 {
    let c = cos_f64(x);
    if abs_f64(c) < 1.0e-15 {
        return if sin_f64(x) >= 0.0 { 1.0e15 } else { -1.0e15 };
    }
    sin_f64(x) / c
}

pub(crate) fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    if x > 700.0 {
        return 1.0e304;
    }
    if x < -700.0 {
        return 0.0;
    }
    let k = round_f64(x / LN_2) as i64;
    let r = x - (k as f64) * LN_2;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1;
    while n <= 24 {
        term *= r / (n as f64);
        sum += term;
        if abs_f64(term) < 1.0e-16 * abs_f64(sum) {
            break;
        }
        n += 1;
    }
    let mut scale = 1.0;
    let abs_k = if k < 0 { -k } else { k };
    let mut base = 2.0;
    let mut rem = abs_k;
    while rem > 0 {
        if (rem & 1) == 1 {
            scale *= base;
        }
        rem >>= 1;
        if rem > 0 {
            base *= base;
        }
    }
    if k >= 0 { sum * scale } else { sum / scale }
}

pub(crate) fn ln_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return -700.0;
    }
    let mut m = x;
    let mut k = 0i64;
    while m >= 2.0 {
        m *= 0.5;
        k += 1;
    }
    while m < 1.0 {
        m *= 2.0;
        k -= 1;
    }
    let t = (m - 1.0) / (m + 1.0);
    let t2 = t * t;
    let mut term = t;
    let mut sum = term;
    let mut n = 3;
    while n <= 49 {
        term *= t2;
        let add = term / (n as f64);
        sum += add;
        if abs_f64(add) < 1.0e-16 * abs_f64(sum) {
            break;
        }
        n += 2;
    }
    2.0 * sum + (k as f64) * LN_2
}

pub(crate) fn log10_f64(x: f64) -> f64 {
    ln_f64(x) / LN_10
}

pub(crate) fn pow10_f64(x: f64) -> f64 {
    exp_f64(x * LN_10)
}

pub(crate) fn db_to_linear(db: f64) -> f64 {
    pow10_f64(db / 20.0)
}

pub(crate) fn linear_to_db(lin: f64) -> f64 {
    let clamped = if lin < MIN_LINEAR_EPS {
        MIN_LINEAR_EPS
    } else {
        lin
    };
    20.0 * log10_f64(clamped)
}

pub(crate) fn tanh_f64(x: f64) -> f64 {
    if x > 18.0 {
        return 1.0;
    }
    if x < -18.0 {
        return -1.0;
    }
    let e2 = exp_f64(2.0 * x);
    (e2 - 1.0) / (e2 + 1.0)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BiquadCoeffs {
    pub b0: f64,
    pub b1: f64,
    pub b2: f64,
    pub a1: f64,
    pub a2: f64,
}

impl BiquadCoeffs {
    pub fn identity() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
        }
    }

    pub fn scaled(&self, gain: f64) -> Self {
        Self {
            b0: self.b0 * gain,
            b1: self.b1 * gain,
            b2: self.b2 * gain,
            a1: self.a1,
            a2: self.a2,
        }
    }

    pub fn is_finite(&self) -> bool {
        self.b0.is_finite()
            && self.b1.is_finite()
            && self.b2.is_finite()
            && self.a1.is_finite()
            && self.a2.is_finite()
    }

    pub fn is_stable(&self) -> bool {
        self.is_finite()
            && abs_f64(self.a2) < 1.0
            && (1.0 + self.a1 + self.a2) > 0.0
            && (1.0 - self.a1 + self.a2) > 0.0
    }

    pub fn magnitude_response(&self, sample_rate_hz: f64, freq_hz: f64) -> f64 {
        if sample_rate_hz <= 0.0 || freq_hz < 0.0 {
            return 0.0;
        }
        let w = TAU * clamp_f64(freq_hz, 0.0, sample_rate_hz * 0.5) / sample_rate_hz;
        let cos1 = cos_f64(w);
        let sin1 = sin_f64(w);
        let cos2 = cos_f64(2.0 * w);
        let sin2 = sin_f64(2.0 * w);
        let num_re = self.b0 + self.b1 * cos1 + self.b2 * cos2;
        let num_im = -(self.b1 * sin1 + self.b2 * sin2);
        let den_re = 1.0 + self.a1 * cos1 + self.a2 * cos2;
        let den_im = -(self.a1 * sin1 + self.a2 * sin2);
        let num_sq = num_re * num_re + num_im * num_im;
        let den_sq = den_re * den_re + den_im * den_im;
        if den_sq < 1.0e-30 {
            return 0.0;
        }
        sqrt_f64(num_sq / den_sq)
    }

    pub fn magnitude_db(&self, sample_rate_hz: f64, freq_hz: f64) -> f64 {
        linear_to_db(self.magnitude_response(sample_rate_hz, freq_hz))
    }

    pub fn dc_gain(&self) -> f64 {
        let den = 1.0 + self.a1 + self.a2;
        if abs_f64(den) < 1.0e-18 {
            return 0.0;
        }
        (self.b0 + self.b1 + self.b2) / den
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct BiquadState {
    z1: f64,
    z2: f64,
}

impl BiquadState {
    pub fn new() -> Self {
        Self { z1: 0.0, z2: 0.0 }
    }

    pub fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    pub fn process_sample(&mut self, coeffs: &BiquadCoeffs, input: f64) -> f64 {
        let out = coeffs.b0 * input + self.z1;
        self.z1 = coeffs.b1 * input - coeffs.a1 * out + self.z2;
        self.z2 = coeffs.b2 * input - coeffs.a2 * out;
        if !out.is_finite() || !self.z1.is_finite() || !self.z2.is_finite() {
            self.reset();
            return 0.0;
        }
        out
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SubsonicSlope {
    Disabled,
    Slope12DbPerOct,
    Slope24DbPerOct,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LinkwitzTransformParams {
    pub sample_rate_hz: f64,
    pub f0_hz: f64,
    pub q0: f64,
    pub fp_hz: f64,
    pub qp: f64,
    pub headroom_trim_db: f64,
    pub auto_headroom: bool,
}

impl LinkwitzTransformParams {
    pub fn sealed_sub_default(sample_rate_hz: f64) -> Self {
        Self {
            sample_rate_hz,
            f0_hz: 55.0,
            q0: 0.85,
            fp_hz: 28.0,
            qp: INV_SQRT_2,
            headroom_trim_db: 0.0,
            auto_headroom: true,
        }
    }

    pub fn validate(&self) -> Result<(), LinkwitzError> {
        if !self.sample_rate_hz.is_finite() || self.sample_rate_hz <= 0.0 {
            return Err(LinkwitzError::InvalidSampleRate);
        }
        let nyquist = self.sample_rate_hz * 0.5;
        if !self.f0_hz.is_finite() || self.f0_hz <= 0.0 || self.f0_hz >= nyquist {
            return Err(LinkwitzError::InvalidNaturalFrequency);
        }
        if !self.fp_hz.is_finite() || self.fp_hz <= 0.0 || self.fp_hz >= nyquist {
            return Err(LinkwitzError::InvalidTargetFrequency);
        }
        if !self.q0.is_finite() || self.q0 <= 0.0 {
            return Err(LinkwitzError::InvalidQualityFactor);
        }
        if !self.qp.is_finite() || self.qp <= 0.0 {
            return Err(LinkwitzError::InvalidQualityFactor);
        }
        if !self.headroom_trim_db.is_finite() {
            return Err(LinkwitzError::InvalidGainDb);
        }
        Ok(())
    }

    pub fn theoretical_dc_boost_db(&self) -> f64 {
        40.0 * log10_f64(self.f0_hz / self.fp_hz)
    }

    pub fn effective_trim_db(&self) -> f64 {
        if self.auto_headroom {
            let boost = self.theoretical_dc_boost_db();
            let auto_cut = if boost > 0.0 { -boost } else { 0.0 };
            self.headroom_trim_db + auto_cut
        } else {
            self.headroom_trim_db
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SubsonicFilterParams {
    pub slope: SubsonicSlope,
    pub cutoff_hz: f64,
    pub q: f64,
}

impl SubsonicFilterParams {
    pub fn butterworth_24db(cutoff_hz: f64) -> Self {
        Self {
            slope: SubsonicSlope::Slope24DbPerOct,
            cutoff_hz,
            q: INV_SQRT_2,
        }
    }

    pub fn butterworth_12db(cutoff_hz: f64) -> Self {
        Self {
            slope: SubsonicSlope::Slope12DbPerOct,
            cutoff_hz,
            q: INV_SQRT_2,
        }
    }

    pub fn disabled() -> Self {
        Self {
            slope: SubsonicSlope::Disabled,
            cutoff_hz: 20.0,
            q: INV_SQRT_2,
        }
    }

    pub fn validate(&self, sample_rate_hz: f64) -> Result<(), LinkwitzError> {
        if self.slope == SubsonicSlope::Disabled {
            return Ok(());
        }
        let nyquist = sample_rate_hz * 0.5;
        if !self.cutoff_hz.is_finite() || self.cutoff_hz <= 0.0 || self.cutoff_hz >= nyquist {
            return Err(LinkwitzError::InvalidSubsonicFrequency);
        }
        if !self.q.is_finite() || self.q <= 0.0 {
            return Err(LinkwitzError::InvalidQualityFactor);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ExcursionConfig {
    pub enabled: bool,
    pub max_excursion_mm: f64,
    pub full_scale_excursion_mm: f64,
    pub threshold_ratio: f64,
    pub attack_ms: f64,
    pub release_ms: f64,
    pub ceiling_linear: f64,
    pub soft_clip_enabled: bool,
}

impl ExcursionConfig {
    pub fn default_sealed_sub() -> Self {
        Self {
            enabled: true,
            max_excursion_mm: 12.0,
            full_scale_excursion_mm: 10.0,
            threshold_ratio: 0.85,
            attack_ms: 1.5,
            release_ms: 120.0,
            ceiling_linear: 0.99,
            soft_clip_enabled: true,
        }
    }

    pub fn disabled() -> Self {
        Self {
            enabled: false,
            max_excursion_mm: 12.0,
            full_scale_excursion_mm: 10.0,
            threshold_ratio: 0.85,
            attack_ms: 1.5,
            release_ms: 120.0,
            ceiling_linear: 1.0,
            soft_clip_enabled: false,
        }
    }

    pub fn validate(&self) -> Result<(), LinkwitzError> {
        if !self.max_excursion_mm.is_finite() || self.max_excursion_mm <= 0.0 {
            return Err(LinkwitzError::InvalidExcursionLimit);
        }
        if !self.full_scale_excursion_mm.is_finite() || self.full_scale_excursion_mm <= 0.0 {
            return Err(LinkwitzError::InvalidDriveLevel);
        }
        if !self.threshold_ratio.is_finite()
            || self.threshold_ratio <= 0.0
            || self.threshold_ratio > 1.0
        {
            return Err(LinkwitzError::InvalidExcursionLimit);
        }
        if !self.attack_ms.is_finite() || self.attack_ms <= 0.0 {
            return Err(LinkwitzError::InvalidTimeConstant);
        }
        if !self.release_ms.is_finite() || self.release_ms <= 0.0 {
            return Err(LinkwitzError::InvalidTimeConstant);
        }
        if !self.ceiling_linear.is_finite() || self.ceiling_linear <= 0.0 {
            return Err(LinkwitzError::InvalidDriveLevel);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ExcursionTelemetry {
    pub peak_excursion_mm: f64,
    pub max_excursion_ratio: f64,
    pub max_gain_reduction_db: f64,
    pub current_gain_linear: f64,
    pub protected_samples: u64,
    pub clipped_samples: u64,
}

impl ExcursionTelemetry {
    pub fn new() -> Self {
        Self {
            peak_excursion_mm: 0.0,
            max_excursion_ratio: 0.0,
            max_gain_reduction_db: 0.0,
            current_gain_linear: 1.0,
            protected_samples: 0,
            clipped_samples: 0,
        }
    }
}

pub fn compute_linkwitz_transform_coeffs(
    params: &LinkwitzTransformParams,
) -> Result<BiquadCoeffs, LinkwitzError> {
    params.validate()?;
    let sr = params.sample_rate_hz;
    let w0 = TAU * params.f0_hz;
    let wp = TAU * params.fp_hz;
    let fc = sqrt_f64(params.f0_hz * params.fp_hz);
    let tan_arg = clamp_f64(PI * fc / sr, 1.0e-7, FRAC_PI_2 - 1.0e-6);
    let k = (TAU * fc) / tan_f64(tan_arg);
    let k2 = k * k;
    let w0_sq = w0 * w0;
    let wp_sq = wp * wp;

    let d0 = k2 + (wp / params.qp) * k + wp_sq;
    let d1 = 2.0 * (wp_sq - k2);
    let d2 = k2 - (wp / params.qp) * k + wp_sq;

    let n0 = k2 + (w0 / params.q0) * k + w0_sq;
    let n1 = 2.0 * (w0_sq - k2);
    let n2 = k2 - (w0 / params.q0) * k + w0_sq;

    if abs_f64(d0) < 1.0e-30 {
        return Err(LinkwitzError::UnstableFilter);
    }

    let coeffs = BiquadCoeffs {
        b0: n0 / d0,
        b1: n1 / d0,
        b2: n2 / d0,
        a1: d1 / d0,
        a2: d2 / d0,
    };

    if !coeffs.is_stable() {
        return Err(LinkwitzError::UnstableFilter);
    }

    Ok(coeffs)
}

pub fn compute_subsonic_hp_coeffs(
    sample_rate_hz: f64,
    params: &SubsonicFilterParams,
) -> Result<BiquadCoeffs, LinkwitzError> {
    if !sample_rate_hz.is_finite() || sample_rate_hz <= 0.0 {
        return Err(LinkwitzError::InvalidSampleRate);
    }
    params.validate(sample_rate_hz)?;
    if params.slope == SubsonicSlope::Disabled {
        return Ok(BiquadCoeffs::identity());
    }
    let w0 = TAU * params.cutoff_hz / sample_rate_hz;
    let cos_w0 = cos_f64(w0);
    let sin_w0 = sin_f64(w0);
    let alpha = sin_w0 / (2.0 * params.q);
    let a0 = 1.0 + alpha;
    if abs_f64(a0) < 1.0e-30 {
        return Err(LinkwitzError::UnstableFilter);
    }
    let coeffs = BiquadCoeffs {
        b0: (1.0 + cos_w0) * 0.5 / a0,
        b1: -(1.0 + cos_w0) / a0,
        b2: (1.0 + cos_w0) * 0.5 / a0,
        a1: (-2.0 * cos_w0) / a0,
        a2: (1.0 - alpha) / a0,
    };
    if !coeffs.is_stable() {
        return Err(LinkwitzError::UnstableFilter);
    }
    Ok(coeffs)
}

pub fn compute_displacement_model_coeffs(
    sample_rate_hz: f64,
    fp_hz: f64,
    qp: f64,
) -> Result<BiquadCoeffs, LinkwitzError> {
    if !sample_rate_hz.is_finite() || sample_rate_hz <= 0.0 {
        return Err(LinkwitzError::InvalidSampleRate);
    }
    let nyquist = sample_rate_hz * 0.5;
    if !fp_hz.is_finite() || fp_hz <= 0.0 || fp_hz >= nyquist {
        return Err(LinkwitzError::InvalidTargetFrequency);
    }
    if !qp.is_finite() || qp <= 0.0 {
        return Err(LinkwitzError::InvalidQualityFactor);
    }
    let w0 = TAU * fp_hz / sample_rate_hz;
    let cos_w0 = cos_f64(w0);
    let sin_w0 = sin_f64(w0);
    let alpha = sin_w0 / (2.0 * qp);
    let a0 = 1.0 + alpha;
    if abs_f64(a0) < 1.0e-30 {
        return Err(LinkwitzError::UnstableFilter);
    }
    let coeffs = BiquadCoeffs {
        b0: (1.0 - cos_w0) * 0.5 / a0,
        b1: (1.0 - cos_w0) / a0,
        b2: (1.0 - cos_w0) * 0.5 / a0,
        a1: (-2.0 * cos_w0) / a0,
        a2: (1.0 - alpha) / a0,
    };
    if !coeffs.is_stable() {
        return Err(LinkwitzError::UnstableFilter);
    }
    Ok(coeffs)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChannelChainState {
    lt: BiquadState,
    sub1: BiquadState,
    sub2: BiquadState,
    disp: BiquadState,
}

impl ChannelChainState {
    fn new() -> Self {
        Self {
            lt: BiquadState::new(),
            sub1: BiquadState::new(),
            sub2: BiquadState::new(),
            disp: BiquadState::new(),
        }
    }

    fn reset(&mut self) {
        self.lt.reset();
        self.sub1.reset();
        self.sub2.reset();
        self.disp.reset();
    }
}

#[derive(Debug, Clone)]
pub struct LinkwitzSealedSubProcessor {
    channels: usize,
    lt_params: LinkwitzTransformParams,
    sub_params: SubsonicFilterParams,
    excursion_cfg: ExcursionConfig,
    lt_coeffs: BiquadCoeffs,
    sub_coeffs: BiquadCoeffs,
    disp_coeffs: BiquadCoeffs,
    trim_gain: f64,
    attack_coeff: f64,
    release_coeff: f64,
    env_gain: f64,
    bypass: bool,
    states: [ChannelChainState; MAX_CHANNELS],
    telemetry: ExcursionTelemetry,
}

impl LinkwitzSealedSubProcessor {
    pub fn new(
        channels: usize,
        lt_params: LinkwitzTransformParams,
        sub_params: SubsonicFilterParams,
        excursion_cfg: ExcursionConfig,
    ) -> Result<Self, LinkwitzError> {
        if channels == 0 || channels > MAX_CHANNELS {
            return Err(LinkwitzError::InvalidChannelCount);
        }
        lt_params.validate()?;
        sub_params.validate(lt_params.sample_rate_hz)?;
        excursion_cfg.validate()?;

        let lt_coeffs = compute_linkwitz_transform_coeffs(&lt_params)?;
        let sub_coeffs = compute_subsonic_hp_coeffs(lt_params.sample_rate_hz, &sub_params)?;
        let disp_coeffs = compute_displacement_model_coeffs(
            lt_params.sample_rate_hz,
            lt_params.fp_hz,
            lt_params.qp,
        )?;
        let trim_gain = db_to_linear(lt_params.effective_trim_db());
        let attack_coeff =
            exp_f64(-1.0 / (lt_params.sample_rate_hz * excursion_cfg.attack_ms * 0.001));
        let release_coeff =
            exp_f64(-1.0 / (lt_params.sample_rate_hz * excursion_cfg.release_ms * 0.001));

        Ok(Self {
            channels,
            lt_params,
            sub_params,
            excursion_cfg,
            lt_coeffs,
            sub_coeffs,
            disp_coeffs,
            trim_gain,
            attack_coeff,
            release_coeff,
            env_gain: 1.0,
            bypass: false,
            states: [ChannelChainState::new(); MAX_CHANNELS],
            telemetry: ExcursionTelemetry::new(),
        })
    }

    pub fn update_params(
        &mut self,
        lt_params: LinkwitzTransformParams,
        sub_params: SubsonicFilterParams,
        excursion_cfg: ExcursionConfig,
    ) -> Result<(), LinkwitzError> {
        lt_params.validate()?;
        sub_params.validate(lt_params.sample_rate_hz)?;
        excursion_cfg.validate()?;

        let lt_coeffs = compute_linkwitz_transform_coeffs(&lt_params)?;
        let sub_coeffs = compute_subsonic_hp_coeffs(lt_params.sample_rate_hz, &sub_params)?;
        let disp_coeffs = compute_displacement_model_coeffs(
            lt_params.sample_rate_hz,
            lt_params.fp_hz,
            lt_params.qp,
        )?;

        self.lt_params = lt_params;
        self.sub_params = sub_params;
        self.excursion_cfg = excursion_cfg;
        self.lt_coeffs = lt_coeffs;
        self.sub_coeffs = sub_coeffs;
        self.disp_coeffs = disp_coeffs;
        self.trim_gain = db_to_linear(lt_params.effective_trim_db());
        self.attack_coeff =
            exp_f64(-1.0 / (lt_params.sample_rate_hz * excursion_cfg.attack_ms * 0.001));
        self.release_coeff =
            exp_f64(-1.0 / (lt_params.sample_rate_hz * excursion_cfg.release_ms * 0.001));
        Ok(())
    }

    pub fn set_bypass(&mut self, bypass: bool) {
        self.bypass = bypass;
    }

    pub fn is_bypassed(&self) -> bool {
        self.bypass
    }

    pub fn channels(&self) -> usize {
        self.channels
    }

    pub fn linkwitz_coeffs(&self) -> BiquadCoeffs {
        self.lt_coeffs
    }

    pub fn subsonic_coeffs(&self) -> BiquadCoeffs {
        self.sub_coeffs
    }

    pub fn telemetry(&self) -> ExcursionTelemetry {
        self.telemetry
    }

    pub fn reset_telemetry(&mut self) {
        self.telemetry = ExcursionTelemetry::new();
        self.telemetry.current_gain_linear = self.env_gain;
    }

    pub fn reset(&mut self) {
        let mut ch = 0;
        while ch < MAX_CHANNELS {
            self.states[ch].reset();
            ch += 1;
        }
        self.env_gain = 1.0;
        self.telemetry = ExcursionTelemetry::new();
    }

    pub fn frequency_response_db(&self, freq_hz: f64) -> f64 {
        let sr = self.lt_params.sample_rate_hz;
        let mut mag = self.trim_gain * self.lt_coeffs.magnitude_response(sr, freq_hz);
        match self.sub_params.slope {
            SubsonicSlope::Disabled => {}
            SubsonicSlope::Slope12DbPerOct => {
                mag *= self.sub_coeffs.magnitude_response(sr, freq_hz);
            }
            SubsonicSlope::Slope24DbPerOct => {
                let s = self.sub_coeffs.magnitude_response(sr, freq_hz);
                mag *= s * s;
            }
        }
        linear_to_db(mag)
    }

    pub fn process_frame(&mut self, frame: &mut [f64]) -> Result<(), LinkwitzError> {
        if frame.len() != self.channels {
            return Err(LinkwitzError::BufferLengthMismatch);
        }
        let mut ch = 0;
        while ch < self.channels {
            if !frame[ch].is_finite() {
                return Err(LinkwitzError::NonFiniteSample);
            }
            ch += 1;
        }
        if self.bypass {
            return Ok(());
        }

        let mut work = [0.0; MAX_CHANNELS];
        let mut max_excursion_mm = 0.0;

        ch = 0;
        while ch < self.channels {
            let trimmed = frame[ch] * self.trim_gain;
            let mut y = self.states[ch].lt.process_sample(&self.lt_coeffs, trimmed);
            match self.sub_params.slope {
                SubsonicSlope::Disabled => {}
                SubsonicSlope::Slope12DbPerOct => {
                    y = self.states[ch].sub1.process_sample(&self.sub_coeffs, y);
                }
                SubsonicSlope::Slope24DbPerOct => {
                    y = self.states[ch].sub1.process_sample(&self.sub_coeffs, y);
                    y = self.states[ch].sub2.process_sample(&self.sub_coeffs, y);
                }
            }
            let disp = self.states[ch].disp.process_sample(&self.disp_coeffs, y);
            let exc_mm = abs_f64(disp) * self.excursion_cfg.full_scale_excursion_mm;
            if exc_mm > max_excursion_mm {
                max_excursion_mm = exc_mm;
            }
            work[ch] = y;
            ch += 1;
        }

        let ratio = max_excursion_mm / self.excursion_cfg.max_excursion_mm;
        if max_excursion_mm > self.telemetry.peak_excursion_mm {
            self.telemetry.peak_excursion_mm = max_excursion_mm;
        }
        if ratio > self.telemetry.max_excursion_ratio {
            self.telemetry.max_excursion_ratio = ratio;
        }

        let target_gain = if self.excursion_cfg.enabled
            && ratio > self.excursion_cfg.threshold_ratio
        {
            self.telemetry.protected_samples = self.telemetry.protected_samples.saturating_add(1);
            clamp_f64(self.excursion_cfg.threshold_ratio / ratio, 0.05, 1.0)
        } else {
            1.0
        };

        let coeff = if target_gain < self.env_gain {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        self.env_gain = coeff * self.env_gain + (1.0 - coeff) * target_gain;
        self.env_gain = clamp_f64(self.env_gain, 0.05, 1.0);
        self.telemetry.current_gain_linear = self.env_gain;

        let gr_db = -linear_to_db(self.env_gain);
        if gr_db > self.telemetry.max_gain_reduction_db {
            self.telemetry.max_gain_reduction_db = gr_db;
        }

        let ceiling = self.excursion_cfg.ceiling_linear;
        ch = 0;
        while ch < self.channels {
            let mut out = work[ch] * self.env_gain;
            if self.excursion_cfg.soft_clip_enabled && abs_f64(out) > ceiling * 0.9 {
                let norm = out / ceiling;
                out = tanh_f64(norm) * ceiling;
                self.telemetry.clipped_samples = self.telemetry.clipped_samples.saturating_add(1);
            } else if abs_f64(out) > ceiling {
                out = clamp_f64(out, -ceiling, ceiling);
                self.telemetry.clipped_samples = self.telemetry.clipped_samples.saturating_add(1);
            }
            frame[ch] = out;
            ch += 1;
        }

        Ok(())
    }

    pub fn process_interleaved(&mut self, buf: &mut [f64]) -> Result<(), LinkwitzError> {
        if self.channels == 0 || !buf.len().is_multiple_of(self.channels) {
            return Err(LinkwitzError::BufferLengthMismatch);
        }
        let mut idx = 0;
        while idx < buf.len() {
            let end = idx + self.channels;
            self.process_frame(&mut buf[idx..end])?;
            idx = end;
        }
        Ok(())
    }

    pub fn process_mono_in_place(&mut self, buf: &mut [f64]) -> Result<(), LinkwitzError> {
        if self.channels != 1 {
            return Err(LinkwitzError::BufferLengthMismatch);
        }
        let mut i = 0;
        while i < buf.len() {
            self.process_frame(&mut buf[i..=i])?;
            i += 1;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;

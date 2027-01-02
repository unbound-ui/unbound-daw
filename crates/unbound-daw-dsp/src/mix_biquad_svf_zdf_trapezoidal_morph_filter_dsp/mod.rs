#![cfg_attr(not(test), no_std)]

#[cfg(test)]
mod tests;

use core::fmt;

const PI: f64 = core::f64::consts::PI;
const TWO_PI: f64 = PI * 2.0;
const HALF_PI: f64 = PI * 0.5;
const QUARTER_PI: f64 = PI * 0.25;
const LN2: f64 = core::f64::consts::LN_2;
const LN10: f64 = core::f64::consts::LN_10;
const INV_LN10: f64 = 1.0 / LN10;
const DENORMAL_THRESHOLD_F64: f64 = 1.0e-24;
const DENORMAL_THRESHOLD_F32: f32 = 1.0e-18;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 768_000.0;
const MIN_CUTOFF_HZ: f64 = 10.0;
const NYQUIST_SAFETY_RATIO: f64 = 0.495;
const MIN_RESONANCE_Q: f64 = 0.05;
const MAX_RESONANCE_Q: f64 = 40.0;
const MIN_GAIN_DB: f64 = -36.0;
const MAX_GAIN_DB: f64 = 36.0;
const MIN_DRIVE_DB: f64 = 0.0;
const MAX_DRIVE_DB: f64 = 24.0;
const MAX_SMOOTHING_MS: f64 = 5_000.0;
const MAX_CASCADE_STAGES: usize = 4;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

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
fn sanitize_f64(x: f64) -> (f64, bool, bool) {
    if !x.is_finite() {
        return (0.0, false, true);
    }
    if abs_f64(x) < DENORMAL_THRESHOLD_F64 {
        return (0.0, x != 0.0, false);
    }
    (x, false, false)
}

#[inline]
fn sanitize_f32(x: f32) -> (f32, bool, bool) {
    if !x.is_finite() {
        return (0.0, false, true);
    }
    let ax = if x < 0.0 { -x } else { x };
    if ax < DENORMAL_THRESHOLD_F32 {
        return (0.0, x != 0.0, false);
    }
    (x, false, false)
}

fn floor_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return x;
    }
    let bits = x.to_bits();
    let exp = ((bits >> 52) & 0x7ff) as i32 - 1023;
    if exp >= 52 {
        return x;
    }
    if exp < 0 {
        return if x < 0.0 { -1.0 } else { 0.0 };
    }
    let frac_mask = (1u64 << (52 - exp)) - 1;
    let truncated = f64::from_bits(bits & !frac_mask);
    if x < 0.0 && (bits & frac_mask) != 0 {
        truncated - 1.0
    } else {
        truncated
    }
}

fn sqrt_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return if x < 0.0 { f64::NAN } else { 0.0 };
    }
    let bits = x.to_bits();
    let mut y = f64::from_bits((bits >> 1) + 0x1ff8_0000_0000_0000);
    let mut i = 0;
    while i < 6 {
        y = 0.5 * (y + x / y);
        i += 1;
    }
    y
}

fn reduce_angle_octant(angle: f64) -> (f64, i32) {
    let k = floor_f64(angle / QUARTER_PI + 0.5);
    let r = angle - k * QUARTER_PI;
    let mut oct = k as i64 % 8;
    if oct < 0 {
        oct += 8;
    }
    (r, oct as i32)
}

fn sin_poly(r: f64) -> f64 {
    let r2 = r * r;
    r * (1.0
        + r2 * (-1.0 / 6.0
            + r2 * (1.0 / 120.0
                + r2 * (-1.0 / 5_040.0 + r2 * (1.0 / 362_880.0 - r2 / 39_916_800.0)))))
}

fn cos_poly(r: f64) -> f64 {
    let r2 = r * r;
    1.0 + r2
        * (-0.5
            + r2 * (1.0 / 24.0
                + r2 * (-1.0 / 720.0
                    + r2 * (1.0 / 40_320.0 + r2 * (-1.0 / 3_628_800.0 + r2 / 479_001_600.0)))))
}

fn sin_cos_f64(angle: f64) -> (f64, f64) {
    let (r, oct) = reduce_angle_octant(angle);
    let s = sin_poly(r);
    let c = cos_poly(r);
    let inv_sqrt2 = core::f64::consts::FRAC_1_SQRT_2;
    match oct {
        0 => (s, c),
        1 => ((c + s) * inv_sqrt2, (c - s) * inv_sqrt2),
        2 => (c, -s),
        3 => ((c - s) * inv_sqrt2, -(c + s) * inv_sqrt2),
        4 => (-s, -c),
        5 => (-(c + s) * inv_sqrt2, (s - c) * inv_sqrt2),
        6 => (-c, s),
        _ => ((s - c) * inv_sqrt2, (c + s) * inv_sqrt2),
    }
}

fn tan_f64(angle: f64) -> f64 {
    let (s, c) = sin_cos_f64(angle);
    let safe_c = if abs_f64(c) < 1.0e-12 {
        if c < 0.0 { -1.0e-12 } else { 1.0e-12 }
    } else {
        c
    };
    s / safe_c
}

fn atan_core(x: f64) -> f64 {
    let x2 = x * x;
    let mut sum = 0.0;
    let mut term = x;
    let mut n = 0usize;
    while n < 18 {
        let denom = (2 * n + 1) as f64;
        if n % 2 == 0 {
            sum += term / denom;
        } else {
            sum -= term / denom;
        }
        term *= x2;
        n += 1;
    }
    sum
}

fn atan2_f64(y: f64, x: f64) -> f64 {
    if x == 0.0 && y == 0.0 {
        return 0.0;
    }
    let ax = abs_f64(x);
    let ay = abs_f64(y);
    let ratio = if ax >= ay { ay / ax } else { ax / ay };
    let base = if ratio > 0.414_213_562_373_095_03 {
        let t = (ratio - 1.0) / (ratio + 1.0);
        QUARTER_PI + atan_core(t)
    } else {
        atan_core(ratio)
    };
    let ang = if ax >= ay { base } else { HALF_PI - base };
    if x >= 0.0 {
        if y >= 0.0 { ang } else { -ang }
    } else if y >= 0.0 {
        PI - ang
    } else {
        ang - PI
    }
}

fn exp_f64(x: f64) -> f64 {
    if x <= -700.0 {
        return 0.0;
    }
    if x >= 700.0 {
        return f64::from_bits(0x7fef_ffff_ffff_ffff);
    }
    let k_f = floor_f64(x / LN2 + 0.5);
    let k = k_f as i64;
    let r = x - k_f * LN2;
    let mut sum = 1.0;
    let mut term = 1.0;
    let mut n = 1usize;
    while n <= 16 {
        term *= r / (n as f64);
        sum += term;
        n += 1;
    }
    let exp_biased = (1023i64 + k).clamp(1, 2046) as u64;
    let scale = f64::from_bits(exp_biased << 52);
    sum * scale
}

fn ln_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return -700.0;
    }
    let bits = x.to_bits();
    let exp_unbiased = ((bits >> 52) & 0x7ff) as i64 - 1023;
    let mant_bits = (bits & 0x000f_ffff_ffff_ffff) | (1023u64 << 52);
    let mut m = f64::from_bits(mant_bits);
    let mut k = exp_unbiased;
    if m > core::f64::consts::SQRT_2 {
        m *= 0.5;
        k += 1;
    }
    let y = (m - 1.0) / (m + 1.0);
    let y2 = y * y;
    let mut sum = 0.0;
    let mut term = y;
    let mut n = 0usize;
    while n < 16 {
        sum += term / ((2 * n + 1) as f64);
        term *= y2;
        n += 1;
    }
    2.0 * sum + (k as f64) * LN2
}

#[inline]
fn db_to_linear(db: f64) -> f64 {
    exp_f64(db * (LN10 * 0.05))
}

#[inline]
fn db_to_amp_half(db: f64) -> f64 {
    exp_f64(db * (LN10 * 0.025))
}

#[inline]
fn linear_to_db(linear: f64) -> f64 {
    let safe = if linear < 1.0e-15 { 1.0e-15 } else { linear };
    20.0 * ln_f64(safe) * INV_LN10
}

#[inline]
fn tanh_pade(x: f64) -> f64 {
    let cx = clamp_f64(x, -4.5, 4.5);
    let x2 = cx * cx;
    let num = cx * (135_135.0 + x2 * (17_325.0 + x2 * (378.0 + x2)));
    let den = 135_135.0 + x2 * (62_370.0 + x2 * (3_150.0 + 28.0 * x2));
    clamp_f64(num / den, -1.0, 1.0)
}

#[inline]
fn asymmetric_saturate(x: f64) -> f64 {
    let bias = 0.06;
    let driven = tanh_pade(x + bias);
    let dc_comp = tanh_pade(bias);
    driven - dc_comp
}

fn fnv1a_update_u64(hash: u64, value: u64) -> u64 {
    let bytes = value.to_le_bytes();
    let mut h = hash;
    let mut i = 0;
    while i < bytes.len() {
        h ^= bytes[i] as u64;
        h = h.wrapping_mul(FNV_PRIME);
        i += 1;
    }
    h
}

#[inline]
fn fnv1a_update_f64(hash: u64, value: f64) -> u64 {
    let normalized = if value == 0.0 { 0.0 } else { value };
    fnv1a_update_u64(hash, normalized.to_bits())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ZdfSvfError {
    InvalidSampleRate,
    InvalidCutoffHz,
    InvalidResonanceQ,
    InvalidGainDb,
    InvalidMorphPosition,
    InvalidSmoothingMs,
    InvalidDriveDb,
    InvalidOutputTrimDb,
    InvalidCascadeStages,
    InvalidFrequencyQuery,
    BufferLengthMismatch,
    StereoBufferMismatch,
    StageIndexOutOfBounds,
}

impl ZdfSvfError {
    pub fn message(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限正数，且处于 8000 Hz 至 768000 Hz 之间",
            Self::InvalidCutoffHz => {
                "截止频率必须为有限正数，且不低于 10 Hz 并严格低于奈奎斯特安全上限"
            }
            Self::InvalidResonanceQ => "品质因数 Q 必须为有限正数，且处于 0.05 至 40.0 之间",
            Self::InvalidGainDb => "搁架或峰值增益必须为有限数值，且处于 -36.0 dB 至 +36.0 dB 之间",
            Self::InvalidMorphPosition => "变形位置参数必须为有限数值，且处于 0.0 至 1.0 之间",
            Self::InvalidSmoothingMs => "参数平滑时间必须为有限非负数，且不超过 5000.0 ms",
            Self::InvalidDriveDb => "驱动增益必须为有限数值，且处于 0.0 dB 至 +24.0 dB 之间",
            Self::InvalidOutputTrimDb => {
                "输出微调增益必须为有限数值，且处于 -36.0 dB 至 +36.0 dB 之间"
            }
            Self::InvalidCascadeStages => "级联阶数必须处于 1 至 4 阶（即 12 至 48 dB/oct）之间",
            Self::InvalidFrequencyQuery => "频响查询频率必须为有限正数，且低于奈奎斯特频率",
            Self::BufferLengthMismatch => "输入缓冲与输出缓冲长度不一致",
            Self::StereoBufferMismatch => "左右声道输入与输出缓冲长度必须一致",
            Self::StageIndexOutOfBounds => "级联滤波器索引超出当前有效范围",
        }
    }
}

impl fmt::Display for ZdfSvfError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SvfMode {
    LowPass,
    BandPass,
    BandPassNormalized,
    HighPass,
    Notch,
    AllPass,
    Peak,
    Bell,
    LowShelf,
    HighShelf,
    Morph,
}

impl SvfMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::LowPass => "低通",
            Self::BandPass => "带通",
            Self::BandPassNormalized => "归一化带通",
            Self::HighPass => "高通",
            Self::Notch => "陷波",
            Self::AllPass => "全通",
            Self::Peak => "峰值谐振",
            Self::Bell => "钟形均衡",
            Self::LowShelf => "低频搁架",
            Self::HighShelf => "高频搁架",
            Self::Morph => "连续变形",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MorphCurve {
    Linear,
    EqualPower,
    SCurve,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SaturationModel {
    Linear,
    SoftTanh,
    AsymmetricSoft,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SvfParams {
    pub sample_rate: f64,
    pub cutoff_hz: f64,
    pub q: f64,
    pub gain_db: f64,
    pub morph: f64,
    pub mode: SvfMode,
    pub morph_curve: MorphCurve,
    pub saturation: SaturationModel,
    pub drive_db: f64,
    pub output_trim_db: f64,
}

impl Default for SvfParams {
    fn default() -> Self {
        Self {
            sample_rate: 48_000.0,
            cutoff_hz: 1_000.0,
            q: core::f64::consts::FRAC_1_SQRT_2,
            gain_db: 0.0,
            morph: 0.0,
            mode: SvfMode::Morph,
            morph_curve: MorphCurve::EqualPower,
            saturation: SaturationModel::Linear,
            drive_db: 0.0,
            output_trim_db: 0.0,
        }
    }
}

impl SvfParams {
    pub fn validate(&self) -> Result<(), ZdfSvfError> {
        if !self.sample_rate.is_finite()
            || self.sample_rate < MIN_SAMPLE_RATE_HZ
            || self.sample_rate > MAX_SAMPLE_RATE_HZ
        {
            return Err(ZdfSvfError::InvalidSampleRate);
        }
        let max_cutoff = self.sample_rate * NYQUIST_SAFETY_RATIO;
        if !self.cutoff_hz.is_finite()
            || self.cutoff_hz < MIN_CUTOFF_HZ
            || self.cutoff_hz >= max_cutoff
        {
            return Err(ZdfSvfError::InvalidCutoffHz);
        }
        if !self.q.is_finite() || self.q < MIN_RESONANCE_Q || self.q > MAX_RESONANCE_Q {
            return Err(ZdfSvfError::InvalidResonanceQ);
        }
        if !self.gain_db.is_finite() || self.gain_db < MIN_GAIN_DB || self.gain_db > MAX_GAIN_DB {
            return Err(ZdfSvfError::InvalidGainDb);
        }
        if !self.morph.is_finite() || self.morph < 0.0 || self.morph > 1.0 {
            return Err(ZdfSvfError::InvalidMorphPosition);
        }
        if !self.drive_db.is_finite()
            || self.drive_db < MIN_DRIVE_DB
            || self.drive_db > MAX_DRIVE_DB
        {
            return Err(ZdfSvfError::InvalidDriveDb);
        }
        if !self.output_trim_db.is_finite()
            || self.output_trim_db < MIN_GAIN_DB
            || self.output_trim_db > MAX_GAIN_DB
        {
            return Err(ZdfSvfError::InvalidOutputTrimDb);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MorphWeights {
    pub m0: f64,
    pub m1: f64,
    pub m2: f64,
}

fn curve_blend_pair(t: f64, curve: MorphCurve) -> (f64, f64) {
    let ct = clamp_f64(t, 0.0, 1.0);
    match curve {
        MorphCurve::Linear => (1.0 - ct, ct),
        MorphCurve::EqualPower => {
            let (s, c) = sin_cos_f64(ct * HALF_PI);
            (c, s)
        }
        MorphCurve::SCurve => {
            let s = ct * ct * (3.0 - 2.0 * ct);
            (1.0 - s, s)
        }
    }
}

pub fn compute_morph_weights(morph: f64, k: f64, curve: MorphCurve) -> MorphWeights {
    let m = clamp_f64(morph, 0.0, 1.0);
    let lp = (0.0, 0.0, 1.0);
    let bp = (0.0, k, 0.0);
    let hp = (1.0, -k, -1.0);
    let notch = (1.0, -k, 0.0);
    let (seg_a, seg_b, local_t) = if m < 0.25 {
        (lp, bp, m * 4.0)
    } else if m < 0.5 {
        (bp, hp, (m - 0.25) * 4.0)
    } else if m < 0.75 {
        (hp, notch, (m - 0.5) * 4.0)
    } else {
        (notch, lp, (m - 0.75) * 4.0)
    };
    let (wa, wb) = curve_blend_pair(local_t, curve);
    MorphWeights {
        m0: wa * seg_a.0 + wb * seg_b.0,
        m1: wa * seg_a.1 + wb * seg_b.1,
        m2: wa * seg_a.2 + wb * seg_b.2,
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BiquadEquivalent {
    pub b0: f64,
    pub b1: f64,
    pub b2: f64,
    pub a1: f64,
    pub a2: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SvfCoefficients {
    pub g: f64,
    pub k: f64,
    pub a1: f64,
    pub a2: f64,
    pub a3: f64,
    pub m0: f64,
    pub m1: f64,
    pub m2: f64,
    pub drive_linear: f64,
    pub trim_linear: f64,
    pub sample_rate: f64,
    pub cutoff_hz: f64,
    pub q: f64,
    pub gain_db: f64,
    pub morph: f64,
    pub mode: SvfMode,
    pub morph_curve: MorphCurve,
    pub saturation: SaturationModel,
}

impl SvfCoefficients {
    pub fn from_params(params: &SvfParams) -> Result<Self, ZdfSvfError> {
        params.validate()?;
        let base_g = tan_f64(PI * params.cutoff_hz / params.sample_rate);
        let base_k = 1.0 / params.q;
        let a_amp = db_to_amp_half(params.gain_db);
        let (g, k, m0, m1, m2) = match params.mode {
            SvfMode::LowPass => (base_g, base_k, 0.0, 0.0, 1.0),
            SvfMode::BandPass => (base_g, base_k, 0.0, 1.0, 0.0),
            SvfMode::BandPassNormalized => (base_g, base_k, 0.0, base_k, 0.0),
            SvfMode::HighPass => (base_g, base_k, 1.0, -base_k, -1.0),
            SvfMode::Notch => (base_g, base_k, 1.0, -base_k, 0.0),
            SvfMode::AllPass => (base_g, base_k, 1.0, -2.0 * base_k, 0.0),
            SvfMode::Peak => (base_g, base_k, 1.0, -base_k, -2.0),
            SvfMode::Bell => {
                let bk = base_k / a_amp;
                (base_g, bk, 1.0, bk * (a_amp * a_amp - 1.0), 0.0)
            }
            SvfMode::LowShelf => {
                let lg = base_g / sqrt_f64(a_amp);
                (lg, base_k, 1.0, base_k * (a_amp - 1.0), a_amp * a_amp - 1.0)
            }
            SvfMode::HighShelf => {
                let hg = base_g * sqrt_f64(a_amp);
                (
                    hg,
                    base_k,
                    a_amp * a_amp,
                    base_k * (1.0 - a_amp) * a_amp,
                    1.0 - a_amp * a_amp,
                )
            }
            SvfMode::Morph => {
                let w = compute_morph_weights(params.morph, base_k, params.morph_curve);
                (base_g, base_k, w.m0, w.m1, w.m2)
            }
        };
        let a1 = 1.0 / (1.0 + g * (g + k));
        let a2 = g * a1;
        let a3 = g * a2;
        Ok(Self {
            g,
            k,
            a1,
            a2,
            a3,
            m0,
            m1,
            m2,
            drive_linear: db_to_linear(params.drive_db),
            trim_linear: db_to_linear(params.output_trim_db),
            sample_rate: params.sample_rate,
            cutoff_hz: params.cutoff_hz,
            q: params.q,
            gain_db: params.gain_db,
            morph: params.morph,
            mode: params.mode,
            morph_curve: params.morph_curve,
            saturation: params.saturation,
        })
    }

    pub fn biquad_equivalent(&self) -> BiquadEquivalent {
        let g = self.g;
        let k = self.k;
        let g2 = g * g;
        let norm = 1.0 / (1.0 + k * g + g2);
        let d0 = self.m0;
        let d1 = self.m1;
        let d2 = self.m2;
        let b0 = (d0 * (1.0 + k * g + g2) + d1 * g + d2 * g2) * norm;
        let b1 = (d0 * 2.0 * (g2 - 1.0) + d2 * 2.0 * g2) * norm;
        let b2 = (d0 * (1.0 - k * g + g2) - d1 * g + d2 * g2) * norm;
        let a1 = 2.0 * (g2 - 1.0) * norm;
        let a2 = (1.0 - k * g + g2) * norm;
        BiquadEquivalent { b0, b1, b2, a1, a2 }
    }

    pub fn frequency_response(&self, freq_hz: f64) -> Result<FrequencyResponse, ZdfSvfError> {
        let nyquist = self.sample_rate * 0.5;
        if !freq_hz.is_finite() || freq_hz <= 0.0 || freq_hz >= nyquist {
            return Err(ZdfSvfError::InvalidFrequencyQuery);
        }
        let omega = TWO_PI * freq_hz / self.sample_rate;
        let bq = self.biquad_equivalent();
        let (s1, c1) = sin_cos_f64(omega);
        let (s2, c2) = sin_cos_f64(2.0 * omega);
        let num_re = bq.b0 + bq.b1 * c1 + bq.b2 * c2;
        let num_im = -(bq.b1 * s1 + bq.b2 * s2);
        let den_re = 1.0 + bq.a1 * c1 + bq.a2 * c2;
        let den_im = -(bq.a1 * s1 + bq.a2 * s2);
        let den_mag2 = den_re * den_re + den_im * den_im;
        let safe_den = if den_mag2 < 1.0e-30 {
            1.0e-30
        } else {
            den_mag2
        };
        let h_re = (num_re * den_re + num_im * den_im) / safe_den;
        let h_im = (num_im * den_re - num_re * den_im) / safe_den;
        let mag = sqrt_f64(h_re * h_re + h_im * h_im);
        let phase = atan2_f64(h_im, h_re);
        let delta_w = 1.0e-5;
        let omega_hi = clamp_f64(omega + delta_w, 1.0e-6, PI - 1.0e-6);
        let omega_lo = clamp_f64(omega - delta_w, 1.0e-6, PI - 1.0e-6);
        let phase_hi = eval_biquad_phase(&bq, omega_hi);
        let phase_lo = eval_biquad_phase(&bq, omega_lo);
        let mut d_phase = phase_hi - phase_lo;
        if d_phase > PI {
            d_phase -= TWO_PI;
        } else if d_phase < -PI {
            d_phase += TWO_PI;
        }
        let span = omega_hi - omega_lo;
        let group_delay = if span > 0.0 { -d_phase / span } else { 0.0 };
        Ok(FrequencyResponse {
            freq_hz,
            magnitude_linear: mag,
            magnitude_db: linear_to_db(mag),
            phase_rad: phase,
            group_delay_samples: group_delay,
        })
    }

    pub fn checksum(&self) -> u64 {
        let mut h = FNV_OFFSET_BASIS;
        h = fnv1a_update_f64(h, self.g);
        h = fnv1a_update_f64(h, self.k);
        h = fnv1a_update_f64(h, self.a1);
        h = fnv1a_update_f64(h, self.a2);
        h = fnv1a_update_f64(h, self.a3);
        h = fnv1a_update_f64(h, self.m0);
        h = fnv1a_update_f64(h, self.m1);
        h = fnv1a_update_f64(h, self.m2);
        h
    }
}

fn eval_biquad_phase(bq: &BiquadEquivalent, omega: f64) -> f64 {
    let (s1, c1) = sin_cos_f64(omega);
    let (s2, c2) = sin_cos_f64(2.0 * omega);
    let num_re = bq.b0 + bq.b1 * c1 + bq.b2 * c2;
    let num_im = -(bq.b1 * s1 + bq.b2 * s2);
    let den_re = 1.0 + bq.a1 * c1 + bq.a2 * c2;
    let den_im = -(bq.a1 * s1 + bq.a2 * s2);
    let den_mag2 = den_re * den_re + den_im * den_im;
    let safe_den = if den_mag2 < 1.0e-30 {
        1.0e-30
    } else {
        den_mag2
    };
    let h_re = (num_re * den_re + num_im * den_im) / safe_den;
    let h_im = (num_im * den_re - num_re * den_im) / safe_den;
    atan2_f64(h_im, h_re)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FrequencyResponse {
    pub freq_hz: f64,
    pub magnitude_linear: f64,
    pub magnitude_db: f64,
    pub phase_rad: f64,
    pub group_delay_samples: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SvfOutputs {
    pub low_pass: f64,
    pub band_pass: f64,
    pub high_pass: f64,
    pub notch: f64,
    pub all_pass: f64,
    pub morphed: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SvfState {
    pub ic1eq: f64,
    pub ic2eq: f64,
}

impl SvfState {
    pub fn reset(&mut self) {
        self.ic1eq = 0.0;
        self.ic2eq = 0.0;
    }

    pub fn is_settled(&self, threshold: f64) -> bool {
        abs_f64(self.ic1eq) <= threshold && abs_f64(self.ic2eq) <= threshold
    }

    pub fn flush_denormals(&mut self) -> u64 {
        let mut count = 0u64;
        let (c1, d1, n1) = sanitize_f64(self.ic1eq);
        let (c2, d2, n2) = sanitize_f64(self.ic2eq);
        self.ic1eq = c1;
        self.ic2eq = c2;
        if d1 || n1 {
            count += 1;
        }
        if d2 || n2 {
            count += 1;
        }
        count
    }

    pub fn energy(&self) -> f64 {
        self.ic1eq * self.ic1eq + self.ic2eq * self.ic2eq
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ParamSmoother {
    current: f64,
    target: f64,
    coeff: f64,
}

impl ParamSmoother {
    pub fn new(initial: f64, sample_rate: f64, smoothing_ms: f64) -> Result<Self, ZdfSvfError> {
        if !sample_rate.is_finite()
            || sample_rate < MIN_SAMPLE_RATE_HZ
            || sample_rate > MAX_SAMPLE_RATE_HZ
        {
            return Err(ZdfSvfError::InvalidSampleRate);
        }
        if !smoothing_ms.is_finite() || smoothing_ms < 0.0 || smoothing_ms > MAX_SMOOTHING_MS {
            return Err(ZdfSvfError::InvalidSmoothingMs);
        }
        let coeff = if smoothing_ms <= 0.0 {
            0.0
        } else {
            let tau_samples = sample_rate * smoothing_ms * 0.001;
            exp_f64(-1.0 / tau_samples)
        };
        Ok(Self {
            current: initial,
            target: initial,
            coeff,
        })
    }

    pub fn set_target(&mut self, target: f64) {
        if target.is_finite() {
            self.target = target;
        }
    }

    pub fn snap_to(&mut self, value: f64) {
        if value.is_finite() {
            self.current = value;
            self.target = value;
        }
    }

    pub fn current(&self) -> f64 {
        self.current
    }

    pub fn target(&self) -> f64 {
        self.target
    }

    pub fn is_settled(&self, epsilon: f64) -> bool {
        abs_f64(self.target - self.current) <= epsilon
    }

    #[inline]
    pub fn next_value(&mut self) -> f64 {
        if self.coeff == 0.0 {
            self.current = self.target;
            return self.current;
        }
        self.current = self.target + self.coeff * (self.current - self.target);
        if abs_f64(self.target - self.current) < 1.0e-12 {
            self.current = self.target;
        }
        self.current
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FilterDiagnosticSnapshot {
    pub processed_samples: u64,
    pub peak_abs: f64,
    pub rms: f64,
    pub denormal_flush_count: u64,
    pub non_finite_recovery_count: u64,
    pub state_energy: f64,
    pub checksum: u64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ZdfSvfFilter {
    params: SvfParams,
    coeffs: SvfCoefficients,
    state: SvfState,
    cutoff_smoother: ParamSmoother,
    q_smoother: ParamSmoother,
    morph_smoother: ParamSmoother,
    smoothing_enabled: bool,
    processed_samples: u64,
    peak_abs: f64,
    energy_sum: f64,
    denormal_flush_count: u64,
    non_finite_recovery_count: u64,
}

impl ZdfSvfFilter {
    pub fn new(params: SvfParams) -> Result<Self, ZdfSvfError> {
        let coeffs = SvfCoefficients::from_params(&params)?;
        let cutoff_smoother = ParamSmoother::new(params.cutoff_hz, params.sample_rate, 0.0)?;
        let q_smoother = ParamSmoother::new(params.q, params.sample_rate, 0.0)?;
        let morph_smoother = ParamSmoother::new(params.morph, params.sample_rate, 0.0)?;
        Ok(Self {
            params,
            coeffs,
            state: SvfState::default(),
            cutoff_smoother,
            q_smoother,
            morph_smoother,
            smoothing_enabled: false,
            processed_samples: 0,
            peak_abs: 0.0,
            energy_sum: 0.0,
            denormal_flush_count: 0,
            non_finite_recovery_count: 0,
        })
    }

    pub fn set_smoothing_ms(&mut self, smoothing_ms: f64) -> Result<(), ZdfSvfError> {
        self.cutoff_smoother =
            ParamSmoother::new(self.params.cutoff_hz, self.params.sample_rate, smoothing_ms)?;
        self.q_smoother = ParamSmoother::new(self.params.q, self.params.sample_rate, smoothing_ms)?;
        self.morph_smoother =
            ParamSmoother::new(self.params.morph, self.params.sample_rate, smoothing_ms)?;
        self.smoothing_enabled = smoothing_ms > 0.0;
        Ok(())
    }

    pub fn set_params(&mut self, params: SvfParams) -> Result<(), ZdfSvfError> {
        params.validate()?;
        if self.smoothing_enabled && params.sample_rate == self.params.sample_rate {
            self.cutoff_smoother.set_target(params.cutoff_hz);
            self.q_smoother.set_target(params.q);
            self.morph_smoother.set_target(params.morph);
            self.params = params;
            Ok(())
        } else {
            let coeffs = SvfCoefficients::from_params(&params)?;
            self.params = params;
            self.coeffs = coeffs;
            self.cutoff_smoother.snap_to(params.cutoff_hz);
            self.q_smoother.snap_to(params.q);
            self.morph_smoother.snap_to(params.morph);
            Ok(())
        }
    }

    pub fn set_cutoff_hz(&mut self, cutoff_hz: f64) -> Result<(), ZdfSvfError> {
        let mut next = self.params;
        next.cutoff_hz = cutoff_hz;
        self.set_params(next)
    }

    pub fn set_q(&mut self, q: f64) -> Result<(), ZdfSvfError> {
        let mut next = self.params;
        next.q = q;
        self.set_params(next)
    }

    pub fn set_morph(&mut self, morph: f64) -> Result<(), ZdfSvfError> {
        let mut next = self.params;
        next.morph = morph;
        self.set_params(next)
    }

    pub fn set_mode(&mut self, mode: SvfMode) -> Result<(), ZdfSvfError> {
        let mut next = self.params;
        next.mode = mode;
        next.validate()?;
        self.params = next;
        self.coeffs = SvfCoefficients::from_params(&next)?;
        Ok(())
    }

    pub fn params(&self) -> SvfParams {
        self.params
    }

    pub fn coefficients(&self) -> SvfCoefficients {
        self.coeffs
    }

    pub fn state(&self) -> SvfState {
        self.state
    }

    pub fn reset(&mut self) {
        self.state.reset();
        self.processed_samples = 0;
        self.peak_abs = 0.0;
        self.energy_sum = 0.0;
        self.denormal_flush_count = 0;
        self.non_finite_recovery_count = 0;
    }

    pub fn frequency_response(&self, freq_hz: f64) -> Result<FrequencyResponse, ZdfSvfError> {
        self.coeffs.frequency_response(freq_hz)
    }

    pub fn biquad_equivalent(&self) -> BiquadEquivalent {
        self.coeffs.biquad_equivalent()
    }

    pub fn diagnostic_snapshot(&self) -> FilterDiagnosticSnapshot {
        let rms = if self.processed_samples > 0 {
            sqrt_f64(self.energy_sum / (self.processed_samples as f64))
        } else {
            0.0
        };
        let mut h = self.coeffs.checksum();
        h = fnv1a_update_u64(h, self.processed_samples);
        h = fnv1a_update_f64(h, self.state.ic1eq);
        h = fnv1a_update_f64(h, self.state.ic2eq);
        FilterDiagnosticSnapshot {
            processed_samples: self.processed_samples,
            peak_abs: self.peak_abs,
            rms,
            denormal_flush_count: self.denormal_flush_count,
            non_finite_recovery_count: self.non_finite_recovery_count,
            state_energy: self.state.energy(),
            checksum: h,
        }
    }

    #[inline]
    fn step_smoothing(&mut self) {
        if !self.smoothing_enabled {
            return;
        }
        if self.cutoff_smoother.is_settled(1.0e-9)
            && self.q_smoother.is_settled(1.0e-9)
            && self.morph_smoother.is_settled(1.0e-9)
        {
            return;
        }
        let mut dynamic = self.params;
        dynamic.cutoff_hz = self.cutoff_smoother.next_value();
        dynamic.q = self.q_smoother.next_value();
        dynamic.morph = self.morph_smoother.next_value();
        if let Ok(updated) = SvfCoefficients::from_params(&dynamic) {
            self.coeffs = updated;
        }
    }

    #[inline]
    fn tick_core(&mut self, input: f64) -> SvfOutputs {
        self.step_smoothing();
        let (clean_in, d_in, n_in) = sanitize_f64(input);
        if d_in {
            self.denormal_flush_count += 1;
        }
        if n_in {
            self.non_finite_recovery_count += 1;
        }

        let driven = match self.coeffs.saturation {
            SaturationModel::Linear => clean_in * self.coeffs.drive_linear,
            SaturationModel::SoftTanh => tanh_pade(clean_in * self.coeffs.drive_linear),
            SaturationModel::AsymmetricSoft => {
                asymmetric_saturate(clean_in * self.coeffs.drive_linear)
            }
        };

        let v3 = driven - self.state.ic2eq;
        let v1_lin = self.coeffs.a1 * self.state.ic1eq + self.coeffs.a2 * v3;
        let v1 = match self.coeffs.saturation {
            SaturationModel::Linear => v1_lin,
            SaturationModel::SoftTanh => tanh_pade(v1_lin),
            SaturationModel::AsymmetricSoft => asymmetric_saturate(v1_lin),
        };
        let v2 = self.state.ic2eq + self.coeffs.a2 * self.state.ic1eq + self.coeffs.a3 * v3;

        let next_ic1 = 2.0 * v1 - self.state.ic1eq;
        let next_ic2 = 2.0 * v2 - self.state.ic2eq;
        let (s_ic1, d1, n1) = sanitize_f64(next_ic1);
        let (s_ic2, d2, n2) = sanitize_f64(next_ic2);
        self.state.ic1eq = s_ic1;
        self.state.ic2eq = s_ic2;
        if d1 || d2 {
            self.denormal_flush_count += (d1 as u64) + (d2 as u64);
        }
        if n1 || n2 {
            self.non_finite_recovery_count += (n1 as u64) + (n2 as u64);
        }

        let lp = v2;
        let bp = v1;
        let hp = driven - self.coeffs.k * v1 - v2;
        let notch = driven - self.coeffs.k * v1;
        let all_pass = driven - 2.0 * self.coeffs.k * v1;
        let raw_morphed = self.coeffs.m0 * driven + self.coeffs.m1 * v1 + self.coeffs.m2 * v2;
        let (morphed, dm, nm) = sanitize_f64(raw_morphed * self.coeffs.trim_linear);
        if dm {
            self.denormal_flush_count += 1;
        }
        if nm {
            self.non_finite_recovery_count += 1;
        }

        self.processed_samples = self.processed_samples.wrapping_add(1);
        let ap = abs_f64(morphed);
        if ap > self.peak_abs {
            self.peak_abs = ap;
        }
        self.energy_sum += morphed * morphed;

        SvfOutputs {
            low_pass: lp * self.coeffs.trim_linear,
            band_pass: bp * self.coeffs.trim_linear,
            high_pass: hp * self.coeffs.trim_linear,
            notch: notch * self.coeffs.trim_linear,
            all_pass: all_pass * self.coeffs.trim_linear,
            morphed,
        }
    }

    #[inline]
    pub fn process_sample(&mut self, input: f64) -> f64 {
        self.tick_core(input).morphed
    }

    #[inline]
    pub fn process_sample_multi(&mut self, input: f64) -> SvfOutputs {
        self.tick_core(input)
    }

    #[inline]
    pub fn process_sample_f32(&mut self, input: f32) -> f32 {
        let (clean, d, n) = sanitize_f32(input);
        if d {
            self.denormal_flush_count += 1;
        }
        if n {
            self.non_finite_recovery_count += 1;
        }
        let out = self.process_sample(clean as f64) as f32;
        let (clean_out, _, _) = sanitize_f32(out);
        clean_out
    }

    pub fn process_block_in_place(&mut self, buffer: &mut [f64]) {
        let mut i = 0;
        while i < buffer.len() {
            buffer[i] = self.process_sample(buffer[i]);
            i += 1;
        }
    }

    pub fn process_block(&mut self, input: &[f64], output: &mut [f64]) -> Result<(), ZdfSvfError> {
        if input.len() != output.len() {
            return Err(ZdfSvfError::BufferLengthMismatch);
        }
        let mut i = 0;
        while i < input.len() {
            output[i] = self.process_sample(input[i]);
            i += 1;
        }
        Ok(())
    }

    pub fn process_block_f32_in_place(&mut self, buffer: &mut [f32]) {
        let mut i = 0;
        while i < buffer.len() {
            buffer[i] = self.process_sample_f32(buffer[i]);
            i += 1;
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StereoRouting {
    LeftRight,
    MidSide,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StereoZdfSvf {
    left: ZdfSvfFilter,
    right: ZdfSvfFilter,
    routing: StereoRouting,
    spread_octaves: f64,
    base_params: SvfParams,
}

impl StereoZdfSvf {
    pub fn new(params: SvfParams, routing: StereoRouting) -> Result<Self, ZdfSvfError> {
        let left = ZdfSvfFilter::new(params)?;
        let right = ZdfSvfFilter::new(params)?;
        Ok(Self {
            left,
            right,
            routing,
            spread_octaves: 0.0,
            base_params: params,
        })
    }

    pub fn set_spread_octaves(&mut self, spread_octaves: f64) -> Result<(), ZdfSvfError> {
        let clamped = clamp_f64(spread_octaves, -2.0, 2.0);
        let max_cutoff = self.base_params.sample_rate * NYQUIST_SAFETY_RATIO;
        let factor_l = exp_f64(-0.5 * clamped * LN2);
        let factor_r = exp_f64(0.5 * clamped * LN2);
        let mut lp = self.base_params;
        let mut rp = self.base_params;
        lp.cutoff_hz = clamp_f64(
            self.base_params.cutoff_hz * factor_l,
            MIN_CUTOFF_HZ,
            max_cutoff - 1.0,
        );
        rp.cutoff_hz = clamp_f64(
            self.base_params.cutoff_hz * factor_r,
            MIN_CUTOFF_HZ,
            max_cutoff - 1.0,
        );
        self.left.set_params(lp)?;
        self.right.set_params(rp)?;
        self.spread_octaves = clamped;
        Ok(())
    }

    pub fn set_params(&mut self, params: SvfParams) -> Result<(), ZdfSvfError> {
        params.validate()?;
        self.base_params = params;
        self.set_spread_octaves(self.spread_octaves)
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
    }

    pub fn routing(&self) -> StereoRouting {
        self.routing
    }

    pub fn process_frame(&mut self, in_l: f64, in_r: f64) -> (f64, f64) {
        match self.routing {
            StereoRouting::LeftRight => (
                self.left.process_sample(in_l),
                self.right.process_sample(in_r),
            ),
            StereoRouting::MidSide => {
                let mid = 0.5 * (in_l + in_r);
                let side = 0.5 * (in_l - in_r);
                let proc_mid = self.left.process_sample(mid);
                let proc_side = self.right.process_sample(side);
                (proc_mid + proc_side, proc_mid - proc_side)
            }
        }
    }

    pub fn process_stereo_block(
        &mut self,
        in_l: &[f64],
        in_r: &[f64],
        out_l: &mut [f64],
        out_r: &mut [f64],
    ) -> Result<(), ZdfSvfError> {
        if in_l.len() != in_r.len() || in_l.len() != out_l.len() || in_l.len() != out_r.len() {
            return Err(ZdfSvfError::StereoBufferMismatch);
        }
        let mut i = 0;
        while i < in_l.len() {
            let (ol, or) = self.process_frame(in_l[i], in_r[i]);
            out_l[i] = ol;
            out_r[i] = or;
            i += 1;
        }
        Ok(())
    }

    pub fn left(&self) -> &ZdfSvfFilter {
        &self.left
    }

    pub fn right(&self) -> &ZdfSvfFilter {
        &self.right
    }
}

pub fn butterworth_stage_q(stage_index: usize, total_stages: usize) -> Result<f64, ZdfSvfError> {
    if total_stages == 0 || total_stages > MAX_CASCADE_STAGES {
        return Err(ZdfSvfError::InvalidCascadeStages);
    }
    if stage_index >= total_stages {
        return Err(ZdfSvfError::StageIndexOutOfBounds);
    }
    let order = (total_stages * 2) as f64;
    let angle = PI * (2.0 * (stage_index as f64) + 1.0) / (2.0 * order);
    let (_, c) = sin_cos_f64(angle);
    let denom = 2.0 * abs_f64(c);
    let safe_denom = if denom < 1.0e-6 { 1.0e-6 } else { denom };
    Ok(clamp_f64(
        1.0 / safe_denom,
        MIN_RESONANCE_Q,
        MAX_RESONANCE_Q,
    ))
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CascadedZdfSvf {
    stages: [ZdfSvfFilter; MAX_CASCADE_STAGES],
    active_stages: usize,
    base_params: SvfParams,
}

impl CascadedZdfSvf {
    pub fn new_butterworth(params: SvfParams, active_stages: usize) -> Result<Self, ZdfSvfError> {
        params.validate()?;
        if active_stages == 0 || active_stages > MAX_CASCADE_STAGES {
            return Err(ZdfSvfError::InvalidCascadeStages);
        }
        let default_filter = ZdfSvfFilter::new(params)?;
        let mut stages = [default_filter; MAX_CASCADE_STAGES];
        let mut i = 0;
        while i < active_stages {
            let mut sp = params;
            sp.q = butterworth_stage_q(i, active_stages)?;
            stages[i] = ZdfSvfFilter::new(sp)?;
            i += 1;
        }
        Ok(Self {
            stages,
            active_stages,
            base_params: params,
        })
    }

    pub fn active_stages(&self) -> usize {
        self.active_stages
    }

    pub fn slope_db_per_octave(&self) -> u32 {
        (self.active_stages as u32) * 12
    }

    pub fn stage(&self, index: usize) -> Result<&ZdfSvfFilter, ZdfSvfError> {
        if index >= self.active_stages {
            return Err(ZdfSvfError::StageIndexOutOfBounds);
        }
        Ok(&self.stages[index])
    }

    pub fn set_cutoff_hz(&mut self, cutoff_hz: f64) -> Result<(), ZdfSvfError> {
        let mut next = self.base_params;
        next.cutoff_hz = cutoff_hz;
        next.validate()?;
        let mut i = 0;
        while i < self.active_stages {
            self.stages[i].set_cutoff_hz(cutoff_hz)?;
            i += 1;
        }
        self.base_params = next;
        Ok(())
    }

    pub fn reset(&mut self) {
        let mut i = 0;
        while i < self.active_stages {
            self.stages[i].reset();
            i += 1;
        }
    }

    pub fn process_sample(&mut self, input: f64) -> f64 {
        let mut sig = input;
        let mut i = 0;
        while i < self.active_stages {
            sig = self.stages[i].process_sample(sig);
            i += 1;
        }
        sig
    }

    pub fn process_block_in_place(&mut self, buffer: &mut [f64]) {
        let mut i = 0;
        while i < buffer.len() {
            buffer[i] = self.process_sample(buffer[i]);
            i += 1;
        }
    }

    pub fn cascade_magnitude_db(&self, freq_hz: f64) -> Result<f64, ZdfSvfError> {
        let mut total_db = 0.0;
        let mut i = 0;
        while i < self.active_stages {
            total_db += self.stages[i].frequency_response(freq_hz)?.magnitude_db;
            i += 1;
        }
        Ok(total_db)
    }
}

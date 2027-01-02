#![cfg_attr(not(test), no_std)]

use core::fmt;

const PI: f64 = core::f64::consts::PI;
const TAU: f64 = core::f64::consts::TAU;
const FRAC_PI_2: f64 = core::f64::consts::FRAC_PI_2;
const FRAC_PI_4: f64 = core::f64::consts::FRAC_PI_4;
const LN_2: f64 = core::f64::consts::LN_2;
const LN_10: f64 = core::f64::consts::LN_10;
const INV_SQRT_2: f64 = core::f64::consts::FRAC_1_SQRT_2;

const DENORMAL_THRESHOLD: f64 = 1.0e-24;
const SMOOTH_SNAP_EPS: f64 = 1.0e-12;
const MAX_STAGES: usize = 8;
const MAX_CHANNELS: usize = 2;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_FREQ_HZ: f64 = 1.0;
const MIN_Q: f64 = 0.05;
const MAX_Q: f64 = 40.0;
const MIN_GAIN_DB: f64 = -48.0;
const MAX_GAIN_DB: f64 = 48.0;
const MIN_SMOOTH_MS: f64 = 0.0;
const MAX_SMOOTH_MS: f64 = 5_000.0;
const MIN_SLOPE: f64 = 0.1;
const MAX_SLOPE: f64 = 4.0;
const MIN_MAG_DB_FLOOR: f64 = -180.0;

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
fn floor_f64(x: f64) -> f64 {
    let truncated = x as i64;
    let t = truncated as f64;
    if x < t { t - 1.0 } else { t }
}

#[inline]
fn flush_denormal(x: f64) -> (f64, bool) {
    if !x.is_finite() {
        (0.0, true)
    } else if x != 0.0 && abs_f64(x) < DENORMAL_THRESHOLD {
        (0.0, true)
    } else {
        (x, false)
    }
}

#[inline]
fn sqrt_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return 0.0;
    }
    let bits = x.to_bits();
    let approx_bits = (bits >> 1) + 0x1ff8_0000_0000_0000;
    let mut y = f64::from_bits(approx_bits);
    y = 0.5 * (y + x / y);
    y = 0.5 * (y + x / y);
    y = 0.5 * (y + x / y);
    y = 0.5 * (y + x / y);
    y = 0.5 * (y + x / y);
    y = 0.5 * (y + x / y);
    y
}

#[inline]
fn sin_poly(r: f64) -> f64 {
    let r2 = r * r;
    r * (1.0
        + r2 * (-1.0 / 6.0
            + r2 * (1.0 / 120.0
                + r2 * (-1.0 / 5_040.0
                    + r2 * (1.0 / 362_880.0
                        + r2 * (-1.0 / 39_916_800.0 + r2 * (1.0 / 6_227_020_800.0)))))))
}

#[inline]
fn cos_poly(r: f64) -> f64 {
    let r2 = r * r;
    1.0 + r2
        * (-0.5
            + r2 * (1.0 / 24.0
                + r2 * (-1.0 / 720.0
                    + r2 * (1.0 / 40_320.0
                        + r2 * (-1.0 / 3_628_800.0
                            + r2 * (1.0 / 479_001_600.0 + r2 * (-1.0 / 87_178_291_200.0)))))))
}

#[inline]
fn sin_cos_f64(angle: f64) -> (f64, f64) {
    if !angle.is_finite() {
        return (0.0, 1.0);
    }
    let k_turns = floor_f64(angle / TAU + 0.5);
    let mut r = angle - k_turns * TAU;
    let mut sign_s = 1.0;
    let mut sign_c = 1.0;
    if r > FRAC_PI_2 {
        r = PI - r;
        sign_c = -1.0;
    } else if r < -FRAC_PI_2 {
        r = -PI - r;
        sign_c = -1.0;
    }
    if r < 0.0 {
        r = -r;
        sign_s = -sign_s;
    }
    let (s, c) = if r > FRAC_PI_4 {
        let u = FRAC_PI_2 - r;
        (cos_poly(u), sin_poly(u))
    } else {
        (sin_poly(r), cos_poly(r))
    };
    (s * sign_s, c * sign_c)
}

#[inline]
fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return if x < 0.0 { 0.0 } else { f64::MAX };
    }
    let clamped = clamp_f64(x, -700.0, 700.0);
    let k_f = floor_f64(clamped / LN_2 + 0.5);
    let r = clamped - k_f * LN_2;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1.0;
    while n <= 16.0 {
        term *= r / n;
        sum += term;
        n += 1.0;
    }
    let k = k_f as i64;
    let pow2 = f64::from_bits(((k + 1023) as u64) << 52);
    sum * pow2
}

#[inline]
fn ln_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return -1_000.0;
    }
    let bits = x.to_bits();
    let exp_biased = ((bits >> 52) & 0x7ff) as i64;
    let mut e = exp_biased - 1023;
    let mut m = f64::from_bits((bits & 0x000f_ffff_ffff_ffff) | 0x3ff0_0000_0000_0000);
    if exp_biased == 0 {
        let scaled = x * f64::from_bits((54 + 1023_u64) << 52);
        let s_bits = scaled.to_bits();
        e = (((s_bits >> 52) & 0x7ff) as i64) - 1023 - 54;
        m = f64::from_bits((s_bits & 0x000f_ffff_ffff_ffff) | 0x3ff0_0000_0000_0000);
    }
    if m > 1.414_213_562_373_095_1 {
        m *= 0.5;
        e += 1;
    }
    let t = (m - 1.0) / (m + 1.0);
    let t2 = t * t;
    let mut term = t;
    let mut sum = term;
    let mut denom = 3.0;
    while denom <= 25.0 {
        term *= t2;
        sum += term / denom;
        denom += 2.0;
    }
    2.0 * sum + (e as f64) * LN_2
}

#[inline]
fn pow10_f64(x: f64) -> f64 {
    exp_f64(x * LN_10)
}

#[inline]
fn log10_f64(x: f64) -> f64 {
    ln_f64(x) / LN_10
}

#[inline]
fn sinh_f64(x: f64) -> f64 {
    let ep = exp_f64(x);
    let em = exp_f64(-x);
    0.5 * (ep - em)
}

#[inline]
fn atan_unit(x: f64) -> f64 {
    let c = 0.267_949_192_431_122_7;
    if x > c {
        let u = (x - 0.577_350_269_189_625_7) / (1.0 + x * 0.577_350_269_189_625_7);
        PI / 6.0 + atan_series(u)
    } else {
        atan_series(x)
    }
}

#[inline]
fn atan_series(x: f64) -> f64 {
    let x2 = x * x;
    let mut term = x;
    let mut sum = x;
    let mut k = 1.0;
    while k <= 14.0 {
        term *= -x2;
        sum += term / (2.0 * k + 1.0);
        k += 1.0;
    }
    sum
}

#[inline]
fn atan2_f64(y: f64, x: f64) -> f64 {
    if !x.is_finite() || !y.is_finite() {
        return 0.0;
    }
    if x == 0.0 {
        if y > 0.0 {
            return FRAC_PI_2;
        } else if y < 0.0 {
            return -FRAC_PI_2;
        } else {
            return 0.0;
        }
    }
    let ax = abs_f64(x);
    let ay = abs_f64(y);
    let base = if ay <= ax {
        atan_unit(ay / ax)
    } else {
        FRAC_PI_2 - atan_unit(ax / ay)
    };
    if x > 0.0 {
        if y >= 0.0 { base } else { -base }
    } else if y >= 0.0 {
        PI - base
    } else {
        base - PI
    }
}

#[inline]
fn wrap_phase_rad(phase: f64) -> f64 {
    if !phase.is_finite() {
        return 0.0;
    }
    let turns = floor_f64(phase / TAU + 0.5);
    phase - turns * TAU
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BiquadDf2tError {
    InvalidSampleRate,
    InvalidFrequency,
    InvalidQ,
    InvalidGainDb,
    InvalidSmoothTime,
    InvalidSlope,
    InvalidStageIndex,
    InvalidStageCount,
    InvalidCoefficients,
    UnstableCoefficients,
    ChannelCountMismatch,
}

impl BiquadDf2tError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效：必须为有限正数且位于 8000 Hz 至 384000 Hz 之间",
            Self::InvalidFrequency => "截止频率无效：必须为有限正数且严格低于奈奎斯特频率",
            Self::InvalidQ => "品质因数 Q 无效：必须为有限正数且位于 0.05 至 40.0 之间",
            Self::InvalidGainDb => "增益分贝无效：必须为有限数值且位于 -48.0 dB 至 48.0 dB 之间",
            Self::InvalidSmoothTime => "平滑时间无效：必须为有限非负数且不超过 5000.0 ms",
            Self::InvalidSlope => "斜率参数无效：必须为有限正数且位于 0.1 至 4.0 之间",
            Self::InvalidStageIndex => "级联段索引越界：超出最大支持段数 8",
            Self::InvalidStageCount => "级联段数量无效：必须位于 1 至 8 之间",
            Self::InvalidCoefficients => "双二阶滤波器系数无效：必须全部为有限数值且归一化分母非零",
            Self::UnstableCoefficients => "双二阶滤波器系数不稳定：极点超出单位圆",
            Self::ChannelCountMismatch => "声道缓冲区长度不一致：左右声道采样点数量必须相同",
        }
    }
}

impl fmt::Display for BiquadDf2tError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl core::error::Error for BiquadDf2tError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BiquadFilterMode {
    Bypass,
    LowPass,
    HighPass,
    BandPassConstantSkirt,
    BandPassConstantPeak,
    Notch,
    AllPass,
    Peaking,
    LowShelf,
    HighShelf,
}

impl BiquadFilterMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Bypass => "直通",
            Self::LowPass => "低通",
            Self::HighPass => "高通",
            Self::BandPassConstantSkirt => "带通（等裙边）",
            Self::BandPassConstantPeak => "带通（等峰值）",
            Self::Notch => "陷波",
            Self::AllPass => "全通",
            Self::Peaking => "峰值均衡",
            Self::LowShelf => "低架均衡",
            Self::HighShelf => "高架均衡",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SmoothingMode {
    Instant,
    OnePoleExponential,
    LinearRamp,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BiquadResponsePoint {
    pub freq_hz: f64,
    pub magnitude_lin: f64,
    pub magnitude_db: f64,
    pub phase_rad: f64,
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

    pub fn from_raw(
        b0: f64,
        b1: f64,
        b2: f64,
        a0: f64,
        a1: f64,
        a2: f64,
    ) -> Result<Self, BiquadDf2tError> {
        if !b0.is_finite()
            || !b1.is_finite()
            || !b2.is_finite()
            || !a0.is_finite()
            || !a1.is_finite()
            || !a2.is_finite()
            || abs_f64(a0) < 1.0e-18
        {
            return Err(BiquadDf2tError::InvalidCoefficients);
        }
        let inv_a0 = 1.0 / a0;
        let coeffs = Self {
            b0: b0 * inv_a0,
            b1: b1 * inv_a0,
            b2: b2 * inv_a0,
            a1: a1 * inv_a0,
            a2: a2 * inv_a0,
        };
        if !coeffs.is_finite() {
            return Err(BiquadDf2tError::InvalidCoefficients);
        }
        if !coeffs.is_stable() {
            return Err(BiquadDf2tError::UnstableCoefficients);
        }
        Ok(coeffs)
    }

    pub fn is_finite(self) -> bool {
        self.b0.is_finite()
            && self.b1.is_finite()
            && self.b2.is_finite()
            && self.a1.is_finite()
            && self.a2.is_finite()
    }

    pub fn is_stable(self) -> bool {
        self.is_finite() && abs_f64(self.a2) < 1.0 && abs_f64(self.a1) < (1.0 + self.a2)
    }

    pub fn max_abs_diff(self, other: Self) -> f64 {
        let d0 = abs_f64(self.b0 - other.b0);
        let d1 = abs_f64(self.b1 - other.b1);
        let d2 = abs_f64(self.b2 - other.b2);
        let d3 = abs_f64(self.a1 - other.a1);
        let d4 = abs_f64(self.a2 - other.a2);
        let mut m = d0;
        if d1 > m {
            m = d1;
        }
        if d2 > m {
            m = d2;
        }
        if d3 > m {
            m = d3;
        }
        if d4 > m {
            m = d4;
        }
        m
    }

    pub fn design(
        mode: BiquadFilterMode,
        sample_rate_hz: f64,
        freq_hz: f64,
        q: f64,
        gain_db: f64,
        slope: f64,
    ) -> Result<Self, BiquadDf2tError> {
        validate_sample_rate(sample_rate_hz)?;
        if matches!(mode, BiquadFilterMode::Bypass) {
            return Ok(Self::identity());
        }
        validate_frequency(freq_hz, sample_rate_hz)?;
        validate_q(q)?;
        validate_gain_db(gain_db)?;
        validate_slope(slope)?;

        let w0 = TAU * freq_hz / sample_rate_hz;
        let (sin_w0, cos_w0) = sin_cos_f64(w0);
        let alpha_q = sin_w0 / (2.0 * q);
        let a_lin = pow10_f64(gain_db / 40.0);

        let (b0, b1, b2, a0, a1, a2) = match mode {
            BiquadFilterMode::Bypass => (1.0, 0.0, 0.0, 1.0, 0.0, 0.0),
            BiquadFilterMode::LowPass => {
                let b1 = 1.0 - cos_w0;
                let b0 = 0.5 * b1;
                (b0, b1, b0, 1.0 + alpha_q, -2.0 * cos_w0, 1.0 - alpha_q)
            }
            BiquadFilterMode::HighPass => {
                let b0 = 0.5 * (1.0 + cos_w0);
                let b1 = -(1.0 + cos_w0);
                (b0, b1, b0, 1.0 + alpha_q, -2.0 * cos_w0, 1.0 - alpha_q)
            }
            BiquadFilterMode::BandPassConstantSkirt => (
                q * alpha_q,
                0.0,
                -q * alpha_q,
                1.0 + alpha_q,
                -2.0 * cos_w0,
                1.0 - alpha_q,
            ),
            BiquadFilterMode::BandPassConstantPeak => (
                alpha_q,
                0.0,
                -alpha_q,
                1.0 + alpha_q,
                -2.0 * cos_w0,
                1.0 - alpha_q,
            ),
            BiquadFilterMode::Notch => (
                1.0,
                -2.0 * cos_w0,
                1.0,
                1.0 + alpha_q,
                -2.0 * cos_w0,
                1.0 - alpha_q,
            ),
            BiquadFilterMode::AllPass => (
                1.0 - alpha_q,
                -2.0 * cos_w0,
                1.0 + alpha_q,
                1.0 + alpha_q,
                -2.0 * cos_w0,
                1.0 - alpha_q,
            ),
            BiquadFilterMode::Peaking => (
                1.0 + alpha_q * a_lin,
                -2.0 * cos_w0,
                1.0 - alpha_q * a_lin,
                1.0 + alpha_q / a_lin,
                -2.0 * cos_w0,
                1.0 - alpha_q / a_lin,
            ),
            BiquadFilterMode::LowShelf => {
                let shelf_inner = (a_lin + 1.0 / a_lin) * (1.0 / slope - 1.0) + 2.0;
                let alpha_s = if shelf_inner > 0.0 {
                    0.5 * sin_w0 * sqrt_f64(shelf_inner)
                } else {
                    alpha_q
                };
                let two_sqrt_a_alpha = 2.0 * sqrt_f64(a_lin) * alpha_s;
                let b0 = a_lin * ((a_lin + 1.0) - (a_lin - 1.0) * cos_w0 + two_sqrt_a_alpha);
                let b1 = 2.0 * a_lin * ((a_lin - 1.0) - (a_lin + 1.0) * cos_w0);
                let b2 = a_lin * ((a_lin + 1.0) - (a_lin - 1.0) * cos_w0 - two_sqrt_a_alpha);
                let a0 = (a_lin + 1.0) + (a_lin - 1.0) * cos_w0 + two_sqrt_a_alpha;
                let a1 = -2.0 * ((a_lin - 1.0) + (a_lin + 1.0) * cos_w0);
                let a2 = (a_lin + 1.0) + (a_lin - 1.0) * cos_w0 - two_sqrt_a_alpha;
                (b0, b1, b2, a0, a1, a2)
            }
            BiquadFilterMode::HighShelf => {
                let shelf_inner = (a_lin + 1.0 / a_lin) * (1.0 / slope - 1.0) + 2.0;
                let alpha_s = if shelf_inner > 0.0 {
                    0.5 * sin_w0 * sqrt_f64(shelf_inner)
                } else {
                    alpha_q
                };
                let two_sqrt_a_alpha = 2.0 * sqrt_f64(a_lin) * alpha_s;
                let b0 = a_lin * ((a_lin + 1.0) + (a_lin - 1.0) * cos_w0 + two_sqrt_a_alpha);
                let b1 = -2.0 * a_lin * ((a_lin - 1.0) + (a_lin + 1.0) * cos_w0);
                let b2 = a_lin * ((a_lin + 1.0) + (a_lin - 1.0) * cos_w0 - two_sqrt_a_alpha);
                let a0 = (a_lin + 1.0) - (a_lin - 1.0) * cos_w0 + two_sqrt_a_alpha;
                let a1 = 2.0 * ((a_lin - 1.0) - (a_lin + 1.0) * cos_w0);
                let a2 = (a_lin + 1.0) - (a_lin - 1.0) * cos_w0 - two_sqrt_a_alpha;
                (b0, b1, b2, a0, a1, a2)
            }
        };

        Self::from_raw(b0, b1, b2, a0, a1, a2)
    }

    pub fn design_with_bandwidth_oct(
        mode: BiquadFilterMode,
        sample_rate_hz: f64,
        freq_hz: f64,
        bandwidth_oct: f64,
        gain_db: f64,
    ) -> Result<Self, BiquadDf2tError> {
        validate_sample_rate(sample_rate_hz)?;
        validate_frequency(freq_hz, sample_rate_hz)?;
        if !bandwidth_oct.is_finite() || bandwidth_oct <= 0.01 || bandwidth_oct > 10.0 {
            return Err(BiquadDf2tError::InvalidQ);
        }
        let w0 = TAU * freq_hz / sample_rate_hz;
        let (sin_w0, _cos_w0) = sin_cos_f64(w0);
        let denom = if abs_f64(sin_w0) < 1.0e-12 {
            1.0e-12
        } else {
            sin_w0
        };
        let sinh_term = sinh_f64(0.5 * LN_2 * bandwidth_oct * w0 / denom);
        let q = clamp_f64(1.0 / (2.0 * sinh_term.max(1.0e-6)), MIN_Q, MAX_Q);
        Self::design(mode, sample_rate_hz, freq_hz, q, gain_db, 1.0)
    }

    pub fn frequency_response(self, freq_hz: f64, sample_rate_hz: f64) -> BiquadResponsePoint {
        let clamped_sr = clamp_f64(sample_rate_hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ);
        let clamped_f = clamp_f64(freq_hz, 0.0, clamped_sr * 0.5);
        let w = TAU * clamped_f / clamped_sr;
        let (s1, c1) = sin_cos_f64(w);
        let (s2, c2) = sin_cos_f64(2.0 * w);

        let num_re = self.b0 + self.b1 * c1 + self.b2 * c2;
        let num_im = -(self.b1 * s1 + self.b2 * s2);
        let den_re = 1.0 + self.a1 * c1 + self.a2 * c2;
        let den_im = -(self.a1 * s1 + self.a2 * s2);

        let den_mag2 = den_re * den_re + den_im * den_im;
        let (h_re, h_im) = if den_mag2 > 1.0e-30 {
            let inv = 1.0 / den_mag2;
            (
                (num_re * den_re + num_im * den_im) * inv,
                (num_im * den_re - num_re * den_im) * inv,
            )
        } else {
            (0.0, 0.0)
        };
        let mag_lin = sqrt_f64(h_re * h_re + h_im * h_im);
        let mag_db = if mag_lin > 1.0e-9 {
            clamp_f64(20.0 * log10_f64(mag_lin), MIN_MAG_DB_FLOOR, 180.0)
        } else {
            MIN_MAG_DB_FLOOR
        };
        let phase_rad = atan2_f64(h_im, h_re);

        BiquadResponsePoint {
            freq_hz: clamped_f,
            magnitude_lin: mag_lin,
            magnitude_db: mag_db,
            phase_rad,
        }
    }

    pub fn magnitude_db(self, freq_hz: f64, sample_rate_hz: f64) -> f64 {
        self.frequency_response(freq_hz, sample_rate_hz)
            .magnitude_db
    }

    pub fn phase_rad(self, freq_hz: f64, sample_rate_hz: f64) -> f64 {
        self.frequency_response(freq_hz, sample_rate_hz).phase_rad
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BiquadStageConfig {
    pub enabled: bool,
    pub mode: BiquadFilterMode,
    pub freq_hz: f64,
    pub q: f64,
    pub gain_db: f64,
    pub slope: f64,
    pub smooth_mode: SmoothingMode,
    pub smooth_ms: f64,
}

impl BiquadStageConfig {
    pub fn bypass() -> Self {
        Self {
            enabled: false,
            mode: BiquadFilterMode::Bypass,
            freq_hz: 1_000.0,
            q: INV_SQRT_2,
            gain_db: 0.0,
            slope: 1.0,
            smooth_mode: SmoothingMode::OnePoleExponential,
            smooth_ms: 5.0,
        }
    }

    pub fn new(
        mode: BiquadFilterMode,
        freq_hz: f64,
        q: f64,
        gain_db: f64,
        slope: f64,
        smooth_mode: SmoothingMode,
        smooth_ms: f64,
    ) -> Self {
        Self {
            enabled: true,
            mode,
            freq_hz,
            q,
            gain_db,
            slope,
            smooth_mode,
            smooth_ms,
        }
    }

    pub fn validate(self, sample_rate_hz: f64) -> Result<(), BiquadDf2tError> {
        validate_sample_rate(sample_rate_hz)?;
        validate_smooth_ms(self.smooth_ms)?;
        if !self.enabled || matches!(self.mode, BiquadFilterMode::Bypass) {
            return Ok(());
        }
        validate_frequency(self.freq_hz, sample_rate_hz)?;
        validate_q(self.q)?;
        validate_gain_db(self.gain_db)?;
        validate_slope(self.slope)?;
        Ok(())
    }

    pub fn to_coeffs(self, sample_rate_hz: f64) -> Result<BiquadCoeffs, BiquadDf2tError> {
        self.validate(sample_rate_hz)?;
        if !self.enabled || matches!(self.mode, BiquadFilterMode::Bypass) {
            return Ok(BiquadCoeffs::identity());
        }
        BiquadCoeffs::design(
            self.mode,
            sample_rate_hz,
            self.freq_hz,
            self.q,
            self.gain_db,
            self.slope,
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tdf2State {
    pub z1: f64,
    pub z2: f64,
    pub denormal_flushed_count: u64,
}

impl Tdf2State {
    pub fn zero() -> Self {
        Self {
            z1: 0.0,
            z2: 0.0,
            denormal_flushed_count: 0,
        }
    }

    #[inline]
    pub fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    #[inline]
    pub fn max_abs_state(&self) -> f64 {
        let a1 = abs_f64(self.z1);
        let a2 = abs_f64(self.z2);
        if a1 > a2 { a1 } else { a2 }
    }

    #[inline]
    pub fn process_sample(&mut self, input: f64, c: BiquadCoeffs, denormal_guard: bool) -> f64 {
        let x = if input.is_finite() { input } else { 0.0 };
        let y_raw = c.b0 * x + self.z1;
        let z1_raw = c.b1 * x - c.a1 * y_raw + self.z2;
        let z2_raw = c.b2 * x - c.a2 * y_raw;

        if denormal_guard {
            let (y, fy) = flush_denormal(y_raw);
            let (z1, f1) = flush_denormal(z1_raw);
            let (z2, f2) = flush_denormal(z2_raw);
            if fy || f1 || f2 {
                self.denormal_flushed_count = self.denormal_flushed_count.saturating_add(1);
            }
            self.z1 = z1;
            self.z2 = z2;
            y
        } else {
            self.z1 = if z1_raw.is_finite() { z1_raw } else { 0.0 };
            self.z2 = if z2_raw.is_finite() { z2_raw } else { 0.0 };
            if y_raw.is_finite() { y_raw } else { 0.0 }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SmoothBiquadStage {
    sample_rate_hz: f64,
    config: BiquadStageConfig,
    current: BiquadCoeffs,
    target: BiquadCoeffs,
    step_delta: BiquadCoeffs,
    remaining_ramp_samples: u32,
    exp_alpha: f64,
    smoothing_active: bool,
    denormal_guard: bool,
    states: [Tdf2State; MAX_CHANNELS],
}

impl SmoothBiquadStage {
    pub fn new(sample_rate_hz: f64, config: BiquadStageConfig) -> Result<Self, BiquadDf2tError> {
        let target = config.to_coeffs(sample_rate_hz)?;
        let exp_alpha = compute_exp_alpha(sample_rate_hz, config.smooth_ms);
        Ok(Self {
            sample_rate_hz,
            config,
            current: target,
            target,
            step_delta: BiquadCoeffs {
                b0: 0.0,
                b1: 0.0,
                b2: 0.0,
                a1: 0.0,
                a2: 0.0,
            },
            remaining_ramp_samples: 0,
            exp_alpha,
            smoothing_active: false,
            denormal_guard: true,
            states: [Tdf2State::zero(); MAX_CHANNELS],
        })
    }

    pub fn bypass(sample_rate_hz: f64) -> Result<Self, BiquadDf2tError> {
        Self::new(sample_rate_hz, BiquadStageConfig::bypass())
    }

    pub fn set_sample_rate(&mut self, sample_rate_hz: f64) -> Result<(), BiquadDf2tError> {
        validate_sample_rate(sample_rate_hz)?;
        let new_target = self.config.to_coeffs(sample_rate_hz)?;
        self.sample_rate_hz = sample_rate_hz;
        self.configure_transition(new_target, self.config.smooth_mode, self.config.smooth_ms);
        Ok(())
    }

    pub fn set_config(&mut self, config: BiquadStageConfig) -> Result<(), BiquadDf2tError> {
        let new_target = config.to_coeffs(self.sample_rate_hz)?;
        self.config = config;
        self.configure_transition(new_target, config.smooth_mode, config.smooth_ms);
        Ok(())
    }

    pub fn set_enabled(&mut self, enabled: bool) -> Result<(), BiquadDf2tError> {
        let mut updated = self.config;
        updated.enabled = enabled;
        self.set_config(updated)
    }

    pub fn set_target_coeffs(
        &mut self,
        target: BiquadCoeffs,
        smooth_mode: SmoothingMode,
        smooth_ms: f64,
    ) -> Result<(), BiquadDf2tError> {
        if !target.is_finite() {
            return Err(BiquadDf2tError::InvalidCoefficients);
        }
        if !target.is_stable() {
            return Err(BiquadDf2tError::UnstableCoefficients);
        }
        validate_smooth_ms(smooth_ms)?;
        self.config.smooth_mode = smooth_mode;
        self.config.smooth_ms = smooth_ms;
        self.configure_transition(target, smooth_mode, smooth_ms);
        Ok(())
    }

    fn configure_transition(
        &mut self,
        target: BiquadCoeffs,
        smooth_mode: SmoothingMode,
        smooth_ms: f64,
    ) {
        self.target = target;
        self.exp_alpha = compute_exp_alpha(self.sample_rate_hz, smooth_ms);

        match smooth_mode {
            SmoothingMode::Instant => {
                self.current = target;
                self.remaining_ramp_samples = 0;
                self.smoothing_active = false;
            }
            SmoothingMode::OnePoleExponential => {
                if smooth_ms <= 0.0 || self.current.max_abs_diff(target) <= SMOOTH_SNAP_EPS {
                    self.current = target;
                    self.smoothing_active = false;
                } else {
                    self.smoothing_active = true;
                }
                self.remaining_ramp_samples = 0;
            }
            SmoothingMode::LinearRamp => {
                let total_samples = compute_ramp_samples(self.sample_rate_hz, smooth_ms);
                if total_samples == 0 || self.current.max_abs_diff(target) <= SMOOTH_SNAP_EPS {
                    self.current = target;
                    self.remaining_ramp_samples = 0;
                    self.smoothing_active = false;
                } else {
                    let inv = 1.0 / (total_samples as f64);
                    self.step_delta = BiquadCoeffs {
                        b0: (target.b0 - self.current.b0) * inv,
                        b1: (target.b1 - self.current.b1) * inv,
                        b2: (target.b2 - self.current.b2) * inv,
                        a1: (target.a1 - self.current.a1) * inv,
                        a2: (target.a2 - self.current.a2) * inv,
                    };
                    self.remaining_ramp_samples = total_samples;
                    self.smoothing_active = true;
                }
            }
        }
    }

    pub fn snap_to_target(&mut self) {
        self.current = self.target;
        self.remaining_ramp_samples = 0;
        self.smoothing_active = false;
    }

    pub fn set_denormal_guard(&mut self, enabled: bool) {
        self.denormal_guard = enabled;
    }

    pub fn reset_states(&mut self) {
        for state in &mut self.states {
            state.reset();
        }
    }

    #[inline]
    pub fn advance_coeffs(&mut self) {
        if !self.smoothing_active {
            return;
        }
        match self.config.smooth_mode {
            SmoothingMode::Instant => {
                self.snap_to_target();
            }
            SmoothingMode::OnePoleExponential => {
                let a = self.exp_alpha;
                let next = BiquadCoeffs {
                    b0: self.current.b0 + a * (self.target.b0 - self.current.b0),
                    b1: self.current.b1 + a * (self.target.b1 - self.current.b1),
                    b2: self.current.b2 + a * (self.target.b2 - self.current.b2),
                    a1: self.current.a1 + a * (self.target.a1 - self.current.a1),
                    a2: self.current.a2 + a * (self.target.a2 - self.current.a2),
                };
                if next.is_stable() {
                    self.current = next;
                } else {
                    self.snap_to_target();
                    return;
                }
                if self.current.max_abs_diff(self.target) <= SMOOTH_SNAP_EPS {
                    self.snap_to_target();
                }
            }
            SmoothingMode::LinearRamp => {
                if self.remaining_ramp_samples <= 1 {
                    self.snap_to_target();
                } else {
                    let next = BiquadCoeffs {
                        b0: self.current.b0 + self.step_delta.b0,
                        b1: self.current.b1 + self.step_delta.b1,
                        b2: self.current.b2 + self.step_delta.b2,
                        a1: self.current.a1 + self.step_delta.a1,
                        a2: self.current.a2 + self.step_delta.a2,
                    };
                    self.remaining_ramp_samples -= 1;
                    if next.is_stable() {
                        self.current = next;
                    } else {
                        self.snap_to_target();
                    }
                }
            }
        }
    }

    #[inline]
    pub fn process_sample_mono(&mut self, input: f64) -> f64 {
        self.advance_coeffs();
        self.states[0].process_sample(input, self.current, self.denormal_guard)
    }

    #[inline]
    pub fn process_sample_stereo(&mut self, left: f64, right: f64) -> (f64, f64) {
        self.advance_coeffs();
        let c = self.current;
        let guard = self.denormal_guard;
        let out_l = self.states[0].process_sample(left, c, guard);
        let out_r = self.states[1].process_sample(right, c, guard);
        (out_l, out_r)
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
    ) -> Result<(), BiquadDf2tError> {
        if left.len() != right.len() {
            return Err(BiquadDf2tError::ChannelCountMismatch);
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (ol, or) = self.process_sample_stereo(*l, *r);
            *l = ol;
            *r = or;
        }
        Ok(())
    }

    pub fn config(&self) -> BiquadStageConfig {
        self.config
    }

    pub fn current_coeffs(&self) -> BiquadCoeffs {
        self.current
    }

    pub fn target_coeffs(&self) -> BiquadCoeffs {
        self.target
    }

    pub fn is_smoothing(&self) -> bool {
        self.smoothing_active
    }

    pub fn remaining_ramp_samples(&self) -> u32 {
        self.remaining_ramp_samples
    }

    pub fn denormal_flushed_total(&self) -> u64 {
        self.states[0]
            .denormal_flushed_count
            .saturating_add(self.states[1].denormal_flushed_count)
    }

    pub fn max_abs_state(&self) -> f64 {
        let s0 = self.states[0].max_abs_state();
        let s1 = self.states[1].max_abs_state();
        if s0 > s1 { s0 } else { s1 }
    }

    pub fn frequency_response(&self, freq_hz: f64) -> BiquadResponsePoint {
        self.current
            .frequency_response(freq_hz, self.sample_rate_hz)
    }

    pub fn target_frequency_response(&self, freq_hz: f64) -> BiquadResponsePoint {
        self.target.frequency_response(freq_hz, self.sample_rate_hz)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BiquadDf2tTelemetry {
    pub active_stages: usize,
    pub smoothing_stages: usize,
    pub global_bypass: bool,
    pub output_trim_lin: f64,
    pub total_denormal_flushed: u64,
    pub max_abs_state: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BiquadDf2tCascade {
    sample_rate_hz: f64,
    active_stages: usize,
    global_bypass: bool,
    output_trim_lin: f64,
    stages: [SmoothBiquadStage; MAX_STAGES],
}

impl BiquadDf2tCascade {
    pub fn new(sample_rate_hz: f64, active_stages: usize) -> Result<Self, BiquadDf2tError> {
        validate_sample_rate(sample_rate_hz)?;
        validate_stage_count(active_stages)?;
        let proto = SmoothBiquadStage::bypass(sample_rate_hz)?;
        Ok(Self {
            sample_rate_hz,
            active_stages,
            global_bypass: false,
            output_trim_lin: 1.0,
            stages: [proto; MAX_STAGES],
        })
    }

    pub fn max_stages() -> usize {
        MAX_STAGES
    }

    pub fn sample_rate_hz(&self) -> f64 {
        self.sample_rate_hz
    }

    pub fn active_stages(&self) -> usize {
        self.active_stages
    }

    pub fn set_active_stages(&mut self, count: usize) -> Result<(), BiquadDf2tError> {
        validate_stage_count(count)?;
        self.active_stages = count;
        Ok(())
    }

    pub fn set_global_bypass(&mut self, bypass: bool) {
        self.global_bypass = bypass;
    }

    pub fn set_output_trim_db(&mut self, trim_db: f64) -> Result<(), BiquadDf2tError> {
        validate_gain_db(trim_db)?;
        self.output_trim_lin = pow10_f64(trim_db / 20.0);
        Ok(())
    }

    pub fn set_sample_rate(&mut self, sample_rate_hz: f64) -> Result<(), BiquadDf2tError> {
        validate_sample_rate(sample_rate_hz)?;
        for stage in &mut self.stages {
            stage.set_sample_rate(sample_rate_hz)?;
        }
        self.sample_rate_hz = sample_rate_hz;
        Ok(())
    }

    pub fn set_denormal_guard(&mut self, enabled: bool) {
        for stage in &mut self.stages {
            stage.set_denormal_guard(enabled);
        }
    }

    pub fn configure_stage(
        &mut self,
        index: usize,
        config: BiquadStageConfig,
    ) -> Result<(), BiquadDf2tError> {
        if index >= MAX_STAGES {
            return Err(BiquadDf2tError::InvalidStageIndex);
        }
        self.stages[index].set_config(config)
    }

    pub fn set_stage_enabled(
        &mut self,
        index: usize,
        enabled: bool,
    ) -> Result<(), BiquadDf2tError> {
        if index >= MAX_STAGES {
            return Err(BiquadDf2tError::InvalidStageIndex);
        }
        self.stages[index].set_enabled(enabled)
    }

    pub fn configure_butterworth(
        &mut self,
        mode: BiquadFilterMode,
        freq_hz: f64,
        order_stages: usize,
        smooth_mode: SmoothingMode,
        smooth_ms: f64,
    ) -> Result<(), BiquadDf2tError> {
        validate_stage_count(order_stages)?;
        validate_frequency(freq_hz, self.sample_rate_hz)?;
        validate_smooth_ms(smooth_ms)?;
        let filter_mode = match mode {
            BiquadFilterMode::LowPass => BiquadFilterMode::LowPass,
            BiquadFilterMode::HighPass => BiquadFilterMode::HighPass,
            _ => return Err(BiquadDf2tError::InvalidCoefficients),
        };
        let total_order = (order_stages * 2) as f64;
        for k in 0..order_stages {
            let angle = ((2 * k + 1) as f64) * PI / (2.0 * total_order);
            let (_s, c) = sin_cos_f64(angle);
            let q = clamp_f64(1.0 / (2.0 * c.max(1.0e-6)), MIN_Q, MAX_Q);
            let cfg =
                BiquadStageConfig::new(filter_mode, freq_hz, q, 0.0, 1.0, smooth_mode, smooth_ms);
            self.stages[k].set_config(cfg)?;
        }
        for k in order_stages..MAX_STAGES {
            self.stages[k].set_config(BiquadStageConfig::bypass())?;
        }
        self.active_stages = order_stages;
        Ok(())
    }

    pub fn configure_linkwitz_riley_lr4(
        &mut self,
        mode: BiquadFilterMode,
        freq_hz: f64,
        smooth_mode: SmoothingMode,
        smooth_ms: f64,
    ) -> Result<(), BiquadDf2tError> {
        validate_frequency(freq_hz, self.sample_rate_hz)?;
        validate_smooth_ms(smooth_ms)?;
        let filter_mode = match mode {
            BiquadFilterMode::LowPass => BiquadFilterMode::LowPass,
            BiquadFilterMode::HighPass => BiquadFilterMode::HighPass,
            _ => return Err(BiquadDf2tError::InvalidCoefficients),
        };
        let cfg = BiquadStageConfig::new(
            filter_mode,
            freq_hz,
            INV_SQRT_2,
            0.0,
            1.0,
            smooth_mode,
            smooth_ms,
        );
        self.stages[0].set_config(cfg)?;
        self.stages[1].set_config(cfg)?;
        for k in 2..MAX_STAGES {
            self.stages[k].set_config(BiquadStageConfig::bypass())?;
        }
        self.active_stages = 2;
        Ok(())
    }

    pub fn stage(&self, index: usize) -> Result<&SmoothBiquadStage, BiquadDf2tError> {
        if index >= MAX_STAGES {
            return Err(BiquadDf2tError::InvalidStageIndex);
        }
        Ok(&self.stages[index])
    }

    pub fn snap_all_to_target(&mut self) {
        for stage in &mut self.stages {
            stage.snap_to_target();
        }
    }

    pub fn reset_all_states(&mut self) {
        for stage in &mut self.stages {
            stage.reset_states();
        }
    }

    #[inline]
    pub fn process_sample_mono(&mut self, input: f64) -> f64 {
        if self.global_bypass {
            return if input.is_finite() { input } else { 0.0 };
        }
        let mut x = input;
        for idx in 0..self.active_stages {
            x = self.stages[idx].process_sample_mono(x);
        }
        x * self.output_trim_lin
    }

    #[inline]
    pub fn process_sample_stereo(&mut self, left: f64, right: f64) -> (f64, f64) {
        if self.global_bypass {
            let l = if left.is_finite() { left } else { 0.0 };
            let r = if right.is_finite() { right } else { 0.0 };
            return (l, r);
        }
        let mut l = left;
        let mut r = right;
        for idx in 0..self.active_stages {
            let (ol, or) = self.stages[idx].process_sample_stereo(l, r);
            l = ol;
            r = or;
        }
        (l * self.output_trim_lin, r * self.output_trim_lin)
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
    ) -> Result<(), BiquadDf2tError> {
        if left.len() != right.len() {
            return Err(BiquadDf2tError::ChannelCountMismatch);
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (ol, or) = self.process_sample_stereo(*l, *r);
            *l = ol;
            *r = or;
        }
        Ok(())
    }

    pub fn combined_response(&self, freq_hz: f64) -> BiquadResponsePoint {
        let clamped_f = clamp_f64(freq_hz, 0.0, self.sample_rate_hz * 0.5);
        if self.global_bypass {
            return BiquadResponsePoint {
                freq_hz: clamped_f,
                magnitude_lin: 1.0,
                magnitude_db: 0.0,
                phase_rad: 0.0,
            };
        }
        let mut mag_lin = self.output_trim_lin;
        let mut phase_sum = 0.0;
        for idx in 0..self.active_stages {
            let p = self.stages[idx].frequency_response(clamped_f);
            mag_lin *= p.magnitude_lin;
            phase_sum += p.phase_rad;
        }
        let mag_db = if mag_lin > 1.0e-9 {
            clamp_f64(20.0 * log10_f64(mag_lin), MIN_MAG_DB_FLOOR, 180.0)
        } else {
            MIN_MAG_DB_FLOOR
        };
        BiquadResponsePoint {
            freq_hz: clamped_f,
            magnitude_lin: mag_lin,
            magnitude_db: mag_db,
            phase_rad: wrap_phase_rad(phase_sum),
        }
    }

    pub fn combined_target_response(&self, freq_hz: f64) -> BiquadResponsePoint {
        let clamped_f = clamp_f64(freq_hz, 0.0, self.sample_rate_hz * 0.5);
        if self.global_bypass {
            return BiquadResponsePoint {
                freq_hz: clamped_f,
                magnitude_lin: 1.0,
                magnitude_db: 0.0,
                phase_rad: 0.0,
            };
        }
        let mut mag_lin = self.output_trim_lin;
        let mut phase_sum = 0.0;
        for idx in 0..self.active_stages {
            let p = self.stages[idx].target_frequency_response(clamped_f);
            mag_lin *= p.magnitude_lin;
            phase_sum += p.phase_rad;
        }
        let mag_db = if mag_lin > 1.0e-9 {
            clamp_f64(20.0 * log10_f64(mag_lin), MIN_MAG_DB_FLOOR, 180.0)
        } else {
            MIN_MAG_DB_FLOOR
        };
        BiquadResponsePoint {
            freq_hz: clamped_f,
            magnitude_lin: mag_lin,
            magnitude_db: mag_db,
            phase_rad: wrap_phase_rad(phase_sum),
        }
    }

    pub fn sample_combined_response_grid(
        &self,
        freqs_hz: &[f64],
        out_points: &mut [BiquadResponsePoint],
    ) -> usize {
        let n = if freqs_hz.len() < out_points.len() {
            freqs_hz.len()
        } else {
            out_points.len()
        };
        for i in 0..n {
            out_points[i] = self.combined_response(freqs_hz[i]);
        }
        n
    }

    pub fn is_any_smoothing(&self) -> bool {
        for idx in 0..self.active_stages {
            if self.stages[idx].is_smoothing() {
                return true;
            }
        }
        false
    }

    pub fn total_denormal_flushed(&self) -> u64 {
        let mut total = 0_u64;
        for idx in 0..self.active_stages {
            total = total.saturating_add(self.stages[idx].denormal_flushed_total());
        }
        total
    }

    pub fn telemetry(&self) -> BiquadDf2tTelemetry {
        let mut smoothing_stages = 0_usize;
        let mut total_flushed = 0_u64;
        let mut max_state = 0.0_f64;
        for idx in 0..self.active_stages {
            let st = &self.stages[idx];
            if st.is_smoothing() {
                smoothing_stages += 1;
            }
            total_flushed = total_flushed.saturating_add(st.denormal_flushed_total());
            let s = st.max_abs_state();
            if s > max_state {
                max_state = s;
            }
        }
        BiquadDf2tTelemetry {
            active_stages: self.active_stages,
            smoothing_stages,
            global_bypass: self.global_bypass,
            output_trim_lin: self.output_trim_lin,
            total_denormal_flushed: total_flushed,
            max_abs_state: max_state,
        }
    }
}

#[inline]
fn validate_sample_rate(sample_rate_hz: f64) -> Result<(), BiquadDf2tError> {
    if !sample_rate_hz.is_finite()
        || sample_rate_hz < MIN_SAMPLE_RATE_HZ
        || sample_rate_hz > MAX_SAMPLE_RATE_HZ
    {
        return Err(BiquadDf2tError::InvalidSampleRate);
    }
    Ok(())
}

#[inline]
fn validate_frequency(freq_hz: f64, sample_rate_hz: f64) -> Result<(), BiquadDf2tError> {
    if !freq_hz.is_finite() || freq_hz < MIN_FREQ_HZ || freq_hz >= sample_rate_hz * 0.5 {
        return Err(BiquadDf2tError::InvalidFrequency);
    }
    Ok(())
}

#[inline]
fn validate_q(q: f64) -> Result<(), BiquadDf2tError> {
    if !q.is_finite() || q < MIN_Q || q > MAX_Q {
        return Err(BiquadDf2tError::InvalidQ);
    }
    Ok(())
}

#[inline]
fn validate_gain_db(gain_db: f64) -> Result<(), BiquadDf2tError> {
    if !gain_db.is_finite() || gain_db < MIN_GAIN_DB || gain_db > MAX_GAIN_DB {
        return Err(BiquadDf2tError::InvalidGainDb);
    }
    Ok(())
}

#[inline]
fn validate_smooth_ms(smooth_ms: f64) -> Result<(), BiquadDf2tError> {
    if !smooth_ms.is_finite() || smooth_ms < MIN_SMOOTH_MS || smooth_ms > MAX_SMOOTH_MS {
        return Err(BiquadDf2tError::InvalidSmoothTime);
    }
    Ok(())
}

#[inline]
fn validate_slope(slope: f64) -> Result<(), BiquadDf2tError> {
    if !slope.is_finite() || slope < MIN_SLOPE || slope > MAX_SLOPE {
        return Err(BiquadDf2tError::InvalidSlope);
    }
    Ok(())
}

#[inline]
fn validate_stage_count(count: usize) -> Result<(), BiquadDf2tError> {
    if count == 0 || count > MAX_STAGES {
        return Err(BiquadDf2tError::InvalidStageCount);
    }
    Ok(())
}

#[inline]
fn compute_ramp_samples(sample_rate_hz: f64, smooth_ms: f64) -> u32 {
    if smooth_ms <= 0.0 {
        return 0;
    }
    let samples = sample_rate_hz * smooth_ms * 0.001;
    if samples < 1.0 {
        1
    } else if samples > u32::MAX as f64 {
        u32::MAX
    } else {
        floor_f64(samples + 0.5) as u32
    }
}

#[inline]
fn compute_exp_alpha(sample_rate_hz: f64, smooth_ms: f64) -> f64 {
    if smooth_ms <= 0.0 {
        return 1.0;
    }
    let tau_samples = sample_rate_hz * smooth_ms * 0.001;
    if tau_samples <= 1.0 {
        return 1.0;
    }
    clamp_f64(1.0 - exp_f64(-1.0 / tau_samples), 1.0e-6, 1.0)
}

#[cfg(test)]
mod tests;

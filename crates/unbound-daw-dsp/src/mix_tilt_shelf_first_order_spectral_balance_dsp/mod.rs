#![cfg_attr(not(test), no_std)]

use core::error::Error;
use core::fmt;

const PI_F64: f64 = core::f64::consts::PI;
const TAU_F64: f64 = core::f64::consts::TAU;
const FRAC_PI_2_F64: f64 = core::f64::consts::FRAC_PI_2;
const FRAC_PI_4_F64: f64 = core::f64::consts::FRAC_PI_4;
const FRAC_PI_6_F64: f64 = core::f64::consts::FRAC_PI_6;
const LN_2_F64: f64 = core::f64::consts::LN_2;
const LN_10_F64: f64 = core::f64::consts::LN_10;
const SQRT_2_F64: f64 = core::f64::consts::SQRT_2;
const FRAC_1_SQRT_2_F64: f64 = core::f64::consts::FRAC_1_SQRT_2;
const TAN_PI_6_F64: f64 = 0.577_350_269_189_625_7_f64;
const TAN_PI_12_F64: f64 = 0.267_949_192_431_122_7_f64;
const DENORMAL_FLOOR_F64: f64 = 1.0e-30;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_PIVOT_HZ: f64 = 20.0;
const MAX_PIVOT_NYQUIST_RATIO: f64 = 0.45;
const MIN_TILT_DB: f64 = -24.0;
const MAX_TILT_DB: f64 = 24.0;
const MIN_OUTPUT_GAIN_DB: f64 = -24.0;
const MAX_OUTPUT_GAIN_DB: f64 = 24.0;
const MIN_SMOOTH_MS: f64 = 0.0;
const MAX_SMOOTH_MS: f64 = 500.0;
const MIN_DB_FLOOR: f64 = -180.0;

#[inline]
fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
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
fn flush_denormal(x: f64) -> f64 {
    if abs_f64(x) < DENORMAL_FLOOR_F64 {
        0.0
    } else {
        x
    }
}

fn sqrt_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return 0.0;
    }
    let mut y = f64::from_bits((x.to_bits() >> 1) + 0x1ff8_0000_0000_0000);
    let mut i = 0;
    while i < 6 {
        y = 0.5 * (y + x / y);
        i += 1;
    }
    y
}

fn hypot_f64(re: f64, im: f64) -> f64 {
    let a = abs_f64(re);
    let b = abs_f64(im);
    if a == 0.0 {
        return b;
    }
    if b == 0.0 {
        return a;
    }
    let (hi, lo) = if a >= b { (a, b) } else { (b, a) };
    let r = lo / hi;
    hi * sqrt_f64(1.0 + r * r)
}

fn scale_pow2_f64(x: f64, k: i32) -> f64 {
    if x == 0.0 || !x.is_finite() {
        return x;
    }
    if k > 1020 {
        return f64::MAX;
    }
    if k < -1020 {
        return 0.0;
    }
    let exp_bits = ((k + 1023) as u64) << 52;
    x * f64::from_bits(exp_bits)
}

fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return if x > 0.0 { f64::INFINITY } else { 0.0 };
    }
    if x > 709.0 {
        return f64::MAX;
    }
    if x < -709.0 {
        return 0.0;
    }
    let k_f = round_f64(x / LN_2_F64);
    let k = k_f as i32;
    let r = x - k_f * LN_2_F64;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1;
    while n <= 20 {
        term *= r / (n as f64);
        sum += term;
        if abs_f64(term) < 1.0e-16 * abs_f64(sum) {
            break;
        }
        n += 1;
    }
    scale_pow2_f64(sum, k)
}

fn ln_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return f64::NEG_INFINITY;
    }
    let bits = x.to_bits();
    let exp_raw = ((bits >> 52) & 0x7ff) as i32;
    let mant_bits = (bits & 0x000f_ffff_ffff_ffff) | 0x3ff0_0000_0000_0000;
    let mut m = f64::from_bits(mant_bits);
    let mut k = exp_raw - 1023;
    if m > SQRT_2_F64 {
        m *= 0.5;
        k += 1;
    } else if m < FRAC_1_SQRT_2_F64 {
        m *= 2.0;
        k -= 1;
    }
    let t = (m - 1.0) / (m + 1.0);
    let t2 = t * t;
    let mut power = t;
    let mut sum = 0.0;
    let mut n = 0;
    while n < 16 {
        let denom = (2 * n + 1) as f64;
        let term = power / denom;
        sum += term;
        if abs_f64(term) < 1.0e-16 {
            break;
        }
        power *= t2;
        n += 1;
    }
    2.0 * sum + (k as f64) * LN_2_F64
}

fn pow10_f64(x: f64) -> f64 {
    exp_f64(x * LN_10_F64)
}

fn log10_f64(x: f64) -> f64 {
    ln_f64(x) / LN_10_F64
}

fn sin_poly(r: f64) -> f64 {
    let r2 = r * r;
    let mut term = r;
    let mut sum = r;
    let mut n = 1;
    while n <= 10 {
        let d1 = (2 * n) as f64;
        let d2 = (2 * n + 1) as f64;
        term *= -r2 / (d1 * d2);
        sum += term;
        if abs_f64(term) < 1.0e-16 {
            break;
        }
        n += 1;
    }
    sum
}

fn cos_poly(r: f64) -> f64 {
    let r2 = r * r;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1;
    while n <= 10 {
        let d1 = (2 * n - 1) as f64;
        let d2 = (2 * n) as f64;
        term *= -r2 / (d1 * d2);
        sum += term;
        if abs_f64(term) < 1.0e-16 {
            break;
        }
        n += 1;
    }
    sum
}

fn sin_cos_f64(x: f64) -> (f64, f64) {
    if !x.is_finite() {
        return (0.0, 1.0);
    }
    let q_f = round_f64(x / FRAC_PI_2_F64);
    let r = x - q_f * FRAC_PI_2_F64;
    let q = (q_f as i64).rem_euclid(4);
    let (s, c) = if abs_f64(r) <= FRAC_PI_4_F64 {
        (sin_poly(r), cos_poly(r))
    } else if r > 0.0 {
        let u = FRAC_PI_2_F64 - r;
        (cos_poly(u), sin_poly(u))
    } else {
        let u = FRAC_PI_2_F64 + r;
        (-cos_poly(u), sin_poly(u))
    };
    match q {
        0 => (s, c),
        1 => (c, -s),
        2 => (-s, -c),
        _ => (-c, s),
    }
}

fn tan_f64(x: f64) -> f64 {
    let (s, c) = sin_cos_f64(x);
    if abs_f64(c) < 1.0e-15 {
        if s >= 0.0 { 1.0e15 } else { -1.0e15 }
    } else {
        s / c
    }
}

fn atan_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return if x > 0.0 {
            FRAC_PI_2_F64
        } else {
            -FRAC_PI_2_F64
        };
    }
    let neg = x < 0.0;
    let mut v = abs_f64(x);
    let inv = v > 1.0;
    if inv {
        v = 1.0 / v;
    }
    let shift = v > TAN_PI_12_F64;
    if shift {
        v = (v - TAN_PI_6_F64) / (1.0 + v * TAN_PI_6_F64);
    }
    let v2 = v * v;
    let mut power = v;
    let mut sum = 0.0;
    let mut n = 0;
    while n < 16 {
        let denom = (2 * n + 1) as f64;
        let term = if n % 2 == 0 {
            power / denom
        } else {
            -power / denom
        };
        sum += term;
        if abs_f64(term) < 1.0e-16 {
            break;
        }
        power *= v2;
        n += 1;
    }
    let mut out = if shift { sum + FRAC_PI_6_F64 } else { sum };
    if inv {
        out = FRAC_PI_2_F64 - out;
    }
    if neg { -out } else { out }
}

fn atan2_f64(y: f64, x: f64) -> f64 {
    if x > 0.0 {
        atan_f64(y / x)
    } else if x < 0.0 && y >= 0.0 {
        atan_f64(y / x) + PI_F64
    } else if x < 0.0 && y < 0.0 {
        atan_f64(y / x) - PI_F64
    } else if x == 0.0 && y > 0.0 {
        FRAC_PI_2_F64
    } else if x == 0.0 && y < 0.0 {
        -FRAC_PI_2_F64
    } else {
        0.0
    }
}

#[inline]
pub fn db_to_linear(db: f64) -> f64 {
    if !db.is_finite() {
        return 1.0;
    }
    pow10_f64(db / 20.0)
}

#[inline]
pub fn linear_to_db(linear: f64) -> f64 {
    let mag = abs_f64(linear);
    if !mag.is_finite() || mag <= 1.0e-9 {
        return MIN_DB_FLOOR;
    }
    20.0 * log10_f64(mag)
}

#[inline]
fn tau_ms_to_coeff(smooth_ms: f64, sample_rate_hz: f64) -> f64 {
    if smooth_ms <= 0.0 || !smooth_ms.is_finite() || sample_rate_hz <= 0.0 {
        return 1.0;
    }
    let tau_samples = smooth_ms * 0.001 * sample_rate_hz;
    if tau_samples <= 1.0e-6 {
        1.0
    } else {
        1.0 - exp_f64(-1.0 / tau_samples)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TiltShelfError {
    InvalidSampleRate(f64),
    InvalidPivotHz { pivot_hz: f64, max_hz: f64 },
    InvalidTiltDb(f64),
    InvalidOutputGainDb(f64),
    InvalidMix(f64),
    InvalidSmoothingMs(f64),
    InvalidFrequencyHz { frequency_hz: f64, nyquist_hz: f64 },
    InvalidBufferLength { left_len: usize, right_len: usize },
}

impl fmt::Display for TiltShelfError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Self::InvalidSampleRate(sr) => write!(
                f,
                "采样率无效：{sr} Hz，允许范围为 {MIN_SAMPLE_RATE_HZ} 至 {MAX_SAMPLE_RATE_HZ} Hz"
            ),
            Self::InvalidPivotHz { pivot_hz, max_hz } => write!(
                f,
                "枢轴频率无效：{pivot_hz} Hz，允许范围为 {MIN_PIVOT_HZ} 至 {max_hz} Hz"
            ),
            Self::InvalidTiltDb(db) => write!(
                f,
                "倾斜增益无效：{db} dB，允许范围为 {MIN_TILT_DB} 至 {MAX_TILT_DB} dB"
            ),
            Self::InvalidOutputGainDb(db) => write!(
                f,
                "输出增益无效：{db} dB，允许范围为 {MIN_OUTPUT_GAIN_DB} 至 {MAX_OUTPUT_GAIN_DB} dB"
            ),
            Self::InvalidMix(mix) => {
                write!(f, "干湿比无效：{mix}，允许范围为 0.0 至 1.0")
            }
            Self::InvalidSmoothingMs(ms) => write!(
                f,
                "平滑时间常数无效：{ms} ms，允许范围为 {MIN_SMOOTH_MS} 至 {MAX_SMOOTH_MS} ms"
            ),
            Self::InvalidFrequencyHz {
                frequency_hz,
                nyquist_hz,
            } => write!(
                f,
                "分析频率无效：{frequency_hz} Hz，允许范围为 0.0 至 {nyquist_hz} Hz"
            ),
            Self::InvalidBufferLength {
                left_len,
                right_len,
            } => write!(
                f,
                "立体声缓冲区长度不一致：左声道 {left_len}，右声道 {right_len}"
            ),
        }
    }
}

impl Error for TiltShelfError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Complex {
    pub re: f64,
    pub im: f64,
}

impl Complex {
    #[inline]
    pub fn new(re: f64, im: f64) -> Self {
        Self { re, im }
    }

    #[inline]
    pub fn add(self, rhs: Self) -> Self {
        Self {
            re: self.re + rhs.re,
            im: self.im + rhs.im,
        }
    }

    #[inline]
    pub fn sub(self, rhs: Self) -> Self {
        Self {
            re: self.re - rhs.re,
            im: self.im - rhs.im,
        }
    }

    #[inline]
    pub fn mul(self, rhs: Self) -> Self {
        Self {
            re: self.re * rhs.re - self.im * rhs.im,
            im: self.re * rhs.im + self.im * rhs.re,
        }
    }

    #[inline]
    pub fn div(self, rhs: Self) -> Self {
        let denom = rhs.re * rhs.re + rhs.im * rhs.im;
        if denom <= 1.0e-30 {
            Self { re: 0.0, im: 0.0 }
        } else {
            Self {
                re: (self.re * rhs.re + self.im * rhs.im) / denom,
                im: (self.im * rhs.re - self.re * rhs.im) / denom,
            }
        }
    }

    #[inline]
    pub fn magnitude(self) -> f64 {
        hypot_f64(self.re, self.im)
    }

    #[inline]
    pub fn magnitude_db(self) -> f64 {
        linear_to_db(self.magnitude())
    }

    #[inline]
    pub fn phase_rad(self) -> f64 {
        atan2_f64(self.im, self.re)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FrequencyResponsePoint {
    pub frequency_hz: f64,
    pub complex: Complex,
    pub magnitude: f64,
    pub magnitude_db: f64,
    pub phase_rad: f64,
    pub group_delay_samples: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TiltShelfPreset {
    Flat,
    WarmDark,
    BrightAir,
    VocalClarity,
    MasteringTiltGentle,
    BroadcastPresence,
}

impl TiltShelfPreset {
    pub fn to_params(self) -> TiltShelfParams {
        match self {
            Self::Flat => TiltShelfParams {
                pivot_hz: 1_000.0,
                tilt_db: 0.0,
                output_gain_db: 0.0,
                mix: 1.0,
                smoothing_ms: 15.0,
                bypass: false,
            },
            Self::WarmDark => TiltShelfParams {
                pivot_hz: 850.0,
                tilt_db: -4.5,
                output_gain_db: 0.0,
                mix: 1.0,
                smoothing_ms: 20.0,
                bypass: false,
            },
            Self::BrightAir => TiltShelfParams {
                pivot_hz: 1_400.0,
                tilt_db: 4.5,
                output_gain_db: 0.0,
                mix: 1.0,
                smoothing_ms: 20.0,
                bypass: false,
            },
            Self::VocalClarity => TiltShelfParams {
                pivot_hz: 1_100.0,
                tilt_db: 3.0,
                output_gain_db: 0.0,
                mix: 0.85,
                smoothing_ms: 15.0,
                bypass: false,
            },
            Self::MasteringTiltGentle => TiltShelfParams {
                pivot_hz: 1_000.0,
                tilt_db: 1.5,
                output_gain_db: 0.0,
                mix: 1.0,
                smoothing_ms: 35.0,
                bypass: false,
            },
            Self::BroadcastPresence => TiltShelfParams {
                pivot_hz: 750.0,
                tilt_db: 6.0,
                output_gain_db: -0.5,
                mix: 1.0,
                smoothing_ms: 10.0,
                bypass: false,
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TiltShelfParams {
    pub pivot_hz: f64,
    pub tilt_db: f64,
    pub output_gain_db: f64,
    pub mix: f64,
    pub smoothing_ms: f64,
    pub bypass: bool,
}

impl Default for TiltShelfParams {
    fn default() -> Self {
        TiltShelfPreset::Flat.to_params()
    }
}

impl TiltShelfParams {
    pub fn validate(self, sample_rate_hz: f64) -> Result<(), TiltShelfError> {
        validate_sample_rate(sample_rate_hz)?;
        let max_pivot = sample_rate_hz * MAX_PIVOT_NYQUIST_RATIO;
        if !self.pivot_hz.is_finite() || self.pivot_hz < MIN_PIVOT_HZ || self.pivot_hz > max_pivot {
            return Err(TiltShelfError::InvalidPivotHz {
                pivot_hz: self.pivot_hz,
                max_hz: max_pivot,
            });
        }
        if !self.tilt_db.is_finite() || self.tilt_db < MIN_TILT_DB || self.tilt_db > MAX_TILT_DB {
            return Err(TiltShelfError::InvalidTiltDb(self.tilt_db));
        }
        if !self.output_gain_db.is_finite()
            || self.output_gain_db < MIN_OUTPUT_GAIN_DB
            || self.output_gain_db > MAX_OUTPUT_GAIN_DB
        {
            return Err(TiltShelfError::InvalidOutputGainDb(self.output_gain_db));
        }
        if !self.mix.is_finite() || self.mix < 0.0 || self.mix > 1.0 {
            return Err(TiltShelfError::InvalidMix(self.mix));
        }
        if !self.smoothing_ms.is_finite()
            || self.smoothing_ms < MIN_SMOOTH_MS
            || self.smoothing_ms > MAX_SMOOTH_MS
        {
            return Err(TiltShelfError::InvalidSmoothingMs(self.smoothing_ms));
        }
        Ok(())
    }

    pub fn complementary_gains_db(self) -> (f64, f64) {
        let half = 0.5 * self.tilt_db;
        (-half, half)
    }

    pub fn complementary_gains_linear(self) -> (f64, f64) {
        let (low_db, high_db) = self.complementary_gains_db();
        (db_to_linear(low_db), db_to_linear(high_db))
    }
}

fn validate_sample_rate(sample_rate_hz: f64) -> Result<(), TiltShelfError> {
    if !sample_rate_hz.is_finite()
        || sample_rate_hz < MIN_SAMPLE_RATE_HZ
        || sample_rate_hz > MAX_SAMPLE_RATE_HZ
    {
        return Err(TiltShelfError::InvalidSampleRate(sample_rate_hz));
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TiltShelfCoeffs {
    pub b0: f64,
    pub b1: f64,
    pub a1: f64,
    pub warp_k: f64,
    pub half_gain_linear: f64,
    pub pivot_hz: f64,
    pub tilt_db: f64,
    pub sample_rate_hz: f64,
}

impl TiltShelfCoeffs {
    pub fn compute(
        sample_rate_hz: f64,
        pivot_hz: f64,
        tilt_db: f64,
    ) -> Result<Self, TiltShelfError> {
        validate_sample_rate(sample_rate_hz)?;
        let max_pivot = sample_rate_hz * MAX_PIVOT_NYQUIST_RATIO;
        if !pivot_hz.is_finite() || pivot_hz < MIN_PIVOT_HZ || pivot_hz > max_pivot {
            return Err(TiltShelfError::InvalidPivotHz {
                pivot_hz,
                max_hz: max_pivot,
            });
        }
        if !tilt_db.is_finite() || tilt_db < MIN_TILT_DB || tilt_db > MAX_TILT_DB {
            return Err(TiltShelfError::InvalidTiltDb(tilt_db));
        }
        Ok(Self::compute_unchecked(sample_rate_hz, pivot_hz, tilt_db))
    }

    fn compute_unchecked(sample_rate_hz: f64, pivot_hz: f64, tilt_db: f64) -> Self {
        let max_pivot = sample_rate_hz * MAX_PIVOT_NYQUIST_RATIO;
        let f0 = clamp_f64(pivot_hz, MIN_PIVOT_HZ, max_pivot);
        let g = clamp_f64(tilt_db, MIN_TILT_DB, MAX_TILT_DB);
        let warp_k = tan_f64(PI_F64 * f0 / sample_rate_hz);
        let half_gain_linear = pow10_f64(g / 40.0);
        let denom = 1.0 + half_gain_linear * warp_k;
        let inv_denom = 1.0 / denom;
        let b0 = (warp_k + half_gain_linear) * inv_denom;
        let b1 = (warp_k - half_gain_linear) * inv_denom;
        let a1 = (half_gain_linear * warp_k - 1.0) * inv_denom;
        Self {
            b0,
            b1,
            a1,
            warp_k,
            half_gain_linear,
            pivot_hz: f0,
            tilt_db: g,
            sample_rate_hz,
        }
    }

    pub fn low_gain_db(self) -> f64 {
        -0.5 * self.tilt_db
    }

    pub fn high_gain_db(self) -> f64 {
        0.5 * self.tilt_db
    }

    pub fn is_stable(self) -> bool {
        self.a1.is_finite() && self.b0.is_finite() && self.b1.is_finite() && abs_f64(self.a1) < 1.0
    }

    pub fn evaluate_complex(self, frequency_hz: f64) -> Result<Complex, TiltShelfError> {
        let nyquist = 0.5 * self.sample_rate_hz;
        if !frequency_hz.is_finite() || frequency_hz < 0.0 || frequency_hz > nyquist {
            return Err(TiltShelfError::InvalidFrequencyHz {
                frequency_hz,
                nyquist_hz: nyquist,
            });
        }
        let omega = TAU_F64 * frequency_hz / self.sample_rate_hz;
        let (s, c) = sin_cos_f64(omega);
        let z_inv = Complex::new(c, -s);
        let num = Complex::new(self.b0, 0.0).add(Complex::new(self.b1, 0.0).mul(z_inv));
        let den = Complex::new(1.0, 0.0).add(Complex::new(self.a1, 0.0).mul(z_inv));
        Ok(num.div(den))
    }

    pub fn evaluate_response(
        self,
        frequency_hz: f64,
    ) -> Result<FrequencyResponsePoint, TiltShelfError> {
        let complex = self.evaluate_complex(frequency_hz)?;
        let omega = TAU_F64 * frequency_hz / self.sample_rate_hz;
        let (s, c) = sin_cos_f64(omega);
        let z_inv = Complex::new(c, -s);
        let num = Complex::new(self.b0, 0.0).add(Complex::new(self.b1, 0.0).mul(z_inv));
        let num_d = Complex::new(self.b1, 0.0).mul(z_inv);
        let den = Complex::new(1.0, 0.0).add(Complex::new(self.a1, 0.0).mul(z_inv));
        let den_d = Complex::new(self.a1, 0.0).mul(z_inv);
        let gd = num_d.div(num).re - den_d.div(den).re;
        Ok(FrequencyResponsePoint {
            frequency_hz,
            complex,
            magnitude: complex.magnitude(),
            magnitude_db: complex.magnitude_db(),
            phase_rad: complex.phase_rad(),
            group_delay_samples: gd,
        })
    }

    pub fn evaluate_analog_complex(self, frequency_hz: f64) -> Result<Complex, TiltShelfError> {
        let nyquist = 0.5 * self.sample_rate_hz;
        if !frequency_hz.is_finite() || frequency_hz < 0.0 || frequency_hz > nyquist {
            return Err(TiltShelfError::InvalidFrequencyHz {
                frequency_hz,
                nyquist_hz: nyquist,
            });
        }
        let ratio = frequency_hz / self.pivot_hz;
        let a = self.half_gain_linear;
        let num = Complex::new(1.0, a * ratio);
        let den = Complex::new(a, ratio);
        Ok(num.div(den))
    }

    pub fn evaluate_dc_gain_linear(self) -> f64 {
        (self.b0 + self.b1) / (1.0 + self.a1)
    }

    pub fn evaluate_nyquist_gain_linear(self) -> f64 {
        (self.b0 - self.b1) / (1.0 - self.a1)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct ParamSmoother {
    current: f64,
    target: f64,
    coeff: f64,
}

impl ParamSmoother {
    fn new(initial: f64, coeff: f64) -> Self {
        Self {
            current: initial,
            target: initial,
            coeff,
        }
    }

    fn set_target(&mut self, target: f64) {
        self.target = target;
    }

    fn set_coeff(&mut self, coeff: f64) {
        self.coeff = coeff;
    }

    fn snap(&mut self, value: f64) {
        self.current = value;
        self.target = value;
    }

    #[inline]
    fn is_settled(&self) -> bool {
        abs_f64(self.target - self.current) <= 1.0e-9
    }

    #[inline]
    fn next_value(&mut self) -> f64 {
        let diff = self.target - self.current;
        if abs_f64(diff) <= 1.0e-9 {
            self.current = self.target;
        } else {
            self.current += self.coeff * diff;
        }
        self.current
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Tdf2FirstOrderState {
    z1: f64,
}

impl Tdf2FirstOrderState {
    fn new() -> Self {
        Self { z1: 0.0 }
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
    }

    #[inline]
    fn process(&mut self, x: f64, coeffs: TiltShelfCoeffs) -> f64 {
        let y = coeffs.b0 * x + self.z1;
        self.z1 = flush_denormal(coeffs.b1 * x - coeffs.a1 * y);
        flush_denormal(y)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TiltShelfStats {
    pub processed_samples: u64,
    pub sanitized_inputs: u64,
    pub sanitized_outputs: u64,
}

impl TiltShelfStats {
    fn new() -> Self {
        Self {
            processed_samples: 0,
            sanitized_inputs: 0,
            sanitized_outputs: 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TiltShelfMono {
    sample_rate_hz: f64,
    params: TiltShelfParams,
    pivot_smoother: ParamSmoother,
    tilt_smoother: ParamSmoother,
    gain_smoother: ParamSmoother,
    mix_smoother: ParamSmoother,
    coeffs: TiltShelfCoeffs,
    state: Tdf2FirstOrderState,
    stats: TiltShelfStats,
}

impl TiltShelfMono {
    pub fn new(sample_rate_hz: f64, params: TiltShelfParams) -> Result<Self, TiltShelfError> {
        params.validate(sample_rate_hz)?;
        let coeff = tau_ms_to_coeff(params.smoothing_ms, sample_rate_hz);
        let coeffs =
            TiltShelfCoeffs::compute_unchecked(sample_rate_hz, params.pivot_hz, params.tilt_db);
        Ok(Self {
            sample_rate_hz,
            params,
            pivot_smoother: ParamSmoother::new(params.pivot_hz, coeff),
            tilt_smoother: ParamSmoother::new(params.tilt_db, coeff),
            gain_smoother: ParamSmoother::new(db_to_linear(params.output_gain_db), coeff),
            mix_smoother: ParamSmoother::new(params.mix, coeff),
            coeffs,
            state: Tdf2FirstOrderState::new(),
            stats: TiltShelfStats::new(),
        })
    }

    pub fn from_preset(
        sample_rate_hz: f64,
        preset: TiltShelfPreset,
    ) -> Result<Self, TiltShelfError> {
        Self::new(sample_rate_hz, preset.to_params())
    }

    pub fn sample_rate_hz(&self) -> f64 {
        self.sample_rate_hz
    }

    pub fn params(&self) -> TiltShelfParams {
        self.params
    }

    pub fn coeffs(&self) -> TiltShelfCoeffs {
        self.coeffs
    }

    pub fn stats(&self) -> TiltShelfStats {
        self.stats
    }

    pub fn set_params(&mut self, params: TiltShelfParams) -> Result<(), TiltShelfError> {
        params.validate(self.sample_rate_hz)?;
        let coeff = tau_ms_to_coeff(params.smoothing_ms, self.sample_rate_hz);
        self.pivot_smoother.set_coeff(coeff);
        self.tilt_smoother.set_coeff(coeff);
        self.gain_smoother.set_coeff(coeff);
        self.mix_smoother.set_coeff(coeff);
        self.pivot_smoother.set_target(params.pivot_hz);
        self.tilt_smoother.set_target(params.tilt_db);
        self.gain_smoother
            .set_target(db_to_linear(params.output_gain_db));
        self.mix_smoother.set_target(params.mix);
        self.params = params;
        Ok(())
    }

    pub fn apply_preset(&mut self, preset: TiltShelfPreset) -> Result<(), TiltShelfError> {
        self.set_params(preset.to_params())
    }

    pub fn snap_parameters(&mut self) {
        self.pivot_smoother.snap(self.params.pivot_hz);
        self.tilt_smoother.snap(self.params.tilt_db);
        self.gain_smoother
            .snap(db_to_linear(self.params.output_gain_db));
        self.mix_smoother.snap(self.params.mix);
        self.coeffs = TiltShelfCoeffs::compute_unchecked(
            self.sample_rate_hz,
            self.params.pivot_hz,
            self.params.tilt_db,
        );
    }

    pub fn reset(&mut self) {
        self.state.reset();
        self.stats = TiltShelfStats::new();
    }

    #[inline]
    pub fn process_sample(&mut self, input: f64) -> f64 {
        self.stats.processed_samples += 1;
        let x = if input.is_finite() {
            input
        } else {
            self.stats.sanitized_inputs += 1;
            0.0
        };
        let needs_update = !self.pivot_smoother.is_settled() || !self.tilt_smoother.is_settled();
        let pivot_now = self.pivot_smoother.next_value();
        let tilt_now = self.tilt_smoother.next_value();
        if needs_update {
            self.coeffs =
                TiltShelfCoeffs::compute_unchecked(self.sample_rate_hz, pivot_now, tilt_now);
        }
        let gain_now = self.gain_smoother.next_value();
        let mix_now = self.mix_smoother.next_value();
        if self.params.bypass {
            return x;
        }
        let wet = self.state.process(x, self.coeffs);
        let blended = x + mix_now * (wet - x);
        let out = blended * gain_now;
        if out.is_finite() {
            flush_denormal(out)
        } else {
            self.stats.sanitized_outputs += 1;
            self.state.reset();
            0.0
        }
    }

    pub fn process_block(&mut self, buffer: &mut [f64]) {
        for sample in buffer.iter_mut() {
            *sample = self.process_sample(*sample);
        }
    }

    pub fn evaluate_response(
        &self,
        frequency_hz: f64,
    ) -> Result<FrequencyResponsePoint, TiltShelfError> {
        let target = TiltShelfCoeffs::compute(
            self.sample_rate_hz,
            self.params.pivot_hz,
            self.params.tilt_db,
        )?;
        let base = target.evaluate_response(frequency_hz)?;
        let out_gain = if self.params.bypass {
            1.0
        } else {
            db_to_linear(self.params.output_gain_db)
        };
        let mix = if self.params.bypass {
            0.0
        } else {
            self.params.mix
        };
        let blended = Complex::new(1.0 - mix, 0.0)
            .add(base.complex.mul(Complex::new(mix, 0.0)))
            .mul(Complex::new(out_gain, 0.0));
        Ok(FrequencyResponsePoint {
            frequency_hz,
            complex: blended,
            magnitude: blended.magnitude(),
            magnitude_db: blended.magnitude_db(),
            phase_rad: blended.phase_rad(),
            group_delay_samples: base.group_delay_samples,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TiltShelfStereo {
    sample_rate_hz: f64,
    params: TiltShelfParams,
    pivot_smoother: ParamSmoother,
    tilt_smoother: ParamSmoother,
    gain_smoother: ParamSmoother,
    mix_smoother: ParamSmoother,
    coeffs: TiltShelfCoeffs,
    left_state: Tdf2FirstOrderState,
    right_state: Tdf2FirstOrderState,
    stats: TiltShelfStats,
}

impl TiltShelfStereo {
    pub fn new(sample_rate_hz: f64, params: TiltShelfParams) -> Result<Self, TiltShelfError> {
        params.validate(sample_rate_hz)?;
        let coeff = tau_ms_to_coeff(params.smoothing_ms, sample_rate_hz);
        let coeffs =
            TiltShelfCoeffs::compute_unchecked(sample_rate_hz, params.pivot_hz, params.tilt_db);
        Ok(Self {
            sample_rate_hz,
            params,
            pivot_smoother: ParamSmoother::new(params.pivot_hz, coeff),
            tilt_smoother: ParamSmoother::new(params.tilt_db, coeff),
            gain_smoother: ParamSmoother::new(db_to_linear(params.output_gain_db), coeff),
            mix_smoother: ParamSmoother::new(params.mix, coeff),
            coeffs,
            left_state: Tdf2FirstOrderState::new(),
            right_state: Tdf2FirstOrderState::new(),
            stats: TiltShelfStats::new(),
        })
    }

    pub fn from_preset(
        sample_rate_hz: f64,
        preset: TiltShelfPreset,
    ) -> Result<Self, TiltShelfError> {
        Self::new(sample_rate_hz, preset.to_params())
    }

    pub fn sample_rate_hz(&self) -> f64 {
        self.sample_rate_hz
    }

    pub fn params(&self) -> TiltShelfParams {
        self.params
    }

    pub fn coeffs(&self) -> TiltShelfCoeffs {
        self.coeffs
    }

    pub fn stats(&self) -> TiltShelfStats {
        self.stats
    }

    pub fn set_params(&mut self, params: TiltShelfParams) -> Result<(), TiltShelfError> {
        params.validate(self.sample_rate_hz)?;
        let coeff = tau_ms_to_coeff(params.smoothing_ms, self.sample_rate_hz);
        self.pivot_smoother.set_coeff(coeff);
        self.tilt_smoother.set_coeff(coeff);
        self.gain_smoother.set_coeff(coeff);
        self.mix_smoother.set_coeff(coeff);
        self.pivot_smoother.set_target(params.pivot_hz);
        self.tilt_smoother.set_target(params.tilt_db);
        self.gain_smoother
            .set_target(db_to_linear(params.output_gain_db));
        self.mix_smoother.set_target(params.mix);
        self.params = params;
        Ok(())
    }

    pub fn apply_preset(&mut self, preset: TiltShelfPreset) -> Result<(), TiltShelfError> {
        self.set_params(preset.to_params())
    }

    pub fn snap_parameters(&mut self) {
        self.pivot_smoother.snap(self.params.pivot_hz);
        self.tilt_smoother.snap(self.params.tilt_db);
        self.gain_smoother
            .snap(db_to_linear(self.params.output_gain_db));
        self.mix_smoother.snap(self.params.mix);
        self.coeffs = TiltShelfCoeffs::compute_unchecked(
            self.sample_rate_hz,
            self.params.pivot_hz,
            self.params.tilt_db,
        );
    }

    pub fn reset(&mut self) {
        self.left_state.reset();
        self.right_state.reset();
        self.stats = TiltShelfStats::new();
    }

    #[inline]
    pub fn process_frame(&mut self, left_in: f64, right_in: f64) -> (f64, f64) {
        self.stats.processed_samples += 1;
        let xl = if left_in.is_finite() {
            left_in
        } else {
            self.stats.sanitized_inputs += 1;
            0.0
        };
        let xr = if right_in.is_finite() {
            right_in
        } else {
            self.stats.sanitized_inputs += 1;
            0.0
        };
        let needs_update = !self.pivot_smoother.is_settled() || !self.tilt_smoother.is_settled();
        let pivot_now = self.pivot_smoother.next_value();
        let tilt_now = self.tilt_smoother.next_value();
        if needs_update {
            self.coeffs =
                TiltShelfCoeffs::compute_unchecked(self.sample_rate_hz, pivot_now, tilt_now);
        }
        let gain_now = self.gain_smoother.next_value();
        let mix_now = self.mix_smoother.next_value();
        if self.params.bypass {
            return (xl, xr);
        }
        let wet_l = self.left_state.process(xl, self.coeffs);
        let wet_r = self.right_state.process(xr, self.coeffs);
        let out_l = (xl + mix_now * (wet_l - xl)) * gain_now;
        let out_r = (xr + mix_now * (wet_r - xr)) * gain_now;
        let safe_l = if out_l.is_finite() {
            flush_denormal(out_l)
        } else {
            self.stats.sanitized_outputs += 1;
            self.left_state.reset();
            0.0
        };
        let safe_r = if out_r.is_finite() {
            flush_denormal(out_r)
        } else {
            self.stats.sanitized_outputs += 1;
            self.right_state.reset();
            0.0
        };
        (safe_l, safe_r)
    }

    pub fn process_blocks(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
    ) -> Result<(), TiltShelfError> {
        if left.len() != right.len() {
            return Err(TiltShelfError::InvalidBufferLength {
                left_len: left.len(),
                right_len: right.len(),
            });
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (ol, or) = self.process_frame(*l, *r);
            *l = ol;
            *r = or;
        }
        Ok(())
    }

    pub fn evaluate_response(
        &self,
        frequency_hz: f64,
    ) -> Result<FrequencyResponsePoint, TiltShelfError> {
        let target = TiltShelfCoeffs::compute(
            self.sample_rate_hz,
            self.params.pivot_hz,
            self.params.tilt_db,
        )?;
        let base = target.evaluate_response(frequency_hz)?;
        let out_gain = if self.params.bypass {
            1.0
        } else {
            db_to_linear(self.params.output_gain_db)
        };
        let mix = if self.params.bypass {
            0.0
        } else {
            self.params.mix
        };
        let blended = Complex::new(1.0 - mix, 0.0)
            .add(base.complex.mul(Complex::new(mix, 0.0)))
            .mul(Complex::new(out_gain, 0.0));
        Ok(FrequencyResponsePoint {
            frequency_hz,
            complex: blended,
            magnitude: blended.magnitude(),
            magnitude_db: blended.magnitude_db(),
            phase_rad: blended.phase_rad(),
            group_delay_samples: base.group_delay_samples,
        })
    }
}

#[cfg(test)]
mod tests;

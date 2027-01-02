#![cfg_attr(not(test), no_std)]

use core::error::Error;
use core::fmt;

const PI: f64 = core::f64::consts::PI;
const FRAC_PI_2: f64 = core::f64::consts::FRAC_PI_2;
const FRAC_PI_4: f64 = core::f64::consts::FRAC_PI_4;
const FRAC_PI_8: f64 = core::f64::consts::FRAC_PI_8;
const TWO_PI: f64 = PI * 2.0;
const LN_2: f64 = core::f64::consts::LN_2;
const LN_10: f64 = core::f64::consts::LN_10;
const MIN_SAMPLE_RATE_HZ: f64 = 1_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 768_000.0;
const MIN_CENTER_FREQ_HZ: f64 = 1.0;
const MIN_OCTAVE_BW: f64 = 0.001;
const MAX_OCTAVE_BW: f64 = 10.0;
const MIN_Q_FACTOR: f64 = 0.05;
const MAX_Q_FACTOR: f64 = 500.0;
const MIN_DEPTH_DB: f64 = -120.0;
const MAX_DEPTH_DB: f64 = 0.0;
const DENORMAL_THRESHOLD: f64 = 1.0e-30;
const MAX_CASCADE_STAGES: usize = 4;

fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

fn floor_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return x;
    }
    let i = x as i64;
    let f = i as f64;
    if x < f { f - 1.0 } else { f }
}

fn sqrt_f64(x: f64) -> f64 {
    if x < 0.0 || x.is_nan() {
        return f64::NAN;
    }
    if x == 0.0 || x.is_infinite() {
        return x;
    }
    let mut y = f64::from_bits((x.to_bits() >> 1) + 0x1ff8_0000_0000_0000);
    let mut i = 0;
    while i < 8 {
        y = 0.5 * (y + x / y);
        i += 1;
    }
    y
}

fn sin_cos_reduced(r: f64) -> (f64, f64) {
    let r2 = r * r;
    let mut s_term = r;
    let mut s = r;
    let mut c_term = 1.0;
    let mut c = 1.0;
    let mut n = 1.0;
    while n <= 12.0 {
        c_term *= -r2 / ((2.0 * n - 1.0) * (2.0 * n));
        c += c_term;
        s_term *= -r2 / ((2.0 * n) * (2.0 * n + 1.0));
        s += s_term;
        n += 1.0;
    }
    (s, c)
}

fn sin_cos_f64(x: f64) -> (f64, f64) {
    if !x.is_finite() {
        return (f64::NAN, f64::NAN);
    }
    let q = floor_f64(x / FRAC_PI_2 + 0.5);
    let r = x - q * FRAC_PI_2;
    let (s, c) = sin_cos_reduced(r);
    let quad = ((q as i64).rem_euclid(4)) as u8;
    match quad {
        0 => (s, c),
        1 => (c, -s),
        2 => (-s, -c),
        _ => (-c, s),
    }
}

fn sin_f64(x: f64) -> f64 {
    sin_cos_f64(x).0
}

fn tan_f64(x: f64) -> f64 {
    let (s, c) = sin_cos_f64(x);
    if abs_f64(c) < 1.0e-15 {
        return if s >= 0.0 { 1.0e15 } else { -1.0e15 };
    }
    s / c
}

fn exp_f64(x: f64) -> f64 {
    if x.is_nan() {
        return f64::NAN;
    }
    if x > 709.0 {
        return f64::INFINITY;
    }
    if x < -745.0 {
        return 0.0;
    }
    let k = floor_f64(x / LN_2 + 0.5) as i32;
    let r = x - (k as f64) * LN_2;
    let mut sum = 1.0;
    let mut term = 1.0;
    let mut n = 1.0;
    while n <= 18.0 {
        term *= r / n;
        sum += term;
        n += 1.0;
    }
    let mut scale = 1.0;
    if k >= 0 {
        let mut p = k;
        let mut base = 2.0;
        while p > 0 {
            if (p & 1) != 0 {
                scale *= base;
            }
            base *= base;
            p >>= 1;
        }
    } else {
        let mut p = -k;
        let mut base = 0.5;
        while p > 0 {
            if (p & 1) != 0 {
                scale *= base;
            }
            base *= base;
            p >>= 1;
        }
    }
    sum * scale
}

fn exp2_f64(x: f64) -> f64 {
    exp_f64(x * LN_2)
}

fn pow10_f64(x: f64) -> f64 {
    exp_f64(x * LN_10)
}

fn ln_f64(x: f64) -> f64 {
    if x < 0.0 || x.is_nan() {
        return f64::NAN;
    }
    if x == 0.0 {
        return f64::NEG_INFINITY;
    }
    if x.is_infinite() {
        return f64::INFINITY;
    }
    let bits = x.to_bits();
    let raw_exp = ((bits >> 52) & 0x7ff) as i32;
    let mut m = f64::from_bits((bits & 0x000f_ffff_ffff_ffff) | 0x3ff0_0000_0000_0000);
    let mut e = raw_exp - 1023;
    if raw_exp == 0 {
        let scaled = x * exp2_f64(64.0);
        return ln_f64(scaled) - 64.0 * LN_2;
    }
    if m > core::f64::consts::SQRT_2 {
        m *= 0.5;
        e += 1;
    }
    let y = (m - 1.0) / (m + 1.0);
    let y2 = y * y;
    let mut term = y;
    let mut sum = y;
    let mut k = 1.0;
    while k <= 16.0 {
        term *= y2;
        sum += term / (2.0 * k + 1.0);
        k += 1.0;
    }
    2.0 * sum + (e as f64) * LN_2
}

fn log10_f64(x: f64) -> f64 {
    ln_f64(x) / LN_10
}

fn log2_f64(x: f64) -> f64 {
    ln_f64(x) / LN_2
}

fn sinh_f64(x: f64) -> f64 {
    if abs_f64(x) < 1.0e-5 {
        let x2 = x * x;
        return x * (1.0 + x2 / 6.0 + x2 * x2 / 120.0);
    }
    0.5 * (exp_f64(x) - exp_f64(-x))
}

fn asinh_f64(x: f64) -> f64 {
    let ax = abs_f64(x);
    let res = ln_f64(ax + sqrt_f64(ax * ax + 1.0));
    if x < 0.0 { -res } else { res }
}

fn atan_reduced(x: f64) -> f64 {
    let x2 = x * x;
    let mut term = x;
    let mut sum = x;
    let mut k = 1.0;
    while k <= 18.0 {
        term *= -x2;
        sum += term / (2.0 * k + 1.0);
        k += 1.0;
    }
    sum
}

fn atan_f64(x: f64) -> f64 {
    if x.is_nan() {
        return f64::NAN;
    }
    if x < 0.0 {
        return -atan_f64(-x);
    }
    if x > 1.0 {
        return FRAC_PI_2 - atan_f64(1.0 / x);
    }
    let tan_pi_8 = tan_f64(FRAC_PI_8);
    if x > tan_pi_8 {
        return FRAC_PI_4 + atan_reduced((x - 1.0) / (x + 1.0));
    }
    atan_reduced(x)
}

fn atan2_f64(y: f64, x: f64) -> f64 {
    if x > 0.0 {
        atan_f64(y / x)
    } else if x < 0.0 && y >= 0.0 {
        atan_f64(y / x) + PI
    } else if x < 0.0 && y < 0.0 {
        atan_f64(y / x) - PI
    } else if y > 0.0 {
        FRAC_PI_2
    } else if y < 0.0 {
        -FRAC_PI_2
    } else {
        0.0
    }
}

fn db_to_linear(db: f64) -> f64 {
    if db <= MIN_DEPTH_DB {
        0.0
    } else if db >= 0.0 {
        1.0
    } else {
        pow10_f64(db / 20.0)
    }
}

fn linear_to_db(linear: f64) -> f64 {
    if linear <= 1.0e-12 {
        -240.0
    } else {
        20.0 * log10_f64(linear)
    }
}

fn flush_denormal(x: f64) -> f64 {
    if abs_f64(x) < DENORMAL_THRESHOLD {
        0.0
    } else {
        x
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum NotchDspError {
    InvalidSampleRate(f64),
    InvalidCenterFreq { freq_hz: f64, nyquist_hz: f64 },
    InvalidOctaveBandwidth(f64),
    InvalidQFactor(f64),
    InvalidDepthDb(f64),
    InvalidEvaluationFreq { freq_hz: f64, nyquist_hz: f64 },
    InvalidSmoothingTimeMs(f64),
    InvalidCascadeStages(usize),
    NonFiniteInput,
    UnstableCoefficients,
    BufferLengthMismatch { left: usize, right: usize },
}

impl fmt::Display for NotchDspError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Self::InvalidSampleRate(sr) => {
                write!(
                    f,
                    "采样率无效：{sr} Hz，需为有限数值且位于 {MIN_SAMPLE_RATE_HZ}..={MAX_SAMPLE_RATE_HZ} Hz"
                )
            }
            Self::InvalidCenterFreq {
                freq_hz,
                nyquist_hz,
            } => {
                write!(
                    f,
                    "陷波中心频率无效：{freq_hz} Hz，需位于 {MIN_CENTER_FREQ_HZ}..<{nyquist_hz} Hz"
                )
            }
            Self::InvalidOctaveBandwidth(bw) => {
                write!(
                    f,
                    "倍频程带宽无效：{bw} oct，需为有限数值且位于 {MIN_OCTAVE_BW}..={MAX_OCTAVE_BW} oct"
                )
            }
            Self::InvalidQFactor(q) => {
                write!(
                    f,
                    "品质因数 Q 无效：{q}，需为有限数值且位于 {MIN_Q_FACTOR}..={MAX_Q_FACTOR}"
                )
            }
            Self::InvalidDepthDb(db) => {
                write!(
                    f,
                    "陷波深度无效：{db} dB，需为有限数值且位于 {MIN_DEPTH_DB}..={MAX_DEPTH_DB} dB"
                )
            }
            Self::InvalidEvaluationFreq {
                freq_hz,
                nyquist_hz,
            } => {
                write!(
                    f,
                    "频响评估频率无效：{freq_hz} Hz，需为有限数值且位于 0.0..={nyquist_hz} Hz"
                )
            }
            Self::InvalidSmoothingTimeMs(ms) => {
                write!(f, "系数平滑时间无效：{ms} ms，需为非负有限数值")
            }
            Self::InvalidCascadeStages(stages) => {
                write!(f, "级联阶数无效：{stages}，需位于 1..={MAX_CASCADE_STAGES}")
            }
            Self::NonFiniteInput => write!(f, "输入音频采样包含非有限数值（NaN 或 Inf）"),
            Self::UnstableCoefficients => write!(f, "双二阶滤波器系数不满足 Jury 稳定性条件"),
            Self::BufferLengthMismatch { left, right } => {
                write!(f, "立体声缓冲长度不一致：左声道 {left}，右声道 {right}")
            }
        }
    }
}

impl Error for NotchDspError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WarpMode {
    UnwarpedAnalog,
    BilinearPrewarped,
    HighFreqCompensated,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DepthControlMode {
    AnalogPrototypeDepth,
    CoefficientMix,
    ParallelWetDry,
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

    pub fn is_finite(&self) -> bool {
        self.b0.is_finite()
            && self.b1.is_finite()
            && self.b2.is_finite()
            && self.a1.is_finite()
            && self.a2.is_finite()
    }

    pub fn is_stable(&self) -> bool {
        if !self.is_finite() {
            return false;
        }
        abs_f64(self.a2) < 1.0 && abs_f64(self.a1) < 1.0 + self.a2
    }

    pub fn dc_gain(&self) -> f64 {
        let den = 1.0 + self.a1 + self.a2;
        if abs_f64(den) < 1.0e-15 {
            return 0.0;
        }
        (self.b0 + self.b1 + self.b2) / den
    }

    pub fn nyquist_gain(&self) -> f64 {
        let den = 1.0 - self.a1 + self.a2;
        if abs_f64(den) < 1.0e-15 {
            return 0.0;
        }
        (self.b0 - self.b1 + self.b2) / den
    }

    pub fn eval_complex(
        &self,
        freq_hz: f64,
        sample_rate_hz: f64,
    ) -> Result<(f64, f64), NotchDspError> {
        validate_sample_rate(sample_rate_hz)?;
        let nyquist_hz = sample_rate_hz * 0.5;
        if !freq_hz.is_finite() || freq_hz < 0.0 || freq_hz > nyquist_hz {
            return Err(NotchDspError::InvalidEvaluationFreq {
                freq_hz,
                nyquist_hz,
            });
        }
        let w = TWO_PI * freq_hz / sample_rate_hz;
        let (sin1, cos1) = sin_cos_f64(w);
        let (sin2, cos2) = sin_cos_f64(2.0 * w);

        let num_re = self.b0 + self.b1 * cos1 + self.b2 * cos2;
        let num_im = -(self.b1 * sin1 + self.b2 * sin2);
        let den_re = 1.0 + self.a1 * cos1 + self.a2 * cos2;
        let den_im = -(self.a1 * sin1 + self.a2 * sin2);
        let den_mag2 = den_re * den_re + den_im * den_im;
        if den_mag2 < 1.0e-24 {
            return Err(NotchDspError::UnstableCoefficients);
        }
        let re = (num_re * den_re + num_im * den_im) / den_mag2;
        let im = (num_im * den_re - num_re * den_im) / den_mag2;
        Ok((re, im))
    }

    pub fn magnitude(&self, freq_hz: f64, sample_rate_hz: f64) -> Result<f64, NotchDspError> {
        let (re, im) = self.eval_complex(freq_hz, sample_rate_hz)?;
        Ok(sqrt_f64(re * re + im * im))
    }

    pub fn magnitude_db(&self, freq_hz: f64, sample_rate_hz: f64) -> Result<f64, NotchDspError> {
        let mag = self.magnitude(freq_hz, sample_rate_hz)?;
        Ok(linear_to_db(mag))
    }

    pub fn phase_rad(&self, freq_hz: f64, sample_rate_hz: f64) -> Result<f64, NotchDspError> {
        let (re, im) = self.eval_complex(freq_hz, sample_rate_hz)?;
        Ok(atan2_f64(im, re))
    }

    pub fn lerp(&self, target: &Self, alpha: f64) -> Self {
        let a = alpha.clamp(0.0, 1.0);
        let inv = 1.0 - a;
        Self {
            b0: self.b0 * inv + target.b0 * a,
            b1: self.b1 * inv + target.b1 * a,
            b2: self.b2 * inv + target.b2 * a,
            a1: self.a1 * inv + target.a1 * a,
            a2: self.a2 * inv + target.a2 * a,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NotchParams {
    pub sample_rate_hz: f64,
    pub center_freq_hz: f64,
    pub octave_bandwidth: f64,
    pub depth_db: f64,
    pub warp_mode: WarpMode,
    pub depth_mode: DepthControlMode,
}

impl NotchParams {
    pub fn new(
        sample_rate_hz: f64,
        center_freq_hz: f64,
        octave_bandwidth: f64,
        depth_db: f64,
        warp_mode: WarpMode,
        depth_mode: DepthControlMode,
    ) -> Result<Self, NotchDspError> {
        let params = Self {
            sample_rate_hz,
            center_freq_hz,
            octave_bandwidth,
            depth_db,
            warp_mode,
            depth_mode,
        };
        params.validate()?;
        Ok(params)
    }

    pub fn from_q(
        sample_rate_hz: f64,
        center_freq_hz: f64,
        q_factor: f64,
        depth_db: f64,
        warp_mode: WarpMode,
        depth_mode: DepthControlMode,
    ) -> Result<Self, NotchDspError> {
        let octave_bandwidth = q_to_octave_bandwidth(q_factor)?;
        Self::new(
            sample_rate_hz,
            center_freq_hz,
            octave_bandwidth,
            depth_db,
            warp_mode,
            depth_mode,
        )
    }

    pub fn validate(&self) -> Result<(), NotchDspError> {
        validate_sample_rate(self.sample_rate_hz)?;
        let nyquist_hz = self.sample_rate_hz * 0.5;
        if !self.center_freq_hz.is_finite()
            || self.center_freq_hz < MIN_CENTER_FREQ_HZ
            || self.center_freq_hz >= nyquist_hz * 0.999
        {
            return Err(NotchDspError::InvalidCenterFreq {
                freq_hz: self.center_freq_hz,
                nyquist_hz,
            });
        }
        if !self.octave_bandwidth.is_finite()
            || self.octave_bandwidth < MIN_OCTAVE_BW
            || self.octave_bandwidth > MAX_OCTAVE_BW
        {
            return Err(NotchDspError::InvalidOctaveBandwidth(self.octave_bandwidth));
        }
        if !self.depth_db.is_finite()
            || self.depth_db < MIN_DEPTH_DB
            || self.depth_db > MAX_DEPTH_DB
        {
            return Err(NotchDspError::InvalidDepthDb(self.depth_db));
        }
        Ok(())
    }
}

fn validate_sample_rate(sample_rate_hz: f64) -> Result<(), NotchDspError> {
    if !sample_rate_hz.is_finite()
        || sample_rate_hz < MIN_SAMPLE_RATE_HZ
        || sample_rate_hz > MAX_SAMPLE_RATE_HZ
    {
        return Err(NotchDspError::InvalidSampleRate(sample_rate_hz));
    }
    Ok(())
}

pub fn q_to_octave_bandwidth(q_factor: f64) -> Result<f64, NotchDspError> {
    if !q_factor.is_finite() || q_factor < MIN_Q_FACTOR || q_factor > MAX_Q_FACTOR {
        return Err(NotchDspError::InvalidQFactor(q_factor));
    }
    let bw = (2.0 / LN_2) * asinh_f64(1.0 / (2.0 * q_factor));
    Ok(bw)
}

pub fn octave_bandwidth_to_q(octave_bandwidth: f64) -> Result<f64, NotchDspError> {
    if !octave_bandwidth.is_finite()
        || octave_bandwidth < MIN_OCTAVE_BW
        || octave_bandwidth > MAX_OCTAVE_BW
    {
        return Err(NotchDspError::InvalidOctaveBandwidth(octave_bandwidth));
    }
    let denom = 2.0 * sinh_f64(0.5 * LN_2 * octave_bandwidth);
    if denom < 1.0e-15 {
        return Err(NotchDspError::InvalidOctaveBandwidth(octave_bandwidth));
    }
    Ok(1.0 / denom)
}

pub fn band_edges_hz(
    center_freq_hz: f64,
    octave_bandwidth: f64,
) -> Result<(f64, f64), NotchDspError> {
    if !center_freq_hz.is_finite() || center_freq_hz < MIN_CENTER_FREQ_HZ {
        return Err(NotchDspError::InvalidCenterFreq {
            freq_hz: center_freq_hz,
            nyquist_hz: f64::INFINITY,
        });
    }
    if !octave_bandwidth.is_finite()
        || octave_bandwidth < MIN_OCTAVE_BW
        || octave_bandwidth > MAX_OCTAVE_BW
    {
        return Err(NotchDspError::InvalidOctaveBandwidth(octave_bandwidth));
    }
    let half_factor = exp2_f64(0.5 * octave_bandwidth);
    Ok((center_freq_hz / half_factor, center_freq_hz * half_factor))
}

pub fn prewarp_analog_omega(freq_hz: f64, sample_rate_hz: f64) -> Result<f64, NotchDspError> {
    validate_sample_rate(sample_rate_hz)?;
    let nyquist_hz = sample_rate_hz * 0.5;
    if !freq_hz.is_finite() || freq_hz <= 0.0 || freq_hz >= nyquist_hz * 0.9999 {
        return Err(NotchDspError::InvalidCenterFreq {
            freq_hz,
            nyquist_hz,
        });
    }
    Ok(tan_f64(PI * freq_hz / sample_rate_hz))
}

fn compute_analog_bandwidth(params: &NotchParams) -> f64 {
    let nyquist = params.sample_rate_hz * 0.5;
    let w0 = TWO_PI * params.center_freq_hz / params.sample_rate_hz;
    let omega0 = tan_f64(w0 * 0.5);
    match params.warp_mode {
        WarpMode::UnwarpedAnalog => {
            let sin_w0 = sin_f64(w0);
            let alpha = if sin_w0 > 1.0e-12 {
                sin_w0 * sinh_f64(0.5 * LN_2 * params.octave_bandwidth * w0 / sin_w0)
            } else {
                0.5 * LN_2 * params.octave_bandwidth * w0
            };
            let q = if alpha > 1.0e-15 {
                sin_w0 / (2.0 * alpha)
            } else {
                MAX_Q_FACTOR
            };
            omega0 / q
        }
        WarpMode::BilinearPrewarped => {
            let half_factor = exp2_f64(0.5 * params.octave_bandwidth);
            let f_low = (params.center_freq_hz / half_factor).max(0.5);
            let f_high = (params.center_freq_hz * half_factor).min(nyquist * 0.995);
            let omega_low = tan_f64(PI * f_low / params.sample_rate_hz);
            let omega_high = tan_f64(PI * f_high / params.sample_rate_hz);
            (omega_high - omega_low).max(omega0 * 1.0e-5)
        }
        WarpMode::HighFreqCompensated => {
            let half_factor = exp2_f64(0.5 * params.octave_bandwidth);
            let f_low = (params.center_freq_hz / half_factor).max(0.5);
            let omega_low = tan_f64(PI * f_low / params.sample_rate_hz);
            let lower_span = (omega0 - omega_low).max(omega0 * 1.0e-5);
            let sym_high = (omega0 * omega0) / omega_low.max(1.0e-12);
            let max_omega = tan_f64(PI * (nyquist * 0.995) / params.sample_rate_hz);
            let omega_high = sym_high.min(max_omega);
            let raw_bw = omega_high - omega_low;
            let fallback_bw = lower_span * (1.0 + half_factor);
            raw_bw.max(fallback_bw * 0.5).max(omega0 * 1.0e-5)
        }
    }
}

pub fn design_notch_biquad(params: &NotchParams) -> Result<BiquadCoeffs, NotchDspError> {
    params.validate()?;
    let w0 = TWO_PI * params.center_freq_hz / params.sample_rate_hz;
    let omega0 = tan_f64(w0 * 0.5);
    let omega0_sq = omega0 * omega0;
    let bw_omega = compute_analog_bandwidth(params);
    let gamma = db_to_linear(params.depth_db);

    let d = 1.0 + bw_omega + omega0_sq;
    let a1 = 2.0 * (omega0_sq - 1.0) / d;
    let a2 = (1.0 - bw_omega + omega0_sq) / d;

    let coeffs = match params.depth_mode {
        DepthControlMode::AnalogPrototypeDepth => BiquadCoeffs {
            b0: (1.0 + gamma * bw_omega + omega0_sq) / d,
            b1: a1,
            b2: (1.0 - gamma * bw_omega + omega0_sq) / d,
            a1,
            a2,
        },
        DepthControlMode::CoefficientMix => {
            let full = BiquadCoeffs {
                b0: (1.0 + omega0_sq) / d,
                b1: a1,
                b2: (1.0 + omega0_sq) / d,
                a1,
                a2,
            };
            let dry = BiquadCoeffs {
                b0: 1.0,
                b1: a1,
                b2: a2,
                a1,
                a2,
            };
            let wet_mix = 1.0 - gamma;
            dry.lerp(&full, wet_mix)
        }
        DepthControlMode::ParallelWetDry => {
            let wet = 1.0 - gamma;
            let b0_full = (1.0 + omega0_sq) / d;
            let b2_full = b0_full;
            BiquadCoeffs {
                b0: (1.0 - wet) + wet * b0_full,
                b1: (1.0 - wet) * a1 + wet * a1,
                b2: (1.0 - wet) * a2 + wet * b2_full,
                a1,
                a2,
            }
        }
    };

    if !coeffs.is_stable() {
        return Err(NotchDspError::UnstableCoefficients);
    }
    Ok(coeffs)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NotchResponseMetrics {
    pub center_gain_db: f64,
    pub lower_edge_hz: f64,
    pub upper_edge_hz: f64,
    pub lower_edge_gain_db: f64,
    pub upper_edge_gain_db: f64,
    pub dc_gain_db: f64,
    pub nyquist_gain_db: f64,
    pub effective_q: f64,
    pub requested_bw_octaves: f64,
    pub warped_bw_octaves: f64,
}

pub fn measure_response(params: &NotchParams) -> Result<NotchResponseMetrics, NotchDspError> {
    let coeffs = design_notch_biquad(params)?;
    let nyquist = params.sample_rate_hz * 0.5;
    let (raw_low, raw_high) = band_edges_hz(params.center_freq_hz, params.octave_bandwidth)?;
    let lower_edge_hz = raw_low.max(MIN_CENTER_FREQ_HZ);
    let upper_edge_hz = raw_high.min(nyquist * 0.999);
    let center_gain_db = coeffs.magnitude_db(params.center_freq_hz, params.sample_rate_hz)?;
    let lower_edge_gain_db = coeffs.magnitude_db(lower_edge_hz, params.sample_rate_hz)?;
    let upper_edge_gain_db = coeffs.magnitude_db(upper_edge_hz, params.sample_rate_hz)?;
    let dc_gain_db = linear_to_db(abs_f64(coeffs.dc_gain()));
    let nyquist_gain_db = linear_to_db(abs_f64(coeffs.nyquist_gain()));
    let omega0 = tan_f64(PI * params.center_freq_hz / params.sample_rate_hz);
    let bw_omega = compute_analog_bandwidth(params);
    let effective_q = omega0 / bw_omega.max(1.0e-15);
    let warped_bw_octaves = log2_f64(upper_edge_hz / lower_edge_hz);
    Ok(NotchResponseMetrics {
        center_gain_db,
        lower_edge_hz,
        upper_edge_hz,
        lower_edge_gain_db,
        upper_edge_gain_db,
        dc_gain_db,
        nyquist_gain_db,
        effective_q,
        requested_bw_octaves: params.octave_bandwidth,
        warped_bw_octaves,
    })
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NotchBiquad {
    coeffs: BiquadCoeffs,
    z1: f64,
    z2: f64,
}

impl NotchBiquad {
    pub fn new(params: &NotchParams) -> Result<Self, NotchDspError> {
        let coeffs = design_notch_biquad(params)?;
        Ok(Self {
            coeffs,
            z1: 0.0,
            z2: 0.0,
        })
    }

    pub fn from_coeffs(coeffs: BiquadCoeffs) -> Result<Self, NotchDspError> {
        if !coeffs.is_stable() {
            return Err(NotchDspError::UnstableCoefficients);
        }
        Ok(Self {
            coeffs,
            z1: 0.0,
            z2: 0.0,
        })
    }

    pub fn coeffs(&self) -> BiquadCoeffs {
        self.coeffs
    }

    pub fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    pub fn update_params(&mut self, params: &NotchParams) -> Result<(), NotchDspError> {
        self.coeffs = design_notch_biquad(params)?;
        Ok(())
    }

    pub fn set_coeffs(&mut self, coeffs: BiquadCoeffs) -> Result<(), NotchDspError> {
        if !coeffs.is_stable() {
            return Err(NotchDspError::UnstableCoefficients);
        }
        self.coeffs = coeffs;
        Ok(())
    }

    pub fn process_sample(&mut self, input: f64) -> Result<f64, NotchDspError> {
        if !input.is_finite() {
            return Err(NotchDspError::NonFiniteInput);
        }
        let c = self.coeffs;
        let out = c.b0 * input + self.z1;
        let next_z1 = c.b1 * input - c.a1 * out + self.z2;
        let next_z2 = c.b2 * input - c.a2 * out;
        self.z1 = flush_denormal(next_z1);
        self.z2 = flush_denormal(next_z2);
        Ok(flush_denormal(out))
    }

    pub fn process_block_in_place(&mut self, buffer: &mut [f64]) -> Result<(), NotchDspError> {
        for sample in buffer.iter_mut() {
            *sample = self.process_sample(*sample)?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StereoNotchProcessor {
    current: BiquadCoeffs,
    target: BiquadCoeffs,
    smooth_coeff: f64,
    left_z1: f64,
    left_z2: f64,
    right_z1: f64,
    right_z2: f64,
}

impl StereoNotchProcessor {
    pub fn new(params: &NotchParams, smoothing_time_ms: f64) -> Result<Self, NotchDspError> {
        if !smoothing_time_ms.is_finite() || smoothing_time_ms < 0.0 {
            return Err(NotchDspError::InvalidSmoothingTimeMs(smoothing_time_ms));
        }
        let coeffs = design_notch_biquad(params)?;
        let smooth_coeff = compute_smooth_coeff(params.sample_rate_hz, smoothing_time_ms);
        Ok(Self {
            current: coeffs,
            target: coeffs,
            smooth_coeff,
            left_z1: 0.0,
            left_z2: 0.0,
            right_z1: 0.0,
            right_z2: 0.0,
        })
    }

    pub fn reset(&mut self) {
        self.left_z1 = 0.0;
        self.left_z2 = 0.0;
        self.right_z1 = 0.0;
        self.right_z2 = 0.0;
        self.current = self.target;
    }

    pub fn current_coeffs(&self) -> BiquadCoeffs {
        self.current
    }

    pub fn target_coeffs(&self) -> BiquadCoeffs {
        self.target
    }

    pub fn set_target_params(&mut self, params: &NotchParams) -> Result<(), NotchDspError> {
        self.target = design_notch_biquad(params)?;
        if self.smooth_coeff >= 1.0 {
            self.current = self.target;
        }
        Ok(())
    }

    pub fn set_smoothing_time_ms(
        &mut self,
        sample_rate_hz: f64,
        smoothing_time_ms: f64,
    ) -> Result<(), NotchDspError> {
        validate_sample_rate(sample_rate_hz)?;
        if !smoothing_time_ms.is_finite() || smoothing_time_ms < 0.0 {
            return Err(NotchDspError::InvalidSmoothingTimeMs(smoothing_time_ms));
        }
        self.smooth_coeff = compute_smooth_coeff(sample_rate_hz, smoothing_time_ms);
        if self.smooth_coeff >= 1.0 {
            self.current = self.target;
        }
        Ok(())
    }

    pub fn process_stereo_sample(
        &mut self,
        left_in: f64,
        right_in: f64,
    ) -> Result<(f64, f64), NotchDspError> {
        if !left_in.is_finite() || !right_in.is_finite() {
            return Err(NotchDspError::NonFiniteInput);
        }
        if self.smooth_coeff < 1.0 {
            self.current = self.current.lerp(&self.target, self.smooth_coeff);
        }
        let c = self.current;
        let left_out = c.b0 * left_in + self.left_z1;
        let next_lz1 = c.b1 * left_in - c.a1 * left_out + self.left_z2;
        let next_lz2 = c.b2 * left_in - c.a2 * left_out;
        self.left_z1 = flush_denormal(next_lz1);
        self.left_z2 = flush_denormal(next_lz2);

        let right_out = c.b0 * right_in + self.right_z1;
        let next_rz1 = c.b1 * right_in - c.a1 * right_out + self.right_z2;
        let next_rz2 = c.b2 * right_in - c.a2 * right_out;
        self.right_z1 = flush_denormal(next_rz1);
        self.right_z2 = flush_denormal(next_rz2);

        Ok((flush_denormal(left_out), flush_denormal(right_out)))
    }

    pub fn process_stereo_in_place(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
    ) -> Result<(), NotchDspError> {
        if left.len() != right.len() {
            return Err(NotchDspError::BufferLengthMismatch {
                left: left.len(),
                right: right.len(),
            });
        }
        let mut idx = 0;
        while idx < left.len() {
            let (l, r) = self.process_stereo_sample(left[idx], right[idx])?;
            left[idx] = l;
            right[idx] = r;
            idx += 1;
        }
        Ok(())
    }
}

fn compute_smooth_coeff(sample_rate_hz: f64, smoothing_time_ms: f64) -> f64 {
    if smoothing_time_ms <= 0.0 {
        return 1.0;
    }
    let tau_samples = sample_rate_hz * (smoothing_time_ms * 0.001);
    if tau_samples <= 1.0 {
        1.0
    } else {
        1.0 - exp_f64(-1.0 / tau_samples)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CascadedNotch {
    stages: [NotchBiquad; MAX_CASCADE_STAGES],
    active_stages: usize,
}

impl CascadedNotch {
    pub fn new(params: &NotchParams, active_stages: usize) -> Result<Self, NotchDspError> {
        if active_stages == 0 || active_stages > MAX_CASCADE_STAGES {
            return Err(NotchDspError::InvalidCascadeStages(active_stages));
        }
        let section = NotchBiquad::new(params)?;
        Ok(Self {
            stages: [section; MAX_CASCADE_STAGES],
            active_stages,
        })
    }

    pub fn active_stages(&self) -> usize {
        self.active_stages
    }

    pub fn reset(&mut self) {
        let mut i = 0;
        while i < MAX_CASCADE_STAGES {
            self.stages[i].reset();
            i += 1;
        }
    }

    pub fn update_params(&mut self, params: &NotchParams) -> Result<(), NotchDspError> {
        let coeffs = design_notch_biquad(params)?;
        let mut i = 0;
        while i < MAX_CASCADE_STAGES {
            self.stages[i].set_coeffs(coeffs)?;
            i += 1;
        }
        Ok(())
    }

    pub fn process_sample(&mut self, input: f64) -> Result<f64, NotchDspError> {
        let mut x = input;
        let mut i = 0;
        while i < self.active_stages {
            x = self.stages[i].process_sample(x)?;
            i += 1;
        }
        Ok(x)
    }

    pub fn magnitude_db(&self, freq_hz: f64, sample_rate_hz: f64) -> Result<f64, NotchDspError> {
        let single = self.stages[0]
            .coeffs()
            .magnitude_db(freq_hz, sample_rate_hz)?;
        Ok(single * (self.active_stages as f64))
    }
}

#[cfg(test)]
mod tests;

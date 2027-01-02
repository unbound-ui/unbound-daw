#![cfg_attr(not(test), no_std)]

use core::fmt;

const PI_F64: f64 = core::f64::consts::PI;
const LN2_F64: f64 = core::f64::consts::LN_2;
const LN10_F64: f64 = core::f64::consts::LN_10;
const INV_LN2_F64: f64 = core::f64::consts::LOG2_E;
const MIN_SAMPLE_RATE_HZ: f64 = 8000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384000.0;
const MIN_PIVOT_FREQ_HZ: f64 = 20.0;
const MAX_PIVOT_NYQUIST_RATIO: f64 = 0.45;
const MIN_MAX_GAIN_DB: f64 = 0.5;
const MAX_ALLOWED_GAIN_DB: f64 = 18.0;
const MIN_SLOPE_DB_OCT: f64 = 1.0;
const MAX_SLOPE_DB_OCT: f64 = 12.0;
const DEFAULT_SLOPE_DB_OCT: f64 = 6.0;
const DEFAULT_SMOOTHING_MS: f64 = 12.0;
const MIN_SMOOTHING_MS: f64 = 0.0;
const MAX_SMOOTHING_MS: f64 = 500.0;
const ZERO_TILT_EPSILON_DB: f64 = 1.0e-7;
const DENORMAL_GUARD: f64 = 1.0e-24;
const MIN_MAG_LINEAR: f64 = 1.0e-12;
const RAD_TO_DEG: f64 = 180.0 / PI_F64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TiltEqError {
    InvalidSampleRate,
    PivotOutOfRange,
    TiltGainOutOfRange,
    MaxGainOutOfRange,
    SlopeOutOfRange,
    SmoothingTimeInvalid,
    BufferLengthMismatch,
    NonFiniteParameter,
    QueryFrequencyOutOfRange,
    OctaveOffsetInvalid,
}

impl fmt::Display for TiltEqError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate => {
                f.write_str("采样率超出允许范围（需在 8000 Hz 至 384000 Hz 之间）")
            }
            Self::PivotOutOfRange => {
                f.write_str("支点频率超出允许范围（需在 20 Hz 至 0.45 倍采样率之间）")
            }
            Self::TiltGainOutOfRange => f.write_str("倾斜增益超出当前允许的最大增益范围"),
            Self::MaxGainOutOfRange => {
                f.write_str("最大增益上限超出允许范围（需在 0.5 dB 至 18.0 dB 之间）")
            }
            Self::SlopeOutOfRange => {
                f.write_str("斜率超出允许范围（需在 1.0 dB/oct 至 12.0 dB/oct 之间）")
            }
            Self::SmoothingTimeInvalid => {
                f.write_str("平滑时间参数无效（需在 0.0 ms 至 500.0 ms 之间）")
            }
            Self::BufferLengthMismatch => f.write_str("立体声左右声道缓冲区长度不一致"),
            Self::NonFiniteParameter => f.write_str("输入参数包含非有限数值（NaN 或无穷大）"),
            Self::QueryFrequencyOutOfRange => {
                f.write_str("频率响应查询频率超出允许范围（需在 0 Hz 与奈奎斯特频率之间）")
            }
            Self::OctaveOffsetInvalid => {
                f.write_str("倍频程偏移量无效（需为正有限值且不超出有效频率边界）")
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TiltEqConfig {
    pub sample_rate_hz: f64,
    pub pivot_freq_hz: f64,
    pub tilt_gain_db: f64,
    pub max_gain_db: f64,
    pub slope_db_per_oct: f64,
    pub smoothing_time_ms: f64,
}

impl Default for TiltEqConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48000.0,
            pivot_freq_hz: 1000.0,
            tilt_gain_db: 0.0,
            max_gain_db: 12.0,
            slope_db_per_oct: DEFAULT_SLOPE_DB_OCT,
            smoothing_time_ms: DEFAULT_SMOOTHING_MS,
        }
    }
}

impl TiltEqConfig {
    #[inline]
    pub fn default_with_sample_rate(sample_rate_hz: f64) -> Self {
        Self {
            sample_rate_hz,
            ..Self::default()
        }
    }

    pub fn validate(&self) -> Result<(), TiltEqError> {
        if !self.sample_rate_hz.is_finite()
            || !self.pivot_freq_hz.is_finite()
            || !self.tilt_gain_db.is_finite()
            || !self.max_gain_db.is_finite()
            || !self.slope_db_per_oct.is_finite()
            || !self.smoothing_time_ms.is_finite()
        {
            return Err(TiltEqError::NonFiniteParameter);
        }
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&self.sample_rate_hz) {
            return Err(TiltEqError::InvalidSampleRate);
        }
        let max_pivot = self.sample_rate_hz * MAX_PIVOT_NYQUIST_RATIO;
        if !(MIN_PIVOT_FREQ_HZ..=max_pivot).contains(&self.pivot_freq_hz) {
            return Err(TiltEqError::PivotOutOfRange);
        }
        if !(MIN_MAX_GAIN_DB..=MAX_ALLOWED_GAIN_DB).contains(&self.max_gain_db) {
            return Err(TiltEqError::MaxGainOutOfRange);
        }
        if self.tilt_gain_db.abs() > self.max_gain_db {
            return Err(TiltEqError::TiltGainOutOfRange);
        }
        if !(MIN_SLOPE_DB_OCT..=MAX_SLOPE_DB_OCT).contains(&self.slope_db_per_oct) {
            return Err(TiltEqError::SlopeOutOfRange);
        }
        if !(MIN_SMOOTHING_MS..=MAX_SMOOTHING_MS).contains(&self.smoothing_time_ms) {
            return Err(TiltEqError::SmoothingTimeInvalid);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TiltEqCoeffs {
    pub b0: f64,
    pub b1: f64,
    pub a1: f64,
    pub low_shelf_db: f64,
    pub high_shelf_db: f64,
    pub tilt_gain_db: f64,
    pub pivot_freq_hz: f64,
    pub slope_db_per_oct: f64,
    pub is_bypass: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TiltEqFrequencyResponse {
    pub magnitude_linear: f64,
    pub magnitude_db: f64,
    pub phase_rad: f64,
    pub phase_deg: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TiltEqMetrics {
    pub peak_input: f64,
    pub peak_output: f64,
    pub current_tilt_db: f64,
    pub current_pivot_hz: f64,
    pub current_slope_db_oct: f64,
    pub low_shelf_db: f64,
    pub high_shelf_db: f64,
    pub is_passthrough: bool,
    pub processed_frames: u64,
}

#[inline]
pub fn clamp_tilt_gain_db(tilt_db: f64, max_gain_db: f64) -> f64 {
    if !tilt_db.is_finite() || !max_gain_db.is_finite() {
        return 0.0;
    }
    let bound = max_gain_db.clamp(MIN_MAX_GAIN_DB, MAX_ALLOWED_GAIN_DB);
    tilt_db.clamp(-bound, bound)
}

#[inline]
pub fn clamp_slope_db_per_oct(slope_db_oct: f64) -> f64 {
    if !slope_db_oct.is_finite() {
        return DEFAULT_SLOPE_DB_OCT;
    }
    slope_db_oct.clamp(MIN_SLOPE_DB_OCT, MAX_SLOPE_DB_OCT)
}

#[inline]
fn approx_sqrt_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let mut guess = f64::from_bits((x.to_bits() >> 1) + 0x1ff8_0000_0000_0000);
    let mut i = 0;
    while i < 8 {
        guess = 0.5 * (guess + x / guess);
        i += 1;
    }
    guess
}

#[inline]
fn approx_exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return if x > 0.0 { f64::MAX } else { 0.0 };
    }
    let clamped = x.clamp(-40.0, 40.0);
    let k_float = clamped * INV_LN2_F64;
    let k = if k_float >= 0.0 {
        (k_float + 0.5) as i32
    } else {
        (k_float - 0.5) as i32
    };
    let r = clamped - (k as f64) * LN2_F64;
    let r2 = r * r;
    let poly = 1.0
        + r
        + r2 * (0.5
            + r * (1.0 / 6.0
                + r * (1.0 / 24.0
                    + r * (1.0 / 120.0
                        + r * (1.0 / 720.0 + r * (1.0 / 5040.0 + r * (1.0 / 40320.0)))))));
    if k >= 0 {
        let pow2 = f64::from_bits(((k + 1023) as u64) << 52);
        poly * pow2
    } else {
        let pow2 = f64::from_bits(((k + 1023) as u64) << 52);
        poly * pow2
    }
}

#[inline]
fn approx_pow10_f64(x: f64) -> f64 {
    approx_exp_f64(x * LN10_F64)
}

#[inline]
fn approx_ln_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return -100.0;
    }
    let bits = x.to_bits();
    let exp_raw = ((bits >> 52) & 0x7ff) as i32;
    let exp = exp_raw - 1023;
    let mant_bits = (bits & 0x000f_ffff_ffff_ffff) | 0x3ff0_0000_0000_0000;
    let m = f64::from_bits(mant_bits);
    let y = (m - 1.0) / (m + 1.0);
    let y2 = y * y;
    let series = y
        * (2.0
            + y2 * (2.0 / 3.0
                + y2 * (2.0 / 5.0
                    + y2 * (2.0 / 7.0
                        + y2 * (2.0 / 9.0 + y2 * (2.0 / 11.0 + y2 * (2.0 / 13.0)))))));
    series + (exp as f64) * LN2_F64
}

#[inline]
fn approx_log10_f64(x: f64) -> f64 {
    approx_ln_f64(x) / LN10_F64
}

#[inline]
fn approx_sin_cos_f64(x: f64) -> (f64, f64) {
    let two_pi = 2.0 * PI_F64;
    let half_pi = 0.5 * PI_F64;
    let turns = (x / two_pi) as i64;
    let mut r = x - (turns as f64) * two_pi;
    while r > PI_F64 {
        r -= two_pi;
    }
    while r < -PI_F64 {
        r += two_pi;
    }
    let mut cos_sign = 1.0;
    if r > half_pi {
        r = PI_F64 - r;
        cos_sign = -1.0;
    } else if r < -half_pi {
        r = -PI_F64 - r;
        cos_sign = -1.0;
    }
    let r2 = r * r;
    let sin_val = r
        * (1.0
            - r2 * (1.0 / 6.0
                - r2 * (1.0 / 120.0
                    - r2 * (1.0 / 5040.0 - r2 * (1.0 / 362880.0 - r2 * (1.0 / 39916800.0))))));
    let cos_val = cos_sign
        * (1.0
            - r2 * (0.5
                - r2 * (1.0 / 24.0
                    - r2 * (1.0 / 720.0 - r2 * (1.0 / 40320.0 - r2 * (1.0 / 3628800.0))))));
    (sin_val, cos_val)
}

#[inline]
fn approx_tan_f64(x: f64) -> f64 {
    let (s, c) = approx_sin_cos_f64(x);
    let safe_c = if c.abs() < 1.0e-12 {
        if c >= 0.0 { 1.0e-12 } else { -1.0e-12 }
    } else {
        c
    };
    s / safe_c
}

#[inline]
fn approx_atan_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return if x > 0.0 { 0.5 * PI_F64 } else { -0.5 * PI_F64 };
    }
    let neg = x < 0.0;
    let mut v = x.abs();
    let inv = v > 1.0;
    if inv {
        v = 1.0 / v;
    }
    let shifted = v > 0.41421356237309503;
    let mut offset = 0.0;
    if shifted {
        v = (v - 1.0) / (v + 1.0);
        offset = 0.25 * PI_F64;
    }
    let v2 = v * v;
    let poly = v
        * (1.0
            - v2 * (1.0 / 3.0
                - v2 * (1.0 / 5.0
                    - v2 * (1.0 / 7.0
                        - v2 * (1.0 / 9.0
                            - v2 * (1.0 / 11.0 - v2 * (1.0 / 13.0 - v2 * (1.0 / 15.0))))))));
    let mut res = poly + offset;
    if inv {
        res = 0.5 * PI_F64 - res;
    }
    if neg { -res } else { res }
}

#[inline]
fn approx_atan2_f64(y: f64, x: f64) -> f64 {
    if x > 0.0 {
        approx_atan_f64(y / x)
    } else if x < 0.0 && y >= 0.0 {
        approx_atan_f64(y / x) + PI_F64
    } else if x < 0.0 && y < 0.0 {
        approx_atan_f64(y / x) - PI_F64
    } else if y > 0.0 {
        0.5 * PI_F64
    } else if y < 0.0 {
        -0.5 * PI_F64
    } else {
        0.0
    }
}

#[inline]
fn compute_smoothing_alpha(sample_rate_hz: f64, smoothing_time_ms: f64) -> f64 {
    if smoothing_time_ms <= 0.0 {
        return 1.0;
    }
    let tau_s = smoothing_time_ms * 0.001;
    let alpha = 1.0 - approx_exp_f64(-1.0 / (tau_s * sample_rate_hz));
    alpha.clamp(1.0e-6, 1.0)
}

#[inline]
fn sanitize_sample(x: f64) -> f64 {
    if !x.is_finite() || x.abs() < DENORMAL_GUARD {
        0.0
    } else {
        x
    }
}

pub fn compute_tilt_coefficients(
    sample_rate_hz: f64,
    pivot_freq_hz: f64,
    tilt_gain_db: f64,
    slope_db_per_oct: f64,
) -> Result<TiltEqCoeffs, TiltEqError> {
    if !sample_rate_hz.is_finite()
        || !pivot_freq_hz.is_finite()
        || !tilt_gain_db.is_finite()
        || !slope_db_per_oct.is_finite()
    {
        return Err(TiltEqError::NonFiniteParameter);
    }
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
        return Err(TiltEqError::InvalidSampleRate);
    }
    let max_pivot = sample_rate_hz * MAX_PIVOT_NYQUIST_RATIO;
    if !(MIN_PIVOT_FREQ_HZ..=max_pivot).contains(&pivot_freq_hz) {
        return Err(TiltEqError::PivotOutOfRange);
    }
    if !(MIN_SLOPE_DB_OCT..=MAX_SLOPE_DB_OCT).contains(&slope_db_per_oct) {
        return Err(TiltEqError::SlopeOutOfRange);
    }
    let clamped_gain = clamp_tilt_gain_db(tilt_gain_db, MAX_ALLOWED_GAIN_DB);
    if clamped_gain.abs() <= ZERO_TILT_EPSILON_DB {
        return Ok(TiltEqCoeffs {
            b0: 1.0,
            b1: 0.0,
            a1: 0.0,
            low_shelf_db: 0.0,
            high_shelf_db: 0.0,
            tilt_gain_db: 0.0,
            pivot_freq_hz,
            slope_db_per_oct,
            is_bypass: true,
        });
    }
    let slope_scale = (slope_db_per_oct / DEFAULT_SLOPE_DB_OCT).clamp(0.5, 2.0);
    let effective_tilt_db = clamp_tilt_gain_db(clamped_gain * slope_scale, MAX_ALLOWED_GAIN_DB);
    let half_tilt = 0.5 * effective_tilt_db;
    let g = approx_pow10_f64(effective_tilt_db / 40.0);
    let k = approx_tan_f64(PI_F64 * pivot_freq_hz / sample_rate_hz);
    let denom = 1.0 + k * g;
    let inv_denom = 1.0 / denom;
    let b0 = (g + k) * inv_denom;
    let b1 = (k - g) * inv_denom;
    let a1 = (k * g - 1.0) * inv_denom;
    Ok(TiltEqCoeffs {
        b0,
        b1,
        a1,
        low_shelf_db: -half_tilt,
        high_shelf_db: half_tilt,
        tilt_gain_db: effective_tilt_db,
        pivot_freq_hz,
        slope_db_per_oct,
        is_bypass: false,
    })
}

pub fn evaluate_tilt_response(
    coeffs: &TiltEqCoeffs,
    sample_rate_hz: f64,
    freq_hz: f64,
) -> Result<TiltEqFrequencyResponse, TiltEqError> {
    if !sample_rate_hz.is_finite() || !freq_hz.is_finite() {
        return Err(TiltEqError::NonFiniteParameter);
    }
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
        return Err(TiltEqError::InvalidSampleRate);
    }
    if freq_hz < 0.0 || freq_hz > sample_rate_hz * 0.5 {
        return Err(TiltEqError::QueryFrequencyOutOfRange);
    }
    if coeffs.is_bypass {
        return Ok(TiltEqFrequencyResponse {
            magnitude_linear: 1.0,
            magnitude_db: 0.0,
            phase_rad: 0.0,
            phase_deg: 0.0,
        });
    }
    let omega = 2.0 * PI_F64 * freq_hz / sample_rate_hz;
    let (sin_w, cos_w) = approx_sin_cos_f64(omega);
    let num_re = coeffs.b0 + coeffs.b1 * cos_w;
    let num_im = -coeffs.b1 * sin_w;
    let den_re = 1.0 + coeffs.a1 * cos_w;
    let den_im = -coeffs.a1 * sin_w;
    let den_mag_sq = (den_re * den_re + den_im * den_im).max(MIN_MAG_LINEAR * MIN_MAG_LINEAR);
    let h_re = (num_re * den_re + num_im * den_im) / den_mag_sq;
    let h_im = (num_im * den_re - num_re * den_im) / den_mag_sq;
    let mag_sq = (h_re * h_re + h_im * h_im).max(MIN_MAG_LINEAR * MIN_MAG_LINEAR);
    let magnitude_linear = approx_sqrt_f64(mag_sq);
    let magnitude_db = 20.0 * approx_log10_f64(magnitude_linear);
    let phase_rad = approx_atan2_f64(h_im, h_re);
    let phase_deg = phase_rad * RAD_TO_DEG;
    Ok(TiltEqFrequencyResponse {
        magnitude_linear,
        magnitude_db,
        phase_rad,
        phase_deg,
    })
}

pub fn verify_zero_tilt_conservation(
    sample_rate_hz: f64,
    pivot_freq_hz: f64,
    max_gain_db: f64,
) -> Result<bool, TiltEqError> {
    let config = TiltEqConfig {
        sample_rate_hz,
        pivot_freq_hz,
        tilt_gain_db: 0.0,
        max_gain_db,
        slope_db_per_oct: DEFAULT_SLOPE_DB_OCT,
        smoothing_time_ms: 0.0,
    };
    config.validate()?;
    let coeffs =
        compute_tilt_coefficients(sample_rate_hz, pivot_freq_hz, 0.0, DEFAULT_SLOPE_DB_OCT)?;
    let exact_unity = coeffs.is_bypass
        && (coeffs.b0 - 1.0).abs() <= ZERO_TILT_EPSILON_DB
        && coeffs.b1.abs() <= ZERO_TILT_EPSILON_DB
        && coeffs.a1.abs() <= ZERO_TILT_EPSILON_DB
        && (coeffs.low_shelf_db + coeffs.high_shelf_db).abs() <= ZERO_TILT_EPSILON_DB;
    Ok(exact_unity)
}

#[derive(Debug, Clone, Copy)]
pub struct PivotedTiltEqDsp {
    config: TiltEqConfig,
    target_tilt_db: f64,
    smoothed_tilt_db: f64,
    target_pivot_hz: f64,
    smoothed_pivot_hz: f64,
    target_slope_db_oct: f64,
    smoothed_slope_db_oct: f64,
    smooth_alpha: f64,
    coeffs: TiltEqCoeffs,
    z1_left: f64,
    z1_right: f64,
    peak_input: f64,
    peak_output: f64,
    processed_frames: u64,
}

impl PivotedTiltEqDsp {
    pub fn new(config: TiltEqConfig) -> Result<Self, TiltEqError> {
        config.validate()?;
        let coeffs = compute_tilt_coefficients(
            config.sample_rate_hz,
            config.pivot_freq_hz,
            config.tilt_gain_db,
            config.slope_db_per_oct,
        )?;
        let smooth_alpha = compute_smoothing_alpha(config.sample_rate_hz, config.smoothing_time_ms);
        Ok(Self {
            config,
            target_tilt_db: config.tilt_gain_db,
            smoothed_tilt_db: config.tilt_gain_db,
            target_pivot_hz: config.pivot_freq_hz,
            smoothed_pivot_hz: config.pivot_freq_hz,
            target_slope_db_oct: config.slope_db_per_oct,
            smoothed_slope_db_oct: config.slope_db_per_oct,
            smooth_alpha,
            coeffs,
            z1_left: 0.0,
            z1_right: 0.0,
            peak_input: 0.0,
            peak_output: 0.0,
            processed_frames: 0,
        })
    }

    pub fn reset(&mut self) {
        self.z1_left = 0.0;
        self.z1_right = 0.0;
        self.peak_input = 0.0;
        self.peak_output = 0.0;
        self.processed_frames = 0;
    }

    pub fn set_tilt_gain_db(&mut self, tilt_db: f64) -> Result<f64, TiltEqError> {
        if !tilt_db.is_finite() {
            return Err(TiltEqError::NonFiniteParameter);
        }
        let clamped = clamp_tilt_gain_db(tilt_db, self.config.max_gain_db);
        self.target_tilt_db = clamped;
        self.config.tilt_gain_db = clamped;
        Ok(clamped)
    }

    pub fn set_pivot_freq_hz(&mut self, pivot_hz: f64) -> Result<f64, TiltEqError> {
        if !pivot_hz.is_finite() {
            return Err(TiltEqError::NonFiniteParameter);
        }
        let max_pivot = self.config.sample_rate_hz * MAX_PIVOT_NYQUIST_RATIO;
        if !(MIN_PIVOT_FREQ_HZ..=max_pivot).contains(&pivot_hz) {
            return Err(TiltEqError::PivotOutOfRange);
        }
        self.target_pivot_hz = pivot_hz;
        self.config.pivot_freq_hz = pivot_hz;
        Ok(pivot_hz)
    }

    pub fn set_slope_db_per_oct(&mut self, slope_db_oct: f64) -> Result<f64, TiltEqError> {
        if !slope_db_oct.is_finite() {
            return Err(TiltEqError::NonFiniteParameter);
        }
        let clamped = clamp_slope_db_per_oct(slope_db_oct);
        self.target_slope_db_oct = clamped;
        self.config.slope_db_per_oct = clamped;
        Ok(clamped)
    }

    pub fn set_max_gain_db(&mut self, max_gain_db: f64) -> Result<f64, TiltEqError> {
        if !max_gain_db.is_finite() {
            return Err(TiltEqError::NonFiniteParameter);
        }
        if !(MIN_MAX_GAIN_DB..=MAX_ALLOWED_GAIN_DB).contains(&max_gain_db) {
            return Err(TiltEqError::MaxGainOutOfRange);
        }
        self.config.max_gain_db = max_gain_db;
        self.target_tilt_db = clamp_tilt_gain_db(self.target_tilt_db, max_gain_db);
        self.config.tilt_gain_db = self.target_tilt_db;
        Ok(self.target_tilt_db)
    }

    pub fn set_smoothing_time_ms(&mut self, smoothing_ms: f64) -> Result<f64, TiltEqError> {
        if !smoothing_ms.is_finite() {
            return Err(TiltEqError::NonFiniteParameter);
        }
        if !(MIN_SMOOTHING_MS..=MAX_SMOOTHING_MS).contains(&smoothing_ms) {
            return Err(TiltEqError::SmoothingTimeInvalid);
        }
        self.config.smoothing_time_ms = smoothing_ms;
        self.smooth_alpha = compute_smoothing_alpha(self.config.sample_rate_hz, smoothing_ms);
        Ok(smoothing_ms)
    }

    pub fn snap_parameters(&mut self) -> Result<(), TiltEqError> {
        self.smoothed_tilt_db = self.target_tilt_db;
        self.smoothed_pivot_hz = self.target_pivot_hz;
        self.smoothed_slope_db_oct = self.target_slope_db_oct;
        self.coeffs = compute_tilt_coefficients(
            self.config.sample_rate_hz,
            self.smoothed_pivot_hz,
            self.smoothed_tilt_db,
            self.smoothed_slope_db_oct,
        )?;
        Ok(())
    }

    #[inline]
    fn advance_smoothing(&mut self) {
        let a = self.smooth_alpha;
        let tilt_diff = self.target_tilt_db - self.smoothed_tilt_db;
        let pivot_diff = self.target_pivot_hz - self.smoothed_pivot_hz;
        let slope_diff = self.target_slope_db_oct - self.smoothed_slope_db_oct;
        let needs_update =
            tilt_diff.abs() > 1.0e-6 || pivot_diff.abs() > 1.0e-3 || slope_diff.abs() > 1.0e-6;
        if !needs_update {
            return;
        }
        self.smoothed_tilt_db += a * tilt_diff;
        self.smoothed_pivot_hz += a * pivot_diff;
        self.smoothed_slope_db_oct += a * slope_diff;
        if let Ok(updated) = compute_tilt_coefficients(
            self.config.sample_rate_hz,
            self.smoothed_pivot_hz,
            self.smoothed_tilt_db,
            self.smoothed_slope_db_oct,
        ) {
            self.coeffs = updated;
        }
    }

    #[inline]
    pub fn process_sample_pair(&mut self, left: f32, right: f32) -> (f32, f32) {
        self.advance_smoothing();
        let in_l = sanitize_sample(left as f64);
        let in_r = sanitize_sample(right as f64);
        let in_peak = in_l.abs().max(in_r.abs());
        if in_peak > self.peak_input {
            self.peak_input = in_peak;
        }
        let (out_l, out_r) = if self.coeffs.is_bypass {
            (in_l, in_r)
        } else {
            let yl = sanitize_sample(self.coeffs.b0 * in_l + self.z1_left);
            self.z1_left = sanitize_sample(self.coeffs.b1 * in_l - self.coeffs.a1 * yl);
            let yr = sanitize_sample(self.coeffs.b0 * in_r + self.z1_right);
            self.z1_right = sanitize_sample(self.coeffs.b1 * in_r - self.coeffs.a1 * yr);
            (yl, yr)
        };
        let out_peak = out_l.abs().max(out_r.abs());
        if out_peak > self.peak_output {
            self.peak_output = out_peak;
        }
        self.processed_frames = self.processed_frames.saturating_add(1);
        (out_l as f32, out_r as f32)
    }

    pub fn process_stereo_block(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<TiltEqMetrics, TiltEqError> {
        if left.len() != right.len() {
            return Err(TiltEqError::BufferLengthMismatch);
        }
        let mut i = 0;
        while i < left.len() {
            let (ol, or) = self.process_sample_pair(left[i], right[i]);
            left[i] = ol;
            right[i] = or;
            i += 1;
        }
        Ok(self.metrics())
    }

    #[inline]
    pub fn config(&self) -> TiltEqConfig {
        self.config
    }

    #[inline]
    pub fn coefficients(&self) -> TiltEqCoeffs {
        self.coeffs
    }

    #[inline]
    pub fn metrics(&self) -> TiltEqMetrics {
        TiltEqMetrics {
            peak_input: self.peak_input,
            peak_output: self.peak_output,
            current_tilt_db: self.smoothed_tilt_db,
            current_pivot_hz: self.smoothed_pivot_hz,
            current_slope_db_oct: self.smoothed_slope_db_oct,
            low_shelf_db: self.coeffs.low_shelf_db,
            high_shelf_db: self.coeffs.high_shelf_db,
            is_passthrough: self.coeffs.is_bypass,
            processed_frames: self.processed_frames,
        }
    }

    pub fn evaluate_response(&self, freq_hz: f64) -> Result<TiltEqFrequencyResponse, TiltEqError> {
        evaluate_tilt_response(&self.coeffs, self.config.sample_rate_hz, freq_hz)
    }

    pub fn compute_phase_symmetry_error(&self, octave_offset: f64) -> Result<f64, TiltEqError> {
        if !octave_offset.is_finite() || octave_offset <= 0.0 {
            return Err(TiltEqError::OctaveOffsetInvalid);
        }
        let ratio = approx_pow10_f64(octave_offset * approx_log10_f64(2.0));
        let f_high = self.coeffs.pivot_freq_hz * ratio;
        let f_low = self.coeffs.pivot_freq_hz / ratio;
        if f_low < 1.0 || f_high > self.config.sample_rate_hz * 0.49 {
            return Err(TiltEqError::OctaveOffsetInvalid);
        }
        let r_high = self.evaluate_response(f_high)?;
        let r_low = self.evaluate_response(f_low)?;
        Ok((r_high.phase_rad - r_low.phase_rad).abs())
    }

    pub fn compute_magnitude_antisymmetry_error_db(
        &self,
        octave_offset: f64,
    ) -> Result<f64, TiltEqError> {
        if !octave_offset.is_finite() || octave_offset <= 0.0 {
            return Err(TiltEqError::OctaveOffsetInvalid);
        }
        let ratio = approx_pow10_f64(octave_offset * approx_log10_f64(2.0));
        let f_high = self.coeffs.pivot_freq_hz * ratio;
        let f_low = self.coeffs.pivot_freq_hz / ratio;
        if f_low < 1.0 || f_high > self.config.sample_rate_hz * 0.49 {
            return Err(TiltEqError::OctaveOffsetInvalid);
        }
        let r_high = self.evaluate_response(f_high)?;
        let r_low = self.evaluate_response(f_low)?;
        Ok((r_high.magnitude_db + r_low.magnitude_db).abs())
    }
}

#[cfg(test)]
mod tests;

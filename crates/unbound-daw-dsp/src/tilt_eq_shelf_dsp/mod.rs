#[cfg(test)]
mod tests;

use core::f64::consts::PI;
use core::fmt;

const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_PIVOT_HZ: f64 = 100.0;
const MAX_PIVOT_HZ: f64 = 10_000.0;
const MAX_NYQUIST_RATIO: f64 = 0.45;
const MIN_TILT_DB: f64 = -12.0;
const MAX_TILT_DB: f64 = 12.0;
const MIN_SHELF_Q: f64 = 0.35;
const MAX_SHELF_Q: f64 = 2.0;
const DEFAULT_SHELF_Q: f64 = 0.707_106_781_186_547_6;
const DEFAULT_PIVOT_HZ: f64 = 1_000.0;
const MIN_OUTPUT_TRIM_DB: f64 = -12.0;
const MAX_OUTPUT_TRIM_DB: f64 = 12.0;
const MIN_SMOOTHING_MS: f64 = 0.0;
const MAX_SMOOTHING_MS: f64 = 200.0;
const DEFAULT_SMOOTHING_MS: f64 = 15.0;
const DENORMAL_FLOOR: f64 = 1.0e-20;
const LN_10: f64 = 2.302_585_092_994_046;
const LN_2: f64 = 0.693_147_180_559_945_3;
const SQRT_HALF: f64 = 0.707_106_781_186_547_6;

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
fn is_finite_f64(x: f64) -> bool {
    x.is_finite()
}

#[inline]
fn floor_f64(x: f64) -> f64 {
    let truncated = x as i64;
    let t = truncated as f64;
    if t > x { t - 1.0 } else { t }
}

#[inline]
fn sqrt_f64(x: f64) -> f64 {
    if x <= 0.0 {
        return 0.0;
    }
    if !is_finite_f64(x) {
        return x;
    }
    let mut y = x;
    if x > 1.0 {
        let mut s = 1.0;
        let mut v = x;
        while v > 4.0 {
            v *= 0.25;
            s *= 2.0;
        }
        y = v * s;
    } else if x < 0.25 {
        let mut s = 1.0;
        let mut v = x;
        while v < 0.25 {
            v *= 4.0;
            s *= 0.5;
        }
        y = v * s;
    }
    let mut i = 0;
    while i < 12 {
        y = 0.5 * (y + x / y);
        i += 1;
    }
    y
}

#[inline]
fn wrap_angle(angle: f64) -> f64 {
    let two_pi = 2.0 * PI;
    let mut r = angle - two_pi * floor_f64((angle + PI) / two_pi);
    if r > PI {
        r -= two_pi;
    }
    if r < -PI {
        r += two_pi;
    }
    r
}

fn sin_cos_f64(angle: f64) -> (f64, f64) {
    let mut x = wrap_angle(angle);
    let mut sign_cos = 1.0;
    let mut sign_sin = 1.0;
    if x < 0.0 {
        x = -x;
        sign_sin = -1.0;
    }
    if x > 0.5 * PI {
        x = PI - x;
        sign_cos = -1.0;
    }
    let swap = x > 0.25 * PI;
    if swap {
        x = 0.5 * PI - x;
    }
    let x2 = x * x;
    let s = x
        * (1.0
            + x2 * (-1.0 / 6.0
                + x2 * (1.0 / 120.0
                    + x2 * (-1.0 / 5040.0 + x2 * (1.0 / 362_880.0 - x2 / 39_916_800.0)))));
    let c = 1.0
        + x2 * (-0.5
            + x2 * (1.0 / 24.0 + x2 * (-1.0 / 720.0 + x2 * (1.0 / 40_320.0 - x2 / 3_628_800.0))));
    if swap {
        (sign_sin * c, sign_cos * s)
    } else {
        (sign_sin * s, sign_cos * c)
    }
}

fn exp_f64(x: f64) -> f64 {
    if x <= -700.0 {
        return 0.0;
    }
    if x >= 700.0 {
        return f64::INFINITY;
    }
    let k = floor_f64(x / LN_2 + 0.5);
    let r = x - k * LN_2;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1;
    while n <= 16 {
        term *= r / (n as f64);
        sum += term;
        n += 1;
    }
    let mut scale = 1.0;
    let mut ki = k as i32;
    if ki >= 0 {
        while ki > 0 {
            scale *= 2.0;
            ki -= 1;
        }
    } else {
        while ki < 0 {
            scale *= 0.5;
            ki += 1;
        }
    }
    sum * scale
}

fn ln_f64(x: f64) -> f64 {
    if x <= 0.0 {
        return f64::NEG_INFINITY;
    }
    if !is_finite_f64(x) {
        return f64::INFINITY;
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
    if m > 1.414_213_562_373_095_1 {
        m *= 0.5;
        k += 1;
    }
    let t = (m - 1.0) / (m + 1.0);
    let t2 = t * t;
    let mut p = t;
    let mut sum = t;
    let mut n = 3;
    while n <= 23 {
        p *= t2;
        sum += p / (n as f64);
        n += 2;
    }
    2.0 * sum + (k as f64) * LN_2
}

#[inline]
fn log10_f64(x: f64) -> f64 {
    ln_f64(x) / LN_10
}

#[inline]
fn pow10_f64(x: f64) -> f64 {
    exp_f64(x * LN_10)
}

#[inline]
fn db_to_linear(db: f64) -> f64 {
    pow10_f64(db / 20.0)
}

#[inline]
fn linear_to_db(linear: f64) -> f64 {
    if linear <= 1.0e-12 {
        -240.0
    } else {
        20.0 * log10_f64(linear)
    }
}

fn atan2_f64(y: f64, x: f64) -> f64 {
    if x == 0.0 && y == 0.0 {
        return 0.0;
    }
    let ax = abs_f64(x);
    let ay = abs_f64(y);
    let base = if ax >= ay {
        atan_unit(ay / ax)
    } else {
        0.5 * PI - atan_unit(ax / ay)
    };
    if x >= 0.0 {
        if y >= 0.0 { base } else { -base }
    } else if y >= 0.0 {
        PI - base
    } else {
        base - PI
    }
}

fn atan_unit(z: f64) -> f64 {
    let mut v = z;
    let mut offset = 0.0;
    let mut scale = 1.0;
    if v > 0.414_213_562_373_095_03 {
        let t = (v - 1.0) / (v + 1.0);
        offset = 0.25 * PI;
        if t < 0.0 {
            v = -t;
            scale = -1.0;
        } else {
            v = t;
        }
    }
    let v2 = v * v;
    let mut term = v;
    let mut sum = v;
    let mut n = 3;
    while n <= 23 {
        term *= -v2;
        sum += term / (n as f64);
        n += 2;
    }
    offset + scale * sum
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TiltTopology {
    ClassicFirstOrder,
    DualShelfBiquad,
}

impl TiltTopology {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::ClassicFirstOrder => "经典一阶倾斜",
            Self::DualShelfBiquad => "双搁架二阶倾斜",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TiltChannelMode {
    StereoLinked,
    MidOnly,
    SideOnly,
}

impl TiltChannelMode {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::StereoLinked => "立体声联动",
            Self::MidOnly => "仅中置声道",
            Self::SideOnly => "仅侧置声道",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TiltEqShelfError {
    InvalidSampleRate,
    InvalidPivotFrequency,
    InvalidTiltGain,
    InvalidShelfQ,
    InvalidOutputTrim,
    InvalidSmoothingTime,
    BufferLengthMismatch,
}

impl TiltEqShelfError {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效",
            Self::InvalidPivotFrequency => "枢轴频率无效",
            Self::InvalidTiltGain => "倾斜增益无效",
            Self::InvalidShelfQ => "搁架品质因数无效",
            Self::InvalidOutputTrim => "输出微调增益无效",
            Self::InvalidSmoothingTime => "平滑时间无效",
            Self::BufferLengthMismatch => "缓冲区长度不一致",
        }
    }

    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限值且位于 8000 Hz 至 384000 Hz 之间",
            Self::InvalidPivotFrequency => {
                "枢轴频率必须为有限值，位于 100 Hz 至 10000 Hz 之间且低于采样率的 0.45 倍"
            }
            Self::InvalidTiltGain => "倾斜增益必须为有限值且位于 -12.0 dB 至 +12.0 dB 之间",
            Self::InvalidShelfQ => "搁架品质因数必须为有限值且位于 0.35 至 2.0 之间",
            Self::InvalidOutputTrim => "输出微调增益必须为有限值且位于 -12.0 dB 至 +12.0 dB 之间",
            Self::InvalidSmoothingTime => "参数平滑时间必须为有限值且位于 0.0 ms 至 200.0 ms 之间",
            Self::BufferLengthMismatch => "立体声左声道与右声道缓冲区长度必须完全一致",
        }
    }
}

impl fmt::Display for TiltEqShelfError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TiltEqShelfConfig {
    pub sample_rate_hz: f64,
    pub pivot_hz: f64,
    pub tilt_db: f64,
    pub shelf_q: f64,
    pub output_trim_db: f64,
    pub smoothing_ms: f64,
    pub topology: TiltTopology,
    pub channel_mode: TiltChannelMode,
    pub pivot_unity_lock: bool,
    pub bypass: bool,
}

impl TiltEqShelfConfig {
    pub fn default_config(sample_rate_hz: f64) -> Self {
        Self {
            sample_rate_hz,
            pivot_hz: DEFAULT_PIVOT_HZ,
            tilt_db: 0.0,
            shelf_q: DEFAULT_SHELF_Q,
            output_trim_db: 0.0,
            smoothing_ms: DEFAULT_SMOOTHING_MS,
            topology: TiltTopology::DualShelfBiquad,
            channel_mode: TiltChannelMode::StereoLinked,
            pivot_unity_lock: true,
            bypass: false,
        }
    }

    pub fn validate(&self) -> Result<(), TiltEqShelfError> {
        if !is_finite_f64(self.sample_rate_hz)
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(TiltEqShelfError::InvalidSampleRate);
        }
        let max_allowed_pivot = clamp_f64(
            self.sample_rate_hz * MAX_NYQUIST_RATIO,
            MIN_PIVOT_HZ,
            MAX_PIVOT_HZ,
        );
        if !is_finite_f64(self.pivot_hz)
            || self.pivot_hz < MIN_PIVOT_HZ
            || self.pivot_hz > max_allowed_pivot
        {
            return Err(TiltEqShelfError::InvalidPivotFrequency);
        }
        if !is_finite_f64(self.tilt_db) || self.tilt_db < MIN_TILT_DB || self.tilt_db > MAX_TILT_DB
        {
            return Err(TiltEqShelfError::InvalidTiltGain);
        }
        if !is_finite_f64(self.shelf_q) || self.shelf_q < MIN_SHELF_Q || self.shelf_q > MAX_SHELF_Q
        {
            return Err(TiltEqShelfError::InvalidShelfQ);
        }
        if !is_finite_f64(self.output_trim_db)
            || self.output_trim_db < MIN_OUTPUT_TRIM_DB
            || self.output_trim_db > MAX_OUTPUT_TRIM_DB
        {
            return Err(TiltEqShelfError::InvalidOutputTrim);
        }
        if !is_finite_f64(self.smoothing_ms)
            || self.smoothing_ms < MIN_SMOOTHING_MS
            || self.smoothing_ms > MAX_SMOOTHING_MS
        {
            return Err(TiltEqShelfError::InvalidSmoothingTime);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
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

    pub fn low_shelf(sample_rate_hz: f64, freq_hz: f64, gain_db: f64, q: f64) -> Self {
        if abs_f64(gain_db) < 1.0e-9 {
            return Self::identity();
        }
        let a = pow10_f64(gain_db / 40.0);
        let w0 = 2.0 * PI * freq_hz / sample_rate_hz;
        let (sin_w0, cos_w0) = sin_cos_f64(w0);
        let alpha = sin_w0 / (2.0 * q);
        let two_sqrt_a_alpha = 2.0 * sqrt_f64(a) * alpha;
        let b0 = a * ((a + 1.0) - (a - 1.0) * cos_w0 + two_sqrt_a_alpha);
        let b1 = 2.0 * a * ((a - 1.0) - (a + 1.0) * cos_w0);
        let b2 = a * ((a + 1.0) - (a - 1.0) * cos_w0 - two_sqrt_a_alpha);
        let a0 = (a + 1.0) + (a - 1.0) * cos_w0 + two_sqrt_a_alpha;
        let a1 = -2.0 * ((a - 1.0) + (a + 1.0) * cos_w0);
        let a2 = (a + 1.0) + (a - 1.0) * cos_w0 - two_sqrt_a_alpha;
        let inv_a0 = 1.0 / a0;
        Self {
            b0: b0 * inv_a0,
            b1: b1 * inv_a0,
            b2: b2 * inv_a0,
            a1: a1 * inv_a0,
            a2: a2 * inv_a0,
        }
    }

    pub fn high_shelf(sample_rate_hz: f64, freq_hz: f64, gain_db: f64, q: f64) -> Self {
        if abs_f64(gain_db) < 1.0e-9 {
            return Self::identity();
        }
        let a = pow10_f64(gain_db / 40.0);
        let w0 = 2.0 * PI * freq_hz / sample_rate_hz;
        let (sin_w0, cos_w0) = sin_cos_f64(w0);
        let alpha = sin_w0 / (2.0 * q);
        let two_sqrt_a_alpha = 2.0 * sqrt_f64(a) * alpha;
        let b0 = a * ((a + 1.0) + (a - 1.0) * cos_w0 + two_sqrt_a_alpha);
        let b1 = -2.0 * a * ((a - 1.0) + (a + 1.0) * cos_w0);
        let b2 = a * ((a + 1.0) + (a - 1.0) * cos_w0 - two_sqrt_a_alpha);
        let a0 = (a + 1.0) - (a - 1.0) * cos_w0 + two_sqrt_a_alpha;
        let a1 = 2.0 * ((a - 1.0) - (a + 1.0) * cos_w0);
        let a2 = (a + 1.0) - (a - 1.0) * cos_w0 - two_sqrt_a_alpha;
        let inv_a0 = 1.0 / a0;
        Self {
            b0: b0 * inv_a0,
            b1: b1 * inv_a0,
            b2: b2 * inv_a0,
            a1: a1 * inv_a0,
            a2: a2 * inv_a0,
        }
    }

    fn eval_complex(&self, omega: f64) -> (f64, f64) {
        let (s1, c1) = sin_cos_f64(-omega);
        let (s2, c2) = sin_cos_f64(-2.0 * omega);
        let num_re = self.b0 + self.b1 * c1 + self.b2 * c2;
        let num_im = self.b1 * s1 + self.b2 * s2;
        let den_re = 1.0 + self.a1 * c1 + self.a2 * c2;
        let den_im = self.a1 * s1 + self.a2 * s2;
        let den_mag2 = den_re * den_re + den_im * den_im;
        if den_mag2 <= 1.0e-24 {
            return (1.0, 0.0);
        }
        (
            (num_re * den_re + num_im * den_im) / den_mag2,
            (num_im * den_re - num_re * den_im) / den_mag2,
        )
    }
}

#[derive(Clone, Copy, Debug)]
struct BiquadState {
    z1: f64,
    z2: f64,
}

impl BiquadState {
    fn new() -> Self {
        Self { z1: 0.0, z2: 0.0 }
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    #[inline]
    fn process(&mut self, input: f64, coeffs: &BiquadCoeffs, denormal_flushes: &mut u64) -> f64 {
        let y = coeffs.b0 * input + self.z1;
        let mut z1 = coeffs.b1 * input - coeffs.a1 * y + self.z2;
        let mut z2 = coeffs.b2 * input - coeffs.a2 * y;
        if abs_f64(z1) < DENORMAL_FLOOR {
            if z1 != 0.0 {
                *denormal_flushes += 1;
            }
            z1 = 0.0;
        }
        if abs_f64(z2) < DENORMAL_FLOOR {
            if z2 != 0.0 {
                *denormal_flushes += 1;
            }
            z2 = 0.0;
        }
        self.z1 = z1;
        self.z2 = z2;
        y
    }
}

#[derive(Clone, Copy, Debug)]
struct FirstOrderCoeffs {
    pole: f64,
    low_gain: f64,
    high_gain: f64,
    norm_gain: f64,
}

impl FirstOrderCoeffs {
    fn compute(sample_rate_hz: f64, pivot_hz: f64, tilt_db: f64, pivot_unity_lock: bool) -> Self {
        let pole = clamp_f64(
            exp_f64(-2.0 * PI * pivot_hz / sample_rate_hz),
            0.0,
            0.999_999,
        );
        let low_gain = pow10_f64(-tilt_db / 40.0);
        let high_gain = pow10_f64(tilt_db / 40.0);
        let mut coeffs = Self {
            pole,
            low_gain,
            high_gain,
            norm_gain: 1.0,
        };
        if pivot_unity_lock && abs_f64(tilt_db) >= 1.0e-9 {
            let omega = 2.0 * PI * pivot_hz / sample_rate_hz;
            let (re, im) = coeffs.eval_complex(omega);
            let mag = sqrt_f64(re * re + im * im);
            if mag > 1.0e-9 {
                coeffs.norm_gain = 1.0 / mag;
            }
        }
        coeffs
    }

    fn eval_complex(&self, omega: f64) -> (f64, f64) {
        let (s1, c1) = sin_cos_f64(-omega);
        let den_re = 1.0 - self.pole * c1;
        let den_im = -self.pole * s1;
        let den_mag2 = den_re * den_re + den_im * den_im;
        if den_mag2 <= 1.0e-24 {
            return (1.0, 0.0);
        }
        let one_minus_a = 1.0 - self.pole;
        let lp_re = (one_minus_a * den_re) / den_mag2;
        let lp_im = (-one_minus_a * den_im) / den_mag2;
        let hp_re = 1.0 - lp_re;
        let hp_im = -lp_im;
        (
            (self.low_gain * lp_re + self.high_gain * hp_re) * self.norm_gain,
            (self.low_gain * lp_im + self.high_gain * hp_im) * self.norm_gain,
        )
    }
}

#[derive(Clone, Copy, Debug)]
struct FirstOrderState {
    lp: f64,
}

impl FirstOrderState {
    fn new() -> Self {
        Self { lp: 0.0 }
    }

    fn reset(&mut self) {
        self.lp = 0.0;
    }

    #[inline]
    fn process(
        &mut self,
        input: f64,
        coeffs: &FirstOrderCoeffs,
        denormal_flushes: &mut u64,
    ) -> f64 {
        let mut lp = (1.0 - coeffs.pole) * input + coeffs.pole * self.lp;
        if abs_f64(lp) < DENORMAL_FLOOR {
            if lp != 0.0 {
                *denormal_flushes += 1;
            }
            lp = 0.0;
        }
        self.lp = lp;
        let hp = input - lp;
        (coeffs.low_gain * lp + coeffs.high_gain * hp) * coeffs.norm_gain
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TiltEqShelfMetrics {
    pub processed_frames: u64,
    pub sanitized_samples: u64,
    pub denormal_flushes: u64,
    pub peak_output_abs: f32,
    pub current_tilt_db: f64,
    pub current_pivot_hz: f64,
    pub current_trim_db: f64,
}

#[derive(Clone, Debug)]
pub struct TiltEqShelfProcessor {
    config: TiltEqShelfConfig,
    smooth_coeff: f64,
    current_tilt_db: f64,
    current_pivot_hz: f64,
    current_shelf_q: f64,
    current_trim_db: f64,
    current_trim_linear: f64,
    low_coeffs: BiquadCoeffs,
    high_coeffs: BiquadCoeffs,
    dual_norm_gain: f64,
    first_coeffs: FirstOrderCoeffs,
    low_state_l: BiquadState,
    high_state_l: BiquadState,
    low_state_r: BiquadState,
    high_state_r: BiquadState,
    first_state_l: FirstOrderState,
    first_state_r: FirstOrderState,
    processed_frames: u64,
    sanitized_samples: u64,
    denormal_flushes: u64,
    peak_output_abs: f32,
}

impl TiltEqShelfProcessor {
    pub fn new(config: TiltEqShelfConfig) -> Result<Self, TiltEqShelfError> {
        config.validate()?;
        let smooth_coeff = compute_smooth_coeff(config.sample_rate_hz, config.smoothing_ms);
        let mut proc = Self {
            config,
            smooth_coeff,
            current_tilt_db: config.tilt_db,
            current_pivot_hz: config.pivot_hz,
            current_shelf_q: config.shelf_q,
            current_trim_db: config.output_trim_db,
            current_trim_linear: db_to_linear(config.output_trim_db),
            low_coeffs: BiquadCoeffs::identity(),
            high_coeffs: BiquadCoeffs::identity(),
            dual_norm_gain: 1.0,
            first_coeffs: FirstOrderCoeffs::compute(
                config.sample_rate_hz,
                config.pivot_hz,
                config.tilt_db,
                config.pivot_unity_lock,
            ),
            low_state_l: BiquadState::new(),
            high_state_l: BiquadState::new(),
            low_state_r: BiquadState::new(),
            high_state_r: BiquadState::new(),
            first_state_l: FirstOrderState::new(),
            first_state_r: FirstOrderState::new(),
            processed_frames: 0,
            sanitized_samples: 0,
            denormal_flushes: 0,
            peak_output_abs: 0.0,
        };
        proc.recompute_coeffs();
        Ok(proc)
    }

    pub fn config(&self) -> &TiltEqShelfConfig {
        &self.config
    }

    pub fn set_config(&mut self, config: TiltEqShelfConfig) -> Result<(), TiltEqShelfError> {
        config.validate()?;
        let sr_changed = abs_f64(config.sample_rate_hz - self.config.sample_rate_hz) > 1.0e-9;
        let topology_changed = config.topology != self.config.topology;
        self.config = config;
        self.smooth_coeff = compute_smooth_coeff(config.sample_rate_hz, config.smoothing_ms);
        if sr_changed || config.smoothing_ms == 0.0 {
            self.snap_smoothing();
        }
        if topology_changed {
            self.reset_states();
        }
        Ok(())
    }

    pub fn set_tilt_db(&mut self, tilt_db: f64) -> Result<(), TiltEqShelfError> {
        if !is_finite_f64(tilt_db) || tilt_db < MIN_TILT_DB || tilt_db > MAX_TILT_DB {
            return Err(TiltEqShelfError::InvalidTiltGain);
        }
        self.config.tilt_db = tilt_db;
        if self.config.smoothing_ms == 0.0 {
            self.current_tilt_db = tilt_db;
            self.recompute_coeffs();
        }
        Ok(())
    }

    pub fn set_pivot_hz(&mut self, pivot_hz: f64) -> Result<(), TiltEqShelfError> {
        let max_allowed_pivot = clamp_f64(
            self.config.sample_rate_hz * MAX_NYQUIST_RATIO,
            MIN_PIVOT_HZ,
            MAX_PIVOT_HZ,
        );
        if !is_finite_f64(pivot_hz) || pivot_hz < MIN_PIVOT_HZ || pivot_hz > max_allowed_pivot {
            return Err(TiltEqShelfError::InvalidPivotFrequency);
        }
        self.config.pivot_hz = pivot_hz;
        if self.config.smoothing_ms == 0.0 {
            self.current_pivot_hz = pivot_hz;
            self.recompute_coeffs();
        }
        Ok(())
    }

    pub fn set_bypass(&mut self, bypass: bool) {
        self.config.bypass = bypass;
    }

    pub fn reset(&mut self) {
        self.reset_states();
        self.processed_frames = 0;
        self.sanitized_samples = 0;
        self.denormal_flushes = 0;
        self.peak_output_abs = 0.0;
    }

    pub fn snap_smoothing(&mut self) {
        self.current_tilt_db = self.config.tilt_db;
        self.current_pivot_hz = self.config.pivot_hz;
        self.current_shelf_q = self.config.shelf_q;
        self.current_trim_db = self.config.output_trim_db;
        self.current_trim_linear = db_to_linear(self.current_trim_db);
        self.recompute_coeffs();
    }

    pub fn process_sample_pair(&mut self, left: f32, right: f32) -> (f32, f32) {
        self.advance_smoothing();
        let in_l = self.sanitize_input(left);
        let in_r = self.sanitize_input(right);
        self.processed_frames += 1;

        if self.config.bypass {
            let out_l = in_l as f32;
            let out_r = in_r as f32;
            self.track_peak(out_l, out_r);
            return (out_l, out_r);
        }

        let (raw_l, raw_r) = match self.config.channel_mode {
            TiltChannelMode::StereoLinked => {
                let y_l = self.process_single_left(in_l);
                let y_r = self.process_single_right(in_r);
                (y_l, y_r)
            }
            TiltChannelMode::MidOnly => {
                let mid = (in_l + in_r) * SQRT_HALF;
                let side = (in_l - in_r) * SQRT_HALF;
                let proc_mid = self.process_single_left(mid);
                ((proc_mid + side) * SQRT_HALF, (proc_mid - side) * SQRT_HALF)
            }
            TiltChannelMode::SideOnly => {
                let mid = (in_l + in_r) * SQRT_HALF;
                let side = (in_l - in_r) * SQRT_HALF;
                let proc_side = self.process_single_right(side);
                ((mid + proc_side) * SQRT_HALF, (mid - proc_side) * SQRT_HALF)
            }
        };

        let out_l = self.sanitize_output(raw_l * self.current_trim_linear);
        let out_r = self.sanitize_output(raw_r * self.current_trim_linear);
        self.track_peak(out_l, out_r);
        (out_l, out_r)
    }

    pub fn process_block_stereo(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), TiltEqShelfError> {
        if left.len() != right.len() {
            return Err(TiltEqShelfError::BufferLengthMismatch);
        }
        let mut idx = 0;
        while idx < left.len() {
            let (out_l, out_r) = self.process_sample_pair(left[idx], right[idx]);
            left[idx] = out_l;
            right[idx] = out_r;
            idx += 1;
        }
        Ok(())
    }

    pub fn magnitude_response_db(&self, freq_hz: f64) -> f64 {
        let clamped_hz = clamp_f64(freq_hz, 1.0, self.config.sample_rate_hz * 0.499);
        let omega = 2.0 * PI * clamped_hz / self.config.sample_rate_hz;
        let (re, im) = self.eval_complex_response(omega);
        let mag = sqrt_f64(re * re + im * im) * self.current_trim_linear;
        linear_to_db(mag)
    }

    pub fn phase_response_rad(&self, freq_hz: f64) -> f64 {
        let clamped_hz = clamp_f64(freq_hz, 1.0, self.config.sample_rate_hz * 0.499);
        let omega = 2.0 * PI * clamped_hz / self.config.sample_rate_hz;
        let (re, im) = self.eval_complex_response(omega);
        atan2_f64(im, re)
    }

    pub fn metrics(&self) -> TiltEqShelfMetrics {
        TiltEqShelfMetrics {
            processed_frames: self.processed_frames,
            sanitized_samples: self.sanitized_samples,
            denormal_flushes: self.denormal_flushes,
            peak_output_abs: self.peak_output_abs,
            current_tilt_db: self.current_tilt_db,
            current_pivot_hz: self.current_pivot_hz,
            current_trim_db: self.current_trim_db,
        }
    }

    fn eval_complex_response(&self, omega: f64) -> (f64, f64) {
        if self.config.bypass {
            return (1.0, 0.0);
        }
        match self.config.topology {
            TiltTopology::ClassicFirstOrder => self.first_coeffs.eval_complex(omega),
            TiltTopology::DualShelfBiquad => {
                let (lr, li) = self.low_coeffs.eval_complex(omega);
                let (hr, hi) = self.high_coeffs.eval_complex(omega);
                (
                    (lr * hr - li * hi) * self.dual_norm_gain,
                    (lr * hi + li * hr) * self.dual_norm_gain,
                )
            }
        }
    }

    fn reset_states(&mut self) {
        self.low_state_l.reset();
        self.high_state_l.reset();
        self.low_state_r.reset();
        self.high_state_r.reset();
        self.first_state_l.reset();
        self.first_state_r.reset();
    }

    fn recompute_coeffs(&mut self) {
        let half_tilt = self.current_tilt_db * 0.5;
        self.low_coeffs = BiquadCoeffs::low_shelf(
            self.config.sample_rate_hz,
            self.current_pivot_hz,
            -half_tilt,
            self.current_shelf_q,
        );
        self.high_coeffs = BiquadCoeffs::high_shelf(
            self.config.sample_rate_hz,
            self.current_pivot_hz,
            half_tilt,
            self.current_shelf_q,
        );
        self.dual_norm_gain = 1.0;
        if self.config.pivot_unity_lock && abs_f64(self.current_tilt_db) >= 1.0e-9 {
            let omega = 2.0 * PI * self.current_pivot_hz / self.config.sample_rate_hz;
            let (lr, li) = self.low_coeffs.eval_complex(omega);
            let (hr, hi) = self.high_coeffs.eval_complex(omega);
            let re = lr * hr - li * hi;
            let im = lr * hi + li * hr;
            let mag = sqrt_f64(re * re + im * im);
            if mag > 1.0e-9 {
                self.dual_norm_gain = 1.0 / mag;
            }
        }
        self.first_coeffs = FirstOrderCoeffs::compute(
            self.config.sample_rate_hz,
            self.current_pivot_hz,
            self.current_tilt_db,
            self.config.pivot_unity_lock,
        );
    }

    #[inline]
    fn advance_smoothing(&mut self) {
        let mut dirty = false;
        let c = self.smooth_coeff;
        if abs_f64(self.config.tilt_db - self.current_tilt_db) > 1.0e-6 {
            self.current_tilt_db += (self.config.tilt_db - self.current_tilt_db) * c;
            dirty = true;
        } else if self.current_tilt_db != self.config.tilt_db {
            self.current_tilt_db = self.config.tilt_db;
            dirty = true;
        }
        if abs_f64(self.config.pivot_hz - self.current_pivot_hz) > 1.0e-3 {
            self.current_pivot_hz += (self.config.pivot_hz - self.current_pivot_hz) * c;
            dirty = true;
        } else if self.current_pivot_hz != self.config.pivot_hz {
            self.current_pivot_hz = self.config.pivot_hz;
            dirty = true;
        }
        if abs_f64(self.config.shelf_q - self.current_shelf_q) > 1.0e-6 {
            self.current_shelf_q += (self.config.shelf_q - self.current_shelf_q) * c;
            dirty = true;
        } else if self.current_shelf_q != self.config.shelf_q {
            self.current_shelf_q = self.config.shelf_q;
            dirty = true;
        }
        if abs_f64(self.config.output_trim_db - self.current_trim_db) > 1.0e-6 {
            self.current_trim_db += (self.config.output_trim_db - self.current_trim_db) * c;
            self.current_trim_linear = db_to_linear(self.current_trim_db);
        } else if self.current_trim_db != self.config.output_trim_db {
            self.current_trim_db = self.config.output_trim_db;
            self.current_trim_linear = db_to_linear(self.current_trim_db);
        }
        if dirty {
            self.recompute_coeffs();
        }
    }

    #[inline]
    fn process_single_left(&mut self, input: f64) -> f64 {
        match self.config.topology {
            TiltTopology::ClassicFirstOrder => {
                self.first_state_l
                    .process(input, &self.first_coeffs, &mut self.denormal_flushes)
            }
            TiltTopology::DualShelfBiquad => {
                let stage1 =
                    self.low_state_l
                        .process(input, &self.low_coeffs, &mut self.denormal_flushes);
                let stage2 = self.high_state_l.process(
                    stage1,
                    &self.high_coeffs,
                    &mut self.denormal_flushes,
                );
                stage2 * self.dual_norm_gain
            }
        }
    }

    #[inline]
    fn process_single_right(&mut self, input: f64) -> f64 {
        match self.config.topology {
            TiltTopology::ClassicFirstOrder => {
                self.first_state_r
                    .process(input, &self.first_coeffs, &mut self.denormal_flushes)
            }
            TiltTopology::DualShelfBiquad => {
                let stage1 =
                    self.low_state_r
                        .process(input, &self.low_coeffs, &mut self.denormal_flushes);
                let stage2 = self.high_state_r.process(
                    stage1,
                    &self.high_coeffs,
                    &mut self.denormal_flushes,
                );
                stage2 * self.dual_norm_gain
            }
        }
    }

    #[inline]
    fn sanitize_input(&mut self, value: f32) -> f64 {
        if value.is_finite() {
            value as f64
        } else {
            self.sanitized_samples += 1;
            0.0
        }
    }

    #[inline]
    fn sanitize_output(&mut self, value: f64) -> f32 {
        if value.is_finite() {
            clamp_f64(value, -16.0, 16.0) as f32
        } else {
            self.sanitized_samples += 1;
            0.0
        }
    }

    #[inline]
    fn track_peak(&mut self, out_l: f32, out_r: f32) {
        let abs_l = if out_l < 0.0 { -out_l } else { out_l };
        let abs_r = if out_r < 0.0 { -out_r } else { out_r };
        let frame_peak = if abs_l > abs_r { abs_l } else { abs_r };
        if frame_peak > self.peak_output_abs {
            self.peak_output_abs = frame_peak;
        }
    }
}

fn compute_smooth_coeff(sample_rate_hz: f64, smoothing_ms: f64) -> f64 {
    if smoothing_ms <= 0.0 {
        return 1.0;
    }
    let samples = sample_rate_hz * (smoothing_ms * 0.001);
    if samples <= 1.0 {
        1.0
    } else {
        clamp_f64(1.0 - exp_f64(-1.0 / samples), 1.0e-6, 1.0)
    }
}

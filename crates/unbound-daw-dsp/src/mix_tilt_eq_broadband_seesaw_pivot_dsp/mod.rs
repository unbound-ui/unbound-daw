#![cfg_attr(not(test), no_std)]

use core::error::Error;
use core::f64::consts::{LN_2, LN_10, PI};
use core::fmt;

const MIN_SAMPLE_RATE_HZ: f64 = 8000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_PIVOT_HZ: f64 = 200.0;
const MAX_PIVOT_HZ: f64 = 4000.0;
const DEFAULT_PIVOT_HZ: f64 = 1000.0;
const MIN_TILT_DB: f64 = -6.0;
const MAX_TILT_DB: f64 = 6.0;
const MIN_TRIM_DB: f64 = -6.0;
const MAX_TRIM_DB: f64 = 6.0;
const MIN_SMOOTHING_MS: f64 = 0.0;
const MAX_SMOOTHING_MS: f64 = 200.0;
const DEFAULT_SMOOTHING_MS: f64 = 15.0;
const DENORMAL_THRESHOLD: f64 = 1.0e-24;
const SQRT_2: f64 = core::f64::consts::SQRT_2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TiltEqError {
    InvalidSampleRate,
    InvalidPivotHz,
    InvalidTiltDb,
    InvalidLowTrimDb,
    InvalidHighTrimDb,
    InvalidSmoothingMs,
    ChannelLengthMismatch,
}

impl fmt::Display for TiltEqError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let msg = match self {
            Self::InvalidSampleRate => "采样率无效，必须为 8000Hz 至 384000Hz 之间的有限值",
            Self::InvalidPivotHz => "支点频率无效，必须为 200Hz 至 4000Hz 之间且低于奈奎斯特频率",
            Self::InvalidTiltDb => "倾斜增益无效，必须为 -6dB 至 +6dB 之间的有限值",
            Self::InvalidLowTrimDb => "低频微调增益无效，必须为 -6dB 至 +6dB 之间的有限值",
            Self::InvalidHighTrimDb => "高频微调增益无效，必须为 -6dB 至 +6dB 之间的有限值",
            Self::InvalidSmoothingMs => "参数平滑时间无效，必须为 0ms 至 200ms 之间的有限值",
            Self::ChannelLengthMismatch => "立体声左右声道缓冲区长度不一致",
        };
        f.write_str(msg)
    }
}

impl Error for TiltEqError {}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TiltOrder {
    FirstOrder,
    #[default]
    SecondOrder,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TiltEqConfig {
    pub pivot_hz: f64,
    pub tilt_db: f64,
    pub low_trim_db: f64,
    pub high_trim_db: f64,
    pub order: TiltOrder,
    pub smoothing_ms: f64,
}

impl Default for TiltEqConfig {
    fn default() -> Self {
        Self {
            pivot_hz: DEFAULT_PIVOT_HZ,
            tilt_db: 0.0,
            low_trim_db: 0.0,
            high_trim_db: 0.0,
            order: TiltOrder::SecondOrder,
            smoothing_ms: DEFAULT_SMOOTHING_MS,
        }
    }
}

impl TiltEqConfig {
    pub fn validate(&self, sample_rate_hz: f64) -> Result<(), TiltEqError> {
        validate_sample_rate(sample_rate_hz)?;
        validate_pivot_hz(self.pivot_hz, sample_rate_hz)?;
        validate_tilt_db(self.tilt_db)?;
        validate_trim_db(self.low_trim_db, TiltEqError::InvalidLowTrimDb)?;
        validate_trim_db(self.high_trim_db, TiltEqError::InvalidHighTrimDb)?;
        validate_smoothing_ms(self.smoothing_ms)?;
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

    pub fn magnitude_at_hz(&self, freq_hz: f64, sample_rate_hz: f64) -> f64 {
        if !freq_hz.is_finite() || !sample_rate_hz.is_finite() || sample_rate_hz <= 0.0 {
            return 0.0;
        }
        let clamped = freq_hz.clamp(0.0, sample_rate_hz * 0.5);
        let w = 2.0 * PI * clamped / sample_rate_hz;
        let (s1, c1) = sin_cos_f64(w);
        let (s2, c2) = sin_cos_f64(2.0 * w);
        let num_re = self.b0 + self.b1 * c1 + self.b2 * c2;
        let num_im = -(self.b1 * s1 + self.b2 * s2);
        let den_re = 1.0 + self.a1 * c1 + self.a2 * c2;
        let den_im = -(self.a1 * s1 + self.a2 * s2);
        let num_sq = num_re * num_re + num_im * num_im;
        let den_sq = den_re * den_re + den_im * den_im;
        if den_sq <= DENORMAL_THRESHOLD {
            return 0.0;
        }
        sqrt_f64(num_sq / den_sq)
    }

    pub fn magnitude_db_at_hz(&self, freq_hz: f64, sample_rate_hz: f64) -> f64 {
        let mag = self.magnitude_at_hz(freq_hz, sample_rate_hz);
        if mag <= DENORMAL_THRESHOLD {
            return -240.0;
        }
        20.0 * log10_f64(mag)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TiltEqTelemetry {
    pub current_pivot_hz: f64,
    pub current_tilt_db: f64,
    pub current_low_trim_db: f64,
    pub current_high_trim_db: f64,
    pub pivot_gain_db: f64,
    pub low_shelf_gain_db: f64,
    pub high_shelf_gain_db: f64,
    pub sanitized_input_samples: u64,
    pub flushed_denormals: u64,
}

#[derive(Clone, Copy, Debug, Default)]
struct BiquadState {
    z1: f64,
    z2: f64,
}

impl BiquadState {
    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    fn process(&mut self, input: f64, c: BiquadCoeffs, flushed: &mut u64) -> f64 {
        let y = c.b0 * input + self.z1;
        let next_z1 = c.b1 * input - c.a1 * y + self.z2;
        let next_z2 = c.b2 * input - c.a2 * y;
        self.z1 = sanitize_and_flush(next_z1, flushed);
        self.z2 = sanitize_and_flush(next_z2, flushed);
        sanitize_and_flush(y, flushed)
    }
}

#[derive(Clone, Debug)]
pub struct TiltEqProcessor {
    sample_rate_hz: f64,
    target: TiltEqConfig,
    cur_pivot_hz: f64,
    cur_tilt_db: f64,
    cur_low_trim_db: f64,
    cur_high_trim_db: f64,
    smooth_coeff: f64,
    coeffs: BiquadCoeffs,
    left_state: BiquadState,
    right_state: BiquadState,
    sanitized_input_samples: u64,
    flushed_denormals: u64,
}

impl TiltEqProcessor {
    pub fn new(sample_rate_hz: f64, config: TiltEqConfig) -> Result<Self, TiltEqError> {
        config.validate(sample_rate_hz)?;
        let smooth_coeff = compute_smoothing_coeff(config.smoothing_ms, sample_rate_hz);
        let coeffs = compute_coeffs_unchecked(sample_rate_hz, &config);
        Ok(Self {
            sample_rate_hz,
            target: config,
            cur_pivot_hz: config.pivot_hz,
            cur_tilt_db: config.tilt_db,
            cur_low_trim_db: config.low_trim_db,
            cur_high_trim_db: config.high_trim_db,
            smooth_coeff,
            coeffs,
            left_state: BiquadState::default(),
            right_state: BiquadState::default(),
            sanitized_input_samples: 0,
            flushed_denormals: 0,
        })
    }

    pub fn sample_rate_hz(&self) -> f64 {
        self.sample_rate_hz
    }

    pub fn config(&self) -> TiltEqConfig {
        self.target
    }

    pub fn set_config(&mut self, config: TiltEqConfig) -> Result<(), TiltEqError> {
        config.validate(self.sample_rate_hz)?;
        self.target = config;
        self.smooth_coeff = compute_smoothing_coeff(config.smoothing_ms, self.sample_rate_hz);
        if self.smooth_coeff == 1.0 {
            self.snap_parameters();
        }
        Ok(())
    }

    pub fn set_pivot_hz(&mut self, pivot_hz: f64) -> Result<(), TiltEqError> {
        validate_pivot_hz(pivot_hz, self.sample_rate_hz)?;
        self.target.pivot_hz = pivot_hz;
        if self.smooth_coeff == 1.0 {
            self.snap_parameters();
        }
        Ok(())
    }

    pub fn set_tilt_db(&mut self, tilt_db: f64) -> Result<(), TiltEqError> {
        validate_tilt_db(tilt_db)?;
        self.target.tilt_db = tilt_db;
        if self.smooth_coeff == 1.0 {
            self.snap_parameters();
        }
        Ok(())
    }

    pub fn set_low_trim_db(&mut self, low_trim_db: f64) -> Result<(), TiltEqError> {
        validate_trim_db(low_trim_db, TiltEqError::InvalidLowTrimDb)?;
        self.target.low_trim_db = low_trim_db;
        if self.smooth_coeff == 1.0 {
            self.snap_parameters();
        }
        Ok(())
    }

    pub fn set_high_trim_db(&mut self, high_trim_db: f64) -> Result<(), TiltEqError> {
        validate_trim_db(high_trim_db, TiltEqError::InvalidHighTrimDb)?;
        self.target.high_trim_db = high_trim_db;
        if self.smooth_coeff == 1.0 {
            self.snap_parameters();
        }
        Ok(())
    }

    pub fn set_order(&mut self, order: TiltOrder) {
        if self.target.order != order {
            self.target.order = order;
            self.recompute_current_coeffs();
        }
    }

    pub fn set_smoothing_ms(&mut self, smoothing_ms: f64) -> Result<(), TiltEqError> {
        validate_smoothing_ms(smoothing_ms)?;
        self.target.smoothing_ms = smoothing_ms;
        self.smooth_coeff = compute_smoothing_coeff(smoothing_ms, self.sample_rate_hz);
        if self.smooth_coeff == 1.0 {
            self.snap_parameters();
        }
        Ok(())
    }

    pub fn reset(&mut self) {
        self.left_state.reset();
        self.right_state.reset();
        self.snap_parameters();
        self.sanitized_input_samples = 0;
        self.flushed_denormals = 0;
    }

    pub fn snap_parameters(&mut self) {
        self.cur_pivot_hz = self.target.pivot_hz;
        self.cur_tilt_db = self.target.tilt_db;
        self.cur_low_trim_db = self.target.low_trim_db;
        self.cur_high_trim_db = self.target.high_trim_db;
        self.recompute_current_coeffs();
    }

    pub fn current_coeffs(&self) -> BiquadCoeffs {
        self.coeffs
    }

    pub fn telemetry(&self) -> TiltEqTelemetry {
        let low_shelf_gain_db = -self.cur_tilt_db + self.cur_low_trim_db;
        let high_shelf_gain_db = self.cur_tilt_db + self.cur_high_trim_db;
        let pivot_gain_db = 0.5 * (self.cur_low_trim_db + self.cur_high_trim_db);
        TiltEqTelemetry {
            current_pivot_hz: self.cur_pivot_hz,
            current_tilt_db: self.cur_tilt_db,
            current_low_trim_db: self.cur_low_trim_db,
            current_high_trim_db: self.cur_high_trim_db,
            pivot_gain_db,
            low_shelf_gain_db,
            high_shelf_gain_db,
            sanitized_input_samples: self.sanitized_input_samples,
            flushed_denormals: self.flushed_denormals,
        }
    }

    pub fn process_frame(&mut self, left: f64, right: f64) -> (f64, f64) {
        self.step_smoothing();
        let in_l = sanitize_input(
            left,
            &mut self.sanitized_input_samples,
            &mut self.flushed_denormals,
        );
        let in_r = sanitize_input(
            right,
            &mut self.sanitized_input_samples,
            &mut self.flushed_denormals,
        );
        let out_l = self
            .left_state
            .process(in_l, self.coeffs, &mut self.flushed_denormals);
        let out_r = self
            .right_state
            .process(in_r, self.coeffs, &mut self.flushed_denormals);
        (out_l, out_r)
    }

    pub fn process_stereo_block(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
    ) -> Result<(), TiltEqError> {
        if left.len() != right.len() {
            return Err(TiltEqError::ChannelLengthMismatch);
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (out_l, out_r) = self.process_frame(*l, *r);
            *l = out_l;
            *r = out_r;
        }
        Ok(())
    }

    pub fn process_stereo_block_f32(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), TiltEqError> {
        if left.len() != right.len() {
            return Err(TiltEqError::ChannelLengthMismatch);
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (out_l, out_r) = self.process_frame(f64::from(*l), f64::from(*r));
            *l = out_l as f32;
            *r = out_r as f32;
        }
        Ok(())
    }

    fn step_smoothing(&mut self) {
        let a = self.smooth_coeff;
        let dp = self.target.pivot_hz - self.cur_pivot_hz;
        let dt = self.target.tilt_db - self.cur_tilt_db;
        let dl = self.target.low_trim_db - self.cur_low_trim_db;
        let dh = self.target.high_trim_db - self.cur_high_trim_db;
        let changed =
            dp.abs() > 1.0e-9 || dt.abs() > 1.0e-9 || dl.abs() > 1.0e-9 || dh.abs() > 1.0e-9;
        if !changed {
            return;
        }
        if a >= 1.0 {
            self.snap_parameters();
            return;
        }
        self.cur_pivot_hz += dp * a;
        self.cur_tilt_db += dt * a;
        self.cur_low_trim_db += dl * a;
        self.cur_high_trim_db += dh * a;
        if (self.target.pivot_hz - self.cur_pivot_hz).abs() <= 1.0e-6 {
            self.cur_pivot_hz = self.target.pivot_hz;
        }
        if (self.target.tilt_db - self.cur_tilt_db).abs() <= 1.0e-6 {
            self.cur_tilt_db = self.target.tilt_db;
        }
        if (self.target.low_trim_db - self.cur_low_trim_db).abs() <= 1.0e-6 {
            self.cur_low_trim_db = self.target.low_trim_db;
        }
        if (self.target.high_trim_db - self.cur_high_trim_db).abs() <= 1.0e-6 {
            self.cur_high_trim_db = self.target.high_trim_db;
        }
        self.recompute_current_coeffs();
    }

    fn recompute_current_coeffs(&mut self) {
        let cfg = TiltEqConfig {
            pivot_hz: self.cur_pivot_hz,
            tilt_db: self.cur_tilt_db,
            low_trim_db: self.cur_low_trim_db,
            high_trim_db: self.cur_high_trim_db,
            order: self.target.order,
            smoothing_ms: self.target.smoothing_ms,
        };
        self.coeffs = compute_coeffs_unchecked(self.sample_rate_hz, &cfg);
    }
}

pub fn design_tilt_eq_coeffs(
    sample_rate_hz: f64,
    config: &TiltEqConfig,
) -> Result<BiquadCoeffs, TiltEqError> {
    config.validate(sample_rate_hz)?;
    Ok(compute_coeffs_unchecked(sample_rate_hz, config))
}

fn compute_coeffs_unchecked(sample_rate_hz: f64, config: &TiltEqConfig) -> BiquadCoeffs {
    let low_db = -config.tilt_db + config.low_trim_db;
    let high_db = config.tilt_db + config.high_trim_db;
    if low_db.abs() <= 1.0e-12 && high_db.abs() <= 1.0e-12 {
        return BiquadCoeffs::identity();
    }
    let g_l = db_to_lin(low_db);
    let g_h = db_to_lin(high_db);
    let r = sqrt_f64(g_h / g_l);
    let m = sqrt_f64(g_l * g_h);
    let k = tan_f64(PI * config.pivot_hz / sample_rate_hz);
    match config.order {
        TiltOrder::FirstOrder => {
            let num0 = m * (r + k);
            let num1 = m * (k - r);
            let den0 = 1.0 + k * r;
            let den1 = k * r - 1.0;
            let inv = 1.0 / den0;
            BiquadCoeffs {
                b0: num0 * inv,
                b1: num1 * inv,
                b2: 0.0,
                a1: den1 * inv,
                a2: 0.0,
            }
        }
        TiltOrder::SecondOrder => {
            let alpha = SQRT_2 * sqrt_f64(r);
            let k2 = k * k;
            let num0 = m * (r + alpha * k + k2);
            let num1 = m * (2.0 * k2 - 2.0 * r);
            let num2 = m * (r - alpha * k + k2);
            let den0 = 1.0 + alpha * k + r * k2;
            let den1 = 2.0 * r * k2 - 2.0;
            let den2 = 1.0 - alpha * k + r * k2;
            let inv = 1.0 / den0;
            BiquadCoeffs {
                b0: num0 * inv,
                b1: num1 * inv,
                b2: num2 * inv,
                a1: den1 * inv,
                a2: den2 * inv,
            }
        }
    }
}

fn validate_sample_rate(sample_rate_hz: f64) -> Result<(), TiltEqError> {
    if !sample_rate_hz.is_finite()
        || sample_rate_hz < MIN_SAMPLE_RATE_HZ
        || sample_rate_hz > MAX_SAMPLE_RATE_HZ
    {
        return Err(TiltEqError::InvalidSampleRate);
    }
    Ok(())
}

fn validate_pivot_hz(pivot_hz: f64, sample_rate_hz: f64) -> Result<(), TiltEqError> {
    let max_pivot = (sample_rate_hz * 0.45).min(MAX_PIVOT_HZ);
    if !pivot_hz.is_finite() || pivot_hz < MIN_PIVOT_HZ || pivot_hz > max_pivot {
        return Err(TiltEqError::InvalidPivotHz);
    }
    Ok(())
}

fn validate_tilt_db(tilt_db: f64) -> Result<(), TiltEqError> {
    if !tilt_db.is_finite() || !(MIN_TILT_DB..=MAX_TILT_DB).contains(&tilt_db) {
        return Err(TiltEqError::InvalidTiltDb);
    }
    Ok(())
}

fn validate_trim_db(trim_db: f64, err: TiltEqError) -> Result<(), TiltEqError> {
    if !trim_db.is_finite() || !(MIN_TRIM_DB..=MAX_TRIM_DB).contains(&trim_db) {
        return Err(err);
    }
    Ok(())
}

fn validate_smoothing_ms(smoothing_ms: f64) -> Result<(), TiltEqError> {
    if !smoothing_ms.is_finite() || !(MIN_SMOOTHING_MS..=MAX_SMOOTHING_MS).contains(&smoothing_ms) {
        return Err(TiltEqError::InvalidSmoothingMs);
    }
    Ok(())
}

fn compute_smoothing_coeff(smoothing_ms: f64, sample_rate_hz: f64) -> f64 {
    if smoothing_ms <= 0.0 {
        return 1.0;
    }
    let samples = smoothing_ms * 0.001 * sample_rate_hz;
    if samples <= 1.0 {
        return 1.0;
    }
    (1.0 - exp_f64(-1.0 / samples)).clamp(0.0, 1.0)
}

fn sanitize_input(x: f64, sanitized: &mut u64, flushed: &mut u64) -> f64 {
    if !x.is_finite() {
        *sanitized = sanitized.saturating_add(1);
        return 0.0;
    }
    if x.abs() < DENORMAL_THRESHOLD {
        if x != 0.0 {
            *flushed = flushed.saturating_add(1);
        }
        return 0.0;
    }
    x
}

fn sanitize_and_flush(x: f64, flushed: &mut u64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    if x.abs() < DENORMAL_THRESHOLD {
        if x != 0.0 {
            *flushed = flushed.saturating_add(1);
        }
        return 0.0;
    }
    x
}

fn db_to_lin(db: f64) -> f64 {
    exp_f64(db * (LN_10 * 0.05))
}

fn log10_f64(x: f64) -> f64 {
    ln_f64(x) / LN_10
}

fn sqrt_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return 0.0;
    }
    let mut g = if x >= 1.0 { x * 0.5 } else { 1.0 };
    let mut i = 0;
    while i < 16 {
        g = 0.5 * (g + x / g);
        i += 1;
    }
    g
}

fn exp_f64(x: f64) -> f64 {
    if x < -700.0 {
        return 0.0;
    }
    if x > 700.0 {
        return f64::INFINITY;
    }
    let k_f = x / LN_2;
    let k = if k_f >= 0.0 {
        (k_f + 0.5) as i32
    } else {
        (k_f - 0.5) as i32
    };
    let r = x - f64::from(k) * LN_2;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1;
    while n <= 16 {
        term *= r / f64::from(n);
        sum += term;
        n += 1;
    }
    scale_pow2(sum, k)
}

fn scale_pow2(mut val: f64, mut exp: i32) -> f64 {
    while exp > 0 {
        val *= 2.0;
        exp -= 1;
    }
    while exp < 0 {
        val *= 0.5;
        exp += 1;
    }
    val
}

fn ln_f64(mut x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return f64::NEG_INFINITY;
    }
    let mut k = 0_i32;
    while x >= 2.0 {
        x *= 0.5;
        k += 1;
    }
    while x < 0.5 {
        x *= 2.0;
        k -= 1;
    }
    let y = (x - 1.0) / (x + 1.0);
    let y2 = y * y;
    let mut term = y;
    let mut sum = y;
    let mut n = 3;
    while n <= 23 {
        term *= y2;
        sum += term / f64::from(n);
        n += 2;
    }
    2.0 * sum + f64::from(k) * LN_2
}

fn sin_cos_f64(angle: f64) -> (f64, f64) {
    let two_pi = 2.0 * PI;
    let turns = (angle / two_pi) as i64;
    let mut x = angle - (turns as f64) * two_pi;
    while x > PI {
        x -= two_pi;
    }
    while x < -PI {
        x += two_pi;
    }
    let mut sign_c = 1.0;
    if x > PI * 0.5 {
        x = PI - x;
        sign_c = -1.0;
    } else if x < -PI * 0.5 {
        x = -PI - x;
        sign_c = -1.0;
    }
    let x2 = x * x;
    let mut s_term = x;
    let mut s_sum = x;
    let mut c_term = 1.0;
    let mut c_sum = 1.0;
    let mut n = 1;
    while n <= 10 {
        let f1 = f64::from(2 * n);
        let f2 = f64::from(2 * n + 1);
        c_term *= -x2 / ((f1 - 1.0) * f1);
        c_sum += c_term;
        s_term *= -x2 / (f1 * f2);
        s_sum += s_term;
        n += 1;
    }
    (s_sum, sign_c * c_sum)
}

fn tan_f64(angle: f64) -> f64 {
    let (s, c) = sin_cos_f64(angle);
    if c.abs() <= 1.0e-12 {
        return 1.0e12;
    }
    s / c
}

#[cfg(test)]
mod tests;

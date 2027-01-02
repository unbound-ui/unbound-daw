#![cfg_attr(not(test), no_std)]

use core::fmt;

const PI: f64 = core::f64::consts::PI;
const TAU: f64 = core::f64::consts::TAU;
const LN2: f64 = core::f64::consts::LN_2;
const LN10: f64 = core::f64::consts::LN_10;
const MIN_SAMPLE_RATE: f64 = 8_000.0;
const MAX_SAMPLE_RATE: f64 = 384_000.0;
const MIN_PIVOT_HZ: f64 = 20.0;
const MAX_PIVOT_NYQUIST_RATIO: f64 = 0.45;
const MAX_TILT_DB: f64 = 18.0;
const MAX_TRIM_DB: f64 = 24.0;
const MIN_SLOPE: f64 = 0.25;
const MAX_SLOPE: f64 = 1.5;
const MIN_SMOOTH_MS: f64 = 0.1;
const MAX_SMOOTH_MS: f64 = 500.0;
const DENORMAL_FLOOR: f64 = 1.0e-24;
const EPS: f64 = 1.0e-12;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TiltEqError {
    InvalidSampleRate,
    InvalidPivotFreq,
    InvalidTiltGain,
    InvalidSlope,
    InvalidOutputTrim,
    InvalidSmoothingMs,
    BufferLengthMismatch,
}

impl fmt::Display for TiltEqError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let msg = match self {
            Self::InvalidSampleRate => "采样率无效，必须在 8000 Hz 到 384000 Hz 之间且为有限值",
            Self::InvalidPivotFreq => "支点频率无效，必须在 20 Hz 到 0.45 倍采样率之间且为有限值",
            Self::InvalidTiltGain => "倾斜增益无效，必须在 -18 dB 到 +18 dB 之间且为有限值",
            Self::InvalidSlope => "搁架斜率无效，必须在 0.25 到 1.5 之间且为有限值",
            Self::InvalidOutputTrim => "输出微调增益无效，必须在 -24 dB 到 +24 dB 之间且为有限值",
            Self::InvalidSmoothingMs => "平滑时间无效，必须在 0.1 ms 到 500 ms 之间且为有限值",
            Self::BufferLengthMismatch => "左右声道缓冲区长度不一致",
        };
        f.write_str(msg)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TiltEqParams {
    pub pivot_hz: f64,
    pub tilt_db: f64,
    pub slope: f64,
    pub output_trim_db: f64,
    pub smoothing_ms: f64,
    pub bypass: bool,
}

impl Default for TiltEqParams {
    fn default() -> Self {
        Self {
            pivot_hz: 1_000.0,
            tilt_db: 0.0,
            slope: 0.5,
            output_trim_db: 0.0,
            smoothing_ms: 15.0,
            bypass: false,
        }
    }
}

impl TiltEqParams {
    pub fn validate(&self, sample_rate_hz: f64) -> Result<(), TiltEqError> {
        validate_sample_rate(sample_rate_hz)?;
        let max_pivot = sample_rate_hz * MAX_PIVOT_NYQUIST_RATIO;
        if !self.pivot_hz.is_finite() || self.pivot_hz < MIN_PIVOT_HZ || self.pivot_hz > max_pivot {
            return Err(TiltEqError::InvalidPivotFreq);
        }
        if !self.tilt_db.is_finite() || self.tilt_db < -MAX_TILT_DB || self.tilt_db > MAX_TILT_DB {
            return Err(TiltEqError::InvalidTiltGain);
        }
        if !self.slope.is_finite() || self.slope < MIN_SLOPE || self.slope > MAX_SLOPE {
            return Err(TiltEqError::InvalidSlope);
        }
        if !self.output_trim_db.is_finite()
            || self.output_trim_db < -MAX_TRIM_DB
            || self.output_trim_db > MAX_TRIM_DB
        {
            return Err(TiltEqError::InvalidOutputTrim);
        }
        if !self.smoothing_ms.is_finite()
            || self.smoothing_ms < MIN_SMOOTH_MS
            || self.smoothing_ms > MAX_SMOOTH_MS
        {
            return Err(TiltEqError::InvalidSmoothingMs);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BiquadCoeffs {
    pub b0: f64,
    pub b1: f64,
    pub b2: f64,
    pub a1: f64,
    pub a2: f64,
}

impl Default for BiquadCoeffs {
    fn default() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
        }
    }
}

impl BiquadCoeffs {
    pub fn magnitude_sq_at(&self, freq_hz: f64, sample_rate_hz: f64) -> f64 {
        let omega = TAU * clamp_f64(freq_hz, 0.0, sample_rate_hz * 0.5) / sample_rate_hz;
        let c1 = cos_f64(omega);
        let s1 = sin_f64(omega);
        let c2 = c1 * c1 - s1 * s1;
        let s2 = 2.0 * s1 * c1;
        let num_re = self.b0 + self.b1 * c1 + self.b2 * c2;
        let num_im = -(self.b1 * s1 + self.b2 * s2);
        let den_re = 1.0 + self.a1 * c1 + self.a2 * c2;
        let den_im = -(self.a1 * s1 + self.a2 * s2);
        let num_sq = num_re * num_re + num_im * num_im;
        let den_sq = den_re * den_re + den_im * den_im;
        if den_sq <= EPS { 1.0 } else { num_sq / den_sq }
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct BiquadState {
    z1: f64,
    z2: f64,
}

impl BiquadState {
    #[inline]
    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    #[inline]
    fn tick(&mut self, input: f64, c: BiquadCoeffs) -> f64 {
        let x = sanitize(input);
        let y = c.b0 * x + self.z1;
        let next_z1 = c.b1 * x - c.a1 * y + self.z2;
        let next_z2 = c.b2 * x - c.a2 * y;
        self.z1 = flush_denormal(next_z1);
        self.z2 = flush_denormal(next_z2);
        flush_denormal(y)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TiltShelfPair {
    pub low: BiquadCoeffs,
    pub high: BiquadCoeffs,
}

impl Default for TiltShelfPair {
    fn default() -> Self {
        Self {
            low: BiquadCoeffs::default(),
            high: BiquadCoeffs::default(),
        }
    }
}

impl TiltShelfPair {
    pub fn design(sample_rate_hz: f64, pivot_hz: f64, tilt_db: f64, slope: f64) -> Self {
        let sr = clamp_f64(sample_rate_hz, MIN_SAMPLE_RATE, MAX_SAMPLE_RATE);
        let fc = clamp_f64(pivot_hz, MIN_PIVOT_HZ, sr * MAX_PIVOT_NYQUIST_RATIO);
        let g = clamp_f64(tilt_db, -MAX_TILT_DB, MAX_TILT_DB);
        let s = clamp_f64(slope, MIN_SLOPE, MAX_SLOPE);

        let a_low = pow10_f64((-0.5 * g) / 40.0);
        let a_high = 1.0 / a_low;

        let omega = TAU * fc / sr;
        let sn = sin_f64(omega);
        let cs = cos_f64(omega);

        let rad = (a_low + a_high) * (1.0 / s - 1.0) + 2.0;
        let alpha = 0.5 * sn * sqrt_f64(if rad < EPS { EPS } else { rad });

        let low = design_low_shelf(a_low, cs, alpha);
        let high = design_high_shelf(a_high, cs, alpha);
        Self { low, high }
    }

    pub fn magnitude_db_at(&self, freq_hz: f64, sample_rate_hz: f64) -> f64 {
        let low_sq = self.low.magnitude_sq_at(freq_hz, sample_rate_hz);
        let high_sq = self.high.magnitude_sq_at(freq_hz, sample_rate_hz);
        let total_sq = low_sq * high_sq;
        10.0 * log10_f64(if total_sq < EPS { EPS } else { total_sq })
    }

    pub fn pivot_gain_error_db(&self, pivot_hz: f64, sample_rate_hz: f64) -> f64 {
        self.magnitude_db_at(pivot_hz, sample_rate_hz)
    }
}

#[derive(Debug, Clone, Copy)]
struct OnePoleSmoother {
    current: f64,
    target: f64,
    alpha: f64,
}

impl OnePoleSmoother {
    fn new(initial: f64, sample_rate_hz: f64, smoothing_ms: f64) -> Self {
        let mut s = Self {
            current: initial,
            target: initial,
            alpha: 1.0,
        };
        s.set_time_ms(sample_rate_hz, smoothing_ms);
        s
    }

    fn set_time_ms(&mut self, sample_rate_hz: f64, smoothing_ms: f64) {
        let sr = clamp_f64(sample_rate_hz, MIN_SAMPLE_RATE, MAX_SAMPLE_RATE);
        let ms = clamp_f64(smoothing_ms, MIN_SMOOTH_MS, MAX_SMOOTH_MS);
        let tau_samples = (ms * 0.001) * sr;
        let coeff = 1.0 - exp_f64(-1.0 / if tau_samples < 1.0 { 1.0 } else { tau_samples });
        self.alpha = clamp_f64(coeff, 0.0, 1.0);
    }

    #[inline]
    fn set_target(&mut self, target: f64) {
        self.target = target;
    }

    #[inline]
    fn snap(&mut self, value: f64) {
        self.current = value;
        self.target = value;
    }

    #[inline]
    fn next(&mut self) -> (f64, bool) {
        let diff = self.target - self.current;
        if abs_f64(diff) <= 1.0e-9 {
            let changed = abs_f64(self.current - self.target) > 0.0;
            self.current = self.target;
            return (self.current, changed);
        }
        self.current += self.alpha * diff;
        (self.current, true)
    }

    #[inline]
    fn next_log_freq(&mut self) -> (f64, bool) {
        let target_ln = ln_f64(if self.target < MIN_PIVOT_HZ {
            MIN_PIVOT_HZ
        } else {
            self.target
        });
        let current_ln = ln_f64(if self.current < MIN_PIVOT_HZ {
            MIN_PIVOT_HZ
        } else {
            self.current
        });
        let diff = target_ln - current_ln;
        if abs_f64(diff) <= 1.0e-8 {
            let changed = abs_f64(self.current - self.target) > 0.0;
            self.current = self.target;
            return (self.current, changed);
        }
        self.current = exp_f64(current_ln + self.alpha * diff);
        (self.current, true)
    }
}

#[derive(Debug, Clone)]
pub struct BaxandallTiltEq {
    sample_rate_hz: f64,
    target_params: TiltEqParams,
    pivot_smoother: OnePoleSmoother,
    tilt_smoother: OnePoleSmoother,
    slope_smoother: OnePoleSmoother,
    trim_smoother: OnePoleSmoother,
    bypass_mix: OnePoleSmoother,
    coeffs: TiltShelfPair,
    trim_linear: f64,
    left_low: BiquadState,
    left_high: BiquadState,
    right_low: BiquadState,
    right_high: BiquadState,
}

impl BaxandallTiltEq {
    pub fn new(sample_rate_hz: f64, params: TiltEqParams) -> Result<Self, TiltEqError> {
        params.validate(sample_rate_hz)?;
        let coeffs = TiltShelfPair::design(
            sample_rate_hz,
            params.pivot_hz,
            params.tilt_db,
            params.slope,
        );
        let wet_target = if params.bypass { 0.0 } else { 1.0 };
        Ok(Self {
            sample_rate_hz,
            target_params: params,
            pivot_smoother: OnePoleSmoother::new(
                params.pivot_hz,
                sample_rate_hz,
                params.smoothing_ms,
            ),
            tilt_smoother: OnePoleSmoother::new(
                params.tilt_db,
                sample_rate_hz,
                params.smoothing_ms,
            ),
            slope_smoother: OnePoleSmoother::new(params.slope, sample_rate_hz, params.smoothing_ms),
            trim_smoother: OnePoleSmoother::new(
                params.output_trim_db,
                sample_rate_hz,
                params.smoothing_ms,
            ),
            bypass_mix: OnePoleSmoother::new(wet_target, sample_rate_hz, params.smoothing_ms),
            coeffs,
            trim_linear: db_to_lin(params.output_trim_db),
            left_low: BiquadState::default(),
            left_high: BiquadState::default(),
            right_low: BiquadState::default(),
            right_high: BiquadState::default(),
        })
    }

    pub fn sample_rate_hz(&self) -> f64 {
        self.sample_rate_hz
    }

    pub fn params(&self) -> TiltEqParams {
        self.target_params
    }

    pub fn current_pivot_hz(&self) -> f64 {
        self.pivot_smoother.current
    }

    pub fn current_tilt_db(&self) -> f64 {
        self.tilt_smoother.current
    }

    pub fn current_slope(&self) -> f64 {
        self.slope_smoother.current
    }

    pub fn current_output_trim_db(&self) -> f64 {
        self.trim_smoother.current
    }

    pub fn active_coeffs(&self) -> TiltShelfPair {
        self.coeffs
    }

    pub fn set_params(&mut self, params: TiltEqParams) -> Result<(), TiltEqError> {
        params.validate(self.sample_rate_hz)?;
        self.target_params = params;
        self.pivot_smoother
            .set_time_ms(self.sample_rate_hz, params.smoothing_ms);
        self.tilt_smoother
            .set_time_ms(self.sample_rate_hz, params.smoothing_ms);
        self.slope_smoother
            .set_time_ms(self.sample_rate_hz, params.smoothing_ms);
        self.trim_smoother
            .set_time_ms(self.sample_rate_hz, params.smoothing_ms);
        self.bypass_mix
            .set_time_ms(self.sample_rate_hz, params.smoothing_ms);
        self.pivot_smoother.set_target(params.pivot_hz);
        self.tilt_smoother.set_target(params.tilt_db);
        self.slope_smoother.set_target(params.slope);
        self.trim_smoother.set_target(params.output_trim_db);
        self.bypass_mix
            .set_target(if params.bypass { 0.0 } else { 1.0 });
        Ok(())
    }

    pub fn set_sample_rate(&mut self, sample_rate_hz: f64) -> Result<(), TiltEqError> {
        self.target_params.validate(sample_rate_hz)?;
        self.sample_rate_hz = sample_rate_hz;
        self.pivot_smoother
            .set_time_ms(sample_rate_hz, self.target_params.smoothing_ms);
        self.tilt_smoother
            .set_time_ms(sample_rate_hz, self.target_params.smoothing_ms);
        self.slope_smoother
            .set_time_ms(sample_rate_hz, self.target_params.smoothing_ms);
        self.trim_smoother
            .set_time_ms(sample_rate_hz, self.target_params.smoothing_ms);
        self.bypass_mix
            .set_time_ms(sample_rate_hz, self.target_params.smoothing_ms);
        self.coeffs = TiltShelfPair::design(
            self.sample_rate_hz,
            self.pivot_smoother.current,
            self.tilt_smoother.current,
            self.slope_smoother.current,
        );
        self.reset();
        Ok(())
    }

    pub fn snap_parameters(&mut self) {
        self.pivot_smoother.snap(self.target_params.pivot_hz);
        self.tilt_smoother.snap(self.target_params.tilt_db);
        self.slope_smoother.snap(self.target_params.slope);
        self.trim_smoother.snap(self.target_params.output_trim_db);
        self.bypass_mix
            .snap(if self.target_params.bypass { 0.0 } else { 1.0 });
        self.trim_linear = db_to_lin(self.target_params.output_trim_db);
        self.coeffs = TiltShelfPair::design(
            self.sample_rate_hz,
            self.target_params.pivot_hz,
            self.target_params.tilt_db,
            self.target_params.slope,
        );
    }

    pub fn reset(&mut self) {
        self.left_low.reset();
        self.left_high.reset();
        self.right_low.reset();
        self.right_high.reset();
    }

    pub fn magnitude_db_at(&self, freq_hz: f64) -> f64 {
        let wet = self.bypass_mix.current;
        if wet <= 0.0 {
            return 0.0;
        }
        self.coeffs.magnitude_db_at(freq_hz, self.sample_rate_hz) + self.trim_smoother.current
    }

    #[inline]
    fn advance_smoothers(&mut self) -> f64 {
        let (pivot, p_changed) = self.pivot_smoother.next_log_freq();
        let (tilt, t_changed) = self.tilt_smoother.next();
        let (slope, s_changed) = self.slope_smoother.next();
        let (trim_db, trim_changed) = self.trim_smoother.next();
        let (wet, _) = self.bypass_mix.next();

        if p_changed || t_changed || s_changed {
            self.coeffs = TiltShelfPair::design(self.sample_rate_hz, pivot, tilt, slope);
        }
        if trim_changed {
            self.trim_linear = db_to_lin(trim_db);
        }
        wet
    }

    #[inline]
    pub fn process_mono(&mut self, input: f32) -> f32 {
        let wet = self.advance_smoothers();
        let dry = sanitize(input as f64);
        let stage1 = self.left_low.tick(dry, self.coeffs.low);
        let stage2 = self.left_high.tick(stage1, self.coeffs.high) * self.trim_linear;
        let out = dry + (stage2 - dry) * wet;
        sanitize(out) as f32
    }

    #[inline]
    pub fn process_stereo(&mut self, left: f32, right: f32) -> (f32, f32) {
        let wet = self.advance_smoothers();
        let dry_l = sanitize(left as f64);
        let dry_r = sanitize(right as f64);
        let l1 = self.left_low.tick(dry_l, self.coeffs.low);
        let l2 = self.left_high.tick(l1, self.coeffs.high) * self.trim_linear;
        let r1 = self.right_low.tick(dry_r, self.coeffs.low);
        let r2 = self.right_high.tick(r1, self.coeffs.high) * self.trim_linear;
        let out_l = dry_l + (l2 - dry_l) * wet;
        let out_r = dry_r + (r2 - dry_r) * wet;
        (sanitize(out_l) as f32, sanitize(out_r) as f32)
    }

    pub fn process_block_mono(&mut self, buffer: &mut [f32]) {
        for sample in buffer.iter_mut() {
            *sample = self.process_mono(*sample);
        }
    }

    pub fn process_block_stereo(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), TiltEqError> {
        if left.len() != right.len() {
            return Err(TiltEqError::BufferLengthMismatch);
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (out_l, out_r) = self.process_stereo(*l, *r);
            *l = out_l;
            *r = out_r;
        }
        Ok(())
    }
}

fn validate_sample_rate(sample_rate_hz: f64) -> Result<(), TiltEqError> {
    if !sample_rate_hz.is_finite()
        || sample_rate_hz < MIN_SAMPLE_RATE
        || sample_rate_hz > MAX_SAMPLE_RATE
    {
        return Err(TiltEqError::InvalidSampleRate);
    }
    Ok(())
}

fn design_low_shelf(a: f64, cs: f64, alpha: f64) -> BiquadCoeffs {
    let sq = 2.0 * sqrt_f64(a) * alpha;
    let ap1 = a + 1.0;
    let am1 = a - 1.0;
    let b0 = a * (ap1 - am1 * cs + sq);
    let b1 = 2.0 * a * (am1 - ap1 * cs);
    let b2 = a * (ap1 - am1 * cs - sq);
    let a0 = ap1 + am1 * cs + sq;
    let a1 = -2.0 * (am1 + ap1 * cs);
    let a2 = ap1 + am1 * cs - sq;
    normalize_biquad(b0, b1, b2, a0, a1, a2)
}

fn design_high_shelf(a: f64, cs: f64, alpha: f64) -> BiquadCoeffs {
    let sq = 2.0 * sqrt_f64(a) * alpha;
    let ap1 = a + 1.0;
    let am1 = a - 1.0;
    let b0 = a * (ap1 + am1 * cs + sq);
    let b1 = -2.0 * a * (am1 + ap1 * cs);
    let b2 = a * (ap1 + am1 * cs - sq);
    let a0 = ap1 - am1 * cs + sq;
    let a1 = 2.0 * (am1 - ap1 * cs);
    let a2 = ap1 - am1 * cs - sq;
    normalize_biquad(b0, b1, b2, a0, a1, a2)
}

fn normalize_biquad(b0: f64, b1: f64, b2: f64, a0: f64, a1: f64, a2: f64) -> BiquadCoeffs {
    if abs_f64(a0) <= EPS || !a0.is_finite() {
        return BiquadCoeffs::default();
    }
    let inv = 1.0 / a0;
    BiquadCoeffs {
        b0: b0 * inv,
        b1: b1 * inv,
        b2: b2 * inv,
        a1: a1 * inv,
        a2: a2 * inv,
    }
}

#[inline]
pub fn db_to_lin(db: f64) -> f64 {
    pow10_f64(clamp_f64(db, -120.0, 48.0) / 20.0)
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
fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

#[inline]
fn sanitize(x: f64) -> f64 {
    if x.is_finite() { x } else { 0.0 }
}

#[inline]
fn flush_denormal(x: f64) -> f64 {
    if !x.is_finite() || abs_f64(x) < DENORMAL_FLOOR {
        0.0
    } else {
        x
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
    let mut i = 0;
    while i < 16 {
        let next = 0.5 * (y + x / y);
        if abs_f64(next - y) <= 1.0e-15 * y {
            return next;
        }
        y = next;
        i += 1;
    }
    y
}

fn sin_cos_reduced(x: f64) -> (f64, f64) {
    let mut r = x - (x / TAU) as i64 as f64 * TAU;
    if r > PI {
        r -= TAU;
    } else if r < -PI {
        r += TAU;
    }
    let mut sign_s = 1.0;
    let mut sign_c = 1.0;
    if r > PI * 0.5 {
        r = PI - r;
        sign_c = -1.0;
    } else if r < -PI * 0.5 {
        r = -PI - r;
        sign_c = -1.0;
    }
    if r < 0.0 {
        r = -r;
        sign_s = -1.0;
    }
    let x2 = r * r;
    let s = r
        * (1.0
            - x2 / 6.0
                * (1.0 - x2 / 20.0 * (1.0 - x2 / 42.0 * (1.0 - x2 / 72.0 * (1.0 - x2 / 110.0)))));
    let c = 1.0
        - x2 / 2.0 * (1.0 - x2 / 12.0 * (1.0 - x2 / 30.0 * (1.0 - x2 / 56.0 * (1.0 - x2 / 90.0))));
    (sign_s * s, sign_c * c)
}

fn sin_f64(x: f64) -> f64 {
    sin_cos_reduced(x).0
}

fn cos_f64(x: f64) -> f64 {
    sin_cos_reduced(x).1
}

fn exp_f64(x: f64) -> f64 {
    if x <= -700.0 {
        return 0.0;
    }
    if x >= 700.0 {
        return f64::MAX;
    }
    let scaled = x / LN2;
    let k = if scaled >= 0.0 {
        (scaled + 0.5) as i64
    } else {
        (scaled - 0.5) as i64
    };
    let r = x - (k as f64) * LN2;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1;
    while n <= 16 {
        term *= r / (n as f64);
        sum += term;
        if abs_f64(term) < 1.0e-16 {
            break;
        }
        n += 1;
    }
    ldexp_f64(sum, k as i32)
}

fn ldexp_f64(x: f64, exp: i32) -> f64 {
    let mut val = x;
    let mut e = exp;
    while e > 0 {
        val *= 2.0;
        e -= 1;
    }
    while e < 0 {
        val *= 0.5;
        e += 1;
    }
    val
}

fn ln_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return -700.0;
    }
    let mut m = x;
    let mut k = 0i32;
    while m >= 2.0 {
        m *= 0.5;
        k += 1;
    }
    while m < 0.5 {
        m *= 2.0;
        k -= 1;
    }
    let t = (m - 1.0) / (m + 1.0);
    let t2 = t * t;
    let mut pow = t;
    let mut sum = 0.0;
    let mut n = 1;
    while n <= 25 {
        let term = pow / (n as f64);
        sum += term;
        if abs_f64(term) < 1.0e-16 {
            break;
        }
        pow *= t2;
        n += 2;
    }
    2.0 * sum + (k as f64) * LN2
}

fn pow10_f64(x: f64) -> f64 {
    exp_f64(x * LN10)
}

fn log10_f64(x: f64) -> f64 {
    ln_f64(x) / LN10
}

#[cfg(test)]
mod tests;

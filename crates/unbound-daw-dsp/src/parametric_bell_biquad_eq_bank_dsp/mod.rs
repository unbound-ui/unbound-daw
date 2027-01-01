#![cfg_attr(not(test), no_std)]

use core::fmt;

#[cfg(test)]
mod tests;

const BAND_COUNT: usize = 8;
const PI: f64 = core::f64::consts::PI;
const TAU: f64 = core::f64::consts::TAU;
const FRAC_PI_2: f64 = core::f64::consts::FRAC_PI_2;
const FRAC_PI_4: f64 = core::f64::consts::FRAC_PI_4;
const LN_2: f64 = core::f64::consts::LN_2;
const LN_10: f64 = core::f64::consts::LN_10;
const SQRT_2: f64 = core::f64::consts::SQRT_2;
const INV_SQRT_2: f64 = core::f64::consts::FRAC_1_SQRT_2;

const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_FREQ_HZ: f64 = 10.0;
const NYQUIST_SAFETY_RATIO: f64 = 0.495;
const MIN_Q: f64 = 0.1;
const MAX_Q: f64 = 24.0;
const MIN_GAIN_DB: f64 = -24.0;
const MAX_GAIN_DB: f64 = 24.0;
const MIN_SMOOTH_MS: f64 = 0.0;
const MAX_SMOOTH_MS: f64 = 500.0;
const DEFAULT_SMOOTH_MS: f64 = 15.0;
const STABILITY_MARGIN: f64 = 1.0e-6;
const DENORMAL_EPS: f64 = 1.0e-25;
const COEFF_SNAP_EPS: f64 = 1.0e-9;

fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

fn clamp_f64(x: f64, lo: f64, hi: f64) -> f64 {
    if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

fn flush_denormal(x: f64) -> f64 {
    if abs_f64(x) < DENORMAL_EPS { 0.0 } else { x }
}

fn sqrt_f64(x: f64) -> f64 {
    if x <= 0.0 {
        return 0.0;
    }
    if !x.is_finite() {
        return f64::NAN;
    }
    let mut scaled = x;
    let mut factor = 1.0;
    while scaled >= 4.0 {
        scaled *= 0.25;
        factor *= 2.0;
    }
    while scaled < 0.25 {
        scaled *= 4.0;
        factor *= 0.5;
    }
    let mut g = 0.5 * (scaled + 1.0);
    let mut i = 0;
    while i < 8 {
        g = 0.5 * (g + scaled / g);
        i += 1;
    }
    g * factor
}

fn sin_poly(x: f64) -> f64 {
    let x2 = x * x;
    x * (1.0
        + x2 * (-1.0 / 6.0
            + x2 * (1.0 / 120.0
                + x2 * (-1.0 / 5040.0 + x2 * (1.0 / 362_880.0 - x2 / 39_916_800.0)))))
}

fn cos_poly(x: f64) -> f64 {
    let x2 = x * x;
    1.0 + x2
        * (-0.5
            + x2 * (1.0 / 24.0
                + x2 * (-1.0 / 720.0
                    + x2 * (1.0 / 40_320.0 + x2 * (-1.0 / 3_628_800.0 + x2 / 479_001_600.0)))))
}

fn sin_cos_f64(x: f64) -> (f64, f64) {
    if !x.is_finite() {
        return (0.0, 1.0);
    }
    let mut r = x % TAU;
    if r > PI {
        r -= TAU;
    } else if r < -PI {
        r += TAU;
    }
    let neg_sin = r < 0.0;
    let ar = abs_f64(r);
    let (s_raw, c_raw) = if ar <= FRAC_PI_4 {
        (sin_poly(ar), cos_poly(ar))
    } else if ar <= FRAC_PI_2 {
        let u = FRAC_PI_2 - ar;
        (cos_poly(u), sin_poly(u))
    } else if ar <= 3.0 * FRAC_PI_4 {
        let u = ar - FRAC_PI_2;
        (cos_poly(u), -sin_poly(u))
    } else {
        let u = PI - ar;
        (sin_poly(u), -cos_poly(u))
    };
    let s = if neg_sin { -s_raw } else { s_raw };
    (s, c_raw)
}

fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    let xc = clamp_f64(x, -700.0, 700.0);
    let k_f = (xc / LN_2) + if xc >= 0.0 { 0.5 } else { -0.5 };
    let k = k_f as i32;
    let r = xc - (k as f64) * LN_2;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1;
    while n <= 16 {
        term *= r / (n as f64);
        sum += term;
        n += 1;
    }
    let mut pow2 = 1.0;
    if k > 0 {
        let mut i = 0;
        while i < k {
            pow2 *= 2.0;
            i += 1;
        }
    } else if k < 0 {
        let mut i = 0;
        let limit = -k;
        while i < limit {
            pow2 *= 0.5;
            i += 1;
        }
    }
    sum * pow2
}

fn ln_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return -27.631_021_115_928_547;
    }
    let mut m = x;
    let mut k: i32 = 0;
    while m >= SQRT_2 {
        m *= 0.5;
        k += 1;
    }
    while m < INV_SQRT_2 {
        m *= 2.0;
        k -= 1;
    }
    let t = (m - 1.0) / (m + 1.0);
    let t2 = t * t;
    let mut power = t;
    let mut sum = 0.0;
    let mut n = 1;
    while n <= 19 {
        sum += power / (n as f64);
        power *= t2;
        n += 2;
    }
    2.0 * sum + (k as f64) * LN_2
}

fn pow10_f64(x: f64) -> f64 {
    exp_f64(x * LN_10)
}

fn log10_f64(x: f64) -> f64 {
    ln_f64(x) / LN_10
}

fn db_to_lin(db: f64) -> f64 {
    pow10_f64(db * 0.05)
}

fn lin_to_db(lin: f64) -> f64 {
    let safe = if lin < 1.0e-12 { 1.0e-12 } else { lin };
    20.0 * log10_f64(safe)
}

fn atan_unit(x: f64) -> f64 {
    if x > 1.0 {
        return FRAC_PI_2 - atan_unit(1.0 / x);
    }
    if x < -1.0 {
        return -FRAC_PI_2 - atan_unit(1.0 / x);
    }
    if x > 0.414_213_562_373_095_1 {
        let u = (x - 1.0) / (x + 1.0);
        return FRAC_PI_4 + atan_series(u);
    }
    if x < -0.414_213_562_373_095_1 {
        let u = (x + 1.0) / (1.0 - x);
        return -FRAC_PI_4 + atan_series(u);
    }
    atan_series(x)
}

fn atan_series(x: f64) -> f64 {
    let x2 = x * x;
    let mut power = x;
    let mut sum = 0.0;
    let mut n = 1;
    let mut sign = 1.0;
    while n <= 17 {
        sum += sign * power / (n as f64);
        power *= x2;
        sign = -sign;
        n += 2;
    }
    sum
}

fn atan2_f64(y: f64, x: f64) -> f64 {
    if x > 0.0 {
        atan_unit(y / x)
    } else if x < 0.0 {
        if y >= 0.0 {
            atan_unit(y / x) + PI
        } else {
            atan_unit(y / x) - PI
        }
    } else if y > 0.0 {
        FRAC_PI_2
    } else if y < 0.0 {
        -FRAC_PI_2
    } else {
        0.0
    }
}

fn wrap_phase(phase: f64) -> f64 {
    let mut p = phase % TAU;
    if p > PI {
        p -= TAU;
    } else if p < -PI {
        p += TAU;
    }
    p
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EqBankError {
    InvalidSampleRate,
    InvalidBandIndex,
    InvalidFrequency,
    InvalidQ,
    InvalidGainDb,
    InvalidSmoothingMs,
    UnstableCoefficients,
}

impl EqBankError {
    pub fn message(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效，必须在 8000 Hz 至 384000 Hz 之间。",
            Self::InvalidBandIndex => "频段索引越界，有效范围为 0 至 7。",
            Self::InvalidFrequency => "中心或截止频率无效，必须为有限正数。",
            Self::InvalidQ => "Q 值无效，必须在 0.1 至 24.0 之间。",
            Self::InvalidGainDb => "增益无效，必须在 -24.0 dB 至 24.0 dB 之间。",
            Self::InvalidSmoothingMs => "平滑时间无效，必须在 0.0 ms 至 500.0 ms 之间。",
            Self::UnstableCoefficients => "双二阶滤波器系数超出单位圆稳定域。",
        }
    }
}

impl fmt::Display for EqBankError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilterKind {
    LowCut,
    LowShelf,
    Bell,
    HighShelf,
    HighCut,
    Notch,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BandParams {
    pub kind: FilterKind,
    pub freq_hz: f64,
    pub q: f64,
    pub gain_db: f64,
    pub enabled: bool,
    pub bypassed: bool,
    pub proportional_q: bool,
}

impl BandParams {
    pub fn new(kind: FilterKind, freq_hz: f64, q: f64, gain_db: f64) -> Self {
        Self {
            kind,
            freq_hz,
            q,
            gain_db,
            enabled: true,
            bypassed: false,
            proportional_q: true,
        }
    }

    pub fn default_for_band(index: usize) -> Self {
        match index {
            0 => Self {
                kind: FilterKind::LowCut,
                freq_hz: 30.0,
                q: INV_SQRT_2,
                gain_db: 0.0,
                enabled: false,
                bypassed: false,
                proportional_q: false,
            },
            1 => Self::new(FilterKind::LowShelf, 100.0, INV_SQRT_2, 0.0),
            2 => Self::new(FilterKind::Bell, 250.0, 1.0, 0.0),
            3 => Self::new(FilterKind::Bell, 630.0, 1.0, 0.0),
            4 => Self::new(FilterKind::Bell, 1_600.0, 1.0, 0.0),
            5 => Self::new(FilterKind::Bell, 4_000.0, 1.0, 0.0),
            6 => Self::new(FilterKind::HighShelf, 10_000.0, INV_SQRT_2, 0.0),
            _ => Self {
                kind: FilterKind::HighCut,
                freq_hz: 18_000.0,
                q: INV_SQRT_2,
                gain_db: 0.0,
                enabled: false,
                bypassed: false,
                proportional_q: false,
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FreqResponse {
    pub magnitude_linear: f64,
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
        let max_a2 = 1.0 - STABILITY_MARGIN;
        abs_f64(self.a2) < max_a2
            && (1.0 + self.a1 + self.a2) > STABILITY_MARGIN
            && (1.0 - self.a1 + self.a2) > STABILITY_MARGIN
    }

    pub fn max_pole_radius(&self) -> f64 {
        if !self.is_finite() {
            return f64::INFINITY;
        }
        let disc = self.a1 * self.a1 - 4.0 * self.a2;
        if disc <= 0.0 {
            if self.a2 <= 0.0 {
                0.0
            } else {
                sqrt_f64(self.a2)
            }
        } else {
            let s = sqrt_f64(disc);
            let r1 = abs_f64(0.5 * (-self.a1 + s));
            let r2 = abs_f64(0.5 * (-self.a1 - s));
            if r1 > r2 { r1 } else { r2 }
        }
    }

    pub fn clamp_stable(&self) -> Self {
        if !self.is_finite() {
            return Self::identity();
        }
        let a2_limit = 1.0 - 2.0 * STABILITY_MARGIN;
        let a2 = clamp_f64(self.a2, -a2_limit, a2_limit);
        let a1_limit = (1.0 + a2 - 2.0 * STABILITY_MARGIN).max(0.0);
        let a1 = clamp_f64(self.a1, -a1_limit, a1_limit);
        Self {
            b0: self.b0,
            b1: self.b1,
            b2: self.b2,
            a1,
            a2,
        }
    }

    pub fn eval_response(&self, freq_hz: f64, sample_rate_hz: f64) -> FreqResponse {
        let safe_sr = clamp_f64(sample_rate_hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ);
        let safe_f = clamp_f64(freq_hz, 0.0, safe_sr * 0.5);
        let w = TAU * safe_f / safe_sr;
        let (s1, c1) = sin_cos_f64(w);
        let (s2, c2) = sin_cos_f64(2.0 * w);

        let num_re = self.b0 + self.b1 * c1 + self.b2 * c2;
        let num_im = -(self.b1 * s1 + self.b2 * s2);
        let den_re = 1.0 + self.a1 * c1 + self.a2 * c2;
        let den_im = -(self.a1 * s1 + self.a2 * s2);

        let den_sq = den_re * den_re + den_im * den_im;
        let safe_den_sq = if den_sq < 1.0e-24 { 1.0e-24 } else { den_sq };
        let h_re = (num_re * den_re + num_im * den_im) / safe_den_sq;
        let h_im = (num_im * den_re - num_re * den_im) / safe_den_sq;

        let mag = sqrt_f64(h_re * h_re + h_im * h_im);
        let phase = atan2_f64(h_im, h_re);
        FreqResponse {
            magnitude_linear: mag,
            magnitude_db: lin_to_db(mag),
            phase_rad: phase,
        }
    }

    fn max_diff(&self, other: &Self) -> f64 {
        let d0 = abs_f64(self.b0 - other.b0);
        let d1 = abs_f64(self.b1 - other.b1);
        let d2 = abs_f64(self.b2 - other.b2);
        let d3 = abs_f64(self.a1 - other.a1);
        let d4 = abs_f64(self.a2 - other.a2);
        let m01 = if d0 > d1 { d0 } else { d1 };
        let m23 = if d2 > d3 { d2 } else { d3 };
        let m = if m01 > m23 { m01 } else { m23 };
        if m > d4 { m } else { d4 }
    }

    fn lerp_step(&mut self, target: &Self, alpha: f64) -> bool {
        self.b0 += alpha * (target.b0 - self.b0);
        self.b1 += alpha * (target.b1 - self.b1);
        self.b2 += alpha * (target.b2 - self.b2);
        self.a1 += alpha * (target.a1 - self.a1);
        self.a2 += alpha * (target.a2 - self.a2);
        if self.max_diff(target) <= COEFF_SNAP_EPS {
            *self = *target;
            return false;
        }
        true
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct BiquadState {
    z1: f64,
    z2: f64,
}

impl BiquadState {
    fn zero() -> Self {
        Self { z1: 0.0, z2: 0.0 }
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    fn process(&mut self, input: f64, coeffs: &BiquadCoeffs) -> (f64, bool) {
        if !input.is_finite() {
            self.reset();
            return (0.0, true);
        }
        let y = coeffs.b0 * input + self.z1;
        let next_z1 = coeffs.b1 * input - coeffs.a1 * y + self.z2;
        let next_z2 = coeffs.b2 * input - coeffs.a2 * y;
        if !y.is_finite() || !next_z1.is_finite() || !next_z2.is_finite() {
            self.reset();
            return (0.0, true);
        }
        self.z1 = flush_denormal(next_z1);
        self.z2 = flush_denormal(next_z2);
        (flush_denormal(y), false)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BandTelemetry {
    pub active_coeffs: BiquadCoeffs,
    pub effective_q: f64,
    pub clamped_freq_hz: f64,
    pub max_pole_radius: f64,
    pub stabilized_count: u64,
    pub smoothing_remaining: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EqBankStats {
    pub processed_samples: u64,
    pub stabilized_updates: u64,
    pub non_finite_resets: u64,
    pub active_band_count: usize,
}

#[derive(Debug, Clone, Copy)]
struct EqBand {
    params: BandParams,
    active_coeffs: BiquadCoeffs,
    target_coeffs: BiquadCoeffs,
    left_state: BiquadState,
    right_state: BiquadState,
    effective_q: f64,
    clamped_freq_hz: f64,
    stabilized_count: u64,
    smoothing: bool,
}

impl EqBand {
    fn new(params: BandParams, sample_rate_hz: f64) -> Self {
        let mut band = Self {
            params,
            active_coeffs: BiquadCoeffs::identity(),
            target_coeffs: BiquadCoeffs::identity(),
            left_state: BiquadState::zero(),
            right_state: BiquadState::zero(),
            effective_q: params.q,
            clamped_freq_hz: params.freq_hz,
            stabilized_count: 0,
            smoothing: false,
        };
        let _ = band.update_target(sample_rate_hz, true);
        band
    }

    fn is_active(&self) -> bool {
        self.params.enabled && !self.params.bypassed
    }

    fn update_target(&mut self, sample_rate_hz: f64, snap: bool) -> bool {
        let (coeffs, eff_q, clamped_f, stabilized) = if self.is_active() {
            design_rbj_coeffs(&self.params, sample_rate_hz)
        } else {
            let clamped_f = compute_nyquist_safe_freq(self.params.freq_hz, sample_rate_hz);
            (BiquadCoeffs::identity(), self.params.q, clamped_f, false)
        };
        self.target_coeffs = coeffs;
        self.effective_q = eff_q;
        self.clamped_freq_hz = clamped_f;
        if stabilized {
            self.stabilized_count += 1;
        }
        if snap {
            self.active_coeffs = coeffs;
            self.smoothing = false;
        } else {
            self.smoothing = self.active_coeffs.max_diff(&self.target_coeffs) > COEFF_SNAP_EPS;
        }
        stabilized
    }

    fn advance_smoothing(&mut self, alpha: f64) -> bool {
        if !self.smoothing {
            return false;
        }
        self.smoothing = self.active_coeffs.lerp_step(&self.target_coeffs, alpha);
        if !self.active_coeffs.is_stable() {
            self.active_coeffs = self.active_coeffs.clamp_stable();
            self.stabilized_count += 1;
            return true;
        }
        false
    }

    fn reset_states(&mut self) {
        self.left_state.reset();
        self.right_state.reset();
    }
}

fn validate_sample_rate(sample_rate_hz: f64) -> Result<f64, EqBankError> {
    if !sample_rate_hz.is_finite()
        || sample_rate_hz < MIN_SAMPLE_RATE_HZ
        || sample_rate_hz > MAX_SAMPLE_RATE_HZ
    {
        return Err(EqBankError::InvalidSampleRate);
    }
    Ok(sample_rate_hz)
}

fn validate_band_index(index: usize) -> Result<usize, EqBankError> {
    if index >= BAND_COUNT {
        return Err(EqBankError::InvalidBandIndex);
    }
    Ok(index)
}

fn validate_params(params: &BandParams) -> Result<(), EqBankError> {
    if !params.freq_hz.is_finite() || params.freq_hz <= 0.0 {
        return Err(EqBankError::InvalidFrequency);
    }
    if !params.q.is_finite() || params.q < MIN_Q || params.q > MAX_Q {
        return Err(EqBankError::InvalidQ);
    }
    if !params.gain_db.is_finite() || params.gain_db < MIN_GAIN_DB || params.gain_db > MAX_GAIN_DB {
        return Err(EqBankError::InvalidGainDb);
    }
    Ok(())
}

fn compute_nyquist_safe_freq(freq_hz: f64, sample_rate_hz: f64) -> f64 {
    let max_freq = sample_rate_hz * NYQUIST_SAFETY_RATIO;
    clamp_f64(freq_hz, MIN_FREQ_HZ, max_freq)
}

fn compensate_q(
    kind: FilterKind,
    q: f64,
    gain_db: f64,
    clamped_freq_hz: f64,
    sample_rate_hz: f64,
    proportional_q: bool,
) -> f64 {
    let mut eff_q = q;
    if proportional_q && kind == FilterKind::Bell {
        let gain_ratio = abs_f64(gain_db) / MAX_GAIN_DB;
        eff_q *= 1.0 + 0.35 * gain_ratio;
    }
    let norm_freq = clamped_freq_hz / sample_rate_hz;
    if norm_freq > 0.25 {
        let excess = (norm_freq - 0.25) / (NYQUIST_SAFETY_RATIO - 0.25);
        let damping = 1.0 - 0.35 * clamp_f64(excess, 0.0, 1.0);
        eff_q *= damping;
    }
    clamp_f64(eff_q, MIN_Q, MAX_Q)
}

fn design_rbj_coeffs(params: &BandParams, sample_rate_hz: f64) -> (BiquadCoeffs, f64, f64, bool) {
    let clamped_f = compute_nyquist_safe_freq(params.freq_hz, sample_rate_hz);
    let eff_q = compensate_q(
        params.kind,
        params.q,
        params.gain_db,
        clamped_f,
        sample_rate_hz,
        params.proportional_q,
    );
    let w0 = TAU * clamped_f / sample_rate_hz;
    let (sin_w0, cos_w0) = sin_cos_f64(w0);
    let alpha = sin_w0 / (2.0 * eff_q);

    let (b0, b1, b2, a0, a1, a2) = match params.kind {
        FilterKind::LowCut => {
            let hp = 0.5 * (1.0 + cos_w0);
            (
                hp,
                -(1.0 + cos_w0),
                hp,
                1.0 + alpha,
                -2.0 * cos_w0,
                1.0 - alpha,
            )
        }
        FilterKind::HighCut => {
            let lp = 0.5 * (1.0 - cos_w0);
            (
                lp,
                1.0 - cos_w0,
                lp,
                1.0 + alpha,
                -2.0 * cos_w0,
                1.0 - alpha,
            )
        }
        FilterKind::Notch => (
            1.0,
            -2.0 * cos_w0,
            1.0,
            1.0 + alpha,
            -2.0 * cos_w0,
            1.0 - alpha,
        ),
        FilterKind::Bell => {
            let a = pow10_f64(params.gain_db / 40.0);
            (
                1.0 + alpha * a,
                -2.0 * cos_w0,
                1.0 - alpha * a,
                1.0 + alpha / a,
                -2.0 * cos_w0,
                1.0 - alpha / a,
            )
        }
        FilterKind::LowShelf => {
            let a = pow10_f64(params.gain_db / 40.0);
            let two_sqrt_a_alpha = 2.0 * sqrt_f64(a) * alpha;
            let ap1 = a + 1.0;
            let am1 = a - 1.0;
            (
                a * (ap1 - am1 * cos_w0 + two_sqrt_a_alpha),
                2.0 * a * (am1 - ap1 * cos_w0),
                a * (ap1 - am1 * cos_w0 - two_sqrt_a_alpha),
                ap1 + am1 * cos_w0 + two_sqrt_a_alpha,
                -2.0 * (am1 + ap1 * cos_w0),
                ap1 + am1 * cos_w0 - two_sqrt_a_alpha,
            )
        }
        FilterKind::HighShelf => {
            let a = pow10_f64(params.gain_db / 40.0);
            let two_sqrt_a_alpha = 2.0 * sqrt_f64(a) * alpha;
            let ap1 = a + 1.0;
            let am1 = a - 1.0;
            (
                a * (ap1 + am1 * cos_w0 + two_sqrt_a_alpha),
                -2.0 * a * (am1 + ap1 * cos_w0),
                a * (ap1 + am1 * cos_w0 - two_sqrt_a_alpha),
                ap1 - am1 * cos_w0 + two_sqrt_a_alpha,
                2.0 * (am1 - ap1 * cos_w0),
                ap1 - am1 * cos_w0 - two_sqrt_a_alpha,
            )
        }
    };

    if !a0.is_finite() || abs_f64(a0) < 1.0e-18 {
        return (BiquadCoeffs::identity(), eff_q, clamped_f, true);
    }
    let inv_a0 = 1.0 / a0;
    let raw = BiquadCoeffs {
        b0: b0 * inv_a0,
        b1: b1 * inv_a0,
        b2: b2 * inv_a0,
        a1: a1 * inv_a0,
        a2: a2 * inv_a0,
    };
    if raw.is_stable() {
        (raw, eff_q, clamped_f, false)
    } else {
        (raw.clamp_stable(), eff_q, clamped_f, true)
    }
}

fn compute_smooth_alpha(smoothing_ms: f64, sample_rate_hz: f64) -> f64 {
    if smoothing_ms <= 0.0 {
        return 1.0;
    }
    let tau_samples = sample_rate_hz * smoothing_ms * 0.001;
    if tau_samples <= 1.0 {
        return 1.0;
    }
    clamp_f64(1.0 - exp_f64(-1.0 / tau_samples), 1.0e-5, 1.0)
}

#[derive(Debug, Clone)]
pub struct ParametricBellBiquadEqBank {
    bands: [EqBand; BAND_COUNT],
    sample_rate_hz: f64,
    smoothing_ms: f64,
    smooth_alpha: f64,
    output_gain_db: f64,
    output_gain_lin: f64,
    global_bypass: bool,
    processed_samples: u64,
    stabilized_updates: u64,
    non_finite_resets: u64,
}

impl ParametricBellBiquadEqBank {
    pub fn new(sample_rate_hz: f64) -> Result<Self, EqBankError> {
        let sr = validate_sample_rate(sample_rate_hz)?;
        let bands = core::array::from_fn(|idx| EqBand::new(BandParams::default_for_band(idx), sr));
        let smooth_alpha = compute_smooth_alpha(DEFAULT_SMOOTH_MS, sr);
        Ok(Self {
            bands,
            sample_rate_hz: sr,
            smoothing_ms: DEFAULT_SMOOTH_MS,
            smooth_alpha,
            output_gain_db: 0.0,
            output_gain_lin: 1.0,
            global_bypass: false,
            processed_samples: 0,
            stabilized_updates: 0,
            non_finite_resets: 0,
        })
    }

    pub fn band_count(&self) -> usize {
        BAND_COUNT
    }

    pub fn sample_rate_hz(&self) -> f64 {
        self.sample_rate_hz
    }

    pub fn set_sample_rate(&mut self, sample_rate_hz: f64) -> Result<(), EqBankError> {
        let sr = validate_sample_rate(sample_rate_hz)?;
        self.sample_rate_hz = sr;
        self.smooth_alpha = compute_smooth_alpha(self.smoothing_ms, sr);
        for band in &mut self.bands {
            if band.update_target(sr, true) {
                self.stabilized_updates += 1;
            }
            band.reset_states();
        }
        Ok(())
    }

    pub fn smoothing_ms(&self) -> f64 {
        self.smoothing_ms
    }

    pub fn set_smoothing_ms(&mut self, smoothing_ms: f64) -> Result<(), EqBankError> {
        if !smoothing_ms.is_finite() || smoothing_ms < MIN_SMOOTH_MS || smoothing_ms > MAX_SMOOTH_MS
        {
            return Err(EqBankError::InvalidSmoothingMs);
        }
        self.smoothing_ms = smoothing_ms;
        self.smooth_alpha = compute_smooth_alpha(smoothing_ms, self.sample_rate_hz);
        Ok(())
    }

    pub fn output_gain_db(&self) -> f64 {
        self.output_gain_db
    }

    pub fn set_output_gain_db(&mut self, gain_db: f64) -> Result<(), EqBankError> {
        if !gain_db.is_finite() || gain_db < MIN_GAIN_DB || gain_db > MAX_GAIN_DB {
            return Err(EqBankError::InvalidGainDb);
        }
        self.output_gain_db = gain_db;
        self.output_gain_lin = db_to_lin(gain_db);
        Ok(())
    }

    pub fn set_global_bypass(&mut self, bypass: bool) {
        self.global_bypass = bypass;
    }

    pub fn is_global_bypass(&self) -> bool {
        self.global_bypass
    }

    pub fn set_band_params(&mut self, index: usize, params: BandParams) -> Result<(), EqBankError> {
        let idx = validate_band_index(index)?;
        validate_params(&params)?;
        let band = &mut self.bands[idx];
        band.params = params;
        if band.update_target(self.sample_rate_hz, self.smoothing_ms <= 0.0) {
            self.stabilized_updates += 1;
        }
        Ok(())
    }

    pub fn snap_band_params(
        &mut self,
        index: usize,
        params: BandParams,
    ) -> Result<(), EqBankError> {
        let idx = validate_band_index(index)?;
        validate_params(&params)?;
        let band = &mut self.bands[idx];
        band.params = params;
        if band.update_target(self.sample_rate_hz, true) {
            self.stabilized_updates += 1;
        }
        Ok(())
    }

    pub fn set_band_bypass(&mut self, index: usize, bypassed: bool) -> Result<(), EqBankError> {
        let idx = validate_band_index(index)?;
        let band = &mut self.bands[idx];
        band.params.bypassed = bypassed;
        if band.update_target(self.sample_rate_hz, self.smoothing_ms <= 0.0) {
            self.stabilized_updates += 1;
        }
        Ok(())
    }

    pub fn set_band_enabled(&mut self, index: usize, enabled: bool) -> Result<(), EqBankError> {
        let idx = validate_band_index(index)?;
        let band = &mut self.bands[idx];
        band.params.enabled = enabled;
        if band.update_target(self.sample_rate_hz, self.smoothing_ms <= 0.0) {
            self.stabilized_updates += 1;
        }
        Ok(())
    }

    pub fn band_params(&self, index: usize) -> Result<BandParams, EqBankError> {
        let idx = validate_band_index(index)?;
        Ok(self.bands[idx].params)
    }

    pub fn band_telemetry(&self, index: usize) -> Result<BandTelemetry, EqBankError> {
        let idx = validate_band_index(index)?;
        let band = &self.bands[idx];
        Ok(BandTelemetry {
            active_coeffs: band.active_coeffs,
            effective_q: band.effective_q,
            clamped_freq_hz: band.clamped_freq_hz,
            max_pole_radius: band.active_coeffs.max_pole_radius(),
            stabilized_count: band.stabilized_count,
            smoothing_remaining: band.smoothing,
        })
    }

    pub fn stats(&self) -> EqBankStats {
        let mut active_band_count = 0;
        for band in &self.bands {
            if band.is_active() {
                active_band_count += 1;
            }
        }
        EqBankStats {
            processed_samples: self.processed_samples,
            stabilized_updates: self.stabilized_updates,
            non_finite_resets: self.non_finite_resets,
            active_band_count,
        }
    }

    pub fn reset(&mut self) {
        for band in &mut self.bands {
            band.reset_states();
        }
        self.processed_samples = 0;
        self.non_finite_resets = 0;
    }

    pub fn snap_all(&mut self) {
        for band in &mut self.bands {
            band.active_coeffs = band.target_coeffs;
            band.smoothing = false;
        }
    }

    pub fn process_sample(&mut self, input: f64) -> f64 {
        self.processed_samples += 1;
        if self.global_bypass {
            return if input.is_finite() { input } else { 0.0 };
        }
        let mut sample = input;
        let alpha = self.smooth_alpha;
        for band in &mut self.bands {
            if band.advance_smoothing(alpha) {
                self.stabilized_updates += 1;
            }
            if !band.is_active() && !band.smoothing {
                continue;
            }
            let (out, reset_occurred) = band.left_state.process(sample, &band.active_coeffs);
            if reset_occurred {
                self.non_finite_resets += 1;
            }
            sample = out;
        }
        flush_denormal(sample * self.output_gain_lin)
    }

    pub fn process_mono_block(&mut self, buffer: &mut [f64]) {
        for sample in buffer.iter_mut() {
            *sample = self.process_sample(*sample);
        }
    }

    pub fn process_stereo_sample(&mut self, left: f64, right: f64) -> (f64, f64) {
        self.processed_samples += 1;
        if self.global_bypass {
            let safe_l = if left.is_finite() { left } else { 0.0 };
            let safe_r = if right.is_finite() { right } else { 0.0 };
            return (safe_l, safe_r);
        }
        let mut out_l = left;
        let mut out_r = right;
        let alpha = self.smooth_alpha;
        for band in &mut self.bands {
            if band.advance_smoothing(alpha) {
                self.stabilized_updates += 1;
            }
            if !band.is_active() && !band.smoothing {
                continue;
            }
            let (next_l, reset_l) = band.left_state.process(out_l, &band.active_coeffs);
            let (next_r, reset_r) = band.right_state.process(out_r, &band.active_coeffs);
            if reset_l || reset_r {
                self.non_finite_resets += 1;
            }
            out_l = next_l;
            out_r = next_r;
        }
        (
            flush_denormal(out_l * self.output_gain_lin),
            flush_denormal(out_r * self.output_gain_lin),
        )
    }

    pub fn process_stereo_block(&mut self, left: &mut [f64], right: &mut [f64]) {
        let len = if left.len() < right.len() {
            left.len()
        } else {
            right.len()
        };
        let mut i = 0;
        while i < len {
            let (l, r) = self.process_stereo_sample(left[i], right[i]);
            left[i] = l;
            right[i] = r;
            i += 1;
        }
    }

    pub fn eval_band_response(
        &self,
        index: usize,
        freq_hz: f64,
    ) -> Result<FreqResponse, EqBankError> {
        let idx = validate_band_index(index)?;
        if !freq_hz.is_finite() || freq_hz < 0.0 {
            return Err(EqBankError::InvalidFrequency);
        }
        Ok(self.bands[idx]
            .target_coeffs
            .eval_response(freq_hz, self.sample_rate_hz))
    }

    pub fn eval_response(&self, freq_hz: f64) -> Result<FreqResponse, EqBankError> {
        if !freq_hz.is_finite() || freq_hz < 0.0 {
            return Err(EqBankError::InvalidFrequency);
        }
        if self.global_bypass {
            return Ok(FreqResponse {
                magnitude_linear: 1.0,
                magnitude_db: 0.0,
                phase_rad: 0.0,
            });
        }
        let mut total_mag = self.output_gain_lin;
        let mut total_phase = 0.0;
        for band in &self.bands {
            if !band.is_active() {
                continue;
            }
            let resp = band
                .target_coeffs
                .eval_response(freq_hz, self.sample_rate_hz);
            total_mag *= resp.magnitude_linear;
            total_phase += resp.phase_rad;
        }
        Ok(FreqResponse {
            magnitude_linear: total_mag,
            magnitude_db: lin_to_db(total_mag),
            phase_rad: wrap_phase(total_phase),
        })
    }
}

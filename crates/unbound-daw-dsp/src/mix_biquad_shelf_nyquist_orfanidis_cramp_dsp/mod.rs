#![cfg_attr(not(test), no_std)]

use core::fmt;

const PI: f64 = core::f64::consts::PI;
const TAU: f64 = core::f64::consts::TAU;
const LN_2: f64 = core::f64::consts::LN_2;
const LN_10: f64 = core::f64::consts::LN_10;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_FREQ_HZ: f64 = 10.0;
const MAX_FREQ_NYQUIST_RATIO: f64 = 0.495;
const MIN_GAIN_DB: f64 = -24.0;
const MAX_GAIN_DB: f64 = 24.0;
const MIN_Q: f64 = 0.1;
const MAX_Q: f64 = 4.0;
const DENORMAL_GUARD: f64 = 1.0e-25;
const EPS_MAG: f64 = 1.0e-12;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShelfKind {
    Low,
    High,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum NyquistMode {
    AnalogPrototype,
    ManualGainDb(f64),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShelfError {
    InvalidSampleRate,
    InvalidFrequency,
    InvalidGainDb,
    InvalidQ,
    InvalidNyquistGainDb,
    BufferLengthMismatch,
    UnstableCoefficients,
}

impl ShelfError {
    pub fn message(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限值且位于 8000.0 至 384000.0 Hz 之间",
            Self::InvalidFrequency => {
                "架式转折频率必须为有限值且位于 10.0 Hz 至 0.495 倍采样率之间"
            }
            Self::InvalidGainDb => "架式增益必须为有限值且位于 -24.0 至 24.0 dB 之间",
            Self::InvalidQ => "架式品质因数 Q 必须为有限值且位于 0.1 至 4.0 之间",
            Self::InvalidNyquistGainDb => {
                "奈奎斯特目标增益必须为有限值且位于 -24.0 至 24.0 dB 之间"
            }
            Self::BufferLengthMismatch => "输入与输出缓冲区长度不一致",
            Self::UnstableCoefficients => "计算得到的双二阶滤波器系数不稳定",
        }
    }
}

impl fmt::Display for ShelfError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

impl core::error::Error for ShelfError {}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShelfParams {
    pub kind: ShelfKind,
    pub sample_rate_hz: f64,
    pub freq_hz: f64,
    pub gain_db: f64,
    pub q: f64,
    pub nyquist_mode: NyquistMode,
}

impl ShelfParams {
    pub fn new(kind: ShelfKind, sample_rate_hz: f64, freq_hz: f64, gain_db: f64, q: f64) -> Self {
        Self {
            kind,
            sample_rate_hz,
            freq_hz,
            gain_db,
            q,
            nyquist_mode: NyquistMode::AnalogPrototype,
        }
    }

    pub fn with_nyquist_mode(mut self, nyquist_mode: NyquistMode) -> Self {
        self.nyquist_mode = nyquist_mode;
        self
    }

    pub fn validate(&self) -> Result<(), ShelfError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(ShelfError::InvalidSampleRate);
        }
        let max_freq = self.sample_rate_hz * MAX_FREQ_NYQUIST_RATIO;
        if !self.freq_hz.is_finite() || self.freq_hz < MIN_FREQ_HZ || self.freq_hz > max_freq {
            return Err(ShelfError::InvalidFrequency);
        }
        if !self.gain_db.is_finite() || self.gain_db < MIN_GAIN_DB || self.gain_db > MAX_GAIN_DB {
            return Err(ShelfError::InvalidGainDb);
        }
        if !self.q.is_finite() || self.q < MIN_Q || self.q > MAX_Q {
            return Err(ShelfError::InvalidQ);
        }
        if let NyquistMode::ManualGainDb(nyq_db) = self.nyquist_mode
            && (!nyq_db.is_finite() || nyq_db < MIN_GAIN_DB || nyq_db > MAX_GAIN_DB)
        {
            return Err(ShelfError::InvalidNyquistGainDb);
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
    pub fn bypass() -> Self {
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
        self.is_finite()
            && abs_f64(self.a2) < 1.0
            && (1.0 + self.a1 + self.a2) > 0.0
            && (1.0 - self.a1 + self.a2) > 0.0
    }

    pub fn response_at(&self, freq_hz: f64, sample_rate_hz: f64) -> (f64, f64) {
        let omega = TAU * freq_hz / sample_rate_hz;
        let c1 = cos_f64(omega);
        let s1 = sin_f64(omega);
        let c2 = cos_f64(2.0 * omega);
        let s2 = sin_f64(2.0 * omega);
        let nr = self.b0 + self.b1 * c1 + self.b2 * c2;
        let ni = -(self.b1 * s1 + self.b2 * s2);
        let dr = 1.0 + self.a1 * c1 + self.a2 * c2;
        let di = -(self.a1 * s1 + self.a2 * s2);
        let den = dr * dr + di * di;
        if den <= EPS_MAG * EPS_MAG {
            return (0.0, 0.0);
        }
        ((nr * dr + ni * di) / den, (ni * dr - nr * di) / den)
    }

    pub fn magnitude_at(&self, freq_hz: f64, sample_rate_hz: f64) -> f64 {
        let (re, im) = self.response_at(freq_hz, sample_rate_hz);
        sqrt_f64(re * re + im * im)
    }

    pub fn magnitude_db_at(&self, freq_hz: f64, sample_rate_hz: f64) -> f64 {
        lin_to_db(self.magnitude_at(freq_hz, sample_rate_hz))
    }

    pub fn dc_gain(&self) -> f64 {
        let den = 1.0 + self.a1 + self.a2;
        if abs_f64(den) <= EPS_MAG {
            return 0.0;
        }
        abs_f64((self.b0 + self.b1 + self.b2) / den)
    }

    pub fn nyquist_gain(&self) -> f64 {
        let den = 1.0 - self.a1 + self.a2;
        if abs_f64(den) <= EPS_MAG {
            return 0.0;
        }
        abs_f64((self.b0 - self.b1 + self.b2) / den)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShelfDesignReport {
    pub coeffs: BiquadCoeffs,
    pub analog_dc_gain_db: f64,
    pub analog_cutoff_gain_db: f64,
    pub analog_nyquist_gain_db: f64,
    pub digital_dc_gain_db: f64,
    pub digital_cutoff_gain_db: f64,
    pub digital_nyquist_gain_db: f64,
    pub cutoff_error_db: f64,
    pub nyquist_error_db: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct OrfanidisShelfState {
    z1: f64,
    z2: f64,
}

impl OrfanidisShelfState {
    pub fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    pub fn process_sample(&mut self, coeffs: &BiquadCoeffs, input: f64) -> f64 {
        let x = if input.is_finite() { input } else { 0.0 };
        let y = coeffs.b0 * x + self.z1;
        let next_z1 = coeffs.b1 * x - coeffs.a1 * y + self.z2;
        let next_z2 = coeffs.b2 * x - coeffs.a2 * y;
        self.z1 = flush_denormal(next_z1);
        self.z2 = flush_denormal(next_z2);
        if y.is_finite() { y } else { 0.0 }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OrfanidisShelfFilter {
    params: ShelfParams,
    coeffs: BiquadCoeffs,
    state_left: OrfanidisShelfState,
    state_right: OrfanidisShelfState,
}

impl OrfanidisShelfFilter {
    pub fn new(params: ShelfParams) -> Result<Self, ShelfError> {
        let coeffs = design_orfanidis_shelf(&params)?;
        Ok(Self {
            params,
            coeffs,
            state_left: OrfanidisShelfState::default(),
            state_right: OrfanidisShelfState::default(),
        })
    }

    pub fn set_params(&mut self, params: ShelfParams) -> Result<(), ShelfError> {
        let coeffs = design_orfanidis_shelf(&params)?;
        self.params = params;
        self.coeffs = coeffs;
        Ok(())
    }

    pub fn params(&self) -> ShelfParams {
        self.params
    }

    pub fn coeffs(&self) -> BiquadCoeffs {
        self.coeffs
    }

    pub fn reset(&mut self) {
        self.state_left.reset();
        self.state_right.reset();
    }

    pub fn process_mono_sample(&mut self, sample: f64) -> f64 {
        self.state_left.process_sample(&self.coeffs, sample)
    }

    pub fn process_stereo_frame(&mut self, left: f64, right: f64) -> (f64, f64) {
        (
            self.state_left.process_sample(&self.coeffs, left),
            self.state_right.process_sample(&self.coeffs, right),
        )
    }

    pub fn process_mono_block(
        &mut self,
        input: &[f64],
        output: &mut [f64],
    ) -> Result<(), ShelfError> {
        if input.len() != output.len() {
            return Err(ShelfError::BufferLengthMismatch);
        }
        let mut idx = 0;
        while idx < input.len() {
            output[idx] = self.state_left.process_sample(&self.coeffs, input[idx]);
            idx += 1;
        }
        Ok(())
    }

    pub fn process_stereo_block(
        &mut self,
        in_left: &[f64],
        in_right: &[f64],
        out_left: &mut [f64],
        out_right: &mut [f64],
    ) -> Result<(), ShelfError> {
        let len = in_left.len();
        if in_right.len() != len || out_left.len() != len || out_right.len() != len {
            return Err(ShelfError::BufferLengthMismatch);
        }
        let mut idx = 0;
        while idx < len {
            out_left[idx] = self.state_left.process_sample(&self.coeffs, in_left[idx]);
            out_right[idx] = self.state_right.process_sample(&self.coeffs, in_right[idx]);
            idx += 1;
        }
        Ok(())
    }
}

pub fn analog_shelf_magnitude(
    kind: ShelfKind,
    freq_hz: f64,
    cutoff_hz: f64,
    gain_db: f64,
    q: f64,
) -> f64 {
    let a = db_to_lin(gain_db * 0.5);
    let sqrt_a = sqrt_f64(a);
    let ratio = if cutoff_hz > EPS_MAG {
        freq_hz / cutoff_hz
    } else {
        0.0
    };
    let r2 = ratio * ratio;
    let mid = (sqrt_a / q) * ratio;
    let (nr, ni, dr, di) = match kind {
        ShelfKind::Low => (a * (a - r2), a * mid, 1.0 - a * r2, mid),
        ShelfKind::High => (a * (1.0 - a * r2), a * mid, a - r2, mid),
    };
    let den = dr * dr + di * di;
    if den <= EPS_MAG * EPS_MAG {
        return 1.0;
    }
    sqrt_f64((nr * nr + ni * ni) / den)
}

pub fn design_orfanidis_shelf(params: &ShelfParams) -> Result<BiquadCoeffs, ShelfError> {
    params.validate()?;
    if abs_f64(params.gain_db) <= 1.0e-9
        && matches!(params.nyquist_mode, NyquistMode::AnalogPrototype)
    {
        return Ok(BiquadCoeffs::bypass());
    }

    let g_shelf = db_to_lin(params.gain_db);
    let nyquist_hz = params.sample_rate_hz * 0.5;
    let g_dc = match params.kind {
        ShelfKind::Low => g_shelf,
        ShelfKind::High => 1.0,
    };
    let g_nyq = match params.nyquist_mode {
        NyquistMode::AnalogPrototype => analog_shelf_magnitude(
            params.kind,
            nyquist_hz,
            params.freq_hz,
            params.gain_db,
            params.q,
        ),
        NyquistMode::ManualGainDb(db) => db_to_lin(db),
    };

    if abs_f64(g_dc - g_nyq) <= 1.0e-11 {
        return Ok(BiquadCoeffs {
            b0: g_dc,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
        });
    }

    let g_cut = analog_shelf_magnitude(
        params.kind,
        params.freq_hz,
        params.freq_hz,
        params.gain_db,
        params.q,
    );
    let omega_0 = tan_f64(PI * params.freq_hz / params.sample_rate_hz);
    let r = g_dc / g_nyq;
    let sqrt_r = sqrt_f64(r);
    let lo = if g_dc < g_nyq { g_dc } else { g_nyq };
    let hi = if g_dc > g_nyq { g_dc } else { g_nyq };
    let u = if g_cut > lo * (1.0 + 1.0e-7) && g_cut < hi * (1.0 - 1.0e-7) {
        solve_orfanidis_ratio(r, (g_cut * g_cut) / (g_nyq * g_nyq), params.q)
    } else {
        sqrt_r
    };
    let omega_p = omega_0 / sqrt_f64(u);
    let op2 = omega_p * omega_p;
    let d1 = omega_p / params.q;
    let c1 = g_nyq * sqrt_r * d1;

    let a0 = 1.0 + d1 + op2;
    if abs_f64(a0) <= EPS_MAG || !a0.is_finite() {
        return Err(ShelfError::UnstableCoefficients);
    }

    let coeffs = BiquadCoeffs {
        b0: (g_nyq + c1 + g_dc * op2) / a0,
        b1: (2.0 * (g_dc * op2 - g_nyq)) / a0,
        b2: (g_nyq - c1 + g_dc * op2) / a0,
        a1: (2.0 * (op2 - 1.0)) / a0,
        a2: (1.0 - d1 + op2) / a0,
    };
    if !coeffs.is_stable() {
        return Err(ShelfError::UnstableCoefficients);
    }
    Ok(coeffs)
}

pub fn design_orfanidis_shelf_with_report(
    params: &ShelfParams,
) -> Result<ShelfDesignReport, ShelfError> {
    let coeffs = design_orfanidis_shelf(params)?;
    let nyquist_hz = params.sample_rate_hz * 0.5;
    let analog_dc =
        analog_shelf_magnitude(params.kind, 0.0, params.freq_hz, params.gain_db, params.q);
    let analog_cut = analog_shelf_magnitude(
        params.kind,
        params.freq_hz,
        params.freq_hz,
        params.gain_db,
        params.q,
    );
    let analog_nyq = match params.nyquist_mode {
        NyquistMode::AnalogPrototype => analog_shelf_magnitude(
            params.kind,
            nyquist_hz,
            params.freq_hz,
            params.gain_db,
            params.q,
        ),
        NyquistMode::ManualGainDb(db) => db_to_lin(db),
    };
    let digital_dc = coeffs.dc_gain();
    let digital_cut = coeffs.magnitude_at(params.freq_hz, params.sample_rate_hz);
    let digital_nyq = coeffs.nyquist_gain();
    let analog_dc_gain_db = lin_to_db(analog_dc);
    let analog_cutoff_gain_db = lin_to_db(analog_cut);
    let analog_nyquist_gain_db = lin_to_db(analog_nyq);
    let digital_dc_gain_db = lin_to_db(digital_dc);
    let digital_cutoff_gain_db = lin_to_db(digital_cut);
    let digital_nyquist_gain_db = lin_to_db(digital_nyq);
    Ok(ShelfDesignReport {
        coeffs,
        analog_dc_gain_db,
        analog_cutoff_gain_db,
        analog_nyquist_gain_db,
        digital_dc_gain_db,
        digital_cutoff_gain_db,
        digital_nyquist_gain_db,
        cutoff_error_db: digital_cutoff_gain_db - analog_cutoff_gain_db,
        nyquist_error_db: digital_nyquist_gain_db - analog_nyquist_gain_db,
    })
}

pub fn design_cramped_bilinear_shelf(params: &ShelfParams) -> Result<BiquadCoeffs, ShelfError> {
    params.validate()?;
    if abs_f64(params.gain_db) <= 1.0e-9 {
        return Ok(BiquadCoeffs::bypass());
    }
    let a = db_to_lin(params.gain_db * 0.5);
    let w0 = TAU * params.freq_hz / params.sample_rate_hz;
    let cos_w0 = cos_f64(w0);
    let sin_w0 = sin_f64(w0);
    let alpha = sin_w0 / (2.0 * params.q);
    let two_sqrt_a_alpha = 2.0 * sqrt_f64(a) * alpha;
    let (b0, b1, b2, a0, a1, a2) = match params.kind {
        ShelfKind::Low => (
            a * ((a + 1.0) - (a - 1.0) * cos_w0 + two_sqrt_a_alpha),
            2.0 * a * ((a - 1.0) - (a + 1.0) * cos_w0),
            a * ((a + 1.0) - (a - 1.0) * cos_w0 - two_sqrt_a_alpha),
            (a + 1.0) + (a - 1.0) * cos_w0 + two_sqrt_a_alpha,
            -2.0 * ((a - 1.0) + (a + 1.0) * cos_w0),
            (a + 1.0) + (a - 1.0) * cos_w0 - two_sqrt_a_alpha,
        ),
        ShelfKind::High => (
            a * ((a + 1.0) + (a - 1.0) * cos_w0 + two_sqrt_a_alpha),
            -2.0 * a * ((a - 1.0) + (a + 1.0) * cos_w0),
            a * ((a + 1.0) + (a - 1.0) * cos_w0 - two_sqrt_a_alpha),
            (a + 1.0) - (a - 1.0) * cos_w0 + two_sqrt_a_alpha,
            2.0 * ((a - 1.0) - (a + 1.0) * cos_w0),
            (a + 1.0) - (a - 1.0) * cos_w0 - two_sqrt_a_alpha,
        ),
    };
    if abs_f64(a0) <= EPS_MAG || !a0.is_finite() {
        return Err(ShelfError::UnstableCoefficients);
    }
    let coeffs = BiquadCoeffs {
        b0: b0 / a0,
        b1: b1 / a0,
        b2: b2 / a0,
        a1: a1 / a0,
        a2: a2 / a0,
    };
    if !coeffs.is_stable() {
        return Err(ShelfError::UnstableCoefficients);
    }
    Ok(coeffs)
}

fn solve_orfanidis_ratio(r: f64, t: f64, q: f64) -> f64 {
    let qa = 1.0 - t;
    let qb = (r - t) * (1.0 / (q * q) - 2.0);
    let qc = r * r - t;
    let disc = qb * qb - 4.0 * qa * qc;
    if abs_f64(qa) <= EPS_MAG || disc < 0.0 {
        return sqrt_f64(r);
    }
    let sd = sqrt_f64(disc);
    let r1 = (-qb + sd) / (2.0 * qa);
    let r2 = (-qb - sd) / (2.0 * qa);
    if r1 > 0.0 && r1.is_finite() {
        r1
    } else if r2 > 0.0 && r2.is_finite() {
        r2
    } else {
        sqrt_f64(r)
    }
}

fn flush_denormal(value: f64) -> f64 {
    if abs_f64(value) < DENORMAL_GUARD {
        0.0
    } else {
        value
    }
}

fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

fn floor_f64(x: f64) -> f64 {
    let t = x as i64;
    let f = t as f64;
    if f > x { f - 1.0 } else { f }
}

fn sqrt_f64(x: f64) -> f64 {
    if x <= 0.0 {
        return 0.0;
    }
    if !x.is_finite() {
        return x;
    }
    let mut y = f64::from_bits((x.to_bits() >> 1) + 0x1ff8_0000_0000_0000);
    let mut i = 0;
    while i < 6 {
        y = 0.5 * (y + x / y);
        i += 1;
    }
    y
}

fn sin_f64(x: f64) -> f64 {
    let reduced = x - TAU * floor_f64((x + PI) / TAU);
    let (sign, angle) = if reduced > PI * 0.5 {
        (1.0, PI - reduced)
    } else if reduced < -PI * 0.5 {
        (1.0, -PI - reduced)
    } else {
        (1.0, reduced)
    };
    let a2 = angle * angle;
    let mut term = angle;
    let mut sum = angle;
    let mut n = 1;
    while n <= 9 {
        let denom = ((2 * n) * (2 * n + 1)) as f64;
        term *= -a2 / denom;
        sum += term;
        n += 1;
    }
    sign * sum
}

fn cos_f64(x: f64) -> f64 {
    sin_f64(x + PI * 0.5)
}

fn tan_f64(x: f64) -> f64 {
    sin_f64(x) / cos_f64(x)
}

fn exp_f64(x: f64) -> f64 {
    if x > 700.0 {
        return f64::MAX;
    }
    if x < -700.0 {
        return 0.0;
    }
    let k_f = floor_f64(x / LN_2 + 0.5);
    let k = k_f as i64;
    let r = x - k_f * LN_2;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1;
    while n <= 16 {
        term *= r / (n as f64);
        sum += term;
        n += 1;
    }
    let exp_bits = ((k + 1023) as u64) << 52;
    sum * f64::from_bits(exp_bits)
}

fn ln_f64(x: f64) -> f64 {
    if x <= 0.0 {
        return -1000.0;
    }
    let bits = x.to_bits();
    let exp = ((bits >> 52) & 0x7ff) as i64 - 1023;
    let mant_bits = (bits & 0x000f_ffff_ffff_ffff) | 0x3ff0_0000_0000_0000;
    let m = f64::from_bits(mant_bits);
    let t = (m - 1.0) / (m + 1.0);
    let t2 = t * t;
    let mut p = t;
    let mut sum = t;
    let mut k = 1;
    while k <= 14 {
        p *= t2;
        sum += p / ((2 * k + 1) as f64);
        k += 1;
    }
    2.0 * sum + (exp as f64) * LN_2
}

fn db_to_lin(db: f64) -> f64 {
    exp_f64(db * (LN_10 / 20.0))
}

fn lin_to_db(lin: f64) -> f64 {
    let clamped = if lin < EPS_MAG { EPS_MAG } else { lin };
    20.0 * ln_f64(clamped) / LN_10
}

#[cfg(test)]
mod tests;

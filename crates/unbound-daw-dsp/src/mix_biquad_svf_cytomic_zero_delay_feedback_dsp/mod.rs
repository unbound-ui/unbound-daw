#![cfg_attr(not(test), no_std)]

use core::error::Error;
use core::f64::consts::{FRAC_PI_2, FRAC_PI_4, LN_2, LOG2_10, PI};
use core::fmt;

const MIN_SAMPLE_RATE_HZ: f64 = 100.0;
const MAX_SAMPLE_RATE_HZ: f64 = 768_000.0;
const MIN_CUTOFF_HZ: f64 = 1.0;
const MAX_CUTOFF_NYQUIST_RATIO: f64 = 0.49;
const MIN_Q: f64 = 0.05;
const MAX_Q: f64 = 100.0;
const MIN_GAIN_DB: f64 = -48.0;
const MAX_GAIN_DB: f64 = 48.0;
const MAX_G: f64 = 64.0;
const DENORMAL_THRESHOLD_F64: f64 = 1.0e-30;
const DEFAULT_SAMPLE_RATE_HZ: f64 = 48_000.0;
const DEFAULT_CUTOFF_HZ: f64 = 1_000.0;
const DEFAULT_Q: f64 = 0.707_106_781_186_547_6;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SvfMode {
    LowPass,
    HighPass,
    BandPass,
    Notch,
    Peak,
    Bell,
    LowShelf,
    HighShelf,
    Allpass,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CytomicSvfError {
    InvalidSampleRate(f64),
    InvalidCutoff(f64),
    InvalidQ(f64),
    InvalidGainDb(f64),
    InvalidSmoothingTime(f64),
    BufferLengthMismatch { left: usize, right: usize },
}

impl fmt::Display for CytomicSvfError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Self::InvalidSampleRate(sr) => {
                write!(
                    f,
                    "采样率无效：{sr} Hz，必须在 {MIN_SAMPLE_RATE_HZ}..={MAX_SAMPLE_RATE_HZ} 范围内"
                )
            }
            Self::InvalidCutoff(fc) => {
                write!(f, "截止频率无效：{fc} Hz，必须为有限正数")
            }
            Self::InvalidQ(q) => {
                write!(f, "品质因数 Q 无效：{q}，必须在 {MIN_Q}..={MAX_Q} 范围内")
            }
            Self::InvalidGainDb(gain_db) => {
                write!(
                    f,
                    "增益无效：{gain_db} dB，必须在 {MIN_GAIN_DB}..={MAX_GAIN_DB} 范围内"
                )
            }
            Self::InvalidSmoothingTime(ms) => {
                write!(f, "调制平滑时间无效：{ms} ms，必须为非负有限数")
            }
            Self::BufferLengthMismatch { left, right } => {
                write!(f, "缓冲区长度不一致：左侧 {left}，右侧 {right}")
            }
        }
    }
}

impl Error for CytomicSvfError {}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SvfParams {
    pub mode: SvfMode,
    pub cutoff_hz: f64,
    pub q: f64,
    pub gain_db: f64,
}

impl SvfParams {
    pub fn new(
        mode: SvfMode,
        cutoff_hz: f64,
        q: f64,
        gain_db: f64,
    ) -> Result<Self, CytomicSvfError> {
        if !cutoff_hz.is_finite() || cutoff_hz < MIN_CUTOFF_HZ {
            return Err(CytomicSvfError::InvalidCutoff(cutoff_hz));
        }
        if !q.is_finite() || !(MIN_Q..=MAX_Q).contains(&q) {
            return Err(CytomicSvfError::InvalidQ(q));
        }
        if !gain_db.is_finite() || !(MIN_GAIN_DB..=MAX_GAIN_DB).contains(&gain_db) {
            return Err(CytomicSvfError::InvalidGainDb(gain_db));
        }
        Ok(Self {
            mode,
            cutoff_hz,
            q,
            gain_db,
        })
    }

    pub fn low_pass(cutoff_hz: f64, q: f64) -> Result<Self, CytomicSvfError> {
        Self::new(SvfMode::LowPass, cutoff_hz, q, 0.0)
    }

    pub fn high_pass(cutoff_hz: f64, q: f64) -> Result<Self, CytomicSvfError> {
        Self::new(SvfMode::HighPass, cutoff_hz, q, 0.0)
    }

    pub fn band_pass(cutoff_hz: f64, q: f64) -> Result<Self, CytomicSvfError> {
        Self::new(SvfMode::BandPass, cutoff_hz, q, 0.0)
    }

    pub fn notch(cutoff_hz: f64, q: f64) -> Result<Self, CytomicSvfError> {
        Self::new(SvfMode::Notch, cutoff_hz, q, 0.0)
    }

    pub fn peak(cutoff_hz: f64, q: f64) -> Result<Self, CytomicSvfError> {
        Self::new(SvfMode::Peak, cutoff_hz, q, 0.0)
    }

    pub fn bell(cutoff_hz: f64, q: f64, gain_db: f64) -> Result<Self, CytomicSvfError> {
        Self::new(SvfMode::Bell, cutoff_hz, q, gain_db)
    }

    pub fn low_shelf(cutoff_hz: f64, q: f64, gain_db: f64) -> Result<Self, CytomicSvfError> {
        Self::new(SvfMode::LowShelf, cutoff_hz, q, gain_db)
    }

    pub fn high_shelf(cutoff_hz: f64, q: f64, gain_db: f64) -> Result<Self, CytomicSvfError> {
        Self::new(SvfMode::HighShelf, cutoff_hz, q, gain_db)
    }

    pub fn allpass(cutoff_hz: f64, q: f64) -> Result<Self, CytomicSvfError> {
        Self::new(SvfMode::Allpass, cutoff_hz, q, 0.0)
    }
}

impl Default for SvfParams {
    fn default() -> Self {
        Self {
            mode: SvfMode::LowPass,
            cutoff_hz: DEFAULT_CUTOFF_HZ,
            q: DEFAULT_Q,
            gain_db: 0.0,
        }
    }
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
}

impl SvfCoefficients {
    pub fn compute(sample_rate_hz: f64, params: SvfParams) -> Result<Self, CytomicSvfError> {
        validate_sample_rate(sample_rate_hz)?;
        if !params.cutoff_hz.is_finite() || params.cutoff_hz < MIN_CUTOFF_HZ {
            return Err(CytomicSvfError::InvalidCutoff(params.cutoff_hz));
        }
        if !params.q.is_finite() || !(MIN_Q..=MAX_Q).contains(&params.q) {
            return Err(CytomicSvfError::InvalidQ(params.q));
        }
        if !params.gain_db.is_finite() || !(MIN_GAIN_DB..=MAX_GAIN_DB).contains(&params.gain_db) {
            return Err(CytomicSvfError::InvalidGainDb(params.gain_db));
        }
        Ok(Self::compute_clamped(sample_rate_hz, params))
    }

    fn compute_clamped(sample_rate_hz: f64, params: SvfParams) -> Self {
        let sr = clamp_finite(
            sample_rate_hz,
            MIN_SAMPLE_RATE_HZ,
            MAX_SAMPLE_RATE_HZ,
            DEFAULT_SAMPLE_RATE_HZ,
        );
        let max_fc = sr * MAX_CUTOFF_NYQUIST_RATIO;
        let fc = clamp_finite(params.cutoff_hz, MIN_CUTOFF_HZ, max_fc, DEFAULT_CUTOFF_HZ);
        let q = clamp_finite(params.q, MIN_Q, MAX_Q, DEFAULT_Q);
        let gain_db = clamp_finite(params.gain_db, MIN_GAIN_DB, MAX_GAIN_DB, 0.0);

        let omega = PI * (fc / sr);
        let base_g = tan_approx_f64(omega);
        let a_amp = pow10_approx_f64(gain_db * 0.025);
        let a_sq = a_amp * a_amp;
        let sqrt_a = sqrt_approx_f64(a_amp);

        let (g_raw, k, m0, m1, m2) = match params.mode {
            SvfMode::LowPass => (base_g, 1.0 / q, 0.0, 0.0, 1.0),
            SvfMode::HighPass => {
                let k_val = 1.0 / q;
                (base_g, k_val, 1.0, -k_val, -1.0)
            }
            SvfMode::BandPass => {
                let k_val = 1.0 / q;
                (base_g, k_val, 0.0, k_val, 0.0)
            }
            SvfMode::Notch => {
                let k_val = 1.0 / q;
                (base_g, k_val, 1.0, -k_val, 0.0)
            }
            SvfMode::Peak => {
                let k_val = 1.0 / q;
                (base_g, k_val, 1.0, -k_val, -2.0)
            }
            SvfMode::Bell => {
                let k_val = 1.0 / (q * a_amp);
                (base_g, k_val, 1.0, k_val * (a_sq - 1.0), 0.0)
            }
            SvfMode::LowShelf => {
                let k_val = 1.0 / q;
                (
                    base_g / sqrt_a,
                    k_val,
                    1.0,
                    k_val * (a_amp - 1.0),
                    a_sq - 1.0,
                )
            }
            SvfMode::HighShelf => {
                let k_val = 1.0 / q;
                (
                    base_g * sqrt_a,
                    k_val,
                    a_sq,
                    k_val * (1.0 - a_amp) * a_amp,
                    1.0 - a_sq,
                )
            }
            SvfMode::Allpass => {
                let k_val = 1.0 / q;
                (base_g, k_val, 1.0, -2.0 * k_val, 0.0)
            }
        };

        let g = clamp_finite(g_raw, 1.0e-6, MAX_G, 0.1);
        let denom = 1.0 + g * (g + k);
        let a1 = if denom.is_finite() && denom > 1.0e-12 {
            1.0 / denom
        } else {
            1.0
        };
        let a2 = g * a1;
        let a3 = g * a2;

        Self {
            g,
            k,
            a1,
            a2,
            a3,
            m0,
            m1,
            m2,
        }
    }

    pub fn magnitude_response_at(&self, sample_rate_hz: f64, freq_hz: f64) -> f64 {
        if !sample_rate_hz.is_finite()
            || sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || !freq_hz.is_finite()
            || freq_hz < 0.0
        {
            return 0.0;
        }
        let clamped_freq = if freq_hz > sample_rate_hz * 0.4999 {
            sample_rate_hz * 0.4999
        } else {
            freq_hz
        };
        let w = tan_approx_f64(PI * (clamped_freq / sample_rate_hz));
        let r = w / self.g;
        let den_re = 1.0 - r * r;
        let den_im = self.k * r;
        let den_mag_sq = den_re * den_re + den_im * den_im;
        if !den_mag_sq.is_finite() || den_mag_sq <= 1.0e-30 {
            return 0.0;
        }
        let inv_den = 1.0 / den_mag_sq;
        let v2_re = den_re * inv_den;
        let v2_im = -den_im * inv_den;
        let v1_re = -r * v2_im;
        let v1_im = r * v2_re;
        let h_re = self.m0 + self.m1 * v1_re + self.m2 * v2_re;
        let h_im = self.m1 * v1_im + self.m2 * v2_im;
        sqrt_approx_f64(h_re * h_re + h_im * h_im)
    }

    pub fn is_finite(&self) -> bool {
        self.g.is_finite()
            && self.k.is_finite()
            && self.a1.is_finite()
            && self.a2.is_finite()
            && self.a3.is_finite()
            && self.m0.is_finite()
            && self.m1.is_finite()
            && self.m2.is_finite()
    }
}

#[derive(Clone, Copy, Debug)]
pub struct CytomicSvf {
    sample_rate_hz: f64,
    params: SvfParams,
    coeffs: SvfCoefficients,
    ic1eq: f64,
    ic2eq: f64,
}

impl CytomicSvf {
    pub fn new(sample_rate_hz: f64, params: SvfParams) -> Result<Self, CytomicSvfError> {
        let coeffs = SvfCoefficients::compute(sample_rate_hz, params)?;
        Ok(Self {
            sample_rate_hz,
            params,
            coeffs,
            ic1eq: 0.0,
            ic2eq: 0.0,
        })
    }

    pub fn sample_rate_hz(&self) -> f64 {
        self.sample_rate_hz
    }

    pub fn params(&self) -> SvfParams {
        self.params
    }

    pub fn coefficients(&self) -> SvfCoefficients {
        self.coeffs
    }

    pub fn state(&self) -> (f64, f64) {
        (self.ic1eq, self.ic2eq)
    }

    pub fn reset(&mut self) {
        self.ic1eq = 0.0;
        self.ic2eq = 0.0;
    }

    pub fn set_sample_rate(&mut self, sample_rate_hz: f64) -> Result<(), CytomicSvfError> {
        let coeffs = SvfCoefficients::compute(sample_rate_hz, self.params)?;
        self.sample_rate_hz = sample_rate_hz;
        self.coeffs = coeffs;
        self.reset();
        Ok(())
    }

    pub fn set_params(&mut self, params: SvfParams) -> Result<(), CytomicSvfError> {
        let coeffs = SvfCoefficients::compute(self.sample_rate_hz, params)?;
        self.params = params;
        self.coeffs = coeffs;
        Ok(())
    }

    pub fn set_mode(&mut self, mode: SvfMode) {
        self.params.mode = mode;
        self.coeffs = SvfCoefficients::compute_clamped(self.sample_rate_hz, self.params);
    }

    pub fn set_cutoff_clamped(&mut self, cutoff_hz: f64) {
        let max_fc = self.sample_rate_hz * MAX_CUTOFF_NYQUIST_RATIO;
        self.params.cutoff_hz = clamp_finite(cutoff_hz, MIN_CUTOFF_HZ, max_fc, DEFAULT_CUTOFF_HZ);
        self.coeffs = SvfCoefficients::compute_clamped(self.sample_rate_hz, self.params);
    }

    pub fn set_q_clamped(&mut self, q: f64) {
        self.params.q = clamp_finite(q, MIN_Q, MAX_Q, DEFAULT_Q);
        self.coeffs = SvfCoefficients::compute_clamped(self.sample_rate_hz, self.params);
    }

    pub fn set_gain_db_clamped(&mut self, gain_db: f64) {
        self.params.gain_db = clamp_finite(gain_db, MIN_GAIN_DB, MAX_GAIN_DB, 0.0);
        self.coeffs = SvfCoefficients::compute_clamped(self.sample_rate_hz, self.params);
    }

    #[inline]
    pub fn process_sample_f64(&mut self, input: f64) -> f64 {
        if !input.is_finite() || !self.ic1eq.is_finite() || !self.ic2eq.is_finite() {
            self.reset();
            return 0.0;
        }
        let v3 = input - self.ic2eq;
        let v1 = self.coeffs.a1 * self.ic1eq + self.coeffs.a2 * v3;
        let v2 = self.ic2eq + self.coeffs.a2 * self.ic1eq + self.coeffs.a3 * v3;
        let next_ic1 = flush_denormal_f64(2.0 * v1 - self.ic1eq);
        let next_ic2 = flush_denormal_f64(2.0 * v2 - self.ic2eq);
        let out = self.coeffs.m0 * input + self.coeffs.m1 * v1 + self.coeffs.m2 * v2;

        if !next_ic1.is_finite() || !next_ic2.is_finite() || !out.is_finite() {
            self.reset();
            return 0.0;
        }
        self.ic1eq = next_ic1;
        self.ic2eq = next_ic2;
        flush_denormal_f64(out)
    }

    #[inline]
    pub fn process_sample(&mut self, input: f32) -> f32 {
        let out = self.process_sample_f64(input as f64) as f32;
        if out.is_finite() { out } else { 0.0 }
    }

    pub fn process_block(&mut self, buffer: &mut [f32]) {
        for sample in buffer.iter_mut() {
            *sample = self.process_sample(*sample);
        }
    }

    pub fn process_block_f64(&mut self, buffer: &mut [f64]) {
        for sample in buffer.iter_mut() {
            *sample = self.process_sample_f64(*sample);
        }
    }

    pub fn process_block_copy(
        &mut self,
        input: &[f32],
        output: &mut [f32],
    ) -> Result<(), CytomicSvfError> {
        if input.len() != output.len() {
            return Err(CytomicSvfError::BufferLengthMismatch {
                left: input.len(),
                right: output.len(),
            });
        }
        for (dst, &src) in output.iter_mut().zip(input.iter()) {
            *dst = self.process_sample(src);
        }
        Ok(())
    }

    pub fn process_modulated_block(
        &mut self,
        buffer: &mut [f32],
        cutoff_hz_per_sample: &[f32],
    ) -> Result<(), CytomicSvfError> {
        if buffer.len() != cutoff_hz_per_sample.len() {
            return Err(CytomicSvfError::BufferLengthMismatch {
                left: buffer.len(),
                right: cutoff_hz_per_sample.len(),
            });
        }
        for (sample, &cutoff) in buffer.iter_mut().zip(cutoff_hz_per_sample.iter()) {
            self.set_cutoff_clamped(cutoff as f64);
            *sample = self.process_sample(*sample);
        }
        Ok(())
    }

    pub fn process_full_modulated_block(
        &mut self,
        buffer: &mut [f32],
        cutoff_hz: &[f32],
        q_values: &[f32],
        gain_db_values: &[f32],
    ) -> Result<(), CytomicSvfError> {
        let len = buffer.len();
        if cutoff_hz.len() != len {
            return Err(CytomicSvfError::BufferLengthMismatch {
                left: len,
                right: cutoff_hz.len(),
            });
        }
        if q_values.len() != len {
            return Err(CytomicSvfError::BufferLengthMismatch {
                left: len,
                right: q_values.len(),
            });
        }
        if gain_db_values.len() != len {
            return Err(CytomicSvfError::BufferLengthMismatch {
                left: len,
                right: gain_db_values.len(),
            });
        }
        let max_fc = self.sample_rate_hz * MAX_CUTOFF_NYQUIST_RATIO;
        for i in 0..len {
            let fc = clamp_finite(
                cutoff_hz[i] as f64,
                MIN_CUTOFF_HZ,
                max_fc,
                DEFAULT_CUTOFF_HZ,
            );
            let q = clamp_finite(q_values[i] as f64, MIN_Q, MAX_Q, DEFAULT_Q);
            let gain_db = clamp_finite(gain_db_values[i] as f64, MIN_GAIN_DB, MAX_GAIN_DB, 0.0);
            self.params.cutoff_hz = fc;
            self.params.q = q;
            self.params.gain_db = gain_db;
            self.coeffs = SvfCoefficients::compute_clamped(self.sample_rate_hz, self.params);
            buffer[i] = self.process_sample(buffer[i]);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug)]
pub struct CytomicSvfStereo {
    left: CytomicSvf,
    right: CytomicSvf,
}

impl CytomicSvfStereo {
    pub fn new(sample_rate_hz: f64, params: SvfParams) -> Result<Self, CytomicSvfError> {
        let left = CytomicSvf::new(sample_rate_hz, params)?;
        let right = left;
        Ok(Self { left, right })
    }

    pub fn set_params(&mut self, params: SvfParams) -> Result<(), CytomicSvfError> {
        let coeffs = SvfCoefficients::compute(self.left.sample_rate_hz, params)?;
        self.left.params = params;
        self.left.coeffs = coeffs;
        self.right.params = params;
        self.right.coeffs = coeffs;
        Ok(())
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
    }

    pub fn process_frame(&mut self, left: f32, right: f32) -> (f32, f32) {
        (
            self.left.process_sample(left),
            self.right.process_sample(right),
        )
    }

    pub fn process_block(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), CytomicSvfError> {
        if left.len() != right.len() {
            return Err(CytomicSvfError::BufferLengthMismatch {
                left: left.len(),
                right: right.len(),
            });
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            *l = self.left.process_sample(*l);
            *r = self.right.process_sample(*r);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug)]
pub struct SvfSmoother {
    coeff: f64,
    current: f64,
}

impl SvfSmoother {
    pub fn new(
        sample_rate_hz: f64,
        time_ms: f64,
        initial_value: f64,
    ) -> Result<Self, CytomicSvfError> {
        validate_sample_rate(sample_rate_hz)?;
        if !time_ms.is_finite() || time_ms < 0.0 {
            return Err(CytomicSvfError::InvalidSmoothingTime(time_ms));
        }
        let coeff = if time_ms <= 0.0 {
            1.0
        } else {
            let tau_samples = (time_ms * 0.001) * sample_rate_hz;
            let raw = 1.0 - exp_approx_f64(-1.0 / tau_samples);
            clamp_finite(raw, 1.0e-6, 1.0, 1.0)
        };
        let current = if initial_value.is_finite() {
            initial_value
        } else {
            0.0
        };
        Ok(Self { coeff, current })
    }

    #[inline]
    pub fn next(&mut self, target: f64) -> f64 {
        if !target.is_finite() {
            return self.current;
        }
        let next = self.current + self.coeff * (target - self.current);
        if next.is_finite() {
            self.current = flush_denormal_f64(next);
        }
        self.current
    }

    pub fn value(&self) -> f64 {
        self.current
    }

    pub fn snap(&mut self, value: f64) {
        self.current = if value.is_finite() { value } else { 0.0 };
    }
}

fn validate_sample_rate(sample_rate_hz: f64) -> Result<(), CytomicSvfError> {
    if !sample_rate_hz.is_finite()
        || !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz)
    {
        return Err(CytomicSvfError::InvalidSampleRate(sample_rate_hz));
    }
    Ok(())
}

#[inline]
fn clamp_finite(value: f64, min_val: f64, max_val: f64, fallback: f64) -> f64 {
    if !value.is_finite() {
        return fallback;
    }
    if value < min_val {
        min_val
    } else if value > max_val {
        max_val
    } else {
        value
    }
}

#[inline]
fn flush_denormal_f64(value: f64) -> f64 {
    if value.abs() < DENORMAL_THRESHOLD_F64 {
        0.0
    } else {
        value
    }
}

pub fn tan_approx_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    let clamped = clamp_finite(x, -0.495 * PI, 0.495 * PI, 0.0);
    let sign = if clamped < 0.0 { -1.0 } else { 1.0 };
    let ax = clamped.abs();
    if ax <= FRAC_PI_4 {
        sign * tan_pade_quarter(ax)
    } else {
        let reduced = FRAC_PI_2 - ax;
        let t = tan_pade_quarter(reduced);
        if t.abs() < 1.0e-12 {
            sign * MAX_G
        } else {
            sign / t
        }
    }
}

#[inline]
fn tan_pade_quarter(x: f64) -> f64 {
    let x2 = x * x;
    let x4 = x2 * x2;
    let x6 = x4 * x2;
    let num = x * (135_135.0 - 17_325.0 * x2 + 378.0 * x4 - x6);
    let den = 135_135.0 - 62_370.0 * x2 + 3_150.0 * x4 - 28.0 * x6;
    num / den
}

pub fn exp_approx_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return if x.is_sign_negative() { 0.0 } else { 1.0e300 };
    }
    let clamped = clamp_finite(x, -700.0, 700.0, 0.0);
    let y = clamped / LN_2;
    exp2_approx_f64(y)
}

pub fn pow10_approx_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return 1.0;
    }
    let clamped = clamp_finite(x, -100.0, 100.0, 0.0);
    exp2_approx_f64(clamped * LOG2_10)
}

fn exp2_approx_f64(y: f64) -> f64 {
    let clamped = clamp_finite(y, -1020.0, 1020.0, 0.0);
    let k = if clamped >= 0.0 {
        (clamped + 0.5) as i32
    } else {
        (clamped - 0.5) as i32
    };
    let frac = clamped - (k as f64);
    let t = frac * LN_2;
    let mut poly = 1.0;
    let mut term = 1.0;
    let mut idx = 1.0;
    while idx <= 12.0 {
        term *= t / idx;
        poly += term;
        idx += 1.0;
    }
    let exp_bits = ((k + 1023) as u64) << 52;
    let scale = f64::from_bits(exp_bits);
    poly * scale
}

pub fn sqrt_approx_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let mut est = f64::from_bits((x.to_bits() >> 1) + 0x1ff8_0000_0000_0000);
    let mut iter = 0;
    while iter < 5 {
        est = 0.5 * (est + x / est);
        iter += 1;
    }
    est
}

#[cfg(test)]
mod tests;

use std::f64::consts::{FRAC_1_SQRT_2, TAU};

use crate::fx_mastering_dynamics::error::MasteringDynamicsError;
use crate::smoother::flush_denormal;

pub const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
pub const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
pub const DEFAULT_SMOOTHING_TAU_MS: f64 = 5.0;
pub const EPSILON_LINEAR: f64 = 1e-12;
pub const FLOOR_DB: f64 = -120.0;

#[inline]
pub fn sanitize_sample(sample: f32) -> f64 {
    if sample.is_finite() {
        f64::from(sample)
    } else {
        0.0
    }
}

#[inline]
pub fn sanitize_sample_f64(sample: f64) -> f64 {
    if sample.is_finite() { sample } else { 0.0 }
}

#[inline]
pub fn db_to_linear(db: f64) -> f64 {
    10.0_f64.powf(db * 0.05)
}

#[inline]
pub fn linear_to_db(linear: f64) -> f64 {
    let mag = linear.abs();
    if mag <= EPSILON_LINEAR {
        FLOOR_DB
    } else {
        20.0 * mag.log10()
    }
}

#[inline]
pub fn time_constant_coeff(ms: f64, sample_rate_hz: f64) -> f64 {
    let tau_sec = (ms.max(0.05)) * 0.001;
    (-1.0 / (tau_sec * sample_rate_hz)).exp()
}

pub fn validate_sample_rate(sample_rate_hz: f64) -> Result<(), MasteringDynamicsError> {
    if !sample_rate_hz.is_finite()
        || !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz)
    {
        return Err(MasteringDynamicsError::InvalidSampleRate { sample_rate_hz });
    }
    Ok(())
}

pub fn validate_finite_range(
    field: &'static str,
    value: f64,
    min: f64,
    max: f64,
) -> Result<(), MasteringDynamicsError> {
    if !value.is_finite() {
        return Err(MasteringDynamicsError::NonFiniteParam { field, value });
    }
    if !(min..=max).contains(&value) {
        return Err(MasteringDynamicsError::OutOfRangeParam {
            field,
            value,
            min,
            max,
        });
    }
    Ok(())
}

pub fn validate_freq_below_nyquist(
    field: &'static str,
    freq_hz: f64,
    min_hz: f64,
    sample_rate_hz: f64,
) -> Result<(), MasteringDynamicsError> {
    if !freq_hz.is_finite() {
        return Err(MasteringDynamicsError::NonFiniteParam {
            field,
            value: freq_hz,
        });
    }
    let nyquist_hz = sample_rate_hz * 0.5;
    if freq_hz >= nyquist_hz {
        return Err(MasteringDynamicsError::FrequencyExceedsNyquist {
            field,
            freq_hz,
            nyquist_hz,
        });
    }
    if freq_hz < min_hz {
        return Err(MasteringDynamicsError::OutOfRangeParam {
            field,
            value: freq_hz,
            min: min_hz,
            max: nyquist_hz,
        });
    }
    Ok(())
}

pub fn validate_stereo_slices(left: &[f32], right: &[f32]) -> Result<(), MasteringDynamicsError> {
    if left.len() != right.len() {
        return Err(MasteringDynamicsError::BufferLengthMismatch {
            left_len: left.len(),
            right_len: right.len(),
        });
    }
    Ok(())
}

pub fn validate_stereo_io(
    in_l: &[f32],
    in_r: &[f32],
    out_l: &[f32],
    out_r: &[f32],
) -> Result<(), MasteringDynamicsError> {
    validate_stereo_slices(in_l, in_r)?;
    validate_stereo_slices(out_l, out_r)?;
    if in_l.len() != out_l.len() {
        return Err(MasteringDynamicsError::OutputLengthMismatch {
            input_len: in_l.len(),
            output_len: out_l.len(),
        });
    }
    Ok(())
}

#[derive(Debug, Clone, Copy)]
pub struct Biquad {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl Biquad {
    pub const fn bypass() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    pub fn set_bypass(&mut self) {
        self.b0 = 1.0;
        self.b1 = 0.0;
        self.b2 = 0.0;
        self.a1 = 0.0;
        self.a2 = 0.0;
    }

    pub fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    #[inline]
    pub fn process(&mut self, x: f64) -> f64 {
        let y = self.b0 * x + self.z1;
        self.z1 = flush_denormal(self.b1 * x - self.a1 * y + self.z2);
        self.z2 = flush_denormal(self.b2 * x - self.a2 * y);
        flush_denormal(y)
    }

    fn set_normalized(&mut self, b0: f64, b1: f64, b2: f64, a0: f64, a1: f64, a2: f64) {
        let inv_a0 = 1.0 / a0;
        self.b0 = b0 * inv_a0;
        self.b1 = b1 * inv_a0;
        self.b2 = b2 * inv_a0;
        self.a1 = a1 * inv_a0;
        self.a2 = a2 * inv_a0;
    }

    pub fn set_low_pass(&mut self, sample_rate_hz: f64, freq_hz: f64, q: f64) {
        let w0 = TAU * (freq_hz / sample_rate_hz).clamp(1e-5, 0.495);
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / (2.0 * q.max(0.05));
        let b0 = (1.0 - cos_w0) * 0.5;
        let b1 = 1.0 - cos_w0;
        let b2 = b0;
        let a0 = 1.0 + alpha;
        let a1 = -2.0 * cos_w0;
        let a2 = 1.0 - alpha;
        self.set_normalized(b0, b1, b2, a0, a1, a2);
    }

    pub fn set_high_pass(&mut self, sample_rate_hz: f64, freq_hz: f64, q: f64) {
        let w0 = TAU * (freq_hz / sample_rate_hz).clamp(1e-5, 0.495);
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / (2.0 * q.max(0.05));
        let b0 = (1.0 + cos_w0) * 0.5;
        let b1 = -(1.0 + cos_w0);
        let b2 = b0;
        let a0 = 1.0 + alpha;
        let a1 = -2.0 * cos_w0;
        let a2 = 1.0 - alpha;
        self.set_normalized(b0, b1, b2, a0, a1, a2);
    }

    pub fn set_all_pass_2nd(&mut self, sample_rate_hz: f64, freq_hz: f64, q: f64) {
        let w0 = TAU * (freq_hz / sample_rate_hz).clamp(1e-5, 0.495);
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / (2.0 * q.max(0.05));
        let b0 = 1.0 - alpha;
        let b1 = -2.0 * cos_w0;
        let b2 = 1.0 + alpha;
        let a0 = 1.0 + alpha;
        let a1 = -2.0 * cos_w0;
        let a2 = 1.0 - alpha;
        self.set_normalized(b0, b1, b2, a0, a1, a2);
    }

    pub fn set_bell(&mut self, sample_rate_hz: f64, freq_hz: f64, q: f64, gain_db: f64) {
        if gain_db.abs() < 1e-6 {
            self.set_bypass();
            return;
        }
        let a = 10.0_f64.powf(gain_db * 0.025);
        let w0 = TAU * (freq_hz / sample_rate_hz).clamp(1e-5, 0.495);
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / (2.0 * q.max(0.05));
        let b0 = 1.0 + alpha * a;
        let b1 = -2.0 * cos_w0;
        let b2 = 1.0 - alpha * a;
        let a0 = 1.0 + alpha / a;
        let a1 = -2.0 * cos_w0;
        let a2 = 1.0 - alpha / a;
        self.set_normalized(b0, b1, b2, a0, a1, a2);
    }

    pub fn set_low_shelf(&mut self, sample_rate_hz: f64, freq_hz: f64, q: f64, gain_db: f64) {
        if gain_db.abs() < 1e-6 {
            self.set_bypass();
            return;
        }
        let a = 10.0_f64.powf(gain_db * 0.025);
        let w0 = TAU * (freq_hz / sample_rate_hz).clamp(1e-5, 0.495);
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / (2.0 * q.max(0.1));
        let two_sqrt_a_alpha = 2.0 * a.sqrt() * alpha;
        let b0 = a * ((a + 1.0) - (a - 1.0) * cos_w0 + two_sqrt_a_alpha);
        let b1 = 2.0 * a * ((a - 1.0) - (a + 1.0) * cos_w0);
        let b2 = a * ((a + 1.0) - (a - 1.0) * cos_w0 - two_sqrt_a_alpha);
        let a0 = (a + 1.0) + (a - 1.0) * cos_w0 + two_sqrt_a_alpha;
        let a1 = -2.0 * ((a - 1.0) + (a + 1.0) * cos_w0);
        let a2 = (a + 1.0) + (a - 1.0) * cos_w0 - two_sqrt_a_alpha;
        self.set_normalized(b0, b1, b2, a0, a1, a2);
    }

    pub fn set_high_shelf(&mut self, sample_rate_hz: f64, freq_hz: f64, q: f64, gain_db: f64) {
        if gain_db.abs() < 1e-6 {
            self.set_bypass();
            return;
        }
        let a = 10.0_f64.powf(gain_db * 0.025);
        let w0 = TAU * (freq_hz / sample_rate_hz).clamp(1e-5, 0.495);
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / (2.0 * q.max(0.1));
        let two_sqrt_a_alpha = 2.0 * a.sqrt() * alpha;
        let b0 = a * ((a + 1.0) + (a - 1.0) * cos_w0 + two_sqrt_a_alpha);
        let b1 = -2.0 * a * ((a - 1.0) + (a + 1.0) * cos_w0);
        let b2 = a * ((a + 1.0) + (a - 1.0) * cos_w0 - two_sqrt_a_alpha);
        let a0 = (a + 1.0) - (a - 1.0) * cos_w0 + two_sqrt_a_alpha;
        let a1 = 2.0 * ((a - 1.0) - (a + 1.0) * cos_w0);
        let a2 = (a + 1.0) - (a - 1.0) * cos_w0 - two_sqrt_a_alpha;
        self.set_normalized(b0, b1, b2, a0, a1, a2);
    }

    pub fn butterworth_lp2(sample_rate_hz: f64, freq_hz: f64) -> Self {
        let mut bq = Self::bypass();
        bq.set_low_pass(sample_rate_hz, freq_hz, FRAC_1_SQRT_2);
        bq
    }

    pub fn butterworth_hp2(sample_rate_hz: f64, freq_hz: f64) -> Self {
        let mut bq = Self::bypass();
        bq.set_high_pass(sample_rate_hz, freq_hz, FRAC_1_SQRT_2);
        bq
    }

    pub fn all_pass_butterworth(sample_rate_hz: f64, freq_hz: f64) -> Self {
        let mut bq = Self::bypass();
        bq.set_all_pass_2nd(sample_rate_hz, freq_hz, FRAC_1_SQRT_2);
        bq
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Lr4Pair {
    lp1: Biquad,
    lp2: Biquad,
    hp1: Biquad,
    hp2: Biquad,
}

impl Lr4Pair {
    pub fn new(sample_rate_hz: f64, freq_hz: f64) -> Self {
        Self {
            lp1: Biquad::butterworth_lp2(sample_rate_hz, freq_hz),
            lp2: Biquad::butterworth_lp2(sample_rate_hz, freq_hz),
            hp1: Biquad::butterworth_hp2(sample_rate_hz, freq_hz),
            hp2: Biquad::butterworth_hp2(sample_rate_hz, freq_hz),
        }
    }

    pub fn set_frequency(&mut self, sample_rate_hz: f64, freq_hz: f64) {
        self.lp1
            .set_low_pass(sample_rate_hz, freq_hz, FRAC_1_SQRT_2);
        self.lp2
            .set_low_pass(sample_rate_hz, freq_hz, FRAC_1_SQRT_2);
        self.hp1
            .set_high_pass(sample_rate_hz, freq_hz, FRAC_1_SQRT_2);
        self.hp2
            .set_high_pass(sample_rate_hz, freq_hz, FRAC_1_SQRT_2);
    }

    pub fn reset(&mut self) {
        self.lp1.reset();
        self.lp2.reset();
        self.hp1.reset();
        self.hp2.reset();
    }

    #[inline]
    pub fn split(&mut self, x: f64) -> (f64, f64) {
        let low = self.lp2.process(self.lp1.process(x));
        let high = self.hp2.process(self.hp1.process(x));
        (low, high)
    }
}

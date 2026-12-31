use core::f64::consts::PI;

use super::types::{BiquadCoeffs, RiaaFilterMode, VinylDspError};

const RIAA_TAU1_S: f64 = 0.003_180;
const RIAA_TAU2_S: f64 = 0.000_318;
const RIAA_TAU3_S: f64 = 0.000_075;
const RIAA_HF_POLE_HZ: f64 = 100_000.0;
const RIAA_REF_FREQ_HZ: f64 = 1_000.0;
const DENORMAL_FLOOR: f64 = 1.0e-24;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 768_000.0;
const BUTTERWORTH_Q: f64 = core::f64::consts::FRAC_1_SQRT_2;

#[derive(Debug, Clone)]
pub struct BiquadSection {
    coeffs: BiquadCoeffs,
    z1: f64,
    z2: f64,
}

impl BiquadSection {
    pub const fn new(coeffs: BiquadCoeffs) -> Self {
        Self {
            coeffs,
            z1: 0.0,
            z2: 0.0,
        }
    }

    pub fn set_coeffs(&mut self, coeffs: BiquadCoeffs) {
        self.coeffs = coeffs;
    }

    pub fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    #[inline]
    pub fn process_sample(&mut self, input: f64) -> f64 {
        let x = if input.is_finite() { input } else { 0.0 };
        let y = self.coeffs.b0 * x + self.z1;
        let mut next_z1 = self.coeffs.b1 * x - self.coeffs.a1 * y + self.z2;
        let mut next_z2 = self.coeffs.b2 * x - self.coeffs.a2 * y;
        if next_z1.abs() < DENORMAL_FLOOR || !next_z1.is_finite() {
            next_z1 = 0.0;
        }
        if next_z2.abs() < DENORMAL_FLOOR || !next_z2.is_finite() {
            next_z2 = 0.0;
        }
        self.z1 = next_z1;
        self.z2 = next_z2;
        if y.is_finite() { y } else { 0.0 }
    }
}

pub fn validate_sample_rate(sample_rate_hz: f64) -> Result<(), VinylDspError> {
    if !sample_rate_hz.is_finite()
        || sample_rate_hz < MIN_SAMPLE_RATE_HZ
        || sample_rate_hz > MAX_SAMPLE_RATE_HZ
    {
        return Err(VinylDspError::InvalidSampleRate);
    }
    Ok(())
}

pub fn validate_crossover_hz(
    sample_rate_hz: f64,
    crossover_hz: f32,
) -> Result<(), VinylDspError> {
    let freq = f64::from(crossover_hz);
    if !freq.is_finite() || freq < 10.0 || freq >= sample_rate_hz * 0.45 {
        return Err(VinylDspError::InvalidCrossoverFrequency);
    }
    Ok(())
}

fn first_order_bilinear(k: f64, tau_num: f64, tau_den: f64) -> BiquadCoeffs {
    let a0 = 1.0 + k * tau_den;
    let inv_a0 = 1.0 / a0;
    BiquadCoeffs {
        b0: (1.0 + k * tau_num) * inv_a0,
        b1: (1.0 - k * tau_num) * inv_a0,
        b2: 0.0,
        a1: (1.0 - k * tau_den) * inv_a0,
        a2: 0.0,
    }
}

pub fn eval_magnitude(coeffs: &BiquadCoeffs, freq_hz: f64, sample_rate_hz: f64) -> f64 {
    let omega = 2.0 * PI * freq_hz / sample_rate_hz;
    let cos1 = omega.cos();
    let sin1 = omega.sin();
    let cos2 = (2.0 * omega).cos();
    let sin2 = (2.0 * omega).sin();
    let num_re = coeffs.b0 + coeffs.b1 * cos1 + coeffs.b2 * cos2;
    let num_im = -(coeffs.b1 * sin1 + coeffs.b2 * sin2);
    let den_re = 1.0 + coeffs.a1 * cos1 + coeffs.a2 * cos2;
    let den_im = -(coeffs.a1 * sin1 + coeffs.a2 * sin2);
    let num_sq = num_re * num_re + num_im * num_im;
    let den_sq = den_re * den_re + den_im * den_im;
    if den_sq <= 1.0e-30 {
        return 1.0;
    }
    (num_sq / den_sq).sqrt()
}

pub fn design_riaa_coeffs(
    sample_rate_hz: f64,
    mode: RiaaFilterMode,
) -> Result<[BiquadCoeffs; 2], VinylDspError> {
    validate_sample_rate(sample_rate_hz)?;
    if mode == RiaaFilterMode::Bypass {
        return Ok([BiquadCoeffs::identity(), BiquadCoeffs::identity()]);
    }
    let omega_ref = 2.0 * PI * RIAA_REF_FREQ_HZ;
    let k = omega_ref / (omega_ref / (2.0 * sample_rate_hz)).tan();
    let tau4 = 1.0 / (2.0 * PI * RIAA_HF_POLE_HZ);
    let (mut s0, s1) = match mode {
        RiaaFilterMode::DeEmphasis => (
            first_order_bilinear(k, RIAA_TAU2_S, RIAA_TAU1_S),
            first_order_bilinear(k, tau4, RIAA_TAU3_S),
        ),
        RiaaFilterMode::PreEmphasis => (
            first_order_bilinear(k, RIAA_TAU1_S, RIAA_TAU2_S),
            first_order_bilinear(k, RIAA_TAU3_S, tau4),
        ),
        RiaaFilterMode::Bypass => return Ok([BiquadCoeffs::identity(), BiquadCoeffs::identity()]),
    };
    let mag_ref = eval_magnitude(&s0, RIAA_REF_FREQ_HZ, sample_rate_hz)
        * eval_magnitude(&s1, RIAA_REF_FREQ_HZ, sample_rate_hz);
    if mag_ref.is_finite() && mag_ref > 1.0e-12 {
        let gain_norm = 1.0 / mag_ref;
        s0.b0 *= gain_norm;
        s0.b1 *= gain_norm;
        s0.b2 *= gain_norm;
    }
    Ok([s0, s1])
}

pub fn design_butterworth_hpf(sample_rate_hz: f64, cutoff_hz: f64) -> BiquadCoeffs {
    let clamped = cutoff_hz.clamp(10.0, sample_rate_hz * 0.45);
    let omega = 2.0 * PI * clamped / sample_rate_hz;
    let cos_w = omega.cos();
    let sin_w = omega.sin();
    let alpha = sin_w / (2.0 * BUTTERWORTH_Q);
    let a0 = 1.0 + alpha;
    let inv_a0 = 1.0 / a0;
    let b1 = -(1.0 + cos_w);
    let b0 = (1.0 + cos_w) * 0.5;
    BiquadCoeffs {
        b0: b0 * inv_a0,
        b1: b1 * inv_a0,
        b2: b0 * inv_a0,
        a1: (-2.0 * cos_w) * inv_a0,
        a2: (1.0 - alpha) * inv_a0,
    }
}

pub fn design_bandpass(sample_rate_hz: f64, center_hz: f64, q: f64) -> BiquadCoeffs {
    let clamped = center_hz.clamp(100.0, sample_rate_hz * 0.42);
    let omega = 2.0 * PI * clamped / sample_rate_hz;
    let cos_w = omega.cos();
    let sin_w = omega.sin();
    let alpha = sin_w / (2.0 * q.max(0.1));
    let a0 = 1.0 + alpha;
    let inv_a0 = 1.0 / a0;
    BiquadCoeffs {
        b0: alpha * inv_a0,
        b1: 0.0,
        b2: -alpha * inv_a0,
        a1: (-2.0 * cos_w) * inv_a0,
        a2: (1.0 - alpha) * inv_a0,
    }
}

pub fn one_pole_alpha(sample_rate_hz: f64, time_ms: f64) -> f64 {
    let tau = (time_ms * 0.001).max(1.0e-6);
    (-1.0 / (sample_rate_hz * tau)).exp()
}

pub fn one_pole_lpf_coeff(sample_rate_hz: f64, cutoff_hz: f64) -> f64 {
    let clamped = cutoff_hz.clamp(10.0, sample_rate_hz * 0.45);
    (-2.0 * PI * clamped / sample_rate_hz).exp()
}

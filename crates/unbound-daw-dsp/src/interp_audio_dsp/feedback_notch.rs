use crate::interp_audio_dsp::config::NotchBandConfig;

pub const SUBNORMAL_FLUSH_EPS: f32 = 1.0e-20;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BiquadCoeffs {
    pub b0: f32,
    pub b1: f32,
    pub b2: f32,
    pub a1: f32,
    pub a2: f32,
}

impl BiquadCoeffs {
    pub const IDENTITY: Self = Self {
        b0: 1.0,
        b1: 0.0,
        b2: 0.0,
        a1: 0.0,
        a2: 0.0,
    };

    pub fn highpass_butterworth(cutoff_hz: f32, sample_rate_hz: f32) -> Self {
        let nyquist = sample_rate_hz * 0.49;
        if !cutoff_hz.is_finite() || cutoff_hz <= 0.0 || cutoff_hz >= nyquist {
            return Self::IDENTITY;
        }
        let w0 = std::f32::consts::TAU * cutoff_hz / sample_rate_hz;
        let cos_w0 = w0.cos();
        let alpha = w0.sin() * std::f32::consts::FRAC_1_SQRT_2;
        let a0 = 1.0 + alpha;
        if a0 <= 0.0 || !a0.is_finite() {
            return Self::IDENTITY;
        }
        let inv_a0 = 1.0 / a0;
        let one_plus_cos = 1.0 + cos_w0;
        Self {
            b0: (one_plus_cos * 0.5) * inv_a0,
            b1: (-one_plus_cos) * inv_a0,
            b2: (one_plus_cos * 0.5) * inv_a0,
            a1: (-2.0 * cos_w0) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
        }
    }

    pub fn peaking_notch(band: NotchBandConfig, sample_rate_hz: f32) -> Self {
        if !band.enabled
            || !band.center_hz.is_finite()
            || !band.q_factor.is_finite()
            || !band.attenuation_db.is_finite()
            || band.q_factor <= 0.1
            || band.attenuation_db <= 0.0
        {
            return Self::IDENTITY;
        }
        let nyquist = sample_rate_hz * 0.49;
        if band.center_hz <= 10.0 || band.center_hz >= nyquist {
            return Self::IDENTITY;
        }
        let amp = 10.0_f32.powf(-band.attenuation_db.min(48.0) / 40.0);
        let w0 = std::f32::consts::TAU * band.center_hz / sample_rate_hz;
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / (2.0 * band.q_factor);
        let a0 = 1.0 + alpha / amp;
        if a0 <= 0.0 || !a0.is_finite() {
            return Self::IDENTITY;
        }
        let inv_a0 = 1.0 / a0;
        Self {
            b0: (1.0 + alpha * amp) * inv_a0,
            b1: (-2.0 * cos_w0) * inv_a0,
            b2: (1.0 - alpha * amp) * inv_a0,
            a1: (-2.0 * cos_w0) * inv_a0,
            a2: (1.0 - alpha / amp) * inv_a0,
        }
    }
}

#[inline]
pub fn sanitize_sample(sample: f32, sanitized_count: &mut u32) -> f32 {
    if !sample.is_finite() || (sample != 0.0 && sample.abs() < SUBNORMAL_FLUSH_EPS) {
        *sanitized_count = sanitized_count.saturating_add(1);
        0.0
    } else {
        sample
    }
}

#[inline]
pub fn flush_state(value: f32) -> f32 {
    if !value.is_finite() || value.abs() < SUBNORMAL_FLUSH_EPS {
        0.0
    } else {
        value
    }
}

#[inline]
pub fn process_biquad(x: f32, z1: &mut f32, z2: &mut f32, c: &BiquadCoeffs) -> f32 {
    let y = c.b0 * x + *z1;
    let next_z1 = c.b1 * x - c.a1 * y + *z2;
    let next_z2 = c.b2 * x - c.a2 * y;
    *z1 = flush_state(next_z1);
    *z2 = flush_state(next_z2);
    flush_state(y)
}

use std::f32::consts::TAU;

pub const SUBNORMAL_FLOOR: f32 = f32::MIN_POSITIVE;

#[inline]
pub fn sanitize_f32(value: f32) -> f32 {
    if !value.is_finite() || value.abs() < SUBNORMAL_FLOOR {
        0.0
    } else {
        value
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BiquadState {
    pub b0: f32,
    pub b1: f32,
    pub b2: f32,
    pub a1: f32,
    pub a2: f32,
    pub z1: f32,
    pub z2: f32,
}

impl BiquadState {
    pub const fn identity() -> Self {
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

    pub fn bandpass(sample_rate_hz: f32, center_hz: f32, q: f32) -> Self {
        let sr = safe_sample_rate(sample_rate_hz);
        let fc = safe_cutoff(center_hz, sr);
        let safe_q = if q.is_finite() && q > 0.1 {
            q.min(20.0)
        } else {
            0.707_106_77
        };
        let omega = TAU * fc / sr;
        let sin_w = omega.sin();
        let cos_w = omega.cos();
        let alpha = sin_w / (2.0 * safe_q);
        let a0 = 1.0 + alpha;
        if a0.abs() < 1.0e-12 {
            return Self::identity();
        }
        let inv_a0 = 1.0 / a0;
        Self {
            b0: sanitize_f32(alpha * inv_a0),
            b1: 0.0,
            b2: sanitize_f32(-alpha * inv_a0),
            a1: sanitize_f32(-2.0 * cos_w * inv_a0),
            a2: sanitize_f32((1.0 - alpha) * inv_a0),
            z1: 0.0,
            z2: 0.0,
        }
    }

    pub fn lowpass(sample_rate_hz: f32, cutoff_hz: f32, q: f32) -> Self {
        let sr = safe_sample_rate(sample_rate_hz);
        let fc = safe_cutoff(cutoff_hz, sr);
        let safe_q = if q.is_finite() && q > 0.1 {
            q.min(20.0)
        } else {
            0.707_106_77
        };
        let omega = TAU * fc / sr;
        let sin_w = omega.sin();
        let cos_w = omega.cos();
        let alpha = sin_w / (2.0 * safe_q);
        let a0 = 1.0 + alpha;
        if a0.abs() < 1.0e-12 {
            return Self::identity();
        }
        let inv_a0 = 1.0 / a0;
        let one_minus_cos = 1.0 - cos_w;
        Self {
            b0: sanitize_f32((one_minus_cos * 0.5) * inv_a0),
            b1: sanitize_f32(one_minus_cos * inv_a0),
            b2: sanitize_f32((one_minus_cos * 0.5) * inv_a0),
            a1: sanitize_f32(-2.0 * cos_w * inv_a0),
            a2: sanitize_f32((1.0 - alpha) * inv_a0),
            z1: 0.0,
            z2: 0.0,
        }
    }

    pub fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    #[inline]
    pub fn process(&mut self, input: f32) -> f32 {
        let x = sanitize_f32(input);
        let y = sanitize_f32(self.b0 * x + self.z1);
        self.z1 = sanitize_f32(self.b1 * x - self.a1 * y + self.z2);
        self.z2 = sanitize_f32(self.b2 * x - self.a2 * y);
        y
    }
}

#[inline]
pub fn safe_sample_rate(sample_rate_hz: f32) -> f32 {
    if sample_rate_hz.is_finite() && sample_rate_hz >= 8.0 {
        sample_rate_hz
    } else {
        48_000.0
    }
}

#[inline]
fn safe_cutoff(freq_hz: f32, sample_rate_hz: f32) -> f32 {
    let max_fc = (sample_rate_hz * 0.45).max(1.0);
    if !freq_hz.is_finite() || freq_hz <= 0.5 {
        0.5_f32.min(max_fc)
    } else {
        freq_hz.min(max_fc)
    }
}

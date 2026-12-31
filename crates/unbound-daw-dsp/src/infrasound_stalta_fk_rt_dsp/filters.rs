const DENORMAL_FLOOR: f32 = 1.0e-24;
const BUTTERWORTH_Q: f32 = 0.707_106_77;

#[inline]
pub(crate) fn sanitize_sample(sample: f32) -> f32 {
    if !sample.is_finite() || sample.abs() < DENORMAL_FLOOR {
        0.0
    } else {
        sample
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct BiquadCoeffs {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
}

impl BiquadCoeffs {
    pub(crate) fn highpass(sample_rate_hz: f32, cutoff_hz: f32) -> Self {
        let omega = core::f32::consts::TAU * (cutoff_hz / sample_rate_hz);
        let cos_w = omega.cos();
        let sin_w = omega.sin();
        let alpha = sin_w / (2.0 * BUTTERWORTH_Q);
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;
        let b0 = ((1.0 + cos_w) * 0.5) * inv_a0;
        let b1 = -(1.0 + cos_w) * inv_a0;
        let b2 = b0;
        let a1 = (-2.0 * cos_w) * inv_a0;
        let a2 = (1.0 - alpha) * inv_a0;
        Self { b0, b1, b2, a1, a2 }
    }

    pub(crate) fn lowpass(sample_rate_hz: f32, cutoff_hz: f32) -> Self {
        let omega = core::f32::consts::TAU * (cutoff_hz / sample_rate_hz);
        let cos_w = omega.cos();
        let sin_w = omega.sin();
        let alpha = sin_w / (2.0 * BUTTERWORTH_Q);
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;
        let b0 = ((1.0 - cos_w) * 0.5) * inv_a0;
        let b1 = (1.0 - cos_w) * inv_a0;
        let b2 = b0;
        let a1 = (-2.0 * cos_w) * inv_a0;
        let a2 = (1.0 - alpha) * inv_a0;
        Self { b0, b1, b2, a1, a2 }
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct BiquadState {
    z1: f32,
    z2: f32,
}

impl BiquadState {
    #[inline]
    pub(crate) fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    #[inline]
    pub(crate) fn process(&mut self, input: f32, coeffs: BiquadCoeffs) -> f32 {
        let x = sanitize_sample(input);
        let y = sanitize_sample(coeffs.b0 * x + self.z1);
        self.z1 = sanitize_sample(coeffs.b1 * x - coeffs.a1 * y + self.z2);
        self.z2 = sanitize_sample(coeffs.b2 * x - coeffs.a2 * y);
        y
    }
}

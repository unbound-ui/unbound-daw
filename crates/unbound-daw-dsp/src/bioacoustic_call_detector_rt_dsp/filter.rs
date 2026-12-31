pub(crate) const DENORMAL_FLOOR: f32 = 1.0e-20;
pub(crate) const MIN_POWER_FLOOR: f32 = 1.0e-12;
pub(crate) const INITIAL_NOISE_FLOOR_VAR: f32 = 1.0e-8;

#[inline]
pub(crate) fn sanitize_sample(value: f32) -> f32 {
    if !value.is_finite() {
        return 0.0;
    }
    if value != 0.0 && value.abs() < DENORMAL_FLOOR {
        return 0.0;
    }
    value
}

#[inline]
pub(crate) fn clamp_coeff(coeff: f32) -> f32 {
    if !coeff.is_finite() {
        return 0.001;
    }
    coeff.clamp(1.0e-6, 0.5)
}

#[inline]
pub(crate) fn power_to_snr_db(signal_power: f32, noise_var: f32) -> f32 {
    let num = if signal_power.is_finite() {
        signal_power.max(MIN_POWER_FLOOR)
    } else {
        MIN_POWER_FLOOR
    };
    let den = if noise_var.is_finite() {
        noise_var.max(MIN_POWER_FLOOR)
    } else {
        MIN_POWER_FLOOR
    };
    10.0 * (num / den).log10()
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct BiquadBandpass {
    b0: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
    center_hz: f32,
}

impl BiquadBandpass {
    pub(crate) const fn silent() -> Self {
        Self {
            b0: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            z1: 0.0,
            z2: 0.0,
            center_hz: 0.0,
        }
    }

    pub(crate) fn design(sample_rate_hz: f32, low_hz: f32, high_hz: f32) -> Self {
        let nyquist = (sample_rate_hz * 0.5).max(1.0);
        let safe_low = low_hz.clamp(1.0, nyquist * 0.98);
        let safe_high = high_hz.clamp(safe_low + 0.5, nyquist * 0.99);
        let center_hz = (safe_low * safe_high).sqrt();
        let bandwidth = (safe_high - safe_low).max(1.0);
        let q = (center_hz / bandwidth).clamp(0.35, 24.0);
        let omega = core::f32::consts::TAU * center_hz / sample_rate_hz;
        let sin_w = omega.sin();
        let cos_w = omega.cos();
        let alpha = sin_w / (2.0 * q);
        let inv_a0 = 1.0 / (1.0 + alpha);

        Self {
            b0: alpha * inv_a0,
            b2: -alpha * inv_a0,
            a1: (-2.0 * cos_w) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
            z1: 0.0,
            z2: 0.0,
            center_hz,
        }
    }

    pub(crate) const fn center_hz(&self) -> f32 {
        self.center_hz
    }

    #[inline]
    pub(crate) fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    #[inline]
    pub(crate) fn process(&mut self, input: f32) -> f32 {
        let y = self.b0 * input + self.z1;
        let next_z1 = self.z2 - self.a1 * y;
        let next_z2 = self.b2 * input - self.a2 * y;
        self.z1 = sanitize_sample(next_z1);
        self.z2 = sanitize_sample(next_z2);
        sanitize_sample(y)
    }
}

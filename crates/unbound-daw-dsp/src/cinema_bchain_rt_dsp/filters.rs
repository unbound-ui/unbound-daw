use core::f32::consts::TAU;

#[inline]
pub fn flush_denormal(value: f32) -> f32 {
    if !value.is_finite() || (value != 0.0 && (value.is_subnormal() || value.abs() < 1e-24)) {
        0.0
    } else {
        value
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BiquadFilter {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

impl BiquadFilter {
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

    pub fn set_identity(&mut self) {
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

    pub fn set_peaking(&mut self, sample_rate_hz: f32, freq_hz: f32, gain_db: f32, q_factor: f32) {
        if gain_db.abs() < 1e-5 {
            self.set_identity();
            return;
        }
        let clamped_freq = freq_hz.clamp(10.0, sample_rate_hz * 0.45);
        let clamped_q = q_factor.clamp(0.1, 24.0);
        let amp = 10.0_f32.powf(gain_db * 0.025);
        let omega = TAU * clamped_freq / sample_rate_hz;
        let sin_w = omega.sin();
        let cos_w = omega.cos();
        let alpha = sin_w / (2.0 * clamped_q);

        let b0 = 1.0 + alpha * amp;
        let b1 = -2.0 * cos_w;
        let b2 = 1.0 - alpha * amp;
        let a0 = 1.0 + alpha / amp;
        let a1 = -2.0 * cos_w;
        let a2 = 1.0 - alpha / amp;
        let inv_a0 = 1.0 / a0;

        self.b0 = b0 * inv_a0;
        self.b1 = b1 * inv_a0;
        self.b2 = b2 * inv_a0;
        self.a1 = a1 * inv_a0;
        self.a2 = a2 * inv_a0;
    }

    pub fn set_high_shelf(&mut self, sample_rate_hz: f32, freq_hz: f32, gain_db: f32) {
        if gain_db.abs() < 1e-5 {
            self.set_identity();
            return;
        }
        let clamped_freq = freq_hz.clamp(100.0, sample_rate_hz * 0.45);
        let amp = 10.0_f32.powf(gain_db * 0.025);
        let omega = TAU * clamped_freq / sample_rate_hz;
        let sin_w = omega.sin();
        let cos_w = omega.cos();
        let alpha = sin_w * 0.5 * core::f32::consts::SQRT_2;
        let two_sqrt_a_alpha = 2.0 * amp.sqrt() * alpha;

        let b0 = amp * ((amp + 1.0) + (amp - 1.0) * cos_w + two_sqrt_a_alpha);
        let b1 = -2.0 * amp * ((amp - 1.0) + (amp + 1.0) * cos_w);
        let b2 = amp * ((amp + 1.0) + (amp - 1.0) * cos_w - two_sqrt_a_alpha);
        let a0 = (amp + 1.0) - (amp - 1.0) * cos_w + two_sqrt_a_alpha;
        let a1 = 2.0 * ((amp - 1.0) - (amp + 1.0) * cos_w);
        let a2 = (amp + 1.0) - (amp - 1.0) * cos_w - two_sqrt_a_alpha;
        let inv_a0 = 1.0 / a0;

        self.b0 = b0 * inv_a0;
        self.b1 = b1 * inv_a0;
        self.b2 = b2 * inv_a0;
        self.a1 = a1 * inv_a0;
        self.a2 = a2 * inv_a0;
    }

    pub fn set_low_pass(&mut self, sample_rate_hz: f32, freq_hz: f32, q_factor: f32) {
        let clamped_freq = freq_hz.clamp(10.0, sample_rate_hz * 0.45);
        let clamped_q = q_factor.clamp(0.1, 24.0);
        let omega = TAU * clamped_freq / sample_rate_hz;
        let sin_w = omega.sin();
        let cos_w = omega.cos();
        let alpha = sin_w / (2.0 * clamped_q);

        let b0 = (1.0 - cos_w) * 0.5;
        let b1 = 1.0 - cos_w;
        let b2 = (1.0 - cos_w) * 0.5;
        let a0 = 1.0 + alpha;
        let a1 = -2.0 * cos_w;
        let a2 = 1.0 - alpha;
        let inv_a0 = 1.0 / a0;

        self.b0 = b0 * inv_a0;
        self.b1 = b1 * inv_a0;
        self.b2 = b2 * inv_a0;
        self.a1 = a1 * inv_a0;
        self.a2 = a2 * inv_a0;
    }

    pub fn set_high_pass(&mut self, sample_rate_hz: f32, freq_hz: f32, q_factor: f32) {
        let clamped_freq = freq_hz.clamp(10.0, sample_rate_hz * 0.45);
        let clamped_q = q_factor.clamp(0.1, 24.0);
        let omega = TAU * clamped_freq / sample_rate_hz;
        let sin_w = omega.sin();
        let cos_w = omega.cos();
        let alpha = sin_w / (2.0 * clamped_q);

        let b0 = (1.0 + cos_w) * 0.5;
        let b1 = -(1.0 + cos_w);
        let b2 = (1.0 + cos_w) * 0.5;
        let a0 = 1.0 + alpha;
        let a1 = -2.0 * cos_w;
        let a2 = 1.0 - alpha;
        let inv_a0 = 1.0 / a0;

        self.b0 = b0 * inv_a0;
        self.b1 = b1 * inv_a0;
        self.b2 = b2 * inv_a0;
        self.a1 = a1 * inv_a0;
        self.a2 = a2 * inv_a0;
    }

    #[inline]
    pub fn process(&mut self, input: f32) -> f32 {
        let out = self.b0 * input + self.z1;
        let z1 = self.b1 * input - self.a1 * out + self.z2;
        let z2 = self.b2 * input - self.a2 * out;
        self.z1 = flush_denormal(z1);
        self.z2 = flush_denormal(z2);
        flush_denormal(out)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct LinkwitzRiley4LowPass {
    stage1: BiquadFilter,
    stage2: BiquadFilter,
}

impl LinkwitzRiley4LowPass {
    pub const fn new() -> Self {
        Self {
            stage1: BiquadFilter::identity(),
            stage2: BiquadFilter::identity(),
        }
    }

    pub fn configure(&mut self, sample_rate_hz: f32, cutoff_hz: f32) {
        let q = core::f32::consts::FRAC_1_SQRT_2;
        self.stage1.set_low_pass(sample_rate_hz, cutoff_hz, q);
        self.stage2.set_low_pass(sample_rate_hz, cutoff_hz, q);
    }

    pub fn reset(&mut self) {
        self.stage1.reset();
        self.stage2.reset();
    }

    #[inline]
    pub fn process(&mut self, input: f32) -> f32 {
        let mid = self.stage1.process(input);
        self.stage2.process(mid)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ApproxCWeightingFilter {
    hp: BiquadFilter,
    lp: BiquadFilter,
}

impl ApproxCWeightingFilter {
    pub const fn new() -> Self {
        Self {
            hp: BiquadFilter::identity(),
            lp: BiquadFilter::identity(),
        }
    }

    pub fn configure(&mut self, sample_rate_hz: f32) {
        self.hp.set_high_pass(sample_rate_hz, 31.5, 0.55);
        self.lp.set_low_pass(sample_rate_hz, 8000.0, 0.55);
    }

    pub fn reset(&mut self) {
        self.hp.reset();
        self.lp.reset();
    }

    #[inline]
    pub fn process(&mut self, input: f32) -> f32 {
        let mid = self.hp.process(input);
        self.lp.process(mid)
    }
}

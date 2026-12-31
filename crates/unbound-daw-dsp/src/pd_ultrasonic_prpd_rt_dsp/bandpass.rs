use core::f64::consts::TAU;

const STAGE_DENORMAL_FLOOR: f64 = 1.0e-30;

#[derive(Debug, Clone, Copy)]
struct BiquadStage {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl Default for BiquadStage {
    fn default() -> Self {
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
}

impl BiquadStage {
    fn configure_highpass(&mut self, sample_rate_hz: f64, cutoff_hz: f64, q: f64) {
        let clamped_fc = cutoff_hz.clamp(10.0, sample_rate_hz * 0.45);
        let w0 = TAU * clamped_fc / sample_rate_hz;
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let alpha = sin_w0 / (2.0 * q);
        let inv_a0 = 1.0 / (1.0 + alpha);

        self.b0 = ((1.0 + cos_w0) * 0.5) * inv_a0;
        self.b1 = (-(1.0 + cos_w0)) * inv_a0;
        self.b2 = ((1.0 + cos_w0) * 0.5) * inv_a0;
        self.a1 = (-2.0 * cos_w0) * inv_a0;
        self.a2 = (1.0 - alpha) * inv_a0;
    }

    fn configure_lowpass(&mut self, sample_rate_hz: f64, cutoff_hz: f64, q: f64) {
        let clamped_fc = cutoff_hz.clamp(20.0, sample_rate_hz * 0.45);
        let w0 = TAU * clamped_fc / sample_rate_hz;
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let alpha = sin_w0 / (2.0 * q);
        let inv_a0 = 1.0 / (1.0 + alpha);

        self.b0 = ((1.0 - cos_w0) * 0.5) * inv_a0;
        self.b1 = (1.0 - cos_w0) * inv_a0;
        self.b2 = ((1.0 - cos_w0) * 0.5) * inv_a0;
        self.a1 = (-2.0 * cos_w0) * inv_a0;
        self.a2 = (1.0 - alpha) * inv_a0;
    }

    #[inline]
    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    #[inline]
    fn process(&mut self, input: f64) -> f64 {
        let x = if input.is_finite() { input } else { 0.0 };
        let y = self.b0 * x + self.z1;
        let mut next_z1 = self.b1 * x - self.a1 * y + self.z2;
        let mut next_z2 = self.b2 * x - self.a2 * y;

        if !next_z1.is_finite() || next_z1.abs() < STAGE_DENORMAL_FLOOR {
            next_z1 = 0.0;
        }
        if !next_z2.is_finite() || next_z2.abs() < STAGE_DENORMAL_FLOOR {
            next_z2 = 0.0;
        }
        self.z1 = next_z1;
        self.z2 = next_z2;

        if !y.is_finite() || y.abs() < STAGE_DENORMAL_FLOOR {
            0.0
        } else {
            y
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct UltrasonicBandpass {
    hp_stage_1: BiquadStage,
    hp_stage_2: BiquadStage,
    lp_stage_1: BiquadStage,
    lp_stage_2: BiquadStage,
}

impl UltrasonicBandpass {
    const BUTTERWORTH_Q1: f64 = 0.541_196_100_146_197;
    const BUTTERWORTH_Q2: f64 = 1.306_562_964_876_376_6;

    pub fn new(sample_rate_hz: f32, highpass_hz: f32, lowpass_hz: f32) -> Self {
        let mut filter = Self::default();
        filter.configure(sample_rate_hz, highpass_hz, lowpass_hz);
        filter
    }

    pub fn configure(&mut self, sample_rate_hz: f32, highpass_hz: f32, lowpass_hz: f32) {
        let sr = (sample_rate_hz as f64).max(1_000.0);
        let hp = (highpass_hz as f64).clamp(20.0, sr * 0.45);
        let lp = (lowpass_hz as f64).clamp(hp + 10.0, sr * 0.45);

        self.hp_stage_1
            .configure_highpass(sr, hp, Self::BUTTERWORTH_Q1);
        self.hp_stage_2
            .configure_highpass(sr, hp, Self::BUTTERWORTH_Q2);
        self.lp_stage_1
            .configure_lowpass(sr, lp, Self::BUTTERWORTH_Q1);
        self.lp_stage_2
            .configure_lowpass(sr, lp, Self::BUTTERWORTH_Q2);
    }

    pub fn reset(&mut self) {
        self.hp_stage_1.reset();
        self.hp_stage_2.reset();
        self.lp_stage_1.reset();
        self.lp_stage_2.reset();
    }

    #[inline]
    pub fn process_sample(&mut self, sample: f32) -> f32 {
        let x = if sample.is_finite() {
            sample as f64
        } else {
            0.0
        };
        let y1 = self.hp_stage_1.process(x);
        let y2 = self.hp_stage_2.process(y1);
        let y3 = self.lp_stage_1.process(y2);
        let y4 = self.lp_stage_2.process(y3);
        let out = y4 as f32;
        if !out.is_finite() || out.abs() < super::params::DENORMAL_FLOOR {
            0.0
        } else {
            out
        }
    }
}

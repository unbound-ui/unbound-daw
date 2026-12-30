use core::f64::consts::PI;

use super::params::{FORENSIC_LIMITER_CEILING_DBFS, MAX_FORENSIC_NOTCH_HARMONICS};

#[derive(Debug, Clone, Copy)]
pub struct BiquadF64 {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl BiquadF64 {
    pub fn identity() -> Self {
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

    pub fn set_notch(&mut self, sample_rate_hz: f64, freq_hz: f64, q: f64) {
        if freq_hz <= 0.0 || freq_hz >= sample_rate_hz * 0.48 {
            self.b0 = 1.0;
            self.b1 = 0.0;
            self.b2 = 0.0;
            self.a1 = 0.0;
            self.a2 = 0.0;
            return;
        }
        let w0 = 2.0 * PI * freq_hz / sample_rate_hz;
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / (2.0 * q.max(0.5));
        let inv_a0 = 1.0 / (1.0 + alpha);
        self.b0 = inv_a0;
        self.b1 = (-2.0 * cos_w0) * inv_a0;
        self.b2 = inv_a0;
        self.a1 = (-2.0 * cos_w0) * inv_a0;
        self.a2 = (1.0 - alpha) * inv_a0;
    }

    pub fn set_highpass(&mut self, sample_rate_hz: f64, cutoff_hz: f64, q: f64) {
        let clamped = cutoff_hz.clamp(10.0, sample_rate_hz * 0.47);
        let w0 = 2.0 * PI * clamped / sample_rate_hz;
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / (2.0 * q.max(0.1));
        let inv_a0 = 1.0 / (1.0 + alpha);
        self.b0 = ((1.0 + cos_w0) * 0.5) * inv_a0;
        self.b1 = (-(1.0 + cos_w0)) * inv_a0;
        self.b2 = ((1.0 + cos_w0) * 0.5) * inv_a0;
        self.a1 = (-2.0 * cos_w0) * inv_a0;
        self.a2 = (1.0 - alpha) * inv_a0;
    }

    pub fn set_lowpass(&mut self, sample_rate_hz: f64, cutoff_hz: f64, q: f64) {
        let clamped = cutoff_hz.clamp(1.0, sample_rate_hz * 0.47);
        let w0 = 2.0 * PI * clamped / sample_rate_hz;
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / (2.0 * q.max(0.1));
        let inv_a0 = 1.0 / (1.0 + alpha);
        self.b0 = ((1.0 - cos_w0) * 0.5) * inv_a0;
        self.b1 = (1.0 - cos_w0) * inv_a0;
        self.b2 = ((1.0 - cos_w0) * 0.5) * inv_a0;
        self.a1 = (-2.0 * cos_w0) * inv_a0;
        self.a2 = (1.0 - alpha) * inv_a0;
    }

    pub fn set_peaking(&mut self, sample_rate_hz: f64, freq_hz: f64, q: f64, gain_db: f64) {
        if gain_db.abs() <= 1.0e-4 {
            self.b0 = 1.0;
            self.b1 = 0.0;
            self.b2 = 0.0;
            self.a1 = 0.0;
            self.a2 = 0.0;
            return;
        }
        let clamped = freq_hz.clamp(20.0, sample_rate_hz * 0.46);
        let amp = 10.0_f64.powf(gain_db / 40.0);
        let w0 = 2.0 * PI * clamped / sample_rate_hz;
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / (2.0 * q.max(0.1));
        let inv_a0 = 1.0 / (1.0 + alpha / amp);
        self.b0 = (1.0 + alpha * amp) * inv_a0;
        self.b1 = (-2.0 * cos_w0) * inv_a0;
        self.b2 = (1.0 - alpha * amp) * inv_a0;
        self.a1 = (-2.0 * cos_w0) * inv_a0;
        self.a2 = (1.0 - alpha / amp) * inv_a0;
    }

    pub fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    pub fn process_sample(&mut self, input: f64) -> f64 {
        let out = self.b0 * input + self.z1;
        self.z1 = self.b1 * input - self.a1 * out + self.z2;
        self.z2 = self.b2 * input - self.a2 * out;
        if self.z1.abs() < 1.0e-30 {
            self.z1 = 0.0;
        }
        if self.z2.abs() < 1.0e-30 {
            self.z2 = 0.0;
        }
        out
    }
}

#[derive(Debug, Clone)]
pub struct HarmonicNotchBank {
    stages: [BiquadF64; MAX_FORENSIC_NOTCH_HARMONICS],
    active_harmonics: usize,
    enabled: bool,
}

impl HarmonicNotchBank {
    pub fn new(
        sample_rate_hz: f32,
        nominal_grid_hz: f32,
        harmonics: usize,
        q: f32,
        enabled: bool,
    ) -> Self {
        let mut bank = Self {
            stages: [BiquadF64::identity(); MAX_FORENSIC_NOTCH_HARMONICS],
            active_harmonics: harmonics.min(MAX_FORENSIC_NOTCH_HARMONICS),
            enabled,
        };
        bank.configure(sample_rate_hz, nominal_grid_hz, harmonics, q, enabled);
        bank
    }

    pub fn configure(
        &mut self,
        sample_rate_hz: f32,
        nominal_grid_hz: f32,
        harmonics: usize,
        q: f32,
        enabled: bool,
    ) {
        self.active_harmonics = harmonics.min(MAX_FORENSIC_NOTCH_HARMONICS);
        self.enabled = enabled;
        let fs = sample_rate_hz as f64;
        let f0 = nominal_grid_hz as f64;
        let q64 = q as f64;
        let mut idx = 0usize;
        while idx < MAX_FORENSIC_NOTCH_HARMONICS {
            if idx < self.active_harmonics {
                let harmonic_hz = f0 * ((idx + 1) as f64);
                self.stages[idx].set_notch(fs, harmonic_hz, q64);
            } else {
                self.stages[idx].b0 = 1.0;
                self.stages[idx].b1 = 0.0;
                self.stages[idx].b2 = 0.0;
                self.stages[idx].a1 = 0.0;
                self.stages[idx].a2 = 0.0;
            }
            idx += 1;
        }
    }

    pub fn reset(&mut self) {
        let mut idx = 0usize;
        while idx < MAX_FORENSIC_NOTCH_HARMONICS {
            self.stages[idx].reset();
            idx += 1;
        }
    }

    pub fn process_sample(&mut self, input: f64) -> f64 {
        if !self.enabled || self.active_harmonics == 0 {
            return input;
        }
        let mut sample = input;
        let mut idx = 0usize;
        while idx < self.active_harmonics {
            sample = self.stages[idx].process_sample(sample);
            idx += 1;
        }
        sample
    }
}

#[derive(Debug, Clone)]
pub struct SpeechBandFilter {
    hpf: BiquadF64,
    lpf: BiquadF64,
    presence: BiquadF64,
}

impl SpeechBandFilter {
    pub fn new(sample_rate_hz: f32, hpf_hz: f32, lpf_hz: f32, presence_boost_db: f32) -> Self {
        let mut filter = Self {
            hpf: BiquadF64::identity(),
            lpf: BiquadF64::identity(),
            presence: BiquadF64::identity(),
        };
        filter.configure(sample_rate_hz, hpf_hz, lpf_hz, presence_boost_db);
        filter
    }

    pub fn configure(
        &mut self,
        sample_rate_hz: f32,
        hpf_hz: f32,
        lpf_hz: f32,
        presence_boost_db: f32,
    ) {
        let fs = sample_rate_hz as f64;
        let q_butter = core::f64::consts::FRAC_1_SQRT_2;
        self.hpf.set_highpass(fs, hpf_hz as f64, q_butter);
        self.lpf.set_lowpass(fs, lpf_hz as f64, q_butter);
        let presence_freq = 2_000.0_f64.min(fs * 0.42);
        self.presence
            .set_peaking(fs, presence_freq, 1.0, presence_boost_db as f64);
    }

    pub fn reset(&mut self) {
        self.hpf.reset();
        self.lpf.reset();
        self.presence.reset();
    }

    pub fn process_sample(&mut self, input: f64) -> f64 {
        let high = self.hpf.process_sample(input);
        let band = self.lpf.process_sample(high);
        self.presence.process_sample(band)
    }
}

#[derive(Debug, Clone)]
pub struct ForensicBrickwallLimiter {
    ceiling_lin: f32,
    release_coeff: f32,
    gain: f32,
    enabled: bool,
}

impl ForensicBrickwallLimiter {
    pub fn new(sample_rate_hz: f32, enabled: bool) -> Self {
        let ceiling_lin = 10.0_f32.powf(FORENSIC_LIMITER_CEILING_DBFS / 20.0);
        let mut limiter = Self {
            ceiling_lin,
            release_coeff: 0.999,
            gain: 1.0,
            enabled,
        };
        limiter.configure(sample_rate_hz, enabled);
        limiter
    }

    pub fn configure(&mut self, sample_rate_hz: f32, enabled: bool) {
        self.enabled = enabled;
        let release_sec = 0.08_f32;
        self.release_coeff = (-1.0 / (release_sec * sample_rate_hz.max(8_000.0))).exp();
    }

    pub fn reset(&mut self) {
        self.gain = 1.0;
    }

    pub fn process_sample(&mut self, input: f32) -> (f32, f32) {
        if !self.enabled {
            self.gain = 1.0;
            return (input, 0.0);
        }
        let abs_val = input.abs();
        let target_gain = if abs_val > self.ceiling_lin && abs_val > 1.0e-12 {
            self.ceiling_lin / abs_val
        } else {
            1.0
        };
        if target_gain < self.gain {
            self.gain = target_gain;
        } else {
            self.gain = self.release_coeff * self.gain + (1.0 - self.release_coeff) * target_gain;
        }
        let out = (input * self.gain).clamp(-self.ceiling_lin, self.ceiling_lin);
        let gr_db = if self.gain < 0.999_99 {
            -20.0 * self.gain.max(1.0e-6).log10()
        } else {
            0.0
        };
        (out, gr_db)
    }
}

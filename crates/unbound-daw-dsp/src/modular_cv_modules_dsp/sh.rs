use crate::smoother::flush_denormal;
use crate::{DeterministicRng, RenderSeed};

use super::{DEFAULT_SAMPLE_RATE_HZ, read_input, read_param, sanitize_sample_rate, write_output};

pub const SH_IN_SIGNAL: usize = 0;
pub const SH_IN_TRIGGER: usize = 1;

pub const SH_PARAM_USE_INTERNAL_NOISE: usize = 0;
pub const SH_PARAM_SLEW_MS: usize = 1;
pub const SH_PARAM_NOISE_GAIN: usize = 2;

pub const SH_OUT_HELD: usize = 0;
pub const SH_OUT_NOISE: usize = 1;

const SH_RNG_SALT: u64 = 0x5348_4D4F_4455_4C45;
const TRIGGER_THRESHOLD: f64 = 0.5;
const MAX_SLEW_MS: f64 = 500.0;
const OUTPUT_LIMIT: f64 = 10.0;

pub type SampleAndHold = ShCore;

#[derive(Debug, Clone)]
pub struct ShCore {
    sample_rate: f64,
    rng: DeterministicRng,
    held_value: f64,
    slewed_value: f64,
    prev_trigger_high: bool,
}

impl Default for ShCore {
    fn default() -> Self {
        Self::new(DEFAULT_SAMPLE_RATE_HZ, RenderSeed::new(0))
    }
}

impl ShCore {
    pub fn new(sample_rate: f32, seed: RenderSeed) -> Self {
        Self {
            sample_rate: sanitize_sample_rate(sample_rate),
            rng: DeterministicRng::derive(seed, SH_RNG_SALT),
            held_value: 0.0,
            slewed_value: 0.0,
            prev_trigger_high: false,
        }
    }

    pub fn reset(&mut self, sample_rate: f32, seed: RenderSeed) {
        self.sample_rate = sanitize_sample_rate(sample_rate);
        self.rng = DeterministicRng::derive(seed, SH_RNG_SALT);
        self.held_value = 0.0;
        self.slewed_value = 0.0;
        self.prev_trigger_high = false;
    }

    pub fn held_value(&self) -> f64 {
        self.held_value
    }

    pub fn process_sample(&mut self, inputs: &[f32], params: &[f32], outputs: &mut [f32]) {
        let use_internal_noise = read_param(params, SH_PARAM_USE_INTERNAL_NOISE, 1.0) >= 0.5;
        let slew_ms = read_param(params, SH_PARAM_SLEW_MS, 0.0).clamp(0.0, MAX_SLEW_MS);
        let noise_gain = read_param(params, SH_PARAM_NOISE_GAIN, 1.0).clamp(0.0, 2.0);

        let ext_signal = read_input(inputs, SH_IN_SIGNAL).clamp(-OUTPUT_LIMIT, OUTPUT_LIMIT);
        let trigger_high = read_input(inputs, SH_IN_TRIGGER) >= TRIGGER_THRESHOLD;

        let noise = flush_denormal(self.rng.next_f64_bipolar() * noise_gain);

        if trigger_high && !self.prev_trigger_high {
            self.held_value = if use_internal_noise {
                noise
            } else {
                ext_signal
            };
        }
        self.prev_trigger_high = trigger_high;

        if slew_ms <= 0.01 {
            self.slewed_value = self.held_value;
        } else {
            let samples = (slew_ms * 0.001 * self.sample_rate).max(1.0);
            let alpha = (1.0 - (-1.0 / samples).exp()).clamp(1e-6, 1.0);
            self.slewed_value =
                flush_denormal(self.slewed_value + (self.held_value - self.slewed_value) * alpha);
        }

        write_output(outputs, SH_OUT_HELD, self.slewed_value);
        if outputs.len() > SH_OUT_NOISE {
            write_output(outputs, SH_OUT_NOISE, noise);
        }
    }
}

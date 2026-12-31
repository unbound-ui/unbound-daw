use core::f32::consts::{PI, TAU};

use super::config::sanitize_amplitude;
use super::oae_demod::sanitize_sample;

const RAMP_DURATION_SEC: f32 = 0.01;

#[derive(Debug, Clone, Copy)]
pub struct StimulusGenerator {
    phase_f1: f32,
    phase_f2: f32,
    inc_f1: f32,
    inc_f2: f32,
    l1_amp: f32,
    l2_amp: f32,
    ramp_samples: u32,
    ramp_pos: u32,
}

impl StimulusGenerator {
    pub fn new(
        sample_rate_hz: f32,
        f1_hz: f32,
        f2_hz: f32,
        l1_amplitude: f32,
        l2_amplitude: f32,
    ) -> Self {
        let ramp_samples = (sample_rate_hz * RAMP_DURATION_SEC).round().max(1.0) as u32;
        Self {
            phase_f1: 0.0,
            phase_f2: 0.0,
            inc_f1: TAU * f1_hz / sample_rate_hz,
            inc_f2: TAU * f2_hz / sample_rate_hz,
            l1_amp: sanitize_amplitude(l1_amplitude),
            l2_amp: sanitize_amplitude(l2_amplitude),
            ramp_samples,
            ramp_pos: 0,
        }
    }

    pub fn reset(&mut self) {
        self.phase_f1 = 0.0;
        self.phase_f2 = 0.0;
        self.ramp_pos = 0;
    }

    pub fn next_sample(&mut self) -> f32 {
        let env = if self.ramp_pos < self.ramp_samples {
            let progress = (self.ramp_pos as f32) / (self.ramp_samples as f32);
            self.ramp_pos = self.ramp_pos.saturating_add(1);
            0.5 * (1.0 - (PI * progress).cos())
        } else {
            1.0
        };
        let s1 = self.l1_amp * self.phase_f1.sin();
        let s2 = self.l2_amp * self.phase_f2.sin();
        self.phase_f1 += self.inc_f1;
        if self.phase_f1 >= TAU {
            self.phase_f1 -= TAU;
        }
        self.phase_f2 += self.inc_f2;
        if self.phase_f2 >= TAU {
            self.phase_f2 -= TAU;
        }
        let (clean, _) = sanitize_sample(env * (s1 + s2));
        clean
    }
}

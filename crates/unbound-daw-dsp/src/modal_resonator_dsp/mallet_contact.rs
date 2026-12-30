use serde::{Deserialize, Serialize};

use crate::DeterministicRng;
use crate::numeric_stability::sanitize_and_flush_f32;
use crate::smoother::flush_denormal;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ExcitationKind {
    #[default]
    Mallet,
    Pluck,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MalletContactExciter {
    kind: ExcitationKind,
    active: bool,
    phase: f32,
    phase_inc: f32,
    velocity: f32,
    hardness: f32,
    hysteresis: f32,
    noise_level: f32,
    pluck_decay: f32,
    pluck_env: f32,
    lpf_state: f32,
    lpf_alpha: f32,
}

impl Default for MalletContactExciter {
    fn default() -> Self {
        Self::new()
    }
}

impl MalletContactExciter {
    pub const fn new() -> Self {
        Self {
            kind: ExcitationKind::Mallet,
            active: false,
            phase: 0.0,
            phase_inc: 0.0,
            velocity: 0.0,
            hardness: 0.5,
            hysteresis: 0.25,
            noise_level: 0.08,
            pluck_decay: 0.9,
            pluck_env: 0.0,
            lpf_state: 0.0,
            lpf_alpha: 0.5,
        }
    }

    pub fn reset(&mut self) {
        self.active = false;
        self.phase = 0.0;
        self.phase_inc = 0.0;
        self.velocity = 0.0;
        self.pluck_env = 0.0;
        self.lpf_state = 0.0;
    }

    pub fn contact_duration_ms(velocity: f32, hardness: f32) -> f32 {
        let vel = if velocity.is_finite() {
            velocity.clamp(0.01, 1.0)
        } else {
            0.5
        };
        let hard = if hardness.is_finite() {
            hardness.clamp(0.0, 1.0)
        } else {
            0.5
        };
        let base_ms = 6.0 - 5.65 * hard.powf(0.75);
        let vel_scale = vel.powf(-0.2);
        (base_ms * vel_scale).clamp(0.25, 10.0)
    }

    pub fn trigger(
        &mut self,
        kind: ExcitationKind,
        velocity: f32,
        hardness: f32,
        sample_rate: f32,
    ) {
        let vel = if velocity.is_finite() {
            velocity.clamp(0.0, 1.0)
        } else {
            0.0
        };
        if vel <= 1e-6 {
            self.reset();
            return;
        }
        let hard = if hardness.is_finite() {
            hardness.clamp(0.0, 1.0)
        } else {
            0.5
        };
        let sr = if sample_rate.is_finite() {
            sample_rate.clamp(8_000.0, 384_000.0)
        } else {
            48_000.0
        };

        self.kind = kind;
        self.velocity = vel;
        self.hardness = hard;
        self.phase = 0.0;
        self.lpf_state = 0.0;

        let cutoff_hz = (500.0 + hard * hard * (0.42 * sr - 500.0)).clamp(300.0, 0.45 * sr);
        let omega = std::f32::consts::TAU * cutoff_hz / sr;
        self.lpf_alpha = (omega / (1.0 + omega)).clamp(0.02, 0.99);

        match kind {
            ExcitationKind::Mallet => {
                let dur_ms = Self::contact_duration_ms(vel, hard);
                let contact_samples = (dur_ms * 0.001 * sr).max(2.0);
                self.phase_inc = 1.0 / contact_samples;
                self.hysteresis = 0.12 + 0.38 * (1.0 - hard);
                self.noise_level = 0.04 + 0.18 * hard;
                self.pluck_env = 0.0;
                self.pluck_decay = 0.0;
                self.active = true;
            }
            ExcitationKind::Pluck => {
                let ramp_ms = (2.2 - 1.7 * hard).clamp(0.4, 3.0);
                let ramp_samples = (ramp_ms * 0.001 * sr).max(2.0);
                self.phase_inc = 1.0 / ramp_samples;
                let tail_ms = (4.5 - 3.0 * hard).clamp(1.0, 6.0);
                self.pluck_decay = (-1.0 / (tail_ms * 0.001 * sr).max(1.0)).exp();
                self.pluck_env = vel;
                self.noise_level = 0.05 + 0.14 * hard;
                self.hysteresis = 0.0;
                self.active = true;
            }
        }
    }

    pub const fn is_active(&self) -> bool {
        self.active
    }

    pub fn next_sample(&mut self, rng: &mut DeterministicRng) -> f32 {
        if !self.active {
            return 0.0;
        }
        let raw = match self.kind {
            ExcitationKind::Mallet => {
                if self.phase >= 1.0 {
                    self.active = false;
                    self.lpf_state = 0.0;
                    return 0.0;
                }
                let u = self.phase;
                self.phase += self.phase_inc;
                let angle = std::f32::consts::PI * u;
                let disp = angle.sin().max(0.0);
                let hertz = disp * disp.sqrt();
                let damp_term = (1.0 + self.hysteresis * angle.cos()).max(0.0);
                let noise = (rng.next_f64_bipolar() as f32) * self.noise_level * disp;
                let norm = (0.35 + 0.65 * self.hardness) * self.velocity;
                norm * (hertz * damp_term + noise)
            }
            ExcitationKind::Pluck => {
                let noise = (rng.next_f64_bipolar() as f32) * self.noise_level;
                if self.phase < 1.0 {
                    let u = self.phase;
                    self.phase += self.phase_inc;
                    let ramp = if u < 0.75 {
                        u / 0.75
                    } else {
                        1.0 - (u - 0.75) / 0.25
                    };
                    self.velocity * (ramp + noise * ramp)
                } else {
                    self.pluck_env =
                        flush_denormal(f64::from(self.pluck_env * self.pluck_decay)) as f32;
                    if self.pluck_env < 1e-6 {
                        self.active = false;
                        self.pluck_env = 0.0;
                        self.lpf_state = 0.0;
                        return 0.0;
                    }
                    -0.35 * self.pluck_env * (1.0 + noise)
                }
            }
        };

        let filtered = self.lpf_state + self.lpf_alpha * (raw - self.lpf_state);
        self.lpf_state = sanitize_and_flush_f32(flush_denormal(f64::from(filtered)) as f32);
        self.lpf_state
    }
}

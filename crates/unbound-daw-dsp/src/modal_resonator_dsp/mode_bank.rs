use crate::numeric_stability::sanitize_and_flush_f32;
use crate::smoother::{DENORMAL_FLUSH_THRESHOLD, flush_denormal};

use super::eigenmodes::{MODAL_MAX_MODES, ModalGeometry, compute_mode_ratios, compute_mode_shapes};

const MAX_POLE_RADIUS: f32 = 0.999_92_f32;
const SILENCE_STATE_THRESHOLD: f32 = 1e-18_f32;
const ENERGY_SMOOTH_ALPHA: f32 = 0.02_f32;

#[derive(Debug, Clone, Copy)]
pub struct ModeBankConfig {
    pub sample_rate: f32,
    pub fundamental_hz: f32,
    pub geometry: ModalGeometry,
    pub marimba_tuning: f32,
    pub stiffness_x: f32,
    pub damping_y: f32,
    pub inharmonicity: f32,
    pub strike_pos: f32,
    pub pickup_left: f32,
    pub pickup_right: f32,
    pub mallet_hardness: f32,
    pub released: bool,
    pub release_damping: f32,
}

#[derive(Debug, Clone, Copy)]
pub struct ModalResonatorBank {
    y1: [f32; MODAL_MAX_MODES],
    y2: [f32; MODAL_MAX_MODES],
    a1: [f32; MODAL_MAX_MODES],
    a2: [f32; MODAL_MAX_MODES],
    b0: [f32; MODAL_MAX_MODES],
    gain_l: [f32; MODAL_MAX_MODES],
    gain_r: [f32; MODAL_MAX_MODES],
    mode_ratios: [f32; MODAL_MAX_MODES],
    mode_energy: [f32; MODAL_MAX_MODES],
}

impl Default for ModalResonatorBank {
    fn default() -> Self {
        Self::new()
    }
}

#[inline]
fn flush_mode_f32(value: f32) -> f32 {
    if !value.is_finite() {
        return 0.0;
    }
    let f64_flushed = flush_denormal(f64::from(value));
    if f64_flushed.abs() < DENORMAL_FLUSH_THRESHOLD {
        0.0
    } else {
        sanitize_and_flush_f32(f64_flushed as f32)
    }
}

#[inline]
fn sanitize_unit(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

impl ModalResonatorBank {
    pub const fn new() -> Self {
        Self {
            y1: [0.0; MODAL_MAX_MODES],
            y2: [0.0; MODAL_MAX_MODES],
            a1: [0.0; MODAL_MAX_MODES],
            a2: [0.0; MODAL_MAX_MODES],
            b0: [0.0; MODAL_MAX_MODES],
            gain_l: [0.0; MODAL_MAX_MODES],
            gain_r: [0.0; MODAL_MAX_MODES],
            mode_ratios: [1.0; MODAL_MAX_MODES],
            mode_energy: [0.0; MODAL_MAX_MODES],
        }
    }

    pub fn reset(&mut self) {
        self.y1 = [0.0; MODAL_MAX_MODES];
        self.y2 = [0.0; MODAL_MAX_MODES];
        self.mode_energy = [0.0; MODAL_MAX_MODES];
    }

    pub fn configure_modes(&mut self, config: &ModeBankConfig) {
        let sr = if config.sample_rate.is_finite() {
            config.sample_rate.clamp(8_000.0, 384_000.0)
        } else {
            48_000.0
        };
        let f0 = if config.fundamental_hz.is_finite() {
            config.fundamental_hz.clamp(16.0, 0.45 * sr)
        } else {
            220.0
        };
        let stiff = sanitize_unit(config.stiffness_x);
        let damp = sanitize_unit(config.damping_y);
        let inharm = sanitize_unit(config.inharmonicity);
        let marimba = sanitize_unit(config.marimba_tuning);
        let strike_pos = sanitize_unit(config.strike_pos);
        let pickup_l_pos = sanitize_unit(config.pickup_left);
        let pickup_r_pos = sanitize_unit(config.pickup_right);
        let hardness = sanitize_unit(config.mallet_hardness);
        let rel_damp = sanitize_unit(config.release_damping);

        compute_mode_ratios(
            config.geometry,
            marimba,
            stiff,
            inharm,
            &mut self.mode_ratios,
        );

        let mut strike_shapes = [0.0_f32; MODAL_MAX_MODES];
        let mut pickup_l_shapes = [0.0_f32; MODAL_MAX_MODES];
        let mut pickup_r_shapes = [0.0_f32; MODAL_MAX_MODES];

        compute_mode_shapes(config.geometry, strike_pos, 0.125, &mut strike_shapes);
        compute_mode_shapes(config.geometry, pickup_l_pos, 0.25, &mut pickup_l_shapes);
        compute_mode_shapes(config.geometry, pickup_r_pos, 0.625, &mut pickup_r_shapes);

        let nyquist_taper_start = 0.40 * sr;
        let nyquist_hard_cut = 0.48 * sr;
        let freq_clamp_max = 0.45 * sr;

        let base_decay_rate = 0.35
            + damp * 14.0
            + if config.released {
                rel_damp * 18.0
            } else {
                0.0
            };
        let high_mode_damp_slope = 0.08 + damp * 0.45 + (1.0 - stiff) * 0.25;
        let brightness_atten = 0.06 + (1.0 - hardness) * 0.42;
        let level_norm = 0.24_f32;

        for k in 0..MODAL_MAX_MODES {
            let ratio = self.mode_ratios[k];
            let freq_hz = f0 * ratio;

            if !freq_hz.is_finite() || freq_hz < 12.0 || freq_hz >= nyquist_hard_cut {
                self.a1[k] = 0.0;
                self.a2[k] = 0.0;
                self.b0[k] = 0.0;
                self.gain_l[k] = 0.0;
                self.gain_r[k] = 0.0;
                continue;
            }

            let nyq_taper = if freq_hz <= nyquist_taper_start {
                1.0
            } else {
                let t = ((freq_hz - nyquist_taper_start)
                    / (nyquist_hard_cut - nyquist_taper_start))
                    .clamp(0.0, 1.0);
                0.5 * (1.0 + (std::f32::consts::PI * t).cos())
            };

            let clamped_freq = freq_hz.min(freq_clamp_max);
            let omega = std::f32::consts::TAU * clamped_freq / sr;

            let freq_factor = (clamped_freq / 220.0).max(0.25).powf(1.1);
            let extra_nyq_damp = (1.0 - nyq_taper) * 40.0;
            let decay_rate = base_decay_rate + high_mode_damp_slope * freq_factor + extra_nyq_damp;
            let pole_radius = (-decay_rate / sr).exp().clamp(0.0, MAX_POLE_RADIUS);

            self.a1[k] = 2.0 * pole_radius * omega.cos();
            self.a2[k] = -(pole_radius * pole_radius);

            let mode_rolloff = 1.0 / (1.0 + (k as f32) * brightness_atten);
            let exc_gain = strike_shapes[k] * nyq_taper * mode_rolloff * level_norm;
            self.b0[k] = flush_mode_f32(exc_gain * pole_radius * omega.sin());
            self.gain_l[k] = pickup_l_shapes[k];
            self.gain_r[k] = pickup_r_shapes[k];
        }
    }

    pub fn process_sample(&mut self, excitation: f32) -> (f32, f32) {
        let exc = flush_mode_f32(excitation);
        let mut out_l = 0.0_f32;
        let mut out_r = 0.0_f32;

        for k in 0..MODAL_MAX_MODES {
            let y1 = self.y1[k];
            let y2 = self.y2[k];
            let raw = self.a1[k] * y1 + self.a2[k] * y2 + self.b0[k] * exc;
            let y0 = flush_mode_f32(raw);

            if y0.abs() < SILENCE_STATE_THRESHOLD && y1.abs() < SILENCE_STATE_THRESHOLD {
                self.y1[k] = 0.0;
                self.y2[k] = 0.0;
            } else {
                self.y2[k] = y1;
                self.y1[k] = y0;
            }

            let inst_energy = y0 * y0;
            let prev_e = self.mode_energy[k];
            let next_e = prev_e + ENERGY_SMOOTH_ALPHA * (inst_energy - prev_e);
            self.mode_energy[k] = flush_mode_f32(next_e);

            out_l += y0 * self.gain_l[k];
            out_r += y0 * self.gain_r[k];
        }

        (flush_mode_f32(out_l), flush_mode_f32(out_r))
    }

    pub fn is_silent(&self) -> bool {
        for k in 0..MODAL_MAX_MODES {
            if self.y1[k] != 0.0 || self.y2[k] != 0.0 {
                return false;
            }
        }
        true
    }

    pub fn total_energy(&self) -> f32 {
        let mut sum = 0.0_f32;
        for k in 0..MODAL_MAX_MODES {
            sum += self.y1[k] * self.y1[k] + self.y2[k] * self.y2[k];
        }
        flush_mode_f32(sum)
    }

    pub const fn mode_energies(&self) -> &[f32; MODAL_MAX_MODES] {
        &self.mode_energy
    }

    pub const fn mode_ratios(&self) -> &[f32; MODAL_MAX_MODES] {
        &self.mode_ratios
    }
}

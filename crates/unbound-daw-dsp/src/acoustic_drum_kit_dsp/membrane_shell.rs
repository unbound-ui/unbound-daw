use std::f32::consts::TAU;

use super::{PieceDspParams, flush_denormal, sanitize_range};

const MODE_COUNT: usize = 8;
const MEMBRANE_RATIOS: [f32; MODE_COUNT] = [1.000, 1.593, 2.136, 2.295, 2.653, 2.917, 3.155, 3.500];
const MODE_BASE_GAINS: [f32; MODE_COUNT] = [1.00, 0.58, 0.36, 0.30, 0.22, 0.16, 0.12, 0.08];
const MODE_DECAY_SCALES: [f32; MODE_COUNT] = [1.00, 0.80, 0.66, 0.60, 0.50, 0.44, 0.39, 0.33];
const MAX_POLE_RADIUS: f32 = 0.9997;
const MAX_FREQ_RATIO: f32 = 0.44;
const MIN_FREQ_HZ: f32 = 12.0;
const DEFAULT_SAMPLE_RATE: f32 = 48_000.0;
const MIN_SAMPLE_RATE: f32 = 8_000.0;
const MAX_SAMPLE_RATE: f32 = 384_000.0;
const ACTIVITY_EPSILON: f32 = 1.0e-5;

#[derive(Clone, Copy)]
struct ShellMaterialProfile {
    cavity_q: f32,
    hf_damping: f32,
    brightness: f32,
    bottom_coupling: f32,
}

#[derive(Clone, Copy)]
struct PieceProfile {
    default_tuning_hz: f32,
    cavity_ratio: f32,
    base_decay_s: f32,
    click_freq_hz: f32,
    pitch_bend_depth: f32,
    pitch_bend_decay_s: f32,
}

#[derive(Clone, Copy, Default)]
struct DampedResonator {
    y1: f32,
    y2: f32,
    a1: f32,
    a2: f32,
    b0: f32,
    base_freq_hz: f32,
    radius: f32,
    gain: f32,
}

impl DampedResonator {
    fn reset(&mut self) {
        self.y1 = 0.0;
        self.y2 = 0.0;
    }

    fn set_coeffs(&mut self, freq_hz: f32, radius: f32, sample_rate: f32) {
        let max_freq = sample_rate * MAX_FREQ_RATIO;
        let safe_freq = sanitize_range(freq_hz, MIN_FREQ_HZ, max_freq, MIN_FREQ_HZ);
        let safe_radius = sanitize_range(radius, 0.0, MAX_POLE_RADIUS, 0.95);
        let omega = TAU * safe_freq / sample_rate;
        self.a1 = 2.0 * safe_radius * omega.cos();
        self.a2 = -(safe_radius * safe_radius);
        self.b0 = omega.sin().clamp(0.02, 1.0);
        self.radius = safe_radius;
    }

    fn process(&mut self, input: f32) -> f32 {
        let y = self.b0 * input + self.a1 * self.y1 + self.a2 * self.y2;
        let clean = flush_denormal(y.clamp(-8.0, 8.0));
        self.y2 = self.y1;
        self.y1 = clean;
        clean * self.gain
    }

    fn energy(&self) -> f32 {
        self.y1.abs().max(self.y2.abs())
    }
}

fn shell_material_profile(index: u8) -> ShellMaterialProfile {
    match index {
        1 => ShellMaterialProfile {
            cavity_q: 7.2,
            hf_damping: 1.15,
            brightness: 1.18,
            bottom_coupling: 0.62,
        },
        2 => ShellMaterialProfile {
            cavity_q: 5.8,
            hf_damping: 1.30,
            brightness: 0.84,
            bottom_coupling: 0.68,
        },
        3 => ShellMaterialProfile {
            cavity_q: 9.2,
            hf_damping: 0.72,
            brightness: 1.38,
            bottom_coupling: 0.74,
        },
        4 => ShellMaterialProfile {
            cavity_q: 10.5,
            hf_damping: 0.65,
            brightness: 1.48,
            bottom_coupling: 0.76,
        },
        _ => ShellMaterialProfile {
            cavity_q: 6.5,
            hf_damping: 1.00,
            brightness: 1.00,
            bottom_coupling: 0.64,
        },
    }
}

fn piece_profile(piece_index: u8) -> PieceProfile {
    match piece_index {
        0 => PieceProfile {
            default_tuning_hz: 58.0,
            cavity_ratio: 0.62,
            base_decay_s: 0.55,
            click_freq_hz: 2_800.0,
            pitch_bend_depth: 0.42,
            pitch_bend_decay_s: 0.032,
        },
        1 => PieceProfile {
            default_tuning_hz: 185.0,
            cavity_ratio: 0.78,
            base_decay_s: 0.26,
            click_freq_hz: 4_200.0,
            pitch_bend_depth: 0.18,
            pitch_bend_decay_s: 0.018,
        },
        3 => PieceProfile {
            default_tuning_hz: 165.0,
            cavity_ratio: 0.62,
            base_decay_s: 0.42,
            click_freq_hz: 3_400.0,
            pitch_bend_depth: 0.22,
            pitch_bend_decay_s: 0.025,
        },
        4 => PieceProfile {
            default_tuning_hz: 125.0,
            cavity_ratio: 0.62,
            base_decay_s: 0.52,
            click_freq_hz: 3_000.0,
            pitch_bend_depth: 0.25,
            pitch_bend_decay_s: 0.028,
        },
        5 => PieceProfile {
            default_tuning_hz: 85.0,
            cavity_ratio: 0.62,
            base_decay_s: 0.68,
            click_freq_hz: 2_600.0,
            pitch_bend_depth: 0.28,
            pitch_bend_decay_s: 0.034,
        },
        _ => PieceProfile {
            default_tuning_hz: 145.0,
            cavity_ratio: 0.62,
            base_decay_s: 0.45,
            click_freq_hz: 3_000.0,
            pitch_bend_depth: 0.22,
            pitch_bend_decay_s: 0.025,
        },
    }
}

fn strike_radius_weight(mode_index: usize, strike_radius: f32) -> f32 {
    let sr = strike_radius.clamp(0.0, 1.0);
    match mode_index {
        0 => 1.0 - 0.35 * sr,
        1 => 0.25 + 0.85 * sr,
        2 => 0.15 + 0.95 * sr,
        3 => 0.78 - 0.20 * sr,
        4 => 0.10 + 1.05 * sr,
        5 => 0.40 + 0.65 * sr,
        6 => 0.08 + 1.15 * sr,
        _ => 0.48 + 0.32 * sr,
    }
}

pub(crate) struct MembraneShellVoice {
    sample_rate: f32,
    profile: PieceProfile,
    modes: [DampedResonator; MODE_COUNT],
    cavity: DampedResonator,
    click: DampedResonator,
    pending_impulse: f32,
    pending_click: f32,
    bend_env: f32,
    bend_decay_coeff: f32,
    active_energy: f32,
    last_material_index: u8,
    last_tuning_hz: f32,
    last_damping: f32,
}

impl MembraneShellVoice {
    pub(crate) fn new(sample_rate_hz: f32, piece_index: u8) -> Self {
        let sample_rate = sanitize_range(
            sample_rate_hz,
            MIN_SAMPLE_RATE,
            MAX_SAMPLE_RATE,
            DEFAULT_SAMPLE_RATE,
        );
        let profile = piece_profile(piece_index);
        let mut voice = Self {
            sample_rate,
            profile,
            modes: [DampedResonator::default(); MODE_COUNT],
            cavity: DampedResonator::default(),
            click: DampedResonator::default(),
            pending_impulse: 0.0,
            pending_click: 0.0,
            bend_env: 0.0,
            bend_decay_coeff: 0.999,
            active_energy: 0.0,
            last_material_index: 0,
            last_tuning_hz: profile.default_tuning_hz,
            last_damping: 0.45,
        };
        voice.configure_tuning(profile.default_tuning_hz, 0.45, 0, 0.2);
        voice.update_bend_decay();
        voice
    }

    pub(crate) fn set_sample_rate(&mut self, sample_rate_hz: f32) {
        self.sample_rate = sanitize_range(
            sample_rate_hz,
            MIN_SAMPLE_RATE,
            MAX_SAMPLE_RATE,
            DEFAULT_SAMPLE_RATE,
        );
        self.update_bend_decay();
        self.configure_tuning(
            self.last_tuning_hz,
            self.last_damping,
            self.last_material_index,
            0.2,
        );
    }

    pub(crate) fn reset(&mut self) {
        for mode in &mut self.modes {
            mode.reset();
        }
        self.cavity.reset();
        self.click.reset();
        self.pending_impulse = 0.0;
        self.pending_click = 0.0;
        self.bend_env = 0.0;
        self.active_energy = 0.0;
    }

    pub(crate) fn trigger(&mut self, velocity: f32, strike_radius: f32, params: &PieceDspParams) {
        let vel = sanitize_range(velocity, 0.0, 1.0, 0.0);
        if vel <= 0.0 || params.muted {
            return;
        }
        let radius = sanitize_range(strike_radius, 0.0, 1.0, 0.25);
        let tuning = sanitize_range(
            params.tuning_hz,
            25.0,
            1_200.0,
            self.profile.default_tuning_hz,
        );
        let damping = sanitize_range(params.damping, 0.0, 1.0, 0.45);
        let material_index = params.shell_material_index.min(4);
        self.configure_tuning(tuning, damping, material_index, radius);
        let vel_curve = vel.powf(1.25);
        self.pending_impulse = (self.pending_impulse + vel_curve).clamp(0.0, 1.8);
        let rim_factor = 0.18 + 0.82 * radius;
        self.pending_click = (self.pending_click + vel_curve * rim_factor).clamp(0.0, 1.8);
        self.bend_env = vel * self.profile.pitch_bend_depth;
        self.update_bend_decay();
        self.active_energy = self.active_energy.max(vel_curve);
    }

    pub(crate) fn process_sample(&mut self, params: &PieceDspParams) -> (f32, f32) {
        if params.muted || !self.is_active() {
            return (0.0, 0.0);
        }
        let material = shell_material_profile(params.shell_material_index.min(4));
        let impulse = self.pending_impulse;
        let click_impulse = self.pending_click;
        self.pending_impulse = 0.0;
        self.pending_click = 0.0;

        let bend_scale = 1.0 + self.bend_env;
        if self.bend_env > 1.0e-4 {
            for mode in &mut self.modes {
                mode.set_coeffs(
                    mode.base_freq_hz * bend_scale,
                    mode.radius,
                    self.sample_rate,
                );
            }
            self.bend_env = flush_denormal(self.bend_env * self.bend_decay_coeff);
        } else {
            self.bend_env = 0.0;
        }

        let mut membrane_sum = 0.0_f32;
        let mut max_state = 0.0_f32;
        for mode in &mut self.modes {
            let sample = mode.process(impulse);
            membrane_sum += sample;
            max_state = max_state.max(mode.energy());
        }

        let cavity_out = self.cavity.process(impulse * 0.85 + membrane_sum * 0.08);
        let click_out = self.click.process(click_impulse);
        max_state = max_state.max(self.cavity.energy()).max(self.click.energy());

        let top_raw = (membrane_sum * 0.42 + cavity_out * 0.34 + click_out * 0.45)
            * (0.85 + 0.15 * material.brightness);
        let bottom_raw = membrane_sum * 0.36 * material.bottom_coupling
            + cavity_out * 0.44
            + click_out * 0.08 * material.brightness;

        let top_signal = flush_denormal(top_raw.clamp(-4.0, 4.0));
        let bottom_signal = flush_denormal(bottom_raw.clamp(-4.0, 4.0));
        self.active_energy =
            flush_denormal(max_state.max(top_signal.abs()).max(bottom_signal.abs()));
        (top_signal, bottom_signal)
    }

    pub(crate) fn is_active(&self) -> bool {
        self.active_energy > ACTIVITY_EPSILON
            || self.pending_impulse > ACTIVITY_EPSILON
            || self.pending_click > ACTIVITY_EPSILON
    }

    fn update_bend_decay(&mut self) {
        let tau = self.profile.pitch_bend_decay_s.max(0.004);
        self.bend_decay_coeff = (-1.0 / (tau * self.sample_rate)).exp().clamp(0.0, 0.9999);
    }

    fn configure_tuning(
        &mut self,
        tuning_hz: f32,
        damping: f32,
        material_index: u8,
        strike_radius: f32,
    ) {
        self.last_tuning_hz = tuning_hz;
        self.last_damping = damping;
        self.last_material_index = material_index;
        let material = shell_material_profile(material_index);
        let max_freq = self.sample_rate * MAX_FREQ_RATIO;
        let base_decay = (self.profile.base_decay_s * (1.28 - 0.86 * damping)).max(0.025);

        for (i, ((mode, &ratio), (&base_gain, &decay_scale))) in self
            .modes
            .iter_mut()
            .zip(MEMBRANE_RATIOS.iter())
            .zip(MODE_BASE_GAINS.iter().zip(MODE_DECAY_SCALES.iter()))
            .enumerate()
        {
            let freq = (tuning_hz * ratio).clamp(MIN_FREQ_HZ, max_freq);
            let mode_hf_factor = 1.0 + (i as f32) * 0.14 * material.hf_damping;
            let mode_decay = (base_decay * decay_scale / mode_hf_factor).max(0.015);
            let radius = (-1.0 / (mode_decay * self.sample_rate))
                .exp()
                .clamp(0.0, MAX_POLE_RADIUS);
            let sr_weight = strike_radius_weight(i, strike_radius);
            let brightness_tilt = if i >= 2 { material.brightness } else { 1.0 };
            mode.base_freq_hz = freq;
            mode.gain = base_gain * sr_weight * brightness_tilt;
            mode.set_coeffs(freq, radius, self.sample_rate);
        }

        let cavity_freq = (tuning_hz * self.profile.cavity_ratio).clamp(MIN_FREQ_HZ, max_freq);
        let cavity_decay = (base_decay * 0.14 * material.cavity_q).clamp(0.04, 1.4);
        let cavity_radius = (-1.0 / (cavity_decay * self.sample_rate))
            .exp()
            .clamp(0.0, MAX_POLE_RADIUS);
        self.cavity.base_freq_hz = cavity_freq;
        self.cavity.gain = 0.92;
        self.cavity
            .set_coeffs(cavity_freq, cavity_radius, self.sample_rate);

        let click_freq = (self.profile.click_freq_hz * (0.85 + 0.25 * material.brightness))
            .clamp(400.0, max_freq);
        let click_radius = (-1.0 / (0.0022 * self.sample_rate)).exp().clamp(0.0, 0.992);
        self.click.base_freq_hz = click_freq;
        self.click.gain = 0.55 * material.brightness;
        self.click
            .set_coeffs(click_freq, click_radius, self.sample_rate);
    }
}

use std::f32::consts::TAU;

use super::{PieceDspParams, flush_denormal, sanitize_range};

const MODE_COUNT: usize = 12;
const CYMBAL_RATIOS: [f32; MODE_COUNT] = [
    1.000, 1.414, 1.732, 2.091, 2.473, 2.891, 3.317, 3.812, 4.391, 5.107, 5.931, 6.847,
];
const MODE_BASE_GAINS: [f32; MODE_COUNT] = [
    0.65, 0.52, 0.48, 0.44, 0.40, 0.36, 0.32, 0.28, 0.24, 0.20, 0.16, 0.13,
];
const MODE_DECAY_SCALES: [f32; MODE_COUNT] = [
    1.00, 0.94, 0.88, 0.82, 0.76, 0.70, 0.65, 0.60, 0.55, 0.50, 0.45, 0.40,
];
const INITIAL_SEED: u64 = 0xC7B1_4E83_91A5_2D07;
const DEFAULT_SAMPLE_RATE: f32 = 48_000.0;
const MIN_SAMPLE_RATE: f32 = 8_000.0;
const MAX_SAMPLE_RATE: f32 = 384_000.0;
const MAX_POLE_RADIUS: f32 = 0.9997;
const MAX_FREQ_RATIO: f32 = 0.44;
const MIN_CHOKE_MS: f32 = 2.0;
const MAX_CHOKE_MS: f32 = 500.0;
const DEFAULT_CHOKE_MS: f32 = 25.0;
const ACTIVITY_EPSILON: f32 = 1.0e-5;

#[derive(Clone, Copy)]
struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    fn reset(&mut self, seed: u64) {
        self.state = seed;
    }

    fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn next_bipolar(&mut self) -> f32 {
        let bits = (self.next_u64() >> 40) as f32;
        bits * (2.0 / 16_777_215.0) - 1.0
    }
}

#[derive(Clone, Copy, Default)]
struct MetallicResonator {
    y1: f32,
    y2: f32,
    a1: f32,
    a2: f32,
    b0: f32,
    gain: f32,
}

impl MetallicResonator {
    fn reset(&mut self) {
        self.y1 = 0.0;
        self.y2 = 0.0;
    }

    fn set_coeffs(&mut self, freq_hz: f32, radius: f32, sample_rate: f32) {
        let max_freq = sample_rate * MAX_FREQ_RATIO;
        let safe_freq = sanitize_range(freq_hz, 120.0, max_freq, 1_200.0);
        let safe_radius = sanitize_range(radius, 0.0, MAX_POLE_RADIUS, 0.96);
        let omega = TAU * safe_freq / sample_rate;
        self.a1 = 2.0 * safe_radius * omega.cos();
        self.a2 = -(safe_radius * safe_radius);
        self.b0 = (1.0 - safe_radius).clamp(0.002, 0.5);
    }

    fn process(&mut self, input: f32) -> f32 {
        let y = self.b0 * input + self.a1 * self.y1 + self.a2 * self.y2;
        let clean = flush_denormal(y.clamp(-6.0, 6.0));
        self.y2 = self.y1;
        self.y1 = clean;
        clean * self.gain
    }

    fn energy(&self) -> f32 {
        self.y1.abs().max(self.y2.abs())
    }
}

pub(crate) struct CymbalHiHatVoice {
    sample_rate: f32,
    piece_index: u8,
    prng: SplitMix64,
    modes: [MetallicResonator; MODE_COUNT],
    hp_prev_in: f32,
    hp_prev_out: f32,
    hp_alpha: f32,
    noise_env: f32,
    noise_decay_coeff: f32,
    pending_impulse: f32,
    choke_gain: f32,
    choke_decay_coeff: f32,
    choke_active: bool,
    active_openness: f32,
    last_tuning_hz: f32,
    last_damping: f32,
    active_energy: f32,
}

impl CymbalHiHatVoice {
    pub(crate) fn new(sample_rate_hz: f32, piece_index: u8) -> Self {
        let sample_rate = sanitize_range(
            sample_rate_hz,
            MIN_SAMPLE_RATE,
            MAX_SAMPLE_RATE,
            DEFAULT_SAMPLE_RATE,
        );
        let default_tuning = match piece_index {
            2 => 420.0,
            6 => 340.0,
            _ => 480.0,
        };
        let mut voice = Self {
            sample_rate,
            piece_index,
            prng: SplitMix64::new(INITIAL_SEED ^ (u64::from(piece_index) * 0x9E37_79B9)),
            modes: [MetallicResonator::default(); MODE_COUNT],
            hp_prev_in: 0.0,
            hp_prev_out: 0.0,
            hp_alpha: 0.85,
            noise_env: 0.0,
            noise_decay_coeff: 0.999,
            pending_impulse: 0.0,
            choke_gain: 1.0,
            choke_decay_coeff: 1.0,
            choke_active: false,
            active_openness: 0.25,
            last_tuning_hz: default_tuning,
            last_damping: 0.35,
            active_energy: 0.0,
        };
        voice.update_hp_filter();
        voice.configure_modes(default_tuning, 0.35, 0.25, 0.5);
        voice
    }

    pub(crate) fn set_sample_rate(&mut self, sample_rate_hz: f32) {
        self.sample_rate = sanitize_range(
            sample_rate_hz,
            MIN_SAMPLE_RATE,
            MAX_SAMPLE_RATE,
            DEFAULT_SAMPLE_RATE,
        );
        self.update_hp_filter();
        self.configure_modes(
            self.last_tuning_hz,
            self.last_damping,
            self.active_openness,
            0.5,
        );
    }

    pub(crate) fn reset(&mut self) {
        self.prng
            .reset(INITIAL_SEED ^ (u64::from(self.piece_index) * 0x9E37_79B9));
        for mode in &mut self.modes {
            mode.reset();
        }
        self.hp_prev_in = 0.0;
        self.hp_prev_out = 0.0;
        self.noise_env = 0.0;
        self.pending_impulse = 0.0;
        self.choke_gain = 1.0;
        self.choke_decay_coeff = 1.0;
        self.choke_active = false;
        self.active_energy = 0.0;
    }

    pub(crate) fn trigger(
        &mut self,
        velocity: f32,
        strike_radius: f32,
        hihat_openness: f32,
        params: &PieceDspParams,
    ) {
        let vel = sanitize_range(velocity, 0.0, 1.0, 0.0);
        if vel <= 0.0 || params.muted {
            return;
        }
        let radius = sanitize_range(strike_radius, 0.0, 1.0, 0.5);
        let default_tuning = match self.piece_index {
            2 => 420.0,
            6 => 340.0,
            _ => 480.0,
        };
        let tuning = sanitize_range(params.tuning_hz, 150.0, 2_500.0, default_tuning);
        let damping = sanitize_range(params.damping, 0.0, 1.0, 0.35);
        let openness = if self.piece_index == 2 {
            sanitize_range(hihat_openness, 0.0, 1.0, 0.25)
        } else {
            1.0
        };
        self.active_openness = openness;
        self.choke_active = false;
        self.choke_gain = 1.0;
        self.choke_decay_coeff = 1.0;
        self.configure_modes(tuning, damping, openness, radius);

        let vel_curve = vel.powf(1.15);
        self.pending_impulse = (self.pending_impulse + vel_curve).clamp(0.0, 1.8);
        self.noise_env = (self.noise_env + vel_curve * (0.75 + 0.35 * radius)).clamp(0.0, 1.8);
        self.active_energy = self.active_energy.max(vel_curve);
    }

    pub(crate) fn choke(&mut self, decay_ms: f32) {
        let ms = sanitize_range(decay_ms, MIN_CHOKE_MS, MAX_CHOKE_MS, DEFAULT_CHOKE_MS);
        let tau_s = (ms * 0.001) * 0.35;
        self.choke_decay_coeff = (-1.0 / (tau_s * self.sample_rate)).exp().clamp(0.0, 0.9995);
        self.choke_active = true;
    }

    pub(crate) fn process_sample(&mut self, params: &PieceDspParams) -> f32 {
        if params.muted || !self.is_active() {
            return 0.0;
        }
        let impulse = self.pending_impulse;
        self.pending_impulse = 0.0;

        let raw_noise = self.prng.next_bipolar();
        let hp_noise =
            flush_denormal(self.hp_alpha * (self.hp_prev_out + raw_noise - self.hp_prev_in));
        self.hp_prev_in = flush_denormal(raw_noise);
        self.hp_prev_out = hp_noise;

        let noise_drive = hp_noise * self.noise_env;
        self.noise_env = flush_denormal(self.noise_env * self.noise_decay_coeff);

        let excit = impulse * 1.4 + noise_drive * 0.65;
        let mut modal_sum = 0.0_f32;
        let mut max_state = 0.0_f32;
        for mode in &mut self.modes {
            modal_sum += mode.process(excit);
            max_state = max_state.max(mode.energy());
        }

        if self.choke_active {
            self.choke_gain = flush_denormal(self.choke_gain * self.choke_decay_coeff);
            self.noise_env = flush_denormal(self.noise_env * self.choke_decay_coeff);
            if self.choke_gain <= ACTIVITY_EPSILON {
                for mode in &mut self.modes {
                    mode.reset();
                }
                self.noise_env = 0.0;
                self.active_energy = 0.0;
                return 0.0;
            }
        }

        let combined = (modal_sum * 0.55 + noise_drive * 0.48) * self.choke_gain;
        let out = flush_denormal(combined.clamp(-4.0, 4.0));
        self.active_energy =
            flush_denormal(max_state.max(self.noise_env).max(out.abs()) * self.choke_gain);
        out
    }

    pub(crate) fn is_active(&self) -> bool {
        self.active_energy > ACTIVITY_EPSILON
            || self.noise_env > ACTIVITY_EPSILON
            || self.pending_impulse > ACTIVITY_EPSILON
    }

    fn update_hp_filter(&mut self) {
        let cutoff_hz = match self.piece_index {
            2 => 3_600.0,
            6 => 2_200.0,
            _ => 2_800.0,
        };
        self.hp_alpha = (-TAU * cutoff_hz / self.sample_rate)
            .exp()
            .clamp(0.0, 0.999);
    }

    fn configure_modes(&mut self, tuning_hz: f32, damping: f32, openness: f32, strike_radius: f32) {
        self.last_tuning_hz = tuning_hz;
        self.last_damping = damping;
        let max_freq = self.sample_rate * MAX_FREQ_RATIO;
        let base_decay_s = match self.piece_index {
            2 => 0.032 + openness.powf(1.6) * 0.88,
            6 => 1.35 * (1.25 - 0.75 * damping),
            _ => 1.15 * (1.25 - 0.72 * damping),
        }
        .max(0.02);

        let noise_decay_s = match self.piece_index {
            2 => (0.024 + openness.powf(1.5) * 0.62).max(0.015),
            6 => (0.85 * (1.2 - 0.6 * damping)).max(0.08),
            _ => (0.48 * (1.2 - 0.6 * damping)).max(0.06),
        };
        self.noise_decay_coeff = (-1.0 / (noise_decay_s * self.sample_rate))
            .exp()
            .clamp(0.0, 0.9998);

        for (i, ((mode, &ratio), (&base_gain, &decay_scale))) in self
            .modes
            .iter_mut()
            .zip(CYMBAL_RATIOS.iter())
            .zip(MODE_BASE_GAINS.iter().zip(MODE_DECAY_SCALES.iter()))
            .enumerate()
        {
            let freq = (tuning_hz * ratio * 1.45).clamp(180.0, max_freq);
            let mode_decay = (base_decay_s * decay_scale).max(0.012);
            let radius = (-1.0 / (mode_decay * self.sample_rate))
                .exp()
                .clamp(0.0, MAX_POLE_RADIUS);
            let edge_boost = if i >= 5 {
                0.75 + 0.55 * strike_radius
            } else {
                1.1 - 0.25 * strike_radius
            };
            mode.gain = base_gain * edge_boost;
            mode.set_coeffs(freq, radius, self.sample_rate);
        }
    }
}

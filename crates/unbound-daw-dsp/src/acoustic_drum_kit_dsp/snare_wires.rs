use std::f32::consts::TAU;

use super::{flush_denormal, sanitize_range};

const INITIAL_SEED: u64 = 0x5A3C_9E17_2B4D_8061;
const DEFAULT_SAMPLE_RATE: f32 = 48_000.0;
const MIN_SAMPLE_RATE: f32 = 8_000.0;
const MAX_SAMPLE_RATE: f32 = 384_000.0;
const MAX_POLE_RADIUS: f32 = 0.9997;
const MAX_FREQ_RATIO: f32 = 0.44;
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
struct BandPassResonator {
    y1: f32,
    y2: f32,
    a1: f32,
    a2: f32,
    b0: f32,
}

impl BandPassResonator {
    fn reset(&mut self) {
        self.y1 = 0.0;
        self.y2 = 0.0;
    }

    fn set_coeffs(&mut self, freq_hz: f32, radius: f32, sample_rate: f32) {
        let max_freq = sample_rate * MAX_FREQ_RATIO;
        let safe_freq = sanitize_range(freq_hz, 80.0, max_freq, 2_000.0);
        let safe_radius = sanitize_range(radius, 0.0, MAX_POLE_RADIUS, 0.85);
        let omega = TAU * safe_freq / sample_rate;
        self.a1 = 2.0 * safe_radius * omega.cos();
        self.a2 = -(safe_radius * safe_radius);
        self.b0 = (1.0 - safe_radius).clamp(0.01, 1.0);
    }

    fn process(&mut self, input: f32) -> f32 {
        let y = self.b0 * input + self.a1 * self.y1 + self.a2 * self.y2;
        let clean = flush_denormal(y.clamp(-6.0, 6.0));
        self.y2 = self.y1;
        self.y1 = clean;
        clean
    }

    fn energy(&self) -> f32 {
        self.y1.abs().max(self.y2.abs())
    }
}

pub(crate) struct SnareWireResonator {
    sample_rate: f32,
    prng: SplitMix64,
    bp_body: BandPassResonator,
    bp_sizzle: BandPassResonator,
    lf_state: f32,
    lf_coeff: f32,
    lf_env: f32,
    lf_attack_coeff: f32,
    lf_release_coeff: f32,
    direct_env: f32,
    direct_decay_coeff: f32,
    symp_env: f32,
    symp_release_coeff: f32,
    rattle_mod_state: f32,
    last_tension: f32,
}

impl SnareWireResonator {
    pub(crate) fn new(sample_rate_hz: f32) -> Self {
        let sample_rate = sanitize_range(
            sample_rate_hz,
            MIN_SAMPLE_RATE,
            MAX_SAMPLE_RATE,
            DEFAULT_SAMPLE_RATE,
        );
        let mut res = Self {
            sample_rate,
            prng: SplitMix64::new(INITIAL_SEED),
            bp_body: BandPassResonator::default(),
            bp_sizzle: BandPassResonator::default(),
            lf_state: 0.0,
            lf_coeff: 0.0,
            lf_env: 0.0,
            lf_attack_coeff: 0.0,
            lf_release_coeff: 0.0,
            direct_env: 0.0,
            direct_decay_coeff: 0.999,
            symp_env: 0.0,
            symp_release_coeff: 0.999,
            rattle_mod_state: 0.0,
            last_tension: 0.5,
        };
        res.update_time_constants();
        res.update_filters(0.5);
        res
    }

    pub(crate) fn set_sample_rate(&mut self, sample_rate_hz: f32) {
        self.sample_rate = sanitize_range(
            sample_rate_hz,
            MIN_SAMPLE_RATE,
            MAX_SAMPLE_RATE,
            DEFAULT_SAMPLE_RATE,
        );
        self.update_time_constants();
        self.update_filters(self.last_tension);
    }

    pub(crate) fn reset(&mut self) {
        self.prng.reset(INITIAL_SEED);
        self.bp_body.reset();
        self.bp_sizzle.reset();
        self.lf_state = 0.0;
        self.lf_env = 0.0;
        self.direct_env = 0.0;
        self.symp_env = 0.0;
        self.rattle_mod_state = 0.0;
    }

    pub(crate) fn trigger_direct(&mut self, velocity: f32, tension: f32) {
        let vel = sanitize_range(velocity, 0.0, 1.0, 0.0);
        if vel <= 0.0 {
            return;
        }
        let safe_tension = sanitize_range(tension, 0.0, 1.0, 0.5);
        self.update_filters(safe_tension);
        let decay_s = (0.34 - 0.19 * safe_tension).max(0.06);
        self.direct_decay_coeff = (-1.0 / (decay_s * self.sample_rate))
            .exp()
            .clamp(0.0, 0.9999);
        self.direct_env = (self.direct_env + vel.powf(1.15)).clamp(0.0, 1.6);
    }

    pub(crate) fn process_sample(
        &mut self,
        kick_signal: f32,
        floor_tom_signal: f32,
        snare_tension: f32,
        sympathetic_gain: f32,
    ) -> (f32, f32) {
        let tension = sanitize_range(snare_tension, 0.0, 1.0, 0.5);
        if (tension - self.last_tension).abs() > 0.01 {
            self.update_filters(tension);
        }

        let symp_gain = sanitize_range(sympathetic_gain, 0.0, 2.0, 0.0);
        let sympathetic_level = if symp_gain <= 0.0 {
            self.lf_state = 0.0;
            self.lf_env = 0.0;
            self.symp_env = 0.0;
            0.0
        } else {
            let kick = sanitize_range(kick_signal, -4.0, 4.0, 0.0);
            let floor_tom = sanitize_range(floor_tom_signal, -4.0, 4.0, 0.0);
            let lf_input = kick + floor_tom * 0.85;
            self.lf_state =
                flush_denormal(self.lf_state + self.lf_coeff * (lf_input - self.lf_state));
            let rectified = self.lf_state.abs();
            let env_coeff = if rectified > self.lf_env {
                self.lf_attack_coeff
            } else {
                self.lf_release_coeff
            };
            self.lf_env = flush_denormal(env_coeff * self.lf_env + (1.0 - env_coeff) * rectified);
            let tension_sensitivity = 1.15 - 0.35 * tension;
            let exc = ((self.lf_env - 0.008).max(0.0) * symp_gain * tension_sensitivity * 1.4)
                .clamp(0.0, 1.0);
            if exc > self.symp_env {
                self.symp_env = exc;
            } else {
                self.symp_env = flush_denormal(self.symp_env * self.symp_release_coeff);
            }
            flush_denormal(self.symp_env.max(exc).clamp(0.0, 1.0))
        };

        self.direct_env = flush_denormal(self.direct_env * self.direct_decay_coeff);
        let rattle_drive = (self.direct_env + self.symp_env * 0.78).clamp(0.0, 2.0);
        if rattle_drive <= ACTIVITY_EPSILON
            && self.bp_body.energy() <= ACTIVITY_EPSILON
            && self.bp_sizzle.energy() <= ACTIVITY_EPSILON
        {
            return (0.0, sympathetic_level);
        }

        let noise = self.prng.next_bipolar();
        self.rattle_mod_state = flush_denormal(self.rattle_mod_state * 0.92 + noise.abs() * 0.08);
        let micro_buzz = (0.48 + 0.52 * self.rattle_mod_state) * noise;
        let excited = micro_buzz * rattle_drive * (1.0 + 0.25 * tension);
        let body = self.bp_body.process(excited);
        let sizzle = self.bp_sizzle.process(excited * (0.65 + 0.60 * tension));
        let wire_audio = flush_denormal((body * 0.72 + sizzle * 0.88).clamp(-4.0, 4.0));
        (wire_audio, sympathetic_level)
    }

    pub(crate) fn is_active(&self) -> bool {
        self.direct_env > ACTIVITY_EPSILON
            || self.symp_env > ACTIVITY_EPSILON
            || self.bp_body.energy() > ACTIVITY_EPSILON
            || self.bp_sizzle.energy() > ACTIVITY_EPSILON
    }

    fn update_time_constants(&mut self) {
        self.lf_coeff = (1.0 - (-TAU * 180.0 / self.sample_rate).exp()).clamp(0.001, 0.95);
        self.lf_attack_coeff = (-1.0 / (0.002 * self.sample_rate)).exp().clamp(0.0, 0.999);
        self.lf_release_coeff = (-1.0 / (0.055 * self.sample_rate)).exp().clamp(0.0, 0.9999);
        self.symp_release_coeff = (-1.0 / (0.085 * self.sample_rate)).exp().clamp(0.0, 0.9999);
        let decay_s = (0.34 - 0.19 * self.last_tension).max(0.06);
        self.direct_decay_coeff = (-1.0 / (decay_s * self.sample_rate))
            .exp()
            .clamp(0.0, 0.9999);
    }

    fn update_filters(&mut self, tension: f32) {
        self.last_tension = tension;
        let body_freq = 1_900.0 + 3_200.0 * tension;
        let sizzle_freq = 3_900.0 + 4_600.0 * tension;
        let body_radius = 0.78 + 0.14 * tension;
        let sizzle_radius = 0.72 + 0.16 * tension;
        self.bp_body
            .set_coeffs(body_freq, body_radius, self.sample_rate);
        self.bp_sizzle
            .set_coeffs(sizzle_freq, sizzle_radius, self.sample_rate);
    }
}

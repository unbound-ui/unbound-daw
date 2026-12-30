use std::f64::consts::{FRAC_1_SQRT_2, TAU};

use crate::smoother::flush_denormal;
use crate::{DeterministicRng, RenderSeed};

use super::filters::{BiquadSvf, PadTransientShaper, ZeroClickChokeGate, soft_clip_tanh};
use super::{DEFAULT_CHOKE_FADE_MS, DrumVoiceModel, DrumVoiceParams};

const METAL_CLUSTER_RATIOS: [f64; 6] = [205.3, 304.4, 369.6, 522.7, 540.0, 800.0];
const CLAP_BURST_OFFSETS_MS: [f64; 3] = [0.0, 11.0, 22.0];
const SILENCE_FLOOR: f64 = 1e-5;

#[derive(Debug, Clone, Copy)]
pub(crate) struct DrumVoiceSlot {
    active: bool,
    pad_index: u8,
    choke_group: u8,
    age_samples: u64,
    sample_rate: f64,
    velocity: f64,
    params: DrumVoiceParams,
    rng: DeterministicRng,
    transient_shaper: PadTransientShaper,
    choke_gate: ZeroClickChokeGate,
    phase_main: f64,
    phase_aux: f64,
    metal_phases: [f64; 6],
    amp_env: f64,
    amp_decay_mul: f64,
    body_env: f64,
    body_decay_mul: f64,
    pitch_env: f64,
    pitch_decay_mul: f64,
    click_env: f64,
    click_decay_mul: f64,
    attack_cursor: usize,
    attack_frames: usize,
    clap_burst_frames: [usize; 3],
    clap_tail_start: usize,
    svf_primary: BiquadSvf,
    svf_secondary: BiquadSvf,
    left_gain: f64,
    right_gain: f64,
    last_abs_output: f64,
}

impl DrumVoiceSlot {
    pub(crate) fn new(sample_rate: f32, seed: RenderSeed, slot_index: usize) -> Self {
        let sr = f64::from(if sample_rate.is_finite() {
            sample_rate.max(8000.0)
        } else {
            48_000.0
        });
        Self {
            active: false,
            pad_index: 0,
            choke_group: 0,
            age_samples: 0,
            sample_rate: sr,
            velocity: 0.0,
            params: DrumVoiceParams::default(),
            rng: DeterministicRng::derive(seed, (slot_index as u64).wrapping_add(1)),
            transient_shaper: PadTransientShaper::new(sr as f32),
            choke_gate: ZeroClickChokeGate::new(sr as f32, DEFAULT_CHOKE_FADE_MS),
            phase_main: 0.0,
            phase_aux: 0.0,
            metal_phases: [0.0; 6],
            amp_env: 0.0,
            amp_decay_mul: 0.999,
            body_env: 0.0,
            body_decay_mul: 0.999,
            pitch_env: 0.0,
            pitch_decay_mul: 0.99,
            click_env: 0.0,
            click_decay_mul: 0.98,
            attack_cursor: 0,
            attack_frames: 16,
            clap_burst_frames: [0, 528, 1056],
            clap_tail_start: 1584,
            svf_primary: BiquadSvf::new(sr, 1200.0, 0.707),
            svf_secondary: BiquadSvf::new(sr, 6000.0, 0.707),
            left_gain: FRAC_1_SQRT_2,
            right_gain: FRAC_1_SQRT_2,
            last_abs_output: 0.0,
        }
    }

    pub(crate) fn reset(&mut self, seed: RenderSeed, slot_index: usize) {
        self.active = false;
        self.pad_index = 0;
        self.choke_group = 0;
        self.age_samples = 0;
        self.velocity = 0.0;
        self.rng = DeterministicRng::derive(seed, (slot_index as u64).wrapping_add(1));
        self.transient_shaper.reset();
        self.choke_gate.reset();
        self.phase_main = 0.0;
        self.phase_aux = 0.0;
        self.metal_phases = [0.0; 6];
        self.amp_env = 0.0;
        self.body_env = 0.0;
        self.pitch_env = 0.0;
        self.click_env = 0.0;
        self.attack_cursor = 0;
        self.svf_primary.reset();
        self.svf_secondary.reset();
        self.last_abs_output = 0.0;
    }

    pub(crate) const fn is_active(&self) -> bool {
        self.active
    }

    pub(crate) const fn pad_index(&self) -> u8 {
        self.pad_index
    }

    pub(crate) const fn choke_group(&self) -> u8 {
        self.choke_group
    }

    pub(crate) const fn age_samples(&self) -> u64 {
        self.age_samples
    }

    pub(crate) const fn last_abs_output(&self) -> f64 {
        self.last_abs_output
    }

    pub(crate) fn trigger_choke(&mut self) {
        if self.active {
            self.choke_gate.trigger_choke();
        }
    }

    pub(crate) fn trigger(
        &mut self,
        pad_index: u8,
        velocity: f32,
        params: DrumVoiceParams,
        trigger_seed: RenderSeed,
        trigger_counter: u64,
    ) {
        let clean = params.sanitized();
        let vel = if velocity.is_finite() {
            f64::from(velocity.clamp(0.0, 1.0))
        } else {
            0.0
        };
        if vel <= 1e-6 {
            return;
        }
        self.active = true;
        self.pad_index = pad_index;
        self.choke_group = clean.choke_group;
        self.age_samples = 0;
        self.velocity = vel;
        self.params = clean;
        self.rng = DeterministicRng::derive(
            trigger_seed,
            trigger_counter
                .wrapping_mul(0x9E37_79B9_7F4A_7C15)
                .wrapping_add(u64::from(pad_index).wrapping_add(1)),
        );
        self.transient_shaper.reset();
        self.choke_gate.reset();
        self.phase_main = 0.0;
        self.phase_aux = 0.0;
        self.metal_phases = [0.0; 6];
        self.svf_primary.reset();
        self.svf_secondary.reset();
        self.last_abs_output = 0.0;

        let sr = self.sample_rate;
        let decay_s = f64::from(clean.decay_ms) * 0.001;
        let pitch_decay_s = f64::from(clean.pitch_env_decay_ms) * 0.001;
        self.amp_env = 1.0;
        self.amp_decay_mul = decay_multiplier(decay_s, sr);
        self.body_env = 1.0;
        self.body_decay_mul = decay_multiplier((decay_s * 0.42).max(0.015), sr);
        self.pitch_env = 1.0;
        self.pitch_decay_mul = decay_multiplier(pitch_decay_s, sr);
        self.click_env = 1.0;
        self.click_decay_mul = decay_multiplier(0.004, sr);
        self.attack_cursor = 0;

        let attack_ms = match clean.model {
            DrumVoiceModel::CrashCymbalFm => 2.0,
            DrumVoiceModel::OpenHatFm => 0.8,
            _ => 0.4,
        };
        self.attack_frames = ((sr * attack_ms * 0.001).round() as usize).max(4);

        self.clap_burst_frames = [
            (sr * CLAP_BURST_OFFSETS_MS[0] * 0.001).round() as usize,
            (sr * CLAP_BURST_OFFSETS_MS[1] * 0.001).round() as usize,
            (sr * CLAP_BURST_OFFSETS_MS[2] * 0.001).round() as usize,
        ];
        self.clap_tail_start = (sr * 33.0 * 0.001).round() as usize;

        let tone = f64::from(clean.tone_hz);
        match clean.model {
            DrumVoiceModel::Kick808 => {
                self.svf_primary
                    .set_params(sr, tone.clamp(120.0, 4000.0), 0.707);
            }
            DrumVoiceModel::Kick909 => {
                self.svf_primary
                    .set_params(sr, tone.clamp(300.0, 8000.0), 0.8);
                self.svf_secondary.set_params(sr, 2600.0, 1.4);
            }
            DrumVoiceModel::SnareDualMode => {
                self.svf_primary
                    .set_params(sr, tone.clamp(800.0, 9000.0), 1.05);
                self.svf_secondary.set_params(sr, 1200.0, 0.707);
            }
            DrumVoiceModel::ClosedHatFm => {
                self.svf_primary
                    .set_params(sr, tone.clamp(3500.0, 14000.0), 0.9);
                self.svf_secondary.set_params(sr, 9600.0, 1.2);
            }
            DrumVoiceModel::OpenHatFm => {
                self.svf_primary
                    .set_params(sr, tone.clamp(3000.0, 13000.0), 0.85);
                self.svf_secondary.set_params(sr, 8800.0, 1.1);
            }
            DrumVoiceModel::CrashCymbalFm => {
                self.svf_primary
                    .set_params(sr, tone.clamp(2200.0, 12000.0), 0.8);
                self.svf_secondary.set_params(sr, 6400.0, 1.0);
            }
            DrumVoiceModel::TomAnalog => {
                self.svf_primary
                    .set_params(sr, tone.clamp(300.0, 6000.0), 0.75);
                self.svf_secondary.set_params(sr, 1600.0, 1.2);
            }
            DrumVoiceModel::HandClapAnalog => {
                self.svf_primary
                    .set_params(sr, tone.clamp(600.0, 3600.0), 1.7);
                self.svf_secondary.set_params(sr, 1100.0, 0.9);
            }
            DrumVoiceModel::Cowbell808 => {
                self.svf_primary
                    .set_params(sr, tone.clamp(320.0, 1800.0), 2.8);
                self.svf_secondary.set_params(sr, 700.0, 1.2);
            }
        }

        let pan_angle = (f64::from(clean.pan) + 1.0) * 0.25 * std::f64::consts::PI;
        self.left_gain = pan_angle.cos();
        self.right_gain = pan_angle.sin();
    }

    #[inline]
    pub(crate) fn process_sample(&mut self) -> (f64, f64) {
        if !self.active {
            return (0.0, 0.0);
        }

        let choke_gain = self.choke_gate.next_gain();
        if self.choke_gate.is_finished() {
            self.active = false;
            self.last_abs_output = 0.0;
            return (0.0, 0.0);
        }

        let attack_gain = if self.attack_cursor < self.attack_frames {
            let g = (self.attack_cursor as f64 + 1.0) / (self.attack_frames as f64);
            self.attack_cursor += 1;
            g
        } else {
            1.0
        };

        let raw = match self.params.model {
            DrumVoiceModel::Kick808 => self.render_kick_808(),
            DrumVoiceModel::Kick909 => self.render_kick_909(),
            DrumVoiceModel::SnareDualMode => self.render_snare_dual_mode(),
            DrumVoiceModel::ClosedHatFm => self.render_metallic_fm(false, false),
            DrumVoiceModel::OpenHatFm => self.render_metallic_fm(true, false),
            DrumVoiceModel::CrashCymbalFm => self.render_metallic_fm(true, true),
            DrumVoiceModel::TomAnalog => self.render_tom_analog(),
            DrumVoiceModel::HandClapAnalog => self.render_hand_clap(),
            DrumVoiceModel::Cowbell808 => self.render_cowbell_808(),
        };

        let driven = soft_clip_tanh(raw, f64::from(self.params.drive));
        let shaped = self.transient_shaper.process_sample(
            driven,
            f64::from(self.params.transient_attack),
            f64::from(self.params.transient_sustain),
        );
        let mono = flush_denormal(
            shaped * attack_gain * choke_gain * self.velocity * f64::from(self.params.gain_linear),
        );

        self.amp_env = flush_denormal(self.amp_env * self.amp_decay_mul);
        self.body_env = flush_denormal(self.body_env * self.body_decay_mul);
        self.pitch_env = flush_denormal(self.pitch_env * self.pitch_decay_mul);
        self.click_env = flush_denormal(self.click_env * self.click_decay_mul);
        self.age_samples += 1;
        self.last_abs_output = mono.abs();

        let past_clap_bursts = match self.params.model {
            DrumVoiceModel::HandClapAnalog => self.age_samples as usize > self.clap_tail_start + 64,
            _ => true,
        };
        if past_clap_bursts && self.amp_env < SILENCE_FLOOR && self.body_env < SILENCE_FLOOR {
            self.active = false;
        }

        (
            flush_denormal(mono * self.left_gain),
            flush_denormal(mono * self.right_gain),
        )
    }

    #[inline]
    fn render_kick_808(&mut self) -> f64 {
        let base_hz = 52.0 * semitone_ratio(f64::from(self.params.tune_semitones));
        let main_sweep =
            semitone_ratio(f64::from(self.params.pitch_env_semitones) * self.pitch_env);
        let click_sweep = semitone_ratio(16.0 * self.click_env);
        let freq = (base_hz * main_sweep * click_sweep).min(self.sample_rate * 0.4);
        self.phase_main = advance_phase(self.phase_main, freq, self.sample_rate);
        let sine = (self.phase_main * TAU).sin();
        let sub_sat = (sine * 1.15).tanh();
        let click = self.rng.next_f64_bipolar()
            * self.click_env
            * f64::from(self.params.snappy_or_fm_amt)
            * 0.04;
        let combined = sub_sat * self.amp_env + click;
        self.svf_primary.process(combined).low
    }

    #[inline]
    fn render_kick_909(&mut self) -> f64 {
        let base_hz = 58.0 * semitone_ratio(f64::from(self.params.tune_semitones));
        let sweep = semitone_ratio(f64::from(self.params.pitch_env_semitones) * self.pitch_env);
        let punch = semitone_ratio(24.0 * self.click_env);
        let freq = (base_hz * sweep * punch).min(self.sample_rate * 0.4);
        self.phase_main = advance_phase(self.phase_main, freq, self.sample_rate);
        let body = ((self.phase_main * TAU).sin() + 0.14 * (self.phase_main * TAU * 2.0).sin())
            * self.amp_env;
        let filtered_body = self.svf_primary.process(body).low;
        let beater_noise = self.rng.next_f64_bipolar() * self.click_env;
        let beater_click = (self.svf_secondary.process(beater_noise).band + 0.35 * beater_noise)
            * (0.55 + 0.95 * f64::from(self.params.snappy_or_fm_amt));
        filtered_body + beater_click
    }

    #[inline]
    fn render_snare_dual_mode(&mut self) -> f64 {
        let tune = semitone_ratio(f64::from(self.params.tune_semitones));
        let sweep = semitone_ratio(f64::from(self.params.pitch_env_semitones) * self.pitch_env);
        let f1 = (195.0 * tune * sweep).min(self.sample_rate * 0.4);
        let f2 = (355.0 * tune * sweep).min(self.sample_rate * 0.4);
        self.phase_main = advance_phase(self.phase_main, f1, self.sample_rate);
        self.phase_aux = advance_phase(self.phase_aux, f2, self.sample_rate);
        let body = (0.62 * (self.phase_main * TAU).sin() + 0.38 * (self.phase_aux * TAU).sin())
            * self.body_env;

        let noise = self.rng.next_f64_bipolar();
        let snare_wires =
            self.svf_primary.process(noise).band + 0.45 * self.svf_secondary.process(noise).high;
        let snappy = f64::from(self.params.snappy_or_fm_amt);
        let wire_sig = snare_wires * self.amp_env * (0.25 + 0.85 * snappy);
        body * (1.0 - 0.35 * snappy) + wire_sig
    }

    #[inline]
    fn render_metallic_fm(&mut self, is_open: bool, is_crash: bool) -> f64 {
        let tune = semitone_ratio(f64::from(self.params.tune_semitones));
        let fm_depth = 0.25 + 1.6 * f64::from(self.params.snappy_or_fm_amt);
        let mut metal_sum = 0.0;
        let mut prev_mod = 0.0;

        for (i, &base_freq) in METAL_CLUSTER_RATIOS.iter().enumerate() {
            let freq_scale = if is_crash { 1.18 } else { 1.0 };
            let freq = (base_freq * freq_scale * tune).min(self.sample_rate * 0.42);
            self.metal_phases[i] = advance_phase(self.metal_phases[i], freq, self.sample_rate);
            let angle = self.metal_phases[i] * TAU + prev_mod * fm_depth;
            let osc = angle.sin();
            let square_like = if osc >= 0.0 { 1.0 } else { -1.0 };
            prev_mod = osc;
            metal_sum += 0.55 * square_like + 0.45 * osc;
        }
        metal_sum *= 1.0 / 6.0;

        let shimmer_noise = self.rng.next_f64_bipolar();
        let noise_mix = if is_crash {
            0.42
        } else if is_open {
            0.22
        } else {
            0.16
        };
        let combined = metal_sum * (1.0 - noise_mix) + shimmer_noise * noise_mix;
        let hp = self.svf_primary.process(combined).high;
        let bp = self.svf_secondary.process(hp).band;
        let shaped = 0.65 * hp + 0.35 * bp;
        shaped * self.amp_env
    }

    #[inline]
    fn render_tom_analog(&mut self) -> f64 {
        let base_hz = 135.0 * semitone_ratio(f64::from(self.params.tune_semitones));
        let sweep = semitone_ratio(f64::from(self.params.pitch_env_semitones) * self.pitch_env);
        let freq = (base_hz * sweep).min(self.sample_rate * 0.4);
        self.phase_main = advance_phase(self.phase_main, freq, self.sample_rate);
        let cavity = (self.phase_main * TAU).sin() * self.amp_env;
        let stick = self.svf_secondary.process(self.rng.next_f64_bipolar()).band
            * self.click_env
            * (0.2 + 0.5 * f64::from(self.params.snappy_or_fm_amt));
        self.svf_primary.process(cavity + stick).low
    }

    #[inline]
    fn render_hand_clap(&mut self) -> f64 {
        let age = self.age_samples as usize;
        let burst_len = ((self.sample_rate * 0.0085).round() as usize).max(16);
        let mut burst_env = 0.0;
        for &start in &self.clap_burst_frames {
            if age >= start && age < start + burst_len {
                let rel = (age - start) as f64 / (burst_len as f64);
                let env = (-rel * 5.0).exp();
                if env > burst_env {
                    burst_env = env;
                }
            }
        }
        let tail_env = if age >= self.clap_tail_start {
            let tail_age = (age - self.clap_tail_start) as f64;
            let tail_tau = (f64::from(self.params.decay_ms) * 0.001 * self.sample_rate).max(1.0);
            (-tail_age / tail_tau).exp() * 0.72
        } else {
            0.0
        };

        let env = (burst_env + tail_env).min(1.25);
        let noise = self.rng.next_f64_bipolar() * env;
        let bp = self.svf_primary.process(noise).band;
        let body = self.svf_secondary.process(noise).band * 0.25;
        bp + body
    }

    #[inline]
    fn render_cowbell_808(&mut self) -> f64 {
        let tune = semitone_ratio(f64::from(self.params.tune_semitones));
        let f1 = (540.0 * tune).min(self.sample_rate * 0.42);
        let f2 = (800.0 * tune).min(self.sample_rate * 0.42);
        self.phase_main = advance_phase(self.phase_main, f1, self.sample_rate);
        self.phase_aux = advance_phase(self.phase_aux, f2, self.sample_rate);
        let sq1 = if self.phase_main < 0.5 { 1.0 } else { -1.0 };
        let sq2 = if self.phase_aux < 0.5 { 1.0 } else { -1.0 };
        let dual_sq = 0.5 * (sq1 + sq2);
        let bp = self.svf_primary.process(dual_sq).band;
        let fast_hit = 0.55 * self.body_env + 0.45 * self.amp_env;
        bp * fast_hit * 1.4
    }
}

#[inline]
fn advance_phase(phase: f64, freq_hz: f64, sample_rate: f64) -> f64 {
    let next = phase + freq_hz / sample_rate;
    next - next.floor()
}

#[inline]
fn semitone_ratio(semitones: f64) -> f64 {
    2.0_f64.powf(semitones / 12.0)
}

#[inline]
fn decay_multiplier(decay_seconds: f64, sample_rate: f64) -> f64 {
    let samples = (decay_seconds.max(0.002) * sample_rate.max(8000.0)).max(1.0);
    (-6.907_755_278_982_137 / samples).exp()
}

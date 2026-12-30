use std::f64::consts::{FRAC_PI_4, TAU};

use crate::smoother::flush_denormal;

use super::{DspEpnoModel, EPNO_DSP_HARMONIC_BINS, EPNO_DSP_MAX_VOICES, ElectricPianoRtParams};

const RNG_SEED: u64 = 0x517C_C1B7_2722_0A95;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const VOICE_DEACTIVATE_ENERGY: f64 = 1.0e-9;
const VOICE_DEACTIVATE_ENV: f64 = 1.0e-7;

pub(crate) struct TineVoiceSample {
    pub left: f64,
    pub right: f64,
    pub displacement: f64,
    pub harmonic_bins: [f64; EPNO_DSP_HARMONIC_BINS],
}

#[derive(Clone, Copy)]
struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    fn reset(&mut self) {
        self.state = RNG_SEED;
    }

    fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn next_bipolar(&mut self) -> f64 {
        let bits = self.next_u64() >> 11;
        let unit = (bits as f64) * (1.0 / ((1_u64 << 53) as f64));
        unit * 2.0 - 1.0
    }
}

#[derive(Clone, Copy)]
struct ModelProfile {
    fund_decay_s: f64,
    partial2_ratio: f64,
    partial2_gain: f64,
    partial2_decay_s: f64,
    partial3_ratio: f64,
    partial3_gain: f64,
    partial3_decay_s: f64,
    bell_ratio: f64,
    bell_gain: f64,
    bell_decay_s: f64,
    hammer_cutoff_hz: f64,
    hammer_decay_s: f64,
    hammer_gain: f64,
    click_gain: f64,
    damper_freq_hz: f64,
    damper_decay_s: f64,
    stretch_scale: f64,
}

fn model_profile(model: DspEpnoModel) -> ModelProfile {
    match model {
        DspEpnoModel::Stage1973Tine => ModelProfile {
            fund_decay_s: 2.35,
            partial2_ratio: 2.0,
            partial2_gain: 0.14,
            partial2_decay_s: 0.92,
            partial3_ratio: 3.01,
            partial3_gain: 0.06,
            partial3_decay_s: 0.52,
            bell_ratio: 6.27,
            bell_gain: 0.22,
            bell_decay_s: 0.24,
            hammer_cutoff_hz: 1_350.0,
            hammer_decay_s: 0.012,
            hammer_gain: 0.18,
            click_gain: 0.11,
            damper_freq_hz: 96.0,
            damper_decay_s: 0.022,
            stretch_scale: 1.0,
        },
        DspEpnoModel::MarkI1978Bark => ModelProfile {
            fund_decay_s: 2.05,
            partial2_ratio: 2.0,
            partial2_gain: 0.44,
            partial2_decay_s: 1.18,
            partial3_ratio: 3.02,
            partial3_gain: 0.36,
            partial3_decay_s: 0.82,
            bell_ratio: 5.82,
            bell_gain: 0.54,
            bell_decay_s: 0.28,
            hammer_cutoff_hz: 3_200.0,
            hammer_decay_s: 0.0085,
            hammer_gain: 0.31,
            click_gain: 0.21,
            damper_freq_hz: 108.0,
            damper_decay_s: 0.019,
            stretch_scale: 1.15,
        },
        DspEpnoModel::Reed200AClassic => ModelProfile {
            fund_decay_s: 1.55,
            partial2_ratio: 2.98,
            partial2_gain: 0.42,
            partial2_decay_s: 0.68,
            partial3_ratio: 5.04,
            partial3_gain: 0.24,
            partial3_decay_s: 0.34,
            bell_ratio: 3.91,
            bell_gain: 0.28,
            bell_decay_s: 0.17,
            hammer_cutoff_hz: 3_100.0,
            hammer_decay_s: 0.007,
            hammer_gain: 0.25,
            click_gain: 0.17,
            damper_freq_hz: 124.0,
            damper_decay_s: 0.015,
            stretch_scale: 0.75,
        },
        DspEpnoModel::ClavinetD6Funk => ModelProfile {
            fund_decay_s: 0.72,
            partial2_ratio: 2.03,
            partial2_gain: 0.56,
            partial2_decay_s: 0.46,
            partial3_ratio: 4.02,
            partial3_gain: 0.64,
            partial3_decay_s: 0.34,
            bell_ratio: 6.02,
            bell_gain: 0.58,
            bell_decay_s: 0.32,
            hammer_cutoff_hz: 4_800.0,
            hammer_decay_s: 0.0045,
            hammer_gain: 0.38,
            click_gain: 0.34,
            damper_freq_hz: 168.0,
            damper_decay_s: 0.011,
            stretch_scale: 0.55,
        },
    }
}

#[derive(Clone, Copy)]
struct DampedMode {
    x: f64,
    y: f64,
    cos_w: f64,
    sin_w: f64,
    decay_tau_s: f64,
    enabled: bool,
}

impl DampedMode {
    fn inactive() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            cos_w: 1.0,
            sin_w: 0.0,
            decay_tau_s: 1.0,
            enabled: false,
        }
    }

    fn trigger(&mut self, freq_hz: f64, sample_rate_hz: f64, decay_tau_s: f64, amplitude: f64) {
        let max_freq = sample_rate_hz * 0.45;
        if !freq_hz.is_finite() || freq_hz <= 0.0 || freq_hz >= max_freq {
            *self = Self::inactive();
            return;
        }
        let omega = TAU * freq_hz / sample_rate_hz;
        self.cos_w = omega.cos();
        self.sin_w = omega.sin();
        self.x = 0.0;
        self.y = if amplitude.is_finite() {
            amplitude
        } else {
            0.0
        };
        self.decay_tau_s = decay_tau_s.max(0.004);
        self.enabled = true;
    }

    fn step(&mut self, sample_rate_hz: f64, decay_scale: f64, release_tau_s: Option<f64>) -> f64 {
        if !self.enabled {
            return 0.0;
        }
        let base_tau = (self.decay_tau_s * decay_scale).max(0.004);
        let eff_tau = match release_tau_s {
            Some(rel) => base_tau.min(rel.max(0.004)),
            None => base_tau,
        };
        let damp = (-1.0 / (eff_tau * sample_rate_hz)).exp();
        let next_x = (self.x * self.cos_w - self.y * self.sin_w) * damp;
        let next_y = (self.x * self.sin_w + self.y * self.cos_w) * damp;
        if !next_x.is_finite() || !next_y.is_finite() {
            self.x = 0.0;
            self.y = 0.0;
            self.enabled = false;
            return 0.0;
        }
        self.x = flush_denormal(next_x);
        self.y = flush_denormal(next_y);
        self.x
    }

    fn energy(&self) -> f64 {
        if !self.enabled {
            0.0
        } else {
            self.x * self.x + self.y * self.y
        }
    }
}

#[derive(Clone, Copy)]
struct TineVoice {
    active: bool,
    released: bool,
    sustained: bool,
    midi_note: u8,
    age: u64,
    velocity: f64,
    model: DspEpnoModel,
    fundamental: DampedMode,
    partial2: DampedMode,
    partial3: DampedMode,
    bell: DampedMode,
    attack_env: f64,
    attack_step: f64,
    hammer_env: f64,
    hammer_decay: f64,
    hammer_lp: f64,
    hammer_coeff: f64,
    click_env: f64,
    click_decay: f64,
    damper_env: f64,
    damper_decay: f64,
    damper_phase: f64,
    damper_inc: f64,
    damper_lp: f64,
    damper_lp_coeff: f64,
}

impl TineVoice {
    fn inactive() -> Self {
        Self {
            active: false,
            released: false,
            sustained: false,
            midi_note: 60,
            age: 0,
            velocity: 0.0,
            model: DspEpnoModel::Stage1973Tine,
            fundamental: DampedMode::inactive(),
            partial2: DampedMode::inactive(),
            partial3: DampedMode::inactive(),
            bell: DampedMode::inactive(),
            attack_env: 0.0,
            attack_step: 1.0,
            hammer_env: 0.0,
            hammer_decay: 0.0,
            hammer_lp: 0.0,
            hammer_coeff: 0.5,
            click_env: 0.0,
            click_decay: 0.0,
            damper_env: 0.0,
            damper_decay: 0.0,
            damper_phase: 0.0,
            damper_inc: 0.0,
            damper_lp: 0.0,
            damper_lp_coeff: 0.25,
        }
    }

    fn note_freq_hz(midi_note: u8, tuning_cents: f64, stretch_scale: f64) -> f64 {
        let note_f = f64::from(midi_note);
        let norm = (note_f - 60.0) / 60.0;
        let stretch_cents = (1.8 * norm + 4.5 * norm * norm * norm) * stretch_scale;
        let semitones = note_f - 69.0 + (tuning_cents + stretch_cents) / 100.0;
        440.0 * (semitones / 12.0).exp2()
    }

    fn start(
        &mut self,
        midi_note: u8,
        velocity: f32,
        age: u64,
        sample_rate_hz: f64,
        params: &ElectricPianoRtParams,
    ) {
        let profile = model_profile(params.model);
        let raw_vel = if velocity.is_finite() {
            f64::from(velocity.clamp(0.0, 1.0))
        } else {
            0.0
        };
        if raw_vel <= 0.0 {
            *self = Self::inactive();
            return;
        }
        let curve = f64::from(params.velocity_curve.clamp(-1.0, 1.0));
        let exp = (-curve).exp2();
        let vel = raw_vel.powf(exp).clamp(0.0, 1.0);
        let tuning = f64::from(params.tuning_cents.clamp(-50.0, 50.0));
        let hardness = f64::from(params.hammer_hardness.clamp(0.0, 1.0));
        let bell_mix = f64::from(params.bell_mix.clamp(0.0, 1.0));
        let click = f64::from(params.mechanical_click.clamp(0.0, 1.0));

        let f0 = Self::note_freq_hz(midi_note, tuning, profile.stretch_scale);
        let pitch_decay_factor = (440.0 / f0.max(55.0)).powf(0.42).clamp(0.28, 2.2);

        let fund_amp = 0.72 * vel;
        let bright_scale = 0.45 + 0.85 * hardness + 0.35 * vel;
        let p2_amp = fund_amp * profile.partial2_gain * (0.65 + 0.65 * bright_scale);
        let p3_amp = fund_amp * profile.partial3_gain * bright_scale;
        let bell_amp = fund_amp * profile.bell_gain * (0.15 + 1.15 * bell_mix) * (0.4 + 0.9 * vel);

        self.active = true;
        self.released = false;
        self.sustained = false;
        self.midi_note = midi_note;
        self.age = age;
        self.velocity = vel;
        self.model = params.model;

        self.fundamental.trigger(
            f0,
            sample_rate_hz,
            profile.fund_decay_s * pitch_decay_factor,
            fund_amp,
        );
        self.partial2.trigger(
            f0 * profile.partial2_ratio,
            sample_rate_hz,
            profile.partial2_decay_s * pitch_decay_factor,
            p2_amp,
        );
        self.partial3.trigger(
            f0 * profile.partial3_ratio,
            sample_rate_hz,
            profile.partial3_decay_s * pitch_decay_factor,
            p3_amp,
        );
        self.bell.trigger(
            f0 * profile.bell_ratio,
            sample_rate_hz,
            profile.bell_decay_s * pitch_decay_factor.sqrt(),
            bell_amp,
        );

        self.attack_env = 0.0;
        self.attack_step = 1.0 / (0.00035 * sample_rate_hz).max(1.0);

        let hammer_cutoff =
            (profile.hammer_cutoff_hz * (0.65 + 0.9 * hardness)).clamp(300.0, 9_000.0);
        self.hammer_coeff = (1.0 - (-TAU * hammer_cutoff / sample_rate_hz).exp()).clamp(0.02, 0.98);
        self.hammer_env = profile.hammer_gain * vel * (0.35 + 0.85 * hardness);
        self.hammer_decay = (-1.0 / (profile.hammer_decay_s * sample_rate_hz)).exp();
        self.hammer_lp = 0.0;

        self.click_env = profile.click_gain * click * (0.4 + 0.6 * vel);
        self.click_decay = (-1.0 / (0.0022 * sample_rate_hz)).exp();

        self.damper_env = 0.0;
        self.damper_decay = (-1.0 / (profile.damper_decay_s * sample_rate_hz)).exp();
        self.damper_phase = 0.0;
        self.damper_inc = TAU * profile.damper_freq_hz / sample_rate_hz;
        self.damper_lp = 0.0;
        self.damper_lp_coeff = (1.0 - (-TAU * 420.0 / sample_rate_hz).exp()).clamp(0.01, 0.6);
    }

    fn enter_release(&mut self, sample_rate_hz: f64, params: &ElectricPianoRtParams) {
        if !self.active || self.released {
            return;
        }
        self.released = true;
        self.sustained = false;
        let damper_level = f64::from(params.damper_noise_level.clamp(0.0, 1.0));
        if damper_level > 0.0 {
            let profile = model_profile(self.model);
            let current_amp = self.fundamental.energy().sqrt().clamp(0.05, 1.0);
            self.damper_env = damper_level * (0.28 + 0.52 * self.velocity + 0.2 * current_amp);
            self.damper_decay = (-1.0 / (profile.damper_decay_s * sample_rate_hz)).exp();
            self.damper_phase = 0.0;
            self.damper_inc = TAU * profile.damper_freq_hz / sample_rate_hz;
            self.damper_lp = 0.0;
        } else {
            self.damper_env = 0.0;
        }
    }

    fn energy(&self) -> f64 {
        if !self.active {
            return 0.0;
        }
        self.fundamental.energy()
            + self.partial2.energy()
            + self.partial3.energy()
            + self.bell.energy()
            + self.hammer_env * self.hammer_env
            + self.click_env * self.click_env
            + self.damper_env * self.damper_env
    }

    fn step(
        &mut self,
        sample_rate_hz: f64,
        params: &ElectricPianoRtParams,
        rng: &mut SplitMix64,
    ) -> Option<(f64, f64, [f64; EPNO_DSP_HARMONIC_BINS])> {
        if !self.active {
            return None;
        }
        let decay_scale = f64::from(params.decay_scale.clamp(0.3, 2.5));
        let release_tau_s = if self.released {
            Some(f64::from(params.key_release_decay_ms.clamp(20.0, 450.0)) * 0.001)
        } else {
            None
        };

        let s_fund = self
            .fundamental
            .step(sample_rate_hz, decay_scale, release_tau_s);
        let s_p2 = self
            .partial2
            .step(sample_rate_hz, decay_scale, release_tau_s);
        let s_p3 = self
            .partial3
            .step(sample_rate_hz, decay_scale, release_tau_s);
        let s_bell = self.bell.step(sample_rate_hz, decay_scale, release_tau_s);

        if self.attack_env < 1.0 {
            self.attack_env = (self.attack_env + self.attack_step).min(1.0);
        }

        let mut s_hammer = 0.0;
        if self.hammer_env > VOICE_DEACTIVATE_ENV {
            let n = rng.next_bipolar();
            self.hammer_lp =
                flush_denormal(self.hammer_lp + self.hammer_coeff * (n - self.hammer_lp));
            s_hammer = self.hammer_lp * self.hammer_env;
            self.hammer_env = flush_denormal(self.hammer_env * self.hammer_decay);
        } else {
            self.hammer_env = 0.0;
            self.hammer_lp = 0.0;
        }

        let mut s_click = 0.0;
        if self.click_env > VOICE_DEACTIVATE_ENV {
            s_click = rng.next_bipolar() * self.click_env;
            self.click_env = flush_denormal(self.click_env * self.click_decay);
        } else {
            self.click_env = 0.0;
        }

        let mut s_damper = 0.0;
        if self.damper_env > VOICE_DEACTIVATE_ENV {
            let thump = self.damper_phase.sin();
            self.damper_phase += self.damper_inc;
            if self.damper_phase >= TAU {
                self.damper_phase -= TAU;
            }
            let n = rng.next_bipolar();
            self.damper_lp =
                flush_denormal(self.damper_lp + self.damper_lp_coeff * (n - self.damper_lp));
            s_damper = (thump * 0.72 + self.damper_lp * 0.68) * self.damper_env * 0.52;
            self.damper_env = flush_denormal(self.damper_env * self.damper_decay);
        } else {
            self.damper_env = 0.0;
            self.damper_lp = 0.0;
        }

        let tone = (s_fund + s_p2 + s_p3 + s_bell) * self.attack_env;
        let signal = flush_denormal(tone + s_hammer + s_click + s_damper);
        let disp = flush_denormal(s_fund + 0.5 * s_p2 + 0.35 * s_p3 + 0.25 * s_bell);

        let bins = [
            s_fund.abs(),
            s_p2.abs(),
            s_p3.abs(),
            s_p2.abs() * 0.35 + s_p3.abs() * 0.45 + s_hammer.abs() * 0.4,
            s_bell.abs() * 0.55,
            s_bell.abs(),
            s_click.abs() + s_hammer.abs() * 0.35,
            s_damper.abs(),
        ];

        let total_energy = self.energy();
        if total_energy < VOICE_DEACTIVATE_ENERGY
            && self.hammer_env < VOICE_DEACTIVATE_ENV
            && self.click_env < VOICE_DEACTIVATE_ENV
            && self.damper_env < VOICE_DEACTIVATE_ENV
        {
            self.active = false;
            self.released = false;
            self.sustained = false;
        }

        if !signal.is_finite() || !disp.is_finite() {
            self.active = false;
            return None;
        }

        Some((signal, disp, bins))
    }
}

pub(crate) struct TineVoiceBank {
    sample_rate_hz: f64,
    voices: [TineVoice; EPNO_DSP_MAX_VOICES],
    sustain_down: bool,
    age_counter: u64,
    rng: SplitMix64,
}

impl TineVoiceBank {
    pub(crate) fn new(sample_rate_hz: f64) -> Self {
        let sr = if sample_rate_hz.is_finite() && sample_rate_hz >= MIN_SAMPLE_RATE_HZ {
            sample_rate_hz
        } else {
            48_000.0
        };
        Self {
            sample_rate_hz: sr,
            voices: [TineVoice::inactive(); EPNO_DSP_MAX_VOICES],
            sustain_down: false,
            age_counter: 0,
            rng: SplitMix64::new(RNG_SEED),
        }
    }

    pub(crate) fn reset(&mut self) {
        self.voices = [TineVoice::inactive(); EPNO_DSP_MAX_VOICES];
        self.sustain_down = false;
        self.age_counter = 0;
        self.rng.reset();
    }

    fn allocate_voice_index(&self, midi_note: u8) -> usize {
        for (idx, voice) in self.voices.iter().enumerate() {
            if voice.active && voice.midi_note == midi_note {
                return idx;
            }
        }
        for (idx, voice) in self.voices.iter().enumerate() {
            if !voice.active {
                return idx;
            }
        }
        let mut steal_idx = 0_usize;
        let mut lowest_energy = f64::INFINITY;
        let mut oldest_age = u64::MAX;
        for (idx, voice) in self.voices.iter().enumerate() {
            let e = voice.energy();
            if e < lowest_energy || ((e - lowest_energy).abs() <= 1.0e-12 && voice.age < oldest_age)
            {
                lowest_energy = e;
                oldest_age = voice.age;
                steal_idx = idx;
            }
        }
        steal_idx
    }

    pub(crate) fn note_on(&mut self, midi_note: u8, velocity: f32, params: &ElectricPianoRtParams) {
        if !velocity.is_finite() || velocity <= 0.0 {
            self.note_off(midi_note, params);
            return;
        }
        let idx = self.allocate_voice_index(midi_note);
        self.age_counter = self.age_counter.wrapping_add(1);
        let age = self.age_counter;
        self.voices[idx].start(midi_note, velocity, age, self.sample_rate_hz, params);
    }

    pub(crate) fn note_off(&mut self, midi_note: u8, params: &ElectricPianoRtParams) {
        for voice in &mut self.voices {
            if voice.active && voice.midi_note == midi_note && !voice.released {
                if self.sustain_down {
                    voice.sustained = true;
                } else {
                    voice.enter_release(self.sample_rate_hz, params);
                }
            }
        }
    }

    pub(crate) fn set_sustain_pedal(&mut self, down: bool, params: &ElectricPianoRtParams) {
        let was_down = self.sustain_down;
        self.sustain_down = down;
        if was_down && !down {
            for voice in &mut self.voices {
                if voice.active && voice.sustained {
                    voice.enter_release(self.sample_rate_hz, params);
                }
            }
        }
    }

    pub(crate) fn active_voice_count(&self) -> u8 {
        let mut count = 0_u8;
        for voice in &self.voices {
            if voice.active {
                count = count.saturating_add(1);
            }
        }
        count
    }

    pub(crate) fn process_sample(&mut self, params: &ElectricPianoRtParams) -> TineVoiceSample {
        let mut sum_l = 0.0_f64;
        let mut sum_r = 0.0_f64;
        let mut max_disp = 0.0_f64;
        let mut harmonic_bins = [0.0_f64; EPNO_DSP_HARMONIC_BINS];
        let spread = f64::from(params.stereo_spread.clamp(0.0, 1.0));

        for voice in &mut self.voices {
            if !voice.active {
                continue;
            }
            let note = voice.midi_note;
            if let Some((sig, disp, bins)) = voice.step(self.sample_rate_hz, params, &mut self.rng)
            {
                let pan = ((f64::from(note) - 60.0) / 36.0).clamp(-1.0, 1.0) * spread * 0.5;
                let angle = FRAC_PI_4 * (1.0 + pan);
                let gain_l = angle.cos() * std::f64::consts::SQRT_2;
                let gain_r = angle.sin() * std::f64::consts::SQRT_2;
                sum_l += sig * gain_l;
                sum_r += sig * gain_r;
                if disp.abs() > max_disp.abs() {
                    max_disp = disp;
                }
                for (dst, &val) in harmonic_bins.iter_mut().zip(bins.iter()) {
                    *dst += val;
                }
            }
        }

        TineVoiceSample {
            left: flush_denormal(sum_l),
            right: flush_denormal(sum_r),
            displacement: flush_denormal(max_disp),
            harmonic_bins,
        }
    }
}

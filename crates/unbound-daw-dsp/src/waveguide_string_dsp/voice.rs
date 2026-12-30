use crate::numeric_stability::sanitize_and_flush_f64;
use crate::smoother::{ParamSmoother, flush_denormal};
use crate::{DeterministicRng, RenderSeed};

use super::delay_line::{FractionalDelayLine, WAVEGUIDE_MAX_DELAY_SAMPLES};
use super::exciters::{ExciterParams, WaveguideExciter, WaveguideExciterKind};
use super::loop_filters::{MAX_DISPERSION_COEFF, WaveguideLoopFilter};

pub const WAVEGUIDE_MAX_VOICES: usize = 16;
const QUIET_DEACTIVATE_THRESHOLD: f64 = 1e-6;
const QUIET_DEACTIVATE_SAMPLES: usize = 512;
const STEAL_FADE_TAU_SECS: f64 = 0.002;
const VOICE_EXPR_SMOOTH_MS: f64 = 8.0;

#[derive(Debug, Clone, Copy)]
pub struct VoiceRenderParams {
    pub exciter_kind: WaveguideExciterKind,
    pub damping: f64,
    pub brightness: f64,
    pub dispersion: f64,
    pub decay_secs: f64,
    pub release_secs: f64,
    pub exciter_position: f64,
    pub exciter_hardness: f64,
    pub bow_pressure: f64,
    pub bow_velocity: f64,
    pub breath_pressure: f64,
    pub breath_noise: f64,
    pub pickup_position: f64,
    pub stereo_width: f64,
}

#[derive(Debug, Clone)]
pub struct WaveguideVoice {
    sample_rate: f64,
    delay_line: FractionalDelayLine,
    loop_filter: WaveguideLoopFilter,
    exciter: WaveguideExciter,
    rng: DeterministicRng,
    pressure_smoother: ParamSmoother,
    timbre_smoother: ParamSmoother,
    pitch_bend_smoother: ParamSmoother,
    active: bool,
    releasing: bool,
    gate: bool,
    note: u8,
    velocity: f64,
    age_samples: u64,
    envelope_rms: f64,
    quiet_samples: usize,
    last_out_l: f64,
    last_out_r: f64,
    steal_tail_l: f64,
    steal_tail_r: f64,
    steal_decay_coeff: f64,
    reconfig_countdown: u8,
}

impl WaveguideVoice {
    pub fn new(sample_rate: f64, seed: RenderSeed, voice_index: usize) -> Self {
        let sr = sanitize_sample_rate(sample_rate);
        let steal_decay_coeff = (-1.0 / (STEAL_FADE_TAU_SECS * sr)).exp().clamp(0.5, 0.999);
        Self {
            sample_rate: sr,
            delay_line: FractionalDelayLine::new(),
            loop_filter: WaveguideLoopFilter::new(sr),
            exciter: WaveguideExciter::new(sr),
            rng: DeterministicRng::derive(seed, (voice_index as u64) + 1),
            pressure_smoother: ParamSmoother::new(0.0, VOICE_EXPR_SMOOTH_MS, sr),
            timbre_smoother: ParamSmoother::new(0.5, VOICE_EXPR_SMOOTH_MS, sr),
            pitch_bend_smoother: ParamSmoother::new(0.0, VOICE_EXPR_SMOOTH_MS, sr),
            active: false,
            releasing: false,
            gate: false,
            note: 60,
            velocity: 0.0,
            age_samples: 0,
            envelope_rms: 0.0,
            quiet_samples: 0,
            last_out_l: 0.0,
            last_out_r: 0.0,
            steal_tail_l: 0.0,
            steal_tail_r: 0.0,
            steal_decay_coeff,
            reconfig_countdown: 0,
        }
    }

    pub fn set_sample_rate(&mut self, sample_rate: f64) {
        let sr = sanitize_sample_rate(sample_rate);
        self.sample_rate = sr;
        self.loop_filter.set_sample_rate(sr);
        self.exciter.set_sample_rate(sr);
        self.steal_decay_coeff = (-1.0 / (STEAL_FADE_TAU_SECS * sr)).exp().clamp(0.5, 0.999);
        let p = self.pressure_smoother.target();
        let t = self.timbre_smoother.target();
        let b = self.pitch_bend_smoother.target();
        self.pressure_smoother = ParamSmoother::new(p, VOICE_EXPR_SMOOTH_MS, sr);
        self.timbre_smoother = ParamSmoother::new(t, VOICE_EXPR_SMOOTH_MS, sr);
        self.pitch_bend_smoother = ParamSmoother::new(b, VOICE_EXPR_SMOOTH_MS, sr);
        self.reconfig_countdown = 0;
    }

    pub fn reset(&mut self, seed: RenderSeed, voice_index: usize) {
        self.delay_line.reset();
        self.loop_filter.reset();
        self.exciter.reset();
        self.rng = DeterministicRng::derive(seed, (voice_index as u64) + 1);
        self.pressure_smoother.reset(0.0);
        self.timbre_smoother.reset(0.5);
        self.pitch_bend_smoother.reset(0.0);
        self.active = false;
        self.releasing = false;
        self.gate = false;
        self.note = 60;
        self.velocity = 0.0;
        self.age_samples = 0;
        self.envelope_rms = 0.0;
        self.quiet_samples = 0;
        self.last_out_l = 0.0;
        self.last_out_r = 0.0;
        self.steal_tail_l = 0.0;
        self.steal_tail_r = 0.0;
        self.reconfig_countdown = 0;
    }

    pub fn trigger(
        &mut self,
        note: u8,
        velocity: f64,
        seed: RenderSeed,
        trigger_seq: u64,
        params: &VoiceRenderParams,
        is_steal: bool,
    ) {
        if is_steal && self.active {
            self.steal_tail_l = sanitize_and_flush_f64(self.steal_tail_l + self.last_out_l);
            self.steal_tail_r = sanitize_and_flush_f64(self.steal_tail_r + self.last_out_r);
        } else {
            self.steal_tail_l = 0.0;
            self.steal_tail_r = 0.0;
        }

        let safe_vel = if velocity.is_finite() {
            velocity.clamp(0.01, 1.0)
        } else {
            0.8
        };

        self.delay_line.reset();
        self.loop_filter.reset();
        self.exciter.reset();
        self.rng = DeterministicRng::derive(
            seed,
            trigger_seq
                .wrapping_mul(0x9E37_79B9_7F4A_7C15)
                .wrapping_add((note as u64) + 17),
        );

        self.active = true;
        self.releasing = false;
        self.gate = true;
        self.note = note;
        self.velocity = safe_vel;
        self.age_samples = 0;
        self.envelope_rms = safe_vel * 0.25;
        self.quiet_samples = 0;
        self.last_out_l = 0.0;
        self.last_out_r = 0.0;

        self.pressure_smoother.reset(0.0);
        self.timbre_smoother.reset(0.5);
        self.pitch_bend_smoother.reset(0.0);

        let freq_hz = midi_note_to_hz(note, 0.0);
        self.configure_pitch_and_loop(freq_hz, params);
        self.exciter.trigger(
            freq_hz,
            safe_vel,
            params.exciter_position,
            params.exciter_kind,
        );
        self.reconfig_countdown = 16;
    }

    pub fn release(&mut self) {
        if self.active && self.gate {
            self.gate = false;
            self.releasing = true;
            self.reconfig_countdown = 0;
        }
    }

    pub fn set_expression(&mut self, pressure: f64, timbre: f64, pitch_bend_semitones: f64) {
        if pressure.is_finite() {
            self.pressure_smoother.set_target(pressure.clamp(0.0, 1.0));
        }
        if timbre.is_finite() {
            self.timbre_smoother.set_target(timbre.clamp(0.0, 1.0));
        }
        if pitch_bend_semitones.is_finite() {
            self.pitch_bend_smoother
                .set_target(pitch_bend_semitones.clamp(-24.0, 24.0));
        }
    }

    pub const fn is_active(&self) -> bool {
        self.active
    }

    pub const fn is_releasing(&self) -> bool {
        self.active && self.releasing
    }

    pub const fn note(&self) -> u8 {
        self.note
    }

    pub const fn age_samples(&self) -> u64 {
        self.age_samples
    }

    pub const fn envelope_rms(&self) -> f64 {
        self.envelope_rms
    }

    pub const fn exciter_energy(&self) -> f64 {
        if self.active {
            self.exciter.energy()
        } else {
            0.0
        }
    }

    #[inline]
    pub fn process_sample(&mut self, params: &VoiceRenderParams) -> (f64, f64) {
        if !self.active {
            return (0.0, 0.0);
        }

        let pressure = self.pressure_smoother.next();
        let timbre = self.timbre_smoother.next();
        let bend = self.pitch_bend_smoother.next();

        if self.reconfig_countdown == 0 || !self.pitch_bend_smoother.is_settled() {
            let freq_hz = midi_note_to_hz(self.note, bend);
            self.configure_pitch_and_loop(freq_hz, params);
            self.reconfig_countdown = 16;
        } else {
            self.reconfig_countdown -= 1;
        }

        let delayed = self.delay_line.read_delayed();
        let filtered = self.loop_filter.process(delayed);
        let exc_params = ExciterParams {
            kind: params.exciter_kind,
            position: params.exciter_position,
            hardness: params.exciter_hardness,
            bow_pressure: params.bow_pressure,
            bow_velocity: params.bow_velocity,
            breath_pressure: params.breath_pressure,
            breath_noise: params.breath_noise,
            note_pressure: pressure,
            note_timbre: timbre,
        };
        let next_wave =
            self.exciter
                .process_sample(filtered, self.gate, &exc_params, &mut self.rng);
        let bounded_wave = if next_wave.abs() > 2.0 {
            2.0 * (next_wave * 0.5).tanh()
        } else {
            next_wave
        };
        self.delay_line.push(bounded_wave);

        let total_delay = self.delay_line.total_delay_samples();
        let pos = params.pickup_position.clamp(0.08, 0.92);
        let offset = (params.stereo_width.clamp(0.0, 1.0) * 0.18).clamp(0.0, 0.18);
        let left_frac = (pos - offset).clamp(0.04, 0.96);
        let right_frac = (pos + offset).clamp(0.04, 0.96);

        let tap_l = self
            .delay_line
            .read_tap_linear((total_delay * left_frac).max(1.0));
        let tap_r = self
            .delay_line
            .read_tap_linear((total_delay * right_frac).max(1.0));

        self.steal_tail_l = flush_denormal(self.steal_tail_l * self.steal_decay_coeff);
        self.steal_tail_r = flush_denormal(self.steal_tail_r * self.steal_decay_coeff);

        let out_l = sanitize_and_flush_f64(tap_l + self.steal_tail_l);
        let out_r = sanitize_and_flush_f64(tap_r + self.steal_tail_r);

        self.last_out_l = out_l;
        self.last_out_r = out_r;
        self.age_samples = self.age_samples.saturating_add(1);

        let mag = out_l.abs().max(out_r.abs());
        self.envelope_rms = flush_denormal(self.envelope_rms * 0.996 + mag * 0.004);

        let allow_deactivate = !self.gate || params.exciter_kind == WaveguideExciterKind::Pluck;
        if allow_deactivate
            && self.envelope_rms < QUIET_DEACTIVATE_THRESHOLD
            && mag < QUIET_DEACTIVATE_THRESHOLD
            && self.steal_tail_l.abs() < QUIET_DEACTIVATE_THRESHOLD
            && self.steal_tail_r.abs() < QUIET_DEACTIVATE_THRESHOLD
        {
            self.quiet_samples += 1;
            if self.quiet_samples >= QUIET_DEACTIVATE_SAMPLES {
                self.active = false;
                self.releasing = false;
                self.gate = false;
                self.envelope_rms = 0.0;
            }
        } else {
            self.quiet_samples = 0;
        }

        (out_l, out_r)
    }

    fn configure_pitch_and_loop(&mut self, freq_hz: f64, params: &VoiceRenderParams) {
        let safe_freq = freq_hz.clamp(16.0, self.sample_rate * 0.42);
        let decay = if self.releasing {
            params.release_secs.clamp(0.02, 4.0)
        } else {
            params.decay_secs.clamp(0.1, 15.0)
        };
        let extra_release_damping = if self.releasing { 0.35 } else { 0.0 };
        let damping = (params.damping + extra_release_damping).clamp(0.0, 1.0);
        let brightness =
            (params.brightness * 0.8 + self.timbre_smoother.current() * 0.2).clamp(0.0, 1.0);
        let dispersion = params.dispersion.clamp(0.0, MAX_DISPERSION_COEFF);

        self.loop_filter
            .configure(safe_freq, damping, brightness, dispersion, decay);
        let loop_delay = self.loop_filter.phase_delay_samples(safe_freq);
        let period_samples = self.sample_rate / safe_freq;
        let delay_target =
            (period_samples - loop_delay).clamp(2.0, (WAVEGUIDE_MAX_DELAY_SAMPLES - 4) as f64);
        self.delay_line.set_delay_samples(delay_target);
    }
}

pub fn select_victim_voice(voices: &[WaveguideVoice; WAVEGUIDE_MAX_VOICES]) -> (usize, bool) {
    for (idx, voice) in voices.iter().enumerate() {
        if !voice.is_active() {
            return (idx, false);
        }
    }

    let mut best_idx = 0_usize;
    let mut best_releasing = voices[0].is_releasing();
    let mut best_rms = voices[0].envelope_rms();
    let mut best_age = voices[0].age_samples();

    for (idx, voice) in voices.iter().enumerate().skip(1) {
        let rel = voice.is_releasing();
        let rms = voice.envelope_rms();
        let age = voice.age_samples();

        let better = if rel != best_releasing {
            rel
        } else if (rms - best_rms).abs() > 1e-4 {
            rms < best_rms
        } else {
            age > best_age
        };

        if better {
            best_idx = idx;
            best_releasing = rel;
            best_rms = rms;
            best_age = age;
        }
    }

    (best_idx, true)
}

#[inline]
pub fn midi_note_to_hz(note: u8, bend_semitones: f64) -> f64 {
    let bend = if bend_semitones.is_finite() {
        bend_semitones.clamp(-24.0, 24.0)
    } else {
        0.0
    };
    440.0 * 2.0_f64.powf(((note as f64) + bend - 69.0) / 12.0)
}

#[inline]
pub fn sanitize_sample_rate(sample_rate: f64) -> f64 {
    if sample_rate.is_finite() {
        sample_rate.clamp(8_000.0, 192_000.0)
    } else {
        48_000.0
    }
}

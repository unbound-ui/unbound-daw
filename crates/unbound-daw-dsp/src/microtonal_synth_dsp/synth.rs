use std::f64::consts::TAU;

use crate::smoother::{DENORMAL_FLUSH_THRESHOLD, ParamSmoother, flush_denormal};

use super::beat_monitor::{BeatMonitorSnapshot, VoicePullTelemetry, evaluate_beat_monitor};
use super::config::{
    AdaptiveJustConfig, AuditionTimbre, MAX_MICROTONAL_VOICES, sanitize_freq_hz,
    standard_12tet_table_hz,
};
use super::hermode::{HermodeVoiceInput, compute_hermode_offsets_cents};

const DEFAULT_MASTER_GAIN: f32 = 0.5;
const VOICE_HEADROOM_SCALE: f64 = 0.25;
const ENV_IDLE_THRESHOLD: f64 = 1e-6;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EnvelopeStage {
    Idle,
    Attack,
    Decay,
    Sustain,
    Release,
}

#[derive(Debug, Clone, Copy)]
struct AuditionVoice {
    active: bool,
    releasing: bool,
    midi_key: u8,
    velocity: f32,
    age_samples: u64,
    phase: f64,
    env: f64,
    env_stage: EnvelopeStage,
    base_freq_hz: f64,
    pulled_freq_hz: f64,
    offset_smoother: ParamSmoother,
    pan_left: f64,
    pan_right: f64,
}

impl AuditionVoice {
    fn inactive(sample_rate_hz: f64, smooth_ms: f64) -> Self {
        Self {
            active: false,
            releasing: false,
            midi_key: 0,
            velocity: 0.0,
            age_samples: 0,
            phase: 0.0,
            env: 0.0,
            env_stage: EnvelopeStage::Idle,
            base_freq_hz: 440.0,
            pulled_freq_hz: 440.0,
            offset_smoother: ParamSmoother::new(0.0, smooth_ms, sample_rate_hz),
            pan_left: std::f64::consts::FRAC_1_SQRT_2,
            pan_right: std::f64::consts::FRAC_1_SQRT_2,
        }
    }

    fn reset_envelope_for_timbre(&mut self) {
        self.env_stage = EnvelopeStage::Attack;
        self.releasing = false;
        self.age_samples = 0;
    }
}

pub struct MicrotonalAuditionSynth {
    sample_rate_hz: f64,
    tuning_hz: [f64; 128],
    timbre: AuditionTimbre,
    master_gain: f32,
    adaptive_config: AdaptiveJustConfig,
    voices: [AuditionVoice; MAX_MICROTONAL_VOICES],
    telemetry: BeatMonitorSnapshot,
}

impl MicrotonalAuditionSynth {
    pub fn new(sample_rate_hz: f64) -> Self {
        let sr = if sample_rate_hz.is_finite() {
            sample_rate_hz.clamp(8_000.0, 384_000.0)
        } else {
            48_000.0
        };
        let adaptive_config = AdaptiveJustConfig::default();
        let voices = [AuditionVoice::inactive(sr, f64::from(adaptive_config.smooth_ms));
            MAX_MICROTONAL_VOICES];
        Self {
            sample_rate_hz: sr,
            tuning_hz: standard_12tet_table_hz(440.0),
            timbre: AuditionTimbre::PureSine,
            master_gain: DEFAULT_MASTER_GAIN,
            adaptive_config,
            voices,
            telemetry: BeatMonitorSnapshot::default(),
        }
    }

    pub fn set_tuning_table_hz(&mut self, freqs_hz: &[f64; 128]) {
        let fallback = standard_12tet_table_hz(440.0);
        let mut i = 0usize;
        while i < 128 {
            self.tuning_hz[i] = sanitize_freq_hz(freqs_hz[i], fallback[i]);
            i += 1;
        }
        let mut v = 0usize;
        while v < MAX_MICROTONAL_VOICES {
            if self.voices[v].active {
                let key = usize::from(self.voices[v].midi_key.min(127));
                self.voices[v].base_freq_hz = self.tuning_hz[key];
                let offset = self.voices[v].offset_smoother.current();
                self.voices[v].pulled_freq_hz =
                    self.voices[v].base_freq_hz * 2.0_f64.powf(offset / 1200.0);
            }
            v += 1;
        }
        self.recompute_hermode_targets();
        self.refresh_telemetry();
    }

    pub fn set_timbre(&mut self, timbre: AuditionTimbre) {
        self.timbre = timbre;
    }

    pub fn set_master_gain(&mut self, gain: f32) {
        self.master_gain = if gain.is_finite() {
            gain.clamp(0.0, 2.0)
        } else {
            DEFAULT_MASTER_GAIN
        };
    }

    pub fn set_adaptive_config(&mut self, config: AdaptiveJustConfig) {
        self.adaptive_config = config.sanitized();
        let tau_ms = f64::from(self.adaptive_config.smooth_ms);
        let mut v = 0usize;
        while v < MAX_MICROTONAL_VOICES {
            let current = self.voices[v].offset_smoother.current();
            let target = self.voices[v].offset_smoother.target();
            let mut smoother = ParamSmoother::new(current, tau_ms, self.sample_rate_hz);
            smoother.set_target(target);
            self.voices[v].offset_smoother = smoother;
            v += 1;
        }
        self.recompute_hermode_targets();
        self.refresh_telemetry();
    }

    pub fn note_on(&mut self, midi_key: u8, velocity: f32) {
        let key = midi_key.min(127);
        let vel = if velocity.is_finite() {
            velocity.clamp(0.0, 1.0)
        } else {
            0.0
        };
        if vel <= 0.0 {
            self.note_off(key);
            return;
        }

        let slot = self.select_voice_slot(key);
        let base_freq = self.tuning_hz[usize::from(key)];
        let pan = ((f64::from(key) - 60.0) / 48.0).clamp(-0.35, 0.35);
        let angle = (pan + 1.0) * std::f64::consts::FRAC_PI_4;

        let prev_active_same_key = self.voices[slot].active && self.voices[slot].midi_key == key;
        let current_offset = if prev_active_same_key {
            self.voices[slot].offset_smoother.current()
        } else {
            0.0
        };

        let mut smoother = ParamSmoother::new(
            current_offset,
            f64::from(self.adaptive_config.smooth_ms),
            self.sample_rate_hz,
        );
        smoother.set_target(current_offset);

        self.voices[slot].active = true;
        self.voices[slot].midi_key = key;
        self.voices[slot].velocity = vel;
        self.voices[slot].base_freq_hz = base_freq;
        self.voices[slot].pulled_freq_hz = base_freq * 2.0_f64.powf(current_offset / 1200.0);
        self.voices[slot].offset_smoother = smoother;
        self.voices[slot].pan_left = angle.cos();
        self.voices[slot].pan_right = angle.sin();
        if !prev_active_same_key {
            self.voices[slot].phase = 0.0;
            self.voices[slot].env = 0.0;
        }
        self.voices[slot].reset_envelope_for_timbre();

        self.recompute_hermode_targets();
        self.refresh_telemetry();
    }

    pub fn note_off(&mut self, midi_key: u8) {
        let key = midi_key.min(127);
        let mut changed = false;
        let mut v = 0usize;
        while v < MAX_MICROTONAL_VOICES {
            if self.voices[v].active && !self.voices[v].releasing && self.voices[v].midi_key == key
            {
                self.voices[v].releasing = true;
                self.voices[v].env_stage = EnvelopeStage::Release;
                changed = true;
            }
            v += 1;
        }
        if changed {
            self.recompute_hermode_targets();
            self.refresh_telemetry();
        }
    }

    pub fn all_notes_off(&mut self) {
        let mut v = 0usize;
        while v < MAX_MICROTONAL_VOICES {
            if self.voices[v].active {
                self.voices[v].releasing = true;
                self.voices[v].env_stage = EnvelopeStage::Release;
            }
            v += 1;
        }
        self.recompute_hermode_targets();
        self.refresh_telemetry();
    }

    pub fn process_block(&mut self, out_left: &mut [f32], out_right: &mut [f32]) {
        let frames = out_left.len().min(out_right.len());
        let master = f64::from(self.master_gain) * VOICE_HEADROOM_SCALE;
        let inv_sr = 1.0 / self.sample_rate_hz;
        let nyquist_guard = 0.45 * self.sample_rate_hz;

        let mut frame = 0usize;
        while frame < frames {
            let mut sum_l = 0.0_f64;
            let mut sum_r = 0.0_f64;
            let mut any_deactivated = false;

            let mut v = 0usize;
            while v < MAX_MICROTONAL_VOICES {
                if self.voices[v].active {
                    let voice = &mut self.voices[v];
                    let offset_cents = voice.offset_smoother.next();
                    let freq = voice.base_freq_hz * 2.0_f64.powf(offset_cents / 1200.0);
                    voice.pulled_freq_hz = freq;

                    let env = advance_envelope(voice, self.timbre, self.sample_rate_hz);
                    if !voice.active {
                        any_deactivated = true;
                    } else {
                        let sample = render_timbre_sample(
                            self.timbre,
                            voice.phase,
                            freq,
                            nyquist_guard,
                            (voice.age_samples as f64) * inv_sr,
                        );
                        let amp = flush_denormal(sample * env * f64::from(voice.velocity));
                        sum_l += amp * voice.pan_left;
                        sum_r += amp * voice.pan_right;

                        voice.phase += freq * inv_sr;
                        if voice.phase >= 1.0 {
                            voice.phase -= voice.phase.floor();
                        }
                        voice.age_samples = voice.age_samples.saturating_add(1);
                    }
                }
                v += 1;
            }

            if any_deactivated {
                self.recompute_hermode_targets();
            }

            let out_l = sanitize_output_sample(sum_l * master);
            let out_r = sanitize_output_sample(sum_r * master);
            out_left[frame] = out_l;
            out_right[frame] = out_r;
            frame += 1;
        }

        let mut extra = frames;
        while extra < out_left.len() {
            out_left[extra] = 0.0;
            extra += 1;
        }
        extra = frames;
        while extra < out_right.len() {
            out_right[extra] = 0.0;
            extra += 1;
        }

        self.refresh_telemetry();
    }

    pub fn telemetry(&self) -> BeatMonitorSnapshot {
        self.telemetry
    }

    fn select_voice_slot(&self, midi_key: u8) -> usize {
        let mut v = 0usize;
        while v < MAX_MICROTONAL_VOICES {
            if self.voices[v].active && self.voices[v].midi_key == midi_key {
                return v;
            }
            v += 1;
        }

        v = 0;
        while v < MAX_MICROTONAL_VOICES {
            if !self.voices[v].active {
                return v;
            }
            v += 1;
        }

        let mut oldest_releasing: Option<(usize, u64)> = None;
        let mut oldest_any = (0usize, self.voices[0].age_samples);
        v = 0;
        while v < MAX_MICROTONAL_VOICES {
            let age = self.voices[v].age_samples;
            if age > oldest_any.1 {
                oldest_any = (v, age);
            }
            if self.voices[v].releasing {
                match oldest_releasing {
                    None => oldest_releasing = Some((v, age)),
                    Some((_, best_age)) if age > best_age => oldest_releasing = Some((v, age)),
                    _ => {}
                }
            }
            v += 1;
        }

        match oldest_releasing {
            Some((idx, _)) => idx,
            None => oldest_any.0,
        }
    }

    fn recompute_hermode_targets(&mut self) {
        let mut inputs = [HermodeVoiceInput::default(); MAX_MICROTONAL_VOICES];
        let mut v = 0usize;
        while v < MAX_MICROTONAL_VOICES {
            inputs[v] = HermodeVoiceInput {
                active: self.voices[v].active,
                releasing: self.voices[v].releasing,
                midi_key: self.voices[v].midi_key,
                base_freq_hz: self.voices[v].base_freq_hz,
                current_offset_cents: self.voices[v].offset_smoother.current(),
            };
            v += 1;
        }

        let targets = compute_hermode_offsets_cents(&inputs, self.adaptive_config);
        v = 0;
        while v < MAX_MICROTONAL_VOICES {
            if self.voices[v].active {
                self.voices[v].offset_smoother.set_target(targets[v]);
            }
            v += 1;
        }
    }

    fn refresh_telemetry(&mut self) {
        let mut voice_telemetry = [VoicePullTelemetry::default(); MAX_MICROTONAL_VOICES];
        let mut v = 0usize;
        while v < MAX_MICROTONAL_VOICES {
            if self.voices[v].active {
                let offset = self.voices[v].offset_smoother.current();
                let pulled = self.voices[v].base_freq_hz * 2.0_f64.powf(offset / 1200.0);
                voice_telemetry[v] = VoicePullTelemetry {
                    active: true,
                    midi_key: self.voices[v].midi_key,
                    base_freq_hz: self.voices[v].base_freq_hz,
                    pulled_freq_hz: pulled,
                    adaptive_offset_cents: offset as f32,
                };
            }
            v += 1;
        }
        self.telemetry = evaluate_beat_monitor(&voice_telemetry);
    }
}

fn envelope_params_for_timbre(timbre: AuditionTimbre) -> (f64, f64, f64, f64) {
    match timbre {
        AuditionTimbre::PureSine => (0.005, 0.020, 1.0, 0.030),
        AuditionTimbre::HarmonicOrgan => (0.008, 0.020, 1.0, 0.040),
        AuditionTimbre::PluckedHarp => (0.002, 0.450, 0.0, 0.080),
        AuditionTimbre::WarmEpiano => (0.004, 0.650, 0.45, 0.120),
    }
}

fn advance_envelope(voice: &mut AuditionVoice, timbre: AuditionTimbre, sample_rate_hz: f64) -> f64 {
    let (attack_s, decay_s, sustain, release_s) = envelope_params_for_timbre(timbre);
    match voice.env_stage {
        EnvelopeStage::Idle => {
            voice.active = false;
            voice.env = 0.0;
        }
        EnvelopeStage::Attack => {
            let step = 1.0 / (attack_s * sample_rate_hz).max(1.0);
            voice.env += step;
            if voice.env >= 1.0 {
                voice.env = 1.0;
                voice.env_stage = EnvelopeStage::Decay;
            }
        }
        EnvelopeStage::Decay => {
            let coeff = (-1.0 / (decay_s * sample_rate_hz).max(1.0)).exp();
            voice.env = flush_denormal(sustain + (voice.env - sustain) * coeff);
            if sustain <= 0.0 && voice.env <= ENV_IDLE_THRESHOLD {
                voice.env = 0.0;
                voice.env_stage = EnvelopeStage::Idle;
                voice.active = false;
            } else if sustain > 0.0 && (voice.env - sustain).abs() <= ENV_IDLE_THRESHOLD {
                voice.env = sustain;
                voice.env_stage = EnvelopeStage::Sustain;
            }
        }
        EnvelopeStage::Sustain => {
            voice.env = sustain;
        }
        EnvelopeStage::Release => {
            let coeff = (-1.0 / (release_s * sample_rate_hz).max(1.0)).exp();
            voice.env = flush_denormal(voice.env * coeff);
            if voice.env <= ENV_IDLE_THRESHOLD {
                voice.env = 0.0;
                voice.env_stage = EnvelopeStage::Idle;
                voice.active = false;
            }
        }
    }
    voice.env
}

fn render_timbre_sample(
    timbre: AuditionTimbre,
    phase: f64,
    freq_hz: f64,
    nyquist_guard: f64,
    age_sec: f64,
) -> f64 {
    let base_angle = TAU * phase;
    match timbre {
        AuditionTimbre::PureSine => base_angle.sin(),
        AuditionTimbre::HarmonicOrgan => {
            const WEIGHTS: [f64; 6] = [1.0, 0.5, 0.35, 0.22, 0.14, 0.08];
            const NORM: f64 = 1.0 / 2.29;
            let mut acc = 0.0;
            let mut h = 0usize;
            while h < 6 {
                let mult = (h + 1) as f64;
                if freq_hz * mult < nyquist_guard {
                    acc += WEIGHTS[h] * (base_angle * mult).sin();
                }
                h += 1;
            }
            acc * NORM
        }
        AuditionTimbre::PluckedHarp => {
            const WEIGHTS: [f64; 5] = [1.0, 0.55, 0.32, 0.18, 0.10];
            const DECAYS: [f64; 5] = [0.0, 2.2, 4.8, 8.0, 12.0];
            const NORM: f64 = 1.0 / 2.15;
            let mut acc = 0.0;
            let mut h = 0usize;
            while h < 5 {
                let mult = (h + 1) as f64;
                if freq_hz * mult < nyquist_guard {
                    let damp = (-DECAYS[h] * age_sec).exp();
                    acc += WEIGHTS[h] * damp * (base_angle * mult).sin();
                }
                h += 1;
            }
            acc * NORM
        }
        AuditionTimbre::WarmEpiano => {
            let mut acc = base_angle.sin();
            if freq_hz * 2.0 < nyquist_guard {
                acc += 0.28 * (-2.5 * age_sec).exp() * (base_angle * 2.0).sin();
            }
            if freq_hz * 3.0 < nyquist_guard {
                acc += 0.18 * (-7.5 * age_sec).exp() * (base_angle * 3.0).sin();
            }
            if freq_hz * 4.0 < nyquist_guard {
                acc += 0.10 * (-11.0 * age_sec).exp() * (base_angle * 4.0).sin();
            }
            acc * (1.0 / 1.56)
        }
    }
}

fn sanitize_output_sample(value: f64) -> f32 {
    if !value.is_finite() {
        return 0.0;
    }
    let limited = if value.abs() > 1.0 {
        value.tanh()
    } else {
        value
    };
    let flushed = flush_denormal(limited);
    let out = flushed as f32;
    if out.is_finite() && f64::from(out).abs() >= DENORMAL_FLUSH_THRESHOLD {
        out
    } else {
        0.0
    }
}

pub fn render_offline_reference(
    sample_rate_hz: f64,
    freqs_hz: &[f64; 128],
    timbre: AuditionTimbre,
    adaptive_config: AdaptiveJustConfig,
    events: &[(usize, bool, u8, f32)],
    total_frames: usize,
) -> (Vec<f32>, Vec<f32>) {
    let mut synth = MicrotonalAuditionSynth::new(sample_rate_hz);
    synth.set_tuning_table_hz(freqs_hz);
    synth.set_timbre(timbre);
    synth.set_adaptive_config(adaptive_config);

    let mut sorted_indices: Vec<usize> = (0..events.len()).collect();
    sorted_indices.sort_by_key(|&idx| (events[idx].0, idx));

    let mut out_left = vec![0.0_f32; total_frames];
    let mut out_right = vec![0.0_f32; total_frames];

    let mut cursor = 0usize;
    let mut ev_pos = 0usize;
    while cursor < total_frames {
        while ev_pos < sorted_indices.len() {
            let (ev_frame, is_on, key, vel) = events[sorted_indices[ev_pos]];
            if ev_frame <= cursor {
                if is_on {
                    synth.note_on(key, vel);
                } else {
                    synth.note_off(key);
                }
                ev_pos += 1;
            } else {
                break;
            }
        }

        let next_boundary = if ev_pos < sorted_indices.len() {
            events[sorted_indices[ev_pos]].0.min(total_frames)
        } else {
            total_frames
        };

        if next_boundary > cursor {
            synth.process_block(
                &mut out_left[cursor..next_boundary],
                &mut out_right[cursor..next_boundary],
            );
            cursor = next_boundary;
        }
    }

    (out_left, out_right)
}

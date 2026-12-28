use std::f64::consts::{PI, TAU};

use crate::BLOCK_FRAMES;
use crate::nodes::{NoteSource, Waveform, midi_note_to_hz};
use crate::smoother::{ParamSmoother, flush_denormal, param_key_hash};

pub const LEAD_MAX_VOICES: usize = 8;

const HASH_OSC_MIX: u64 = param_key_hash("osc_mix");
const HASH_DETUNE_CENTS: u64 = param_key_hash("detune_cents");
const HASH_PULSE_WIDTH: u64 = param_key_hash("pulse_width");
const HASH_GLIDE_MS: u64 = param_key_hash("glide_ms");
const HASH_VIBRATO_RATE_HZ: u64 = param_key_hash("vibrato_rate_hz");
const HASH_VIBRATO_DEPTH_CENTS: u64 = param_key_hash("vibrato_depth_cents");
const HASH_CUTOFF_HZ: u64 = param_key_hash("cutoff_hz");
const HASH_RESONANCE: u64 = param_key_hash("resonance");
const HASH_FILTER_ENV_HZ: u64 = param_key_hash("filter_env_hz");
const HASH_ATTACK_MS: u64 = param_key_hash("attack_ms");
const HASH_DECAY_MS: u64 = param_key_hash("decay_ms");
const HASH_SUSTAIN: u64 = param_key_hash("sustain");
const HASH_RELEASE_MS: u64 = param_key_hash("release_ms");
const HASH_DRIVE: u64 = param_key_hash("drive");
const HASH_GAIN: u64 = param_key_hash("gain");

#[derive(Debug, Clone, Copy)]
pub struct SynthLeadParams {
    pub waveform: Waveform,
    pub osc_mix: f64,
    pub detune_cents: f64,
    pub pulse_width: f64,
    pub glide_ms: f64,
    pub vibrato_rate_hz: f64,
    pub vibrato_depth_cents: f64,
    pub cutoff_hz: f64,
    pub resonance: f64,
    pub filter_env_hz: f64,
    pub attack_ms: f64,
    pub decay_ms: f64,
    pub sustain: f64,
    pub release_ms: f64,
    pub drive: f64,
    pub gain: f64,
}

impl Default for SynthLeadParams {
    fn default() -> Self {
        Self {
            waveform: Waveform::Saw,
            osc_mix: 0.5,
            detune_cents: 12.0,
            pulse_width: 0.5,
            glide_ms: 25.0,
            vibrato_rate_hz: 5.5,
            vibrato_depth_cents: 8.0,
            cutoff_hz: 2_800.0,
            resonance: 1.6,
            filter_env_hz: 2_400.0,
            attack_ms: 6.0,
            decay_ms: 220.0,
            sustain: 0.7,
            release_ms: 140.0,
            drive: 1.8,
            gain: 0.9,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LeadStage {
    Idle,
    Attack,
    Decay,
    Sustain,
    Release,
    HardFade,
}

#[derive(Debug, Clone, Copy)]
struct LeadVoice {
    stage: LeadStage,
    pitch: u8,
    source: NoteSource,
    velocity_gain: f64,
    current_freq: f64,
    target_freq: f64,
    phase_a: f64,
    phase_b: f64,
    vibrato_phase: f64,
    amp_env: f64,
    filter_env: f64,
    hard_fade_step: f64,
    ic1eq: f64,
    ic2eq: f64,
    trigger_order: u64,
    release_order: u64,
}

impl LeadVoice {
    const fn idle() -> Self {
        Self {
            stage: LeadStage::Idle,
            pitch: 0,
            source: NoteSource::Sequence,
            velocity_gain: 0.0,
            current_freq: 440.0,
            target_freq: 440.0,
            phase_a: 0.0,
            phase_b: 0.0,
            vibrato_phase: 0.0,
            amp_env: 0.0,
            filter_env: 0.0,
            hard_fade_step: 0.0,
            ic1eq: 0.0,
            ic2eq: 0.0,
            trigger_order: 0,
            release_order: 0,
        }
    }
}

#[derive(Debug, Clone)]
pub struct SynthLead {
    params: SynthLeadParams,
    sample_rate_hz: f64,
    voices: [LeadVoice; LEAD_MAX_VOICES],
    last_freq: Option<f64>,
    trigger_counter: u64,
    release_counter: u64,
    cutoff_smoother: ParamSmoother,
    resonance_smoother: ParamSmoother,
    drive_smoother: ParamSmoother,
    gain_smoother: ParamSmoother,
}

impl SynthLead {
    pub fn new(params: SynthLeadParams, sample_rate_hz: f64) -> Self {
        let max_cutoff = sample_rate_hz * 0.45;
        Self {
            params,
            sample_rate_hz,
            voices: [LeadVoice::idle(); LEAD_MAX_VOICES],
            last_freq: None,
            trigger_counter: 0,
            release_counter: 0,
            cutoff_smoother: ParamSmoother::new(
                params.cutoff_hz.clamp(20.0, max_cutoff),
                10.0,
                sample_rate_hz,
            ),
            resonance_smoother: ParamSmoother::new(
                params.resonance.clamp(0.1, 12.0),
                10.0,
                sample_rate_hz,
            ),
            drive_smoother: ParamSmoother::new(params.drive.clamp(1.0, 10.0), 8.0, sample_rate_hz),
            gain_smoother: ParamSmoother::new(params.gain.clamp(0.0, 2.0), 8.0, sample_rate_hz),
        }
    }

    pub fn set_float_param_by_hash(&mut self, param_hash: u64, value: f64) -> bool {
        if !value.is_finite() {
            return false;
        }
        let max_cutoff = self.sample_rate_hz * 0.45;
        match param_hash {
            HASH_OSC_MIX => {
                self.params.osc_mix = value.clamp(0.0, 1.0);
                true
            }
            HASH_DETUNE_CENTS => {
                self.params.detune_cents = value.clamp(-100.0, 100.0);
                true
            }
            HASH_PULSE_WIDTH => {
                self.params.pulse_width = value.clamp(0.1, 0.9);
                true
            }
            HASH_GLIDE_MS => {
                self.params.glide_ms = value.clamp(0.0, 500.0);
                true
            }
            HASH_VIBRATO_RATE_HZ => {
                self.params.vibrato_rate_hz = value.clamp(0.1, 15.0);
                true
            }
            HASH_VIBRATO_DEPTH_CENTS => {
                self.params.vibrato_depth_cents = value.clamp(0.0, 100.0);
                true
            }
            HASH_CUTOFF_HZ => {
                let v = value.clamp(20.0, max_cutoff);
                self.params.cutoff_hz = v;
                self.cutoff_smoother.set_target(v);
                true
            }
            HASH_RESONANCE => {
                let v = value.clamp(0.1, 12.0);
                self.params.resonance = v;
                self.resonance_smoother.set_target(v);
                true
            }
            HASH_FILTER_ENV_HZ => {
                self.params.filter_env_hz = value.clamp(0.0, 12_000.0);
                true
            }
            HASH_ATTACK_MS => {
                self.params.attack_ms = value.clamp(0.5, 2_000.0);
                true
            }
            HASH_DECAY_MS => {
                self.params.decay_ms = value.clamp(5.0, 3_000.0);
                true
            }
            HASH_SUSTAIN => {
                self.params.sustain = value.clamp(0.0, 1.0);
                true
            }
            HASH_RELEASE_MS => {
                self.params.release_ms = value.clamp(5.0, 5_000.0);
                true
            }
            HASH_DRIVE => {
                let v = value.clamp(1.0, 10.0);
                self.params.drive = v;
                self.drive_smoother.set_target(v);
                true
            }
            HASH_GAIN => {
                let v = value.clamp(0.0, 2.0);
                self.params.gain = v;
                self.gain_smoother.set_target(v);
                true
            }
            _ => false,
        }
    }

    pub fn note_on(&mut self, pitch: u8, velocity: u8, source: NoteSource) {
        let slot = self.select_slot();
        self.trigger_counter = self.trigger_counter.wrapping_add(1);
        let target_freq = midi_note_to_hz(pitch);
        let start_freq = if self.params.glide_ms > 0.1 {
            self.last_freq.unwrap_or(target_freq)
        } else {
            target_freq
        };
        self.last_freq = Some(target_freq);
        self.voices[slot] = LeadVoice {
            stage: LeadStage::Attack,
            pitch,
            source,
            velocity_gain: f64::from(velocity) / 127.0,
            current_freq: start_freq,
            target_freq,
            phase_a: 0.0,
            phase_b: 0.25,
            vibrato_phase: 0.0,
            amp_env: 0.0,
            filter_env: 1.0,
            hard_fade_step: 0.0,
            ic1eq: 0.0,
            ic2eq: 0.0,
            trigger_order: self.trigger_counter,
            release_order: 0,
        };
    }

    pub fn note_off(&mut self, pitch: u8, source: NoteSource) {
        for voice in &mut self.voices {
            if voice.pitch == pitch
                && voice.source == source
                && matches!(
                    voice.stage,
                    LeadStage::Attack | LeadStage::Decay | LeadStage::Sustain
                )
            {
                self.release_counter = self.release_counter.wrapping_add(1);
                voice.stage = LeadStage::Release;
                voice.release_order = self.release_counter;
            }
        }
    }

    pub fn release_sequence_notes(&mut self) {
        for voice in &mut self.voices {
            if voice.source == NoteSource::Sequence
                && matches!(
                    voice.stage,
                    LeadStage::Attack | LeadStage::Decay | LeadStage::Sustain
                )
            {
                self.release_counter = self.release_counter.wrapping_add(1);
                voice.stage = LeadStage::Release;
                voice.release_order = self.release_counter;
            }
        }
    }

    pub fn active_voice_count(&self) -> usize {
        self.voices
            .iter()
            .filter(|v| v.stage != LeadStage::Idle)
            .count()
    }

    pub fn all_notes_off(&mut self) {
        for voice in &mut self.voices {
            if matches!(
                voice.stage,
                LeadStage::Attack | LeadStage::Decay | LeadStage::Sustain
            ) {
                self.release_counter = self.release_counter.wrapping_add(1);
                voice.stage = LeadStage::Release;
                voice.release_order = self.release_counter;
            }
        }
    }

    pub fn hard_fade(&mut self, fade_frames: usize) {
        let denom = fade_frames.max(1) as f64;
        for voice in &mut self.voices {
            if voice.stage != LeadStage::Idle {
                voice.stage = LeadStage::HardFade;
                voice.hard_fade_step = voice.amp_env / denom;
            }
        }
    }

    pub fn render_range(
        &mut self,
        out_l: &mut [f64; BLOCK_FRAMES],
        out_r: &mut [f64; BLOCK_FRAMES],
        start: usize,
        end: usize,
    ) {
        out_l[start..end].fill(0.0);
        out_r[start..end].fill(0.0);

        let sr = self.sample_rate_hz;
        let max_cutoff = sr * 0.45;
        let attack_step = 1.0 / ((self.params.attack_ms.max(0.5) * 0.001) * sr).max(1.0);
        let decay_step = (1.0 - self.params.sustain.clamp(0.0, 1.0))
            / ((self.params.decay_ms.max(5.0) * 0.001) * sr).max(1.0);
        let release_step = 1.0 / ((self.params.release_ms.max(5.0) * 0.001) * sr).max(1.0);
        let filter_decay = (-1.0 / ((self.params.decay_ms.max(5.0) * 0.001) * sr).max(1.0)).exp();
        let sustain = self.params.sustain.clamp(0.0, 1.0);
        let detune_ratio = 2.0_f64.powf(self.params.detune_cents / 1200.0);
        let osc_mix = self.params.osc_mix.clamp(0.0, 1.0);
        let pulse_width = self.params.pulse_width.clamp(0.1, 0.9);
        let glide_alpha = if self.params.glide_ms > 0.1 {
            1.0 - (-1.0 / (self.params.glide_ms * 0.001 * sr).max(1.0)).exp()
        } else {
            1.0
        };
        let vib_inc = self.params.vibrato_rate_hz.clamp(0.1, 15.0) / sr;
        let vib_depth = self.params.vibrato_depth_cents.clamp(0.0, 100.0);
        let norm_voices = 1.0 / (LEAD_MAX_VOICES as f64).sqrt();

        let mut cutoff_buf = [0.0_f64; BLOCK_FRAMES];
        let mut q_buf = [0.0_f64; BLOCK_FRAMES];
        let mut drive_buf = [0.0_f64; BLOCK_FRAMES];
        let mut gain_buf = [0.0_f64; BLOCK_FRAMES];
        for i in start..end {
            cutoff_buf[i] = self.cutoff_smoother.next();
            q_buf[i] = self.resonance_smoother.next().clamp(0.1, 12.0);
            drive_buf[i] = self.drive_smoother.next().clamp(1.0, 10.0);
            gain_buf[i] = self.gain_smoother.next() * norm_voices * 0.5;
        }

        for voice in &mut self.voices {
            if voice.stage == LeadStage::Idle {
                continue;
            }
            for i in start..end {
                match voice.stage {
                    LeadStage::Idle => break,
                    LeadStage::Attack => {
                        voice.amp_env += attack_step;
                        if voice.amp_env >= 1.0 {
                            voice.amp_env = 1.0;
                            voice.stage = LeadStage::Decay;
                        }
                    }
                    LeadStage::Decay => {
                        voice.amp_env -= decay_step;
                        if voice.amp_env <= sustain {
                            voice.amp_env = sustain;
                            voice.stage = LeadStage::Sustain;
                        }
                    }
                    LeadStage::Sustain => {}
                    LeadStage::Release => {
                        voice.amp_env -= release_step;
                        if voice.amp_env <= 1e-6 {
                            voice.amp_env = 0.0;
                            voice.stage = LeadStage::Idle;
                            break;
                        }
                    }
                    LeadStage::HardFade => {
                        voice.amp_env -= voice.hard_fade_step;
                        if voice.amp_env <= 1e-6 {
                            voice.amp_env = 0.0;
                            voice.stage = LeadStage::Idle;
                            break;
                        }
                    }
                }

                voice.current_freq += (voice.target_freq - voice.current_freq) * glide_alpha;
                voice.vibrato_phase = (voice.vibrato_phase + vib_inc).fract();
                let vib_cents = (TAU * voice.vibrato_phase).sin() * vib_depth;
                let vib_mul = 2.0_f64.powf(vib_cents / 1200.0);
                let freq_a = voice.current_freq * vib_mul;
                let freq_b = freq_a * detune_ratio;

                let osc_a = eval_lead_osc(self.params.waveform, voice.phase_a, pulse_width);
                let osc_b = eval_lead_osc(self.params.waveform, voice.phase_b, pulse_width);
                voice.phase_a = (voice.phase_a + freq_a / sr).fract();
                voice.phase_b = (voice.phase_b + freq_b / sr).fract();

                let raw = osc_a * (1.0 - osc_mix) + osc_b * osc_mix;

                voice.filter_env = flush_denormal(voice.filter_env * filter_decay);
                let cutoff = (cutoff_buf[i] + self.params.filter_env_hz * voice.filter_env)
                    .clamp(20.0, max_cutoff);
                let g = (PI * cutoff / sr).tan();
                let k = 1.0 / q_buf[i];
                let a1 = 1.0 / (1.0 + g * (g + k));
                let a2 = g * a1;
                let a3 = g * a2;
                let v3 = raw - voice.ic2eq;
                let v1 = a1 * voice.ic1eq + a2 * v3;
                let v2 = voice.ic2eq + a2 * voice.ic1eq + a3 * v3;
                voice.ic1eq = flush_denormal(2.0 * v1 - voice.ic1eq);
                voice.ic2eq = flush_denormal(2.0 * v2 - voice.ic2eq);

                let drive = drive_buf[i];
                let shaped = (v2 * drive).tanh() / drive.tanh();
                let amp = voice.amp_env * voice.velocity_gain * gain_buf[i];
                let sample = shaped * amp;
                out_l[i] += sample * 1.02;
                out_r[i] += sample * 0.98;
            }
        }
    }

    fn select_slot(&self) -> usize {
        if let Some((idx, _)) = self
            .voices
            .iter()
            .enumerate()
            .find(|(_, v)| v.stage == LeadStage::Idle)
        {
            return idx;
        }
        if let Some((idx, _)) = self
            .voices
            .iter()
            .enumerate()
            .filter(|(_, v)| matches!(v.stage, LeadStage::Release | LeadStage::HardFade))
            .min_by_key(|(_, v)| v.release_order)
        {
            return idx;
        }
        self.voices
            .iter()
            .enumerate()
            .min_by_key(|(_, v)| v.trigger_order)
            .map_or(0, |(idx, _)| idx)
    }
}

fn eval_lead_osc(waveform: Waveform, phase: f64, pulse_width: f64) -> f64 {
    match waveform {
        Waveform::Sine => (TAU * phase).sin(),
        Waveform::Saw => 2.0 * phase - 1.0,
        Waveform::Square => {
            if phase < pulse_width {
                1.0
            } else {
                -1.0
            }
        }
        Waveform::Triangle => 1.0 - 4.0 * (phase - 0.5).abs(),
    }
}

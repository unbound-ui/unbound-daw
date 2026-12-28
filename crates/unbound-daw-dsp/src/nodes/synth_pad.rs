use std::f64::consts::{PI, TAU};

use crate::BLOCK_FRAMES;
use crate::nodes::{NoteSource, Waveform, midi_note_to_hz};
use crate::smoother::{ParamSmoother, flush_denormal, param_key_hash};

pub const PAD_MAX_VOICES: usize = 16;
const PAD_UNISON_COUNT: usize = 4;
const UNISON_OFFSETS: [f64; PAD_UNISON_COUNT] = [-1.5, -0.5, 0.5, 1.5];
const UNISON_PANS: [f64; PAD_UNISON_COUNT] = [-0.9, -0.3, 0.3, 0.9];

const HASH_UNISON_SPREAD_CENTS: u64 = param_key_hash("unison_spread_cents");
const HASH_STEREO_WIDTH: u64 = param_key_hash("stereo_width");
const HASH_CUTOFF_HZ: u64 = param_key_hash("cutoff_hz");
const HASH_RESONANCE: u64 = param_key_hash("resonance");
const HASH_FILTER_LFO_RATE_HZ: u64 = param_key_hash("filter_lfo_rate_hz");
const HASH_FILTER_LFO_DEPTH_HZ: u64 = param_key_hash("filter_lfo_depth_hz");
const HASH_ATTACK_MS: u64 = param_key_hash("attack_ms");
const HASH_DECAY_MS: u64 = param_key_hash("decay_ms");
const HASH_SUSTAIN: u64 = param_key_hash("sustain");
const HASH_RELEASE_MS: u64 = param_key_hash("release_ms");
const HASH_GAIN: u64 = param_key_hash("gain");

#[derive(Debug, Clone, Copy)]
pub struct SynthPadParams {
    pub waveform: Waveform,
    pub unison_spread_cents: f64,
    pub stereo_width: f64,
    pub cutoff_hz: f64,
    pub resonance: f64,
    pub filter_lfo_rate_hz: f64,
    pub filter_lfo_depth_hz: f64,
    pub attack_ms: f64,
    pub decay_ms: f64,
    pub sustain: f64,
    pub release_ms: f64,
    pub gain: f64,
}

impl Default for SynthPadParams {
    fn default() -> Self {
        Self {
            waveform: Waveform::Saw,
            unison_spread_cents: 16.0,
            stereo_width: 0.85,
            cutoff_hz: 1_800.0,
            resonance: 0.9,
            filter_lfo_rate_hz: 0.35,
            filter_lfo_depth_hz: 600.0,
            attack_ms: 320.0,
            decay_ms: 600.0,
            sustain: 0.78,
            release_ms: 900.0,
            gain: 0.85,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PadStage {
    Idle,
    Attack,
    Decay,
    Sustain,
    Release,
    HardFade,
}

#[derive(Debug, Clone, Copy)]
struct PadVoice {
    stage: PadStage,
    pitch: u8,
    source: NoteSource,
    velocity_gain: f64,
    freq: f64,
    phases: [f64; PAD_UNISON_COUNT],
    amp_env: f64,
    hard_fade_step: f64,
    ic1eq_l: f64,
    ic2eq_l: f64,
    ic1eq_r: f64,
    ic2eq_r: f64,
    trigger_order: u64,
    release_order: u64,
}

impl PadVoice {
    const fn idle() -> Self {
        Self {
            stage: PadStage::Idle,
            pitch: 0,
            source: NoteSource::Sequence,
            velocity_gain: 0.0,
            freq: 220.0,
            phases: [0.0; PAD_UNISON_COUNT],
            amp_env: 0.0,
            hard_fade_step: 0.0,
            ic1eq_l: 0.0,
            ic2eq_l: 0.0,
            ic1eq_r: 0.0,
            ic2eq_r: 0.0,
            trigger_order: 0,
            release_order: 0,
        }
    }
}

#[derive(Debug, Clone)]
pub struct SynthPad {
    params: SynthPadParams,
    sample_rate_hz: f64,
    voices: [PadVoice; PAD_MAX_VOICES],
    lfo_phase: f64,
    trigger_counter: u64,
    release_counter: u64,
    cutoff_smoother: ParamSmoother,
    resonance_smoother: ParamSmoother,
    width_smoother: ParamSmoother,
    gain_smoother: ParamSmoother,
}

impl SynthPad {
    pub fn new(params: SynthPadParams, sample_rate_hz: f64) -> Self {
        let max_cutoff = sample_rate_hz * 0.45;
        Self {
            params,
            sample_rate_hz,
            voices: [PadVoice::idle(); PAD_MAX_VOICES],
            lfo_phase: 0.0,
            trigger_counter: 0,
            release_counter: 0,
            cutoff_smoother: ParamSmoother::new(
                params.cutoff_hz.clamp(80.0, max_cutoff),
                12.0,
                sample_rate_hz,
            ),
            resonance_smoother: ParamSmoother::new(
                params.resonance.clamp(0.1, 8.0),
                12.0,
                sample_rate_hz,
            ),
            width_smoother: ParamSmoother::new(
                params.stereo_width.clamp(0.0, 1.0),
                10.0,
                sample_rate_hz,
            ),
            gain_smoother: ParamSmoother::new(params.gain.clamp(0.0, 2.0), 10.0, sample_rate_hz),
        }
    }

    pub fn set_float_param_by_hash(&mut self, param_hash: u64, value: f64) -> bool {
        if !value.is_finite() {
            return false;
        }
        let max_cutoff = self.sample_rate_hz * 0.45;
        match param_hash {
            HASH_UNISON_SPREAD_CENTS => {
                self.params.unison_spread_cents = value.clamp(0.0, 50.0);
                true
            }
            HASH_STEREO_WIDTH => {
                let v = value.clamp(0.0, 1.0);
                self.params.stereo_width = v;
                self.width_smoother.set_target(v);
                true
            }
            HASH_CUTOFF_HZ => {
                let v = value.clamp(80.0, max_cutoff);
                self.params.cutoff_hz = v;
                self.cutoff_smoother.set_target(v);
                true
            }
            HASH_RESONANCE => {
                let v = value.clamp(0.1, 8.0);
                self.params.resonance = v;
                self.resonance_smoother.set_target(v);
                true
            }
            HASH_FILTER_LFO_RATE_HZ => {
                self.params.filter_lfo_rate_hz = value.clamp(0.05, 8.0);
                true
            }
            HASH_FILTER_LFO_DEPTH_HZ => {
                self.params.filter_lfo_depth_hz = value.clamp(0.0, 4_000.0);
                true
            }
            HASH_ATTACK_MS => {
                self.params.attack_ms = value.clamp(5.0, 8_000.0);
                true
            }
            HASH_DECAY_MS => {
                self.params.decay_ms = value.clamp(10.0, 8_000.0);
                true
            }
            HASH_SUSTAIN => {
                self.params.sustain = value.clamp(0.0, 1.0);
                true
            }
            HASH_RELEASE_MS => {
                self.params.release_ms = value.clamp(10.0, 12_000.0);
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
        self.voices[slot] = PadVoice {
            stage: PadStage::Attack,
            pitch,
            source,
            velocity_gain: f64::from(velocity) / 127.0,
            freq: midi_note_to_hz(pitch),
            phases: [0.0, 0.23, 0.51, 0.77],
            amp_env: 0.0,
            hard_fade_step: 0.0,
            ic1eq_l: 0.0,
            ic2eq_l: 0.0,
            ic1eq_r: 0.0,
            ic2eq_r: 0.0,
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
                    PadStage::Attack | PadStage::Decay | PadStage::Sustain
                )
            {
                self.release_counter = self.release_counter.wrapping_add(1);
                voice.stage = PadStage::Release;
                voice.release_order = self.release_counter;
            }
        }
    }

    pub fn release_sequence_notes(&mut self) {
        for voice in &mut self.voices {
            if voice.source == NoteSource::Sequence
                && matches!(
                    voice.stage,
                    PadStage::Attack | PadStage::Decay | PadStage::Sustain
                )
            {
                self.release_counter = self.release_counter.wrapping_add(1);
                voice.stage = PadStage::Release;
                voice.release_order = self.release_counter;
            }
        }
    }

    pub fn active_voice_count(&self) -> usize {
        self.voices
            .iter()
            .filter(|v| v.stage != PadStage::Idle)
            .count()
    }

    pub fn all_notes_off(&mut self) {
        for voice in &mut self.voices {
            if matches!(
                voice.stage,
                PadStage::Attack | PadStage::Decay | PadStage::Sustain
            ) {
                self.release_counter = self.release_counter.wrapping_add(1);
                voice.stage = PadStage::Release;
                voice.release_order = self.release_counter;
            }
        }
    }

    pub fn hard_fade(&mut self, fade_frames: usize) {
        let denom = fade_frames.max(1) as f64;
        for voice in &mut self.voices {
            if voice.stage != PadStage::Idle {
                voice.stage = PadStage::HardFade;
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
        let attack_step = 1.0 / ((self.params.attack_ms.max(5.0) * 0.001) * sr).max(1.0);
        let sustain = self.params.sustain.clamp(0.0, 1.0);
        let decay_step = (1.0 - sustain) / ((self.params.decay_ms.max(10.0) * 0.001) * sr).max(1.0);
        let release_step = 1.0 / ((self.params.release_ms.max(10.0) * 0.001) * sr).max(1.0);
        let lfo_inc = self.params.filter_lfo_rate_hz.clamp(0.05, 8.0) / sr;
        let lfo_depth = self.params.filter_lfo_depth_hz.clamp(0.0, 4_000.0);
        let spread = self.params.unison_spread_cents.clamp(0.0, 50.0);
        let norm = 1.0 / ((PAD_MAX_VOICES as f64).sqrt() * (PAD_UNISON_COUNT as f64) * 0.5);

        let mut detune_ratios = [1.0_f64; PAD_UNISON_COUNT];
        for (u, &offset) in UNISON_OFFSETS.iter().enumerate() {
            detune_ratios[u] = 2.0_f64.powf((offset * spread) / 1200.0);
        }

        let mut cutoff_buf = [0.0_f64; BLOCK_FRAMES];
        let mut q_buf = [0.0_f64; BLOCK_FRAMES];
        let mut width_buf = [0.0_f64; BLOCK_FRAMES];
        let mut gain_buf = [0.0_f64; BLOCK_FRAMES];
        for i in start..end {
            self.lfo_phase = (self.lfo_phase + lfo_inc).fract();
            let lfo = (TAU * self.lfo_phase).sin();
            cutoff_buf[i] = (self.cutoff_smoother.next() + lfo * lfo_depth).clamp(40.0, max_cutoff);
            q_buf[i] = self.resonance_smoother.next().clamp(0.1, 8.0);
            width_buf[i] = self.width_smoother.next().clamp(0.0, 1.0);
            gain_buf[i] = self.gain_smoother.next() * norm * 0.45;
        }

        for voice in &mut self.voices {
            if voice.stage == PadStage::Idle {
                continue;
            }
            for i in start..end {
                match voice.stage {
                    PadStage::Idle => break,
                    PadStage::Attack => {
                        voice.amp_env += attack_step;
                        if voice.amp_env >= 1.0 {
                            voice.amp_env = 1.0;
                            voice.stage = PadStage::Decay;
                        }
                    }
                    PadStage::Decay => {
                        voice.amp_env -= decay_step;
                        if voice.amp_env <= sustain {
                            voice.amp_env = sustain;
                            voice.stage = PadStage::Sustain;
                        }
                    }
                    PadStage::Sustain => {}
                    PadStage::Release => {
                        voice.amp_env -= release_step;
                        if voice.amp_env <= 1e-6 {
                            voice.amp_env = 0.0;
                            voice.stage = PadStage::Idle;
                            break;
                        }
                    }
                    PadStage::HardFade => {
                        voice.amp_env -= voice.hard_fade_step;
                        if voice.amp_env <= 1e-6 {
                            voice.amp_env = 0.0;
                            voice.stage = PadStage::Idle;
                            break;
                        }
                    }
                }

                let width = width_buf[i];
                let mut sum_l = 0.0;
                let mut sum_r = 0.0;
                for u in 0..PAD_UNISON_COUNT {
                    let s = eval_pad_osc(self.params.waveform, voice.phases[u]);
                    voice.phases[u] =
                        (voice.phases[u] + (voice.freq * detune_ratios[u]) / sr).fract();
                    let pan = UNISON_PANS[u] * width;
                    let pan_l = 0.5 * (1.0 - pan);
                    let pan_r = 0.5 * (1.0 + pan);
                    sum_l += s * pan_l;
                    sum_r += s * pan_r;
                }

                let g = (PI * cutoff_buf[i] / sr).tan();
                let k = 1.0 / q_buf[i];
                let a1 = 1.0 / (1.0 + g * (g + k));
                let a2 = g * a1;
                let a3 = g * a2;

                let v3_l = sum_l - voice.ic2eq_l;
                let v1_l = a1 * voice.ic1eq_l + a2 * v3_l;
                let v2_l = voice.ic2eq_l + a2 * voice.ic1eq_l + a3 * v3_l;
                voice.ic1eq_l = flush_denormal(2.0 * v1_l - voice.ic1eq_l);
                voice.ic2eq_l = flush_denormal(2.0 * v2_l - voice.ic2eq_l);

                let v3_r = sum_r - voice.ic2eq_r;
                let v1_r = a1 * voice.ic1eq_r + a2 * v3_r;
                let v2_r = voice.ic2eq_r + a2 * voice.ic1eq_r + a3 * v3_r;
                voice.ic1eq_r = flush_denormal(2.0 * v1_r - voice.ic1eq_r);
                voice.ic2eq_r = flush_denormal(2.0 * v2_r - voice.ic2eq_r);

                let amp = voice.amp_env * voice.velocity_gain * gain_buf[i];
                out_l[i] += v2_l * amp;
                out_r[i] += v2_r * amp;
            }
        }
    }

    fn select_slot(&self) -> usize {
        if let Some((idx, _)) = self
            .voices
            .iter()
            .enumerate()
            .find(|(_, v)| v.stage == PadStage::Idle)
        {
            return idx;
        }
        if let Some((idx, _)) = self
            .voices
            .iter()
            .enumerate()
            .filter(|(_, v)| matches!(v.stage, PadStage::Release | PadStage::HardFade))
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

fn eval_pad_osc(waveform: Waveform, phase: f64) -> f64 {
    match waveform {
        Waveform::Sine => (TAU * phase).sin(),
        Waveform::Saw => 2.0 * phase - 1.0,
        Waveform::Square => {
            if phase < 0.5 {
                1.0
            } else {
                -1.0
            }
        }
        Waveform::Triangle => 1.0 - 4.0 * (phase - 0.5).abs(),
    }
}

use std::f64::consts::TAU;

use crate::BLOCK_FRAMES;
use crate::nodes::{NoteSource, midi_note_to_hz};

pub const POLY_MAX_VOICES: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Waveform {
    Sine,
    Saw,
    Square,
    Triangle,
}

#[derive(Debug, Clone, Copy)]
pub struct SynthPolyParams {
    pub waveform: Waveform,
    pub attack_ms: f64,
    pub decay_ms: f64,
    pub sustain: f64,
    pub release_ms: f64,
    pub detune_cents: f64,
    pub gain: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EnvStage {
    Idle,
    Attack,
    Decay,
    Sustain,
    Release,
    HardFade,
}

#[derive(Debug, Clone, Copy)]
struct PolyVoice {
    stage: EnvStage,
    pitch: u8,
    source: NoteSource,
    velocity_gain: f64,
    phase_l: f64,
    phase_r: f64,
    freq_l: f64,
    freq_r: f64,
    env: f64,
    hard_fade_step: f64,
    trigger_order: u64,
    release_order: u64,
}

impl PolyVoice {
    const fn idle() -> Self {
        Self {
            stage: EnvStage::Idle,
            pitch: 0,
            source: NoteSource::Sequence,
            velocity_gain: 0.0,
            phase_l: 0.0,
            phase_r: 0.0,
            freq_l: 0.0,
            freq_r: 0.0,
            env: 0.0,
            hard_fade_step: 0.0,
            trigger_order: 0,
            release_order: 0,
        }
    }
}

#[derive(Debug, Clone)]
pub struct SynthPoly {
    params: SynthPolyParams,
    sample_rate_hz: f64,
    voices: [PolyVoice; POLY_MAX_VOICES],
    trigger_counter: u64,
    release_counter: u64,
}

impl SynthPoly {
    pub fn new(params: SynthPolyParams, sample_rate_hz: f64) -> Self {
        Self {
            params,
            sample_rate_hz,
            voices: [PolyVoice::idle(); POLY_MAX_VOICES],
            trigger_counter: 0,
            release_counter: 0,
        }
    }

    pub fn active_voice_count(&self) -> usize {
        self.voices
            .iter()
            .filter(|v| v.stage != EnvStage::Idle)
            .count()
    }

    pub fn note_on(&mut self, pitch: u8, velocity: u8, source: NoteSource) {
        let slot = self.select_voice_slot();
        self.trigger_counter = self.trigger_counter.wrapping_add(1);
        let base_hz = midi_note_to_hz(pitch);
        let half_detune = self.params.detune_cents * 0.5;
        let ratio_l = 2.0_f64.powf(-half_detune / 1200.0);
        let ratio_r = 2.0_f64.powf(half_detune / 1200.0);
        self.voices[slot] = PolyVoice {
            stage: EnvStage::Attack,
            pitch,
            source,
            velocity_gain: f64::from(velocity) / 127.0,
            phase_l: 0.0,
            phase_r: 0.0,
            freq_l: base_hz * ratio_l,
            freq_r: base_hz * ratio_r,
            env: 0.0,
            hard_fade_step: 0.0,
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
                    EnvStage::Attack | EnvStage::Decay | EnvStage::Sustain
                )
            {
                self.release_counter = self.release_counter.wrapping_add(1);
                voice.stage = EnvStage::Release;
                voice.release_order = self.release_counter;
            }
        }
    }

    pub fn release_sequence_notes(&mut self) {
        for voice in &mut self.voices {
            if voice.source == NoteSource::Sequence
                && matches!(
                    voice.stage,
                    EnvStage::Attack | EnvStage::Decay | EnvStage::Sustain
                )
            {
                self.release_counter = self.release_counter.wrapping_add(1);
                voice.stage = EnvStage::Release;
                voice.release_order = self.release_counter;
            }
        }
    }

    pub fn all_notes_off(&mut self) {
        for voice in &mut self.voices {
            if matches!(
                voice.stage,
                EnvStage::Attack | EnvStage::Decay | EnvStage::Sustain
            ) {
                self.release_counter = self.release_counter.wrapping_add(1);
                voice.stage = EnvStage::Release;
                voice.release_order = self.release_counter;
            }
        }
    }

    pub fn hard_fade(&mut self, fade_frames: usize) {
        let frames = fade_frames.max(1) as f64;
        for voice in &mut self.voices {
            if voice.stage != EnvStage::Idle {
                voice.stage = EnvStage::HardFade;
                voice.hard_fade_step = voice.env / frames;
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
        let attack_step = 1.0 / ((self.params.attack_ms.max(0.5) * 0.001) * sr).max(1.0);
        let decay_step = (1.0 - self.params.sustain).max(0.0)
            / ((self.params.decay_ms.max(1.0) * 0.001) * sr).max(1.0);
        let release_rate = 1.0 / ((self.params.release_ms.max(1.0) * 0.001) * sr).max(1.0);
        let sustain = self.params.sustain;
        let waveform = self.params.waveform;
        let gain = self.params.gain * 0.22;

        for voice in &mut self.voices {
            if voice.stage == EnvStage::Idle {
                continue;
            }
            let inc_l = voice.freq_l / sr;
            let inc_r = voice.freq_r / sr;
            for i in start..end {
                match voice.stage {
                    EnvStage::Idle => break,
                    EnvStage::Attack => {
                        voice.env += attack_step;
                        if voice.env >= 1.0 {
                            voice.env = 1.0;
                            voice.stage = EnvStage::Decay;
                        }
                    }
                    EnvStage::Decay => {
                        voice.env -= decay_step;
                        if voice.env <= sustain {
                            voice.env = sustain;
                            voice.stage = EnvStage::Sustain;
                        }
                    }
                    EnvStage::Sustain => {
                        voice.env = sustain;
                    }
                    EnvStage::Release => {
                        voice.env -= release_rate;
                        if voice.env <= 1e-6 {
                            voice.env = 0.0;
                            voice.stage = EnvStage::Idle;
                            break;
                        }
                    }
                    EnvStage::HardFade => {
                        voice.env -= voice.hard_fade_step;
                        if voice.env <= 1e-6 {
                            voice.env = 0.0;
                            voice.stage = EnvStage::Idle;
                            break;
                        }
                    }
                }

                let osc_l = eval_waveform(waveform, voice.phase_l);
                let osc_r = eval_waveform(waveform, voice.phase_r);
                voice.phase_l = (voice.phase_l + inc_l).fract();
                voice.phase_r = (voice.phase_r + inc_r).fract();

                let amp = voice.env * voice.velocity_gain * gain;
                out_l[i] += osc_l * amp;
                out_r[i] += osc_r * amp;
            }
        }
    }

    fn select_voice_slot(&self) -> usize {
        if let Some((idx, _)) = self
            .voices
            .iter()
            .enumerate()
            .find(|(_, v)| v.stage == EnvStage::Idle)
        {
            return idx;
        }
        if let Some((idx, _)) = self
            .voices
            .iter()
            .enumerate()
            .filter(|(_, v)| matches!(v.stage, EnvStage::Release | EnvStage::HardFade))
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

fn eval_waveform(waveform: Waveform, phase: f64) -> f64 {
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
        Waveform::Triangle => {
            if phase < 0.5 {
                4.0 * phase - 1.0
            } else {
                3.0 - 4.0 * phase
            }
        }
    }
}

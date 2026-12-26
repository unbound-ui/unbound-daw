use std::f64::consts::{PI, TAU};

use crate::BLOCK_FRAMES;
use crate::nodes::{NoteSource, midi_note_to_hz};

#[derive(Debug, Clone, Copy)]
pub struct SynthBassParams {
    pub sub_mix: f64,
    pub cutoff_hz: f64,
    pub resonance: f64,
    pub env_amount_hz: f64,
    pub decay_ms: f64,
    pub drive: f64,
    pub gain: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BassStage {
    Idle,
    Attack,
    Decay,
    Release,
    HardFade,
}

#[derive(Debug, Clone)]
pub struct SynthBass {
    params: SynthBassParams,
    sample_rate_hz: f64,
    stage: BassStage,
    pitch: u8,
    source: NoteSource,
    freq: f64,
    velocity_gain: f64,
    phase_main: f64,
    phase_sub: f64,
    amp_env: f64,
    filter_env: f64,
    hard_fade_step: f64,
    ic1eq: f64,
    ic2eq: f64,
}

impl SynthBass {
    pub fn new(params: SynthBassParams, sample_rate_hz: f64) -> Self {
        Self {
            params,
            sample_rate_hz,
            stage: BassStage::Idle,
            pitch: 0,
            source: NoteSource::Sequence,
            freq: 55.0,
            velocity_gain: 0.0,
            phase_main: 0.0,
            phase_sub: 0.0,
            amp_env: 0.0,
            filter_env: 0.0,
            hard_fade_step: 0.0,
            ic1eq: 0.0,
            ic2eq: 0.0,
        }
    }

    pub fn note_on(&mut self, pitch: u8, velocity: u8, source: NoteSource) {
        self.pitch = pitch;
        self.source = source;
        self.freq = midi_note_to_hz(pitch);
        self.velocity_gain = f64::from(velocity) / 127.0;
        self.stage = BassStage::Attack;
        self.filter_env = 1.0;
    }

    pub fn note_off(&mut self, pitch: u8, source: NoteSource) {
        if self.pitch == pitch
            && self.source == source
            && matches!(self.stage, BassStage::Attack | BassStage::Decay)
        {
            self.stage = BassStage::Release;
        }
    }

    pub fn release_sequence_notes(&mut self) {
        if self.source == NoteSource::Sequence
            && matches!(self.stage, BassStage::Attack | BassStage::Decay)
        {
            self.stage = BassStage::Release;
        }
    }

    pub fn all_notes_off(&mut self) {
        if matches!(self.stage, BassStage::Attack | BassStage::Decay) {
            self.stage = BassStage::Release;
        }
    }

    pub fn hard_fade(&mut self, fade_frames: usize) {
        if self.stage != BassStage::Idle {
            self.stage = BassStage::HardFade;
            self.hard_fade_step = self.amp_env / (fade_frames.max(1) as f64);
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

        if self.stage == BassStage::Idle {
            return;
        }

        let sr = self.sample_rate_hz;
        let attack_step = 1.0 / (0.003 * sr).max(1.0);
        let decay_coef = (-1.0 / ((self.params.decay_ms.max(5.0) * 0.001) * sr).max(1.0)).exp();
        let release_step = 1.0 / (0.040 * sr).max(1.0);
        let sub_mix = self.params.sub_mix.clamp(0.0, 1.0);
        let drive = self.params.drive.clamp(1.0, 10.0);
        let drive_norm = 1.0 / drive.tanh();
        let q = self.params.resonance.clamp(0.1, 12.0);
        let k = 1.0 / q;
        let max_cutoff = sr * 0.45;
        let inc_main = self.freq / sr;
        let inc_sub = (self.freq * 0.5) / sr;
        let gain = self.params.gain * 0.45;

        for i in start..end {
            match self.stage {
                BassStage::Idle => break,
                BassStage::Attack => {
                    self.amp_env += attack_step;
                    if self.amp_env >= 1.0 {
                        self.amp_env = 1.0;
                        self.stage = BassStage::Decay;
                    }
                }
                BassStage::Decay => {
                    self.amp_env = 0.65 + (self.amp_env - 0.65) * decay_coef;
                }
                BassStage::Release => {
                    self.amp_env -= release_step;
                    if self.amp_env <= 1e-6 {
                        self.amp_env = 0.0;
                        self.stage = BassStage::Idle;
                        break;
                    }
                }
                BassStage::HardFade => {
                    self.amp_env -= self.hard_fade_step;
                    if self.amp_env <= 1e-6 {
                        self.amp_env = 0.0;
                        self.stage = BassStage::Idle;
                        break;
                    }
                }
            }

            self.filter_env *= decay_coef;
            let saw = 2.0 * self.phase_main - 1.0;
            let sub = (TAU * self.phase_sub).sin();
            self.phase_main = (self.phase_main + inc_main).fract();
            self.phase_sub = (self.phase_sub + inc_sub).fract();

            let raw = saw * (1.0 - sub_mix * 0.5) + sub * sub_mix;
            let cutoff = (self.params.cutoff_hz + self.params.env_amount_hz * self.filter_env)
                .clamp(20.0, max_cutoff);
            let g = (PI * cutoff / sr).tan();
            let a1 = 1.0 / (1.0 + g * (g + k));
            let a2 = g * a1;
            let a3 = g * a2;
            let v3 = raw - self.ic2eq;
            let v1 = a1 * self.ic1eq + a2 * v3;
            let v2 = self.ic2eq + a2 * self.ic1eq + a3 * v3;
            self.ic1eq = 2.0 * v1 - self.ic1eq;
            self.ic2eq = 2.0 * v2 - self.ic2eq;

            let shaped = (v2 * drive).tanh() * drive_norm;
            let sample = shaped * self.amp_env * self.velocity_gain * gain;
            out_l[i] = sample;
            out_r[i] = sample;
        }
    }
}

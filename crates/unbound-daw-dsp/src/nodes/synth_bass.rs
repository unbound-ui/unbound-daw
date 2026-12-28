use std::f64::consts::{PI, TAU};

use crate::BLOCK_FRAMES;
use crate::nodes::{NoteSource, Waveform, midi_note_to_hz};
use crate::smoother::{ParamSmoother, flush_denormal, param_key_hash};

const HASH_SUB_MIX: u64 = param_key_hash("sub_mix");
const HASH_GLIDE_MS: u64 = param_key_hash("glide_ms");
const HASH_CUTOFF_HZ: u64 = param_key_hash("cutoff_hz");
const HASH_RESONANCE: u64 = param_key_hash("resonance");
const HASH_ENV_AMOUNT_HZ: u64 = param_key_hash("env_amount_hz");
const HASH_DECAY_MS: u64 = param_key_hash("decay_ms");
const HASH_DRIVE: u64 = param_key_hash("drive");
const HASH_GAIN: u64 = param_key_hash("gain");

#[derive(Debug, Clone, Copy)]
pub struct SynthBassParams {
    pub waveform: Waveform,
    pub sub_mix: f64,
    pub glide_ms: f64,
    pub cutoff_hz: f64,
    pub resonance: f64,
    pub env_amount_hz: f64,
    pub decay_ms: f64,
    pub drive: f64,
    pub gain: f64,
}

impl Default for SynthBassParams {
    fn default() -> Self {
        Self {
            waveform: Waveform::Saw,
            sub_mix: 0.55,
            glide_ms: 0.0,
            cutoff_hz: 320.0,
            resonance: 2.0,
            env_amount_hz: 1_400.0,
            decay_ms: 220.0,
            drive: 2.2,
            gain: 1.0,
        }
    }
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
    current_freq: f64,
    target_freq: f64,
    velocity_gain: f64,
    phase_main: f64,
    phase_sub: f64,
    amp_env: f64,
    filter_env: f64,
    hard_fade_step: f64,
    ic1eq: f64,
    ic2eq: f64,
    cutoff_smoother: ParamSmoother,
    resonance_smoother: ParamSmoother,
    drive_smoother: ParamSmoother,
    sub_mix_smoother: ParamSmoother,
    gain_smoother: ParamSmoother,
}

impl SynthBass {
    pub fn new(params: SynthBassParams, sample_rate_hz: f64) -> Self {
        let max_cutoff = sample_rate_hz * 0.45;
        Self {
            params,
            sample_rate_hz,
            stage: BassStage::Idle,
            pitch: 0,
            source: NoteSource::Sequence,
            current_freq: 55.0,
            target_freq: 55.0,
            velocity_gain: 0.0,
            phase_main: 0.0,
            phase_sub: 0.0,
            amp_env: 0.0,
            filter_env: 0.0,
            hard_fade_step: 0.0,
            ic1eq: 0.0,
            ic2eq: 0.0,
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
            sub_mix_smoother: ParamSmoother::new(
                params.sub_mix.clamp(0.0, 1.0),
                8.0,
                sample_rate_hz,
            ),
            gain_smoother: ParamSmoother::new(params.gain.clamp(0.0, 2.0), 8.0, sample_rate_hz),
        }
    }

    pub fn set_float_param_by_hash(&mut self, param_hash: u64, value: f64) -> bool {
        if !value.is_finite() {
            return false;
        }
        let max_cutoff = self.sample_rate_hz * 0.45;
        match param_hash {
            HASH_SUB_MIX => {
                let v = value.clamp(0.0, 1.0);
                self.params.sub_mix = v;
                self.sub_mix_smoother.set_target(v);
                true
            }
            HASH_GLIDE_MS => {
                self.params.glide_ms = value.clamp(0.0, 500.0);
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
            HASH_ENV_AMOUNT_HZ => {
                self.params.env_amount_hz = value.clamp(0.0, 10_000.0);
                true
            }
            HASH_DECAY_MS => {
                self.params.decay_ms = value.clamp(5.0, 3_000.0);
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
        let was_idle = self.stage == BassStage::Idle;
        self.pitch = pitch;
        self.source = source;
        let next_freq = midi_note_to_hz(pitch);
        self.target_freq = next_freq;
        if was_idle || self.params.glide_ms <= 0.1 {
            self.current_freq = next_freq;
        }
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

    pub fn active_voice_count(&self) -> usize {
        usize::from(self.stage != BassStage::Idle)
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
            for _ in start..end {
                let _ = self.cutoff_smoother.next();
                let _ = self.resonance_smoother.next();
                let _ = self.drive_smoother.next();
                let _ = self.sub_mix_smoother.next();
                let _ = self.gain_smoother.next();
            }
            return;
        }

        let sr = self.sample_rate_hz;
        let attack_step = 1.0 / (0.003 * sr).max(1.0);
        let decay_coef = (-1.0 / ((self.params.decay_ms.max(5.0) * 0.001) * sr).max(1.0)).exp();
        let release_step = 1.0 / (0.040 * sr).max(1.0);
        let max_cutoff = sr * 0.45;
        let glide_alpha = if self.params.glide_ms > 0.1 {
            1.0 - (-1.0 / (self.params.glide_ms * 0.001 * sr).max(1.0)).exp()
        } else {
            1.0
        };

        for i in start..end {
            let base_cutoff = self.cutoff_smoother.next();
            let q = self.resonance_smoother.next().clamp(0.1, 12.0);
            let drive = self.drive_smoother.next().clamp(1.0, 10.0);
            let sub_mix = self.sub_mix_smoother.next().clamp(0.0, 1.0);
            let gain = self.gain_smoother.next() * 0.45;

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

            self.current_freq += (self.target_freq - self.current_freq) * glide_alpha;
            let inc_main = self.current_freq / sr;
            let inc_sub = (self.current_freq * 0.5) / sr;

            self.filter_env = flush_denormal(self.filter_env * decay_coef);
            let osc = eval_bass_waveform(self.params.waveform, self.phase_main);
            let sub = (TAU * self.phase_sub).sin();
            self.phase_main = (self.phase_main + inc_main).fract();
            self.phase_sub = (self.phase_sub + inc_sub).fract();

            let raw = osc * (1.0 - sub_mix * 0.5) + sub * sub_mix;
            let cutoff =
                (base_cutoff + self.params.env_amount_hz * self.filter_env).clamp(20.0, max_cutoff);
            let g = (PI * cutoff / sr).tan();
            let k = 1.0 / q;
            let a1 = 1.0 / (1.0 + g * (g + k));
            let a2 = g * a1;
            let a3 = g * a2;
            let v3 = raw - self.ic2eq;
            let v1 = a1 * self.ic1eq + a2 * v3;
            let v2 = self.ic2eq + a2 * self.ic1eq + a3 * v3;
            self.ic1eq = flush_denormal(2.0 * v1 - self.ic1eq);
            self.ic2eq = flush_denormal(2.0 * v2 - self.ic2eq);

            let drive_norm = 1.0 / drive.tanh();
            let shaped = (v2 * drive).tanh() * drive_norm;
            let sample = shaped * self.amp_env * self.velocity_gain * gain;
            out_l[i] = sample;
            out_r[i] = sample;
        }
    }
}

fn eval_bass_waveform(waveform: Waveform, phase: f64) -> f64 {
    match waveform {
        Waveform::Saw => 2.0 * phase - 1.0,
        Waveform::Square => {
            if phase < 0.5 {
                1.0
            } else {
                -1.0
            }
        }
        Waveform::Triangle => 1.0 - 4.0 * (phase - 0.5).abs(),
        Waveform::Sine => (TAU * phase).sin(),
    }
}

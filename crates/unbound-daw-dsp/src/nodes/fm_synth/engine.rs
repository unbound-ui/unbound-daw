use std::f64::consts::TAU;

use crate::nodes::{NoteSource, midi_note_to_hz};
use crate::smoother::{ParamSmoother, flush_denormal};
use crate::{BLOCK_FRAMES, DeterministicRng, RenderSeed};

use super::algorithm::FmAlgorithm;
use super::params::{
    FM4_OPERATOR_COUNT, FmFreqMode, HASH_ALGORITHM, HASH_FEEDBACK, HASH_GAIN,
    HASH_MASTER_MOD_DEPTH, HASH_OP_ATTACK_MS, HASH_OP_DECAY_MS, HASH_OP_DETUNE_CENTS,
    HASH_OP_FIXED_HZ, HASH_OP_FIXED_MODE, HASH_OP_KEY_FOLLOW, HASH_OP_LEVEL, HASH_OP_RATIO,
    HASH_OP_RELEASE_MS, HASH_OP_SUSTAIN, HASH_OP_VEL_SENS, HASH_STEREO_SPREAD, MAX_OP_ATTACK_MS,
    MAX_OP_DECAY_MS, MAX_OP_DETUNE_CENTS, MAX_OP_FIXED_HZ, MAX_OP_RATIO, MAX_OP_RELEASE_MS,
    MIN_OP_ATTACK_MS, MIN_OP_DECAY_MS, MIN_OP_DETUNE_CENTS, MIN_OP_FIXED_HZ, MIN_OP_RATIO,
    MIN_OP_RELEASE_MS, SynthFm4Params,
};
use super::presets::{FmPresetKind, build_fm_preset};

pub const FM4_MAX_VOICES: usize = 16;

const MAX_PM_INDEX_RAD: f64 = 2.0 * TAU;
const MAX_FEEDBACK_RAD: f64 = 2.4;
const DC_BLOCKER_R: f64 = 0.999;
const ENV_IDLE_EPS: f64 = 1e-6;
const SMOOTHER_TAU_MS: f64 = 8.0;
const SOFT_CLIP_KNEE: f64 = 0.85;
const SOFT_CLIP_HEADROOM: f64 = 0.145;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum OpEnvStage {
    Idle,
    Attack,
    Decay,
    Sustain,
    Release,
    HardFade,
}

#[derive(Debug, Clone, Copy)]
struct FmVoice {
    active: bool,
    pitch: u8,
    source: NoteSource,
    velocity_norm: f64,
    base_freq_hz: f64,
    pan_bias: f64,
    phase: [f64; FM4_OPERATOR_COUNT],
    env: [f64; FM4_OPERATOR_COUNT],
    stage: [OpEnvStage; FM4_OPERATOR_COUNT],
    hard_fade_step: [f64; FM4_OPERATOR_COUNT],
    fb_prev1: f64,
    fb_prev2: f64,
    trigger_order: u64,
    release_order: u64,
}

impl FmVoice {
    const fn idle() -> Self {
        Self {
            active: false,
            pitch: 0,
            source: NoteSource::Sequence,
            velocity_norm: 0.0,
            base_freq_hz: 440.0,
            pan_bias: 0.0,
            phase: [0.0; FM4_OPERATOR_COUNT],
            env: [0.0; FM4_OPERATOR_COUNT],
            stage: [OpEnvStage::Idle; FM4_OPERATOR_COUNT],
            hard_fade_step: [0.0; FM4_OPERATOR_COUNT],
            fb_prev1: 0.0,
            fb_prev2: 0.0,
            trigger_order: 0,
            release_order: 0,
        }
    }

    fn is_releasing(&self, algorithm: FmAlgorithm) -> bool {
        if !self.active {
            return false;
        }
        let mut any_carrier = false;
        for (op, stage) in self.stage.iter().enumerate() {
            if algorithm.is_carrier(op) {
                any_carrier = true;
                if matches!(
                    stage,
                    OpEnvStage::Attack | OpEnvStage::Decay | OpEnvStage::Sustain
                ) {
                    return false;
                }
            }
        }
        any_carrier
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FmNoteEventKind {
    NoteOn { pitch: u8, velocity: u8 },
    NoteOff { pitch: u8 },
    AllNotesOff,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FmNoteEvent {
    pub frame: usize,
    pub source: NoteSource,
    pub kind: FmNoteEventKind,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FmParamChangeEvent {
    pub frame: usize,
    pub param_hash: u64,
    pub value: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FmOfflineRenderResult {
    pub left: Vec<f32>,
    pub right: Vec<f32>,
}

#[derive(Debug, Clone)]
pub struct SynthFm4 {
    params: SynthFm4Params,
    sample_rate_hz: f64,
    voices: [FmVoice; FM4_MAX_VOICES],
    rng: DeterministicRng,
    trigger_counter: u64,
    release_counter: u64,
    feedback_smoother: ParamSmoother,
    master_mod_depth_smoother: ParamSmoother,
    stereo_spread_smoother: ParamSmoother,
    gain_smoother: ParamSmoother,
    op_level_smoothers: [ParamSmoother; FM4_OPERATOR_COUNT],
    dc_x_l: f64,
    dc_y_l: f64,
    dc_x_r: f64,
    dc_y_r: f64,
}

impl SynthFm4 {
    pub fn new(params: SynthFm4Params, sample_rate_hz: f64) -> Self {
        Self::with_seed(params, sample_rate_hz, RenderSeed::new(0x0046_4D34_0001))
    }

    pub fn with_seed(params: SynthFm4Params, sample_rate_hz: f64, seed: RenderSeed) -> Self {
        let sanitized = params.sanitized();
        let sr = if sample_rate_hz.is_finite() {
            sample_rate_hz.max(8_000.0)
        } else {
            48_000.0
        };
        Self {
            params: sanitized,
            sample_rate_hz: sr,
            voices: [FmVoice::idle(); FM4_MAX_VOICES],
            rng: DeterministicRng::from_seed(seed),
            trigger_counter: 0,
            release_counter: 0,
            feedback_smoother: ParamSmoother::new(sanitized.feedback, SMOOTHER_TAU_MS, sr),
            master_mod_depth_smoother: ParamSmoother::new(
                sanitized.master_mod_depth,
                SMOOTHER_TAU_MS,
                sr,
            ),
            stereo_spread_smoother: ParamSmoother::new(
                sanitized.stereo_spread,
                SMOOTHER_TAU_MS,
                sr,
            ),
            gain_smoother: ParamSmoother::new(sanitized.gain, SMOOTHER_TAU_MS, sr),
            op_level_smoothers: [
                ParamSmoother::new(sanitized.operators[0].level, SMOOTHER_TAU_MS, sr),
                ParamSmoother::new(sanitized.operators[1].level, SMOOTHER_TAU_MS, sr),
                ParamSmoother::new(sanitized.operators[2].level, SMOOTHER_TAU_MS, sr),
                ParamSmoother::new(sanitized.operators[3].level, SMOOTHER_TAU_MS, sr),
            ],
            dc_x_l: 0.0,
            dc_y_l: 0.0,
            dc_x_r: 0.0,
            dc_y_r: 0.0,
        }
    }

    pub fn from_preset(preset: FmPresetKind, sample_rate_hz: f64) -> Self {
        Self::new(build_fm_preset(preset).params, sample_rate_hz)
    }

    pub const fn params(&self) -> &SynthFm4Params {
        &self.params
    }

    pub const fn algorithm(&self) -> FmAlgorithm {
        self.params.algorithm
    }

    pub fn set_algorithm(&mut self, algorithm: FmAlgorithm) {
        self.params.algorithm = algorithm;
    }

    pub fn set_float_param_by_hash(&mut self, param_hash: u64, value: f64) -> bool {
        if !value.is_finite() {
            return false;
        }
        match param_hash {
            HASH_ALGORITHM => {
                self.params.algorithm = FmAlgorithm::from_float(value);
                return true;
            }
            HASH_FEEDBACK => {
                let v = value.clamp(0.0, 1.0);
                self.params.feedback = v;
                self.feedback_smoother.set_target(v);
                return true;
            }
            HASH_MASTER_MOD_DEPTH => {
                let v = value.clamp(0.0, 2.0);
                self.params.master_mod_depth = v;
                self.master_mod_depth_smoother.set_target(v);
                return true;
            }
            HASH_STEREO_SPREAD => {
                let v = value.clamp(0.0, 1.0);
                self.params.stereo_spread = v;
                self.stereo_spread_smoother.set_target(v);
                return true;
            }
            HASH_GAIN => {
                let v = value.clamp(0.0, 2.0);
                self.params.gain = v;
                self.gain_smoother.set_target(v);
                return true;
            }
            _ => {}
        }

        for op in 0..FM4_OPERATOR_COUNT {
            if param_hash == HASH_OP_FIXED_MODE[op] {
                self.params.operators[op].freq_mode = if value >= 0.5 {
                    FmFreqMode::FixedHz
                } else {
                    FmFreqMode::Ratio
                };
                return true;
            }
            if param_hash == HASH_OP_RATIO[op] {
                self.params.operators[op].ratio = value.clamp(MIN_OP_RATIO, MAX_OP_RATIO);
                return true;
            }
            if param_hash == HASH_OP_FIXED_HZ[op] {
                self.params.operators[op].fixed_hz = value.clamp(MIN_OP_FIXED_HZ, MAX_OP_FIXED_HZ);
                return true;
            }
            if param_hash == HASH_OP_DETUNE_CENTS[op] {
                self.params.operators[op].detune_cents =
                    value.clamp(MIN_OP_DETUNE_CENTS, MAX_OP_DETUNE_CENTS);
                return true;
            }
            if param_hash == HASH_OP_LEVEL[op] {
                let v = value.clamp(0.0, 1.0);
                self.params.operators[op].level = v;
                self.op_level_smoothers[op].set_target(v);
                return true;
            }
            if param_hash == HASH_OP_ATTACK_MS[op] {
                self.params.operators[op].attack_ms =
                    value.clamp(MIN_OP_ATTACK_MS, MAX_OP_ATTACK_MS);
                return true;
            }
            if param_hash == HASH_OP_DECAY_MS[op] {
                self.params.operators[op].decay_ms = value.clamp(MIN_OP_DECAY_MS, MAX_OP_DECAY_MS);
                return true;
            }
            if param_hash == HASH_OP_SUSTAIN[op] {
                self.params.operators[op].sustain = value.clamp(0.0, 1.0);
                return true;
            }
            if param_hash == HASH_OP_RELEASE_MS[op] {
                self.params.operators[op].release_ms =
                    value.clamp(MIN_OP_RELEASE_MS, MAX_OP_RELEASE_MS);
                return true;
            }
            if param_hash == HASH_OP_VEL_SENS[op] {
                self.params.operators[op].vel_sens = value.clamp(0.0, 1.0);
                return true;
            }
            if param_hash == HASH_OP_KEY_FOLLOW[op] {
                self.params.operators[op].key_follow = value.clamp(0.0, 1.0);
                return true;
            }
        }
        false
    }

    pub fn note_on(&mut self, pitch: u8, velocity: u8, source: NoteSource) {
        if velocity == 0 {
            self.note_off(pitch, source);
            return;
        }
        let slot = self.select_slot();
        self.trigger_counter = self.trigger_counter.wrapping_add(1);
        let vel_norm = (f64::from(velocity) / 127.0).clamp(0.0, 1.0);
        let pitch_pan = ((f64::from(pitch) - 60.0) / 36.0).clamp(-1.0, 1.0);
        let jitter_pan = self.rng.next_f64_bipolar() * 0.12;
        let pan_bias = (pitch_pan * 0.75 + jitter_pan).clamp(-1.0, 1.0);

        self.voices[slot] = FmVoice {
            active: true,
            pitch,
            source,
            velocity_norm: vel_norm,
            base_freq_hz: midi_note_to_hz(pitch),
            pan_bias,
            phase: [0.0; FM4_OPERATOR_COUNT],
            env: [0.0; FM4_OPERATOR_COUNT],
            stage: [OpEnvStage::Attack; FM4_OPERATOR_COUNT],
            hard_fade_step: [0.0; FM4_OPERATOR_COUNT],
            fb_prev1: 0.0,
            fb_prev2: 0.0,
            trigger_order: self.trigger_counter,
            release_order: 0,
        };
    }

    pub fn note_off(&mut self, pitch: u8, source: NoteSource) {
        for voice in &mut self.voices {
            if voice.active && voice.pitch == pitch && voice.source == source {
                let mut released = false;
                for stage in &mut voice.stage {
                    if matches!(
                        stage,
                        OpEnvStage::Attack | OpEnvStage::Decay | OpEnvStage::Sustain
                    ) {
                        *stage = OpEnvStage::Release;
                        released = true;
                    }
                }
                if released {
                    self.release_counter = self.release_counter.wrapping_add(1);
                    voice.release_order = self.release_counter;
                }
            }
        }
    }

    pub fn release_sequence_notes(&mut self) {
        for voice in &mut self.voices {
            if voice.active && voice.source == NoteSource::Sequence {
                let mut released = false;
                for stage in &mut voice.stage {
                    if matches!(
                        stage,
                        OpEnvStage::Attack | OpEnvStage::Decay | OpEnvStage::Sustain
                    ) {
                        *stage = OpEnvStage::Release;
                        released = true;
                    }
                }
                if released {
                    self.release_counter = self.release_counter.wrapping_add(1);
                    voice.release_order = self.release_counter;
                }
            }
        }
    }

    pub fn active_voice_count(&self) -> usize {
        self.voices.iter().filter(|v| v.active).count()
    }

    pub fn all_notes_off(&mut self) {
        for voice in &mut self.voices {
            if voice.active {
                let mut released = false;
                for stage in &mut voice.stage {
                    if matches!(
                        stage,
                        OpEnvStage::Attack | OpEnvStage::Decay | OpEnvStage::Sustain
                    ) {
                        *stage = OpEnvStage::Release;
                        released = true;
                    }
                }
                if released {
                    self.release_counter = self.release_counter.wrapping_add(1);
                    voice.release_order = self.release_counter;
                }
            }
        }
    }

    pub fn hard_fade(&mut self, fade_frames: usize) {
        let denom = fade_frames.max(1) as f64;
        for voice in &mut self.voices {
            if voice.active {
                for op in 0..FM4_OPERATOR_COUNT {
                    if voice.stage[op] != OpEnvStage::Idle {
                        voice.stage[op] = OpEnvStage::HardFade;
                        voice.hard_fade_step[op] = (voice.env[op] / denom).max(ENV_IDLE_EPS);
                    }
                }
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
        let clamped_end = end.min(BLOCK_FRAMES);
        if start >= clamped_end {
            return;
        }
        out_l[start..clamped_end].fill(0.0);
        out_r[start..clamped_end].fill(0.0);

        let sr = self.sample_rate_hz;
        let max_freq = sr * 0.45;
        let algorithm = self.params.algorithm;
        let carrier_norm = 1.0 / (algorithm.carrier_count().max(1) as f64).sqrt();
        let voice_norm = 0.55 / (FM4_MAX_VOICES as f64).sqrt();

        let mut feedback_buf = [0.0_f64; BLOCK_FRAMES];
        let mut mod_depth_buf = [0.0_f64; BLOCK_FRAMES];
        let mut spread_buf = [0.0_f64; BLOCK_FRAMES];
        let mut gain_buf = [0.0_f64; BLOCK_FRAMES];
        let mut op_level_buf = [[0.0_f64; BLOCK_FRAMES]; FM4_OPERATOR_COUNT];

        for i in start..clamped_end {
            feedback_buf[i] = self.feedback_smoother.next().clamp(0.0, 1.0);
            mod_depth_buf[i] = self.master_mod_depth_smoother.next().clamp(0.0, 2.0);
            spread_buf[i] = self.stereo_spread_smoother.next().clamp(0.0, 1.0);
            gain_buf[i] = self.gain_smoother.next().clamp(0.0, 2.0) * voice_norm * carrier_norm;
            for op in 0..FM4_OPERATOR_COUNT {
                op_level_buf[op][i] = self.op_level_smoothers[op].next().clamp(0.0, 1.0);
            }
        }

        let mut attack_steps = [0.0_f64; FM4_OPERATOR_COUNT];
        let mut decay_steps = [0.0_f64; FM4_OPERATOR_COUNT];
        let mut release_steps = [0.0_f64; FM4_OPERATOR_COUNT];
        let mut detune_muls = [1.0_f64; FM4_OPERATOR_COUNT];
        for op in 0..FM4_OPERATOR_COUNT {
            let p = self.params.operators[op];
            attack_steps[op] = 1.0 / ((p.attack_ms.max(MIN_OP_ATTACK_MS) * 0.001) * sr).max(1.0);
            decay_steps[op] = (1.0 - p.sustain.clamp(0.0, 1.0))
                / ((p.decay_ms.max(MIN_OP_DECAY_MS) * 0.001) * sr).max(1.0);
            release_steps[op] = 1.0 / ((p.release_ms.max(MIN_OP_RELEASE_MS) * 0.001) * sr).max(1.0);
            detune_muls[op] = 2.0_f64.powf(p.detune_cents / 1200.0);
        }

        for voice in &mut self.voices {
            if !voice.active {
                continue;
            }

            let semitones_above_c4 = (f64::from(voice.pitch) - 60.0).max(0.0);
            let mut op_phase_inc = [0.0_f64; FM4_OPERATOR_COUNT];
            let mut op_vel_scale = [1.0_f64; FM4_OPERATOR_COUNT];
            let mut op_key_scale = [1.0_f64; FM4_OPERATOR_COUNT];
            let mut op_decay_step_scaled = [0.0_f64; FM4_OPERATOR_COUNT];

            for op in 0..FM4_OPERATOR_COUNT {
                let p = self.params.operators[op];
                let raw_freq = match p.freq_mode {
                    FmFreqMode::Ratio => voice.base_freq_hz * p.ratio * detune_muls[op],
                    FmFreqMode::FixedHz => p.fixed_hz * detune_muls[op],
                };
                op_phase_inc[op] = raw_freq.clamp(1.0, max_freq) / sr;
                let vel_curve = voice.velocity_norm.powf(1.5);
                op_vel_scale[op] = (1.0 - p.vel_sens) + p.vel_sens * vel_curve;
                let key_attenuation = 2.0_f64.powf(-p.key_follow * (semitones_above_c4 / 48.0));
                op_key_scale[op] = key_attenuation;
                let decay_speed_mul = 2.0_f64.powf(p.key_follow * (semitones_above_c4 / 36.0));
                op_decay_step_scaled[op] = decay_steps[op] * decay_speed_mul;
            }

            for i in start..clamped_end {
                let mut any_carrier_alive = false;
                for op in 0..FM4_OPERATOR_COUNT {
                    let sustain = self.params.operators[op].sustain.clamp(0.0, 1.0);
                    match voice.stage[op] {
                        OpEnvStage::Idle => {}
                        OpEnvStage::Attack => {
                            voice.env[op] += attack_steps[op];
                            if voice.env[op] >= 1.0 {
                                voice.env[op] = 1.0;
                                voice.stage[op] = OpEnvStage::Decay;
                            }
                        }
                        OpEnvStage::Decay => {
                            if op_decay_step_scaled[op] <= 0.0 || voice.env[op] <= sustain {
                                voice.env[op] = sustain;
                                voice.stage[op] = OpEnvStage::Sustain;
                            } else {
                                voice.env[op] -= op_decay_step_scaled[op];
                                if voice.env[op] <= sustain {
                                    voice.env[op] = sustain;
                                    voice.stage[op] = OpEnvStage::Sustain;
                                }
                            }
                        }
                        OpEnvStage::Sustain => {}
                        OpEnvStage::Release => {
                            voice.env[op] -= release_steps[op];
                            if voice.env[op] <= ENV_IDLE_EPS {
                                voice.env[op] = 0.0;
                                voice.stage[op] = OpEnvStage::Idle;
                            }
                        }
                        OpEnvStage::HardFade => {
                            voice.env[op] -= voice.hard_fade_step[op];
                            if voice.env[op] <= ENV_IDLE_EPS {
                                voice.env[op] = 0.0;
                                voice.stage[op] = OpEnvStage::Idle;
                            }
                        }
                    }
                    if algorithm.is_carrier(op) && voice.stage[op] != OpEnvStage::Idle {
                        any_carrier_alive = true;
                    }
                }

                if !any_carrier_alive {
                    voice.active = false;
                    break;
                }

                let eff = [
                    voice.env[0] * op_level_buf[0][i] * op_vel_scale[0],
                    voice.env[1] * op_level_buf[1][i] * op_vel_scale[1],
                    voice.env[2] * op_level_buf[2][i] * op_vel_scale[2],
                    voice.env[3] * op_level_buf[3][i] * op_vel_scale[3],
                ];
                let pm_scale = MAX_PM_INDEX_RAD * mod_depth_buf[i];
                let fb_avg = 0.5 * (voice.fb_prev1 + voice.fb_prev2);
                let fb_mod = fb_avg * feedback_buf[i] * MAX_FEEDBACK_RAD;

                let y4 = (TAU * voice.phase[3] + fb_mod).sin() * eff[3];
                voice.fb_prev2 = voice.fb_prev1;
                voice.fb_prev1 = flush_denormal(y4);

                let (raw_l, raw_r) = match algorithm {
                    FmAlgorithm::SerialChain => {
                        let y3 =
                            (TAU * voice.phase[2] + y4 * pm_scale * op_key_scale[3]).sin() * eff[2];
                        let y2 =
                            (TAU * voice.phase[1] + y3 * pm_scale * op_key_scale[2]).sin() * eff[1];
                        let y1 =
                            (TAU * voice.phase[0] + y2 * pm_scale * op_key_scale[1]).sin() * eff[0];
                        pan_sample(y1, voice.pan_bias * spread_buf[i])
                    }
                    FmAlgorithm::DualModToStack => {
                        let y3 = (TAU * voice.phase[2]).sin() * eff[2];
                        let mod_to_2 = (y4 * op_key_scale[3] + y3 * op_key_scale[2]) * pm_scale;
                        let y2 = (TAU * voice.phase[1] + mod_to_2).sin() * eff[1];
                        let y1 =
                            (TAU * voice.phase[0] + y2 * pm_scale * op_key_scale[1]).sin() * eff[0];
                        pan_sample(y1, voice.pan_bias * spread_buf[i])
                    }
                    FmAlgorithm::BranchMerge => {
                        let y3 = (TAU * voice.phase[2]).sin() * eff[2];
                        let y2 =
                            (TAU * voice.phase[1] + y3 * pm_scale * op_key_scale[2]).sin() * eff[1];
                        let mod_to_1 = (y2 * op_key_scale[1] + y4 * op_key_scale[3]) * pm_scale;
                        let y1 = (TAU * voice.phase[0] + mod_to_1).sin() * eff[0];
                        pan_sample(y1, voice.pan_bias * spread_buf[i])
                    }
                    FmAlgorithm::SingleSourceSplit => {
                        let mod_from_4 = y4 * pm_scale * op_key_scale[3];
                        let y3 = (TAU * voice.phase[2] + mod_from_4).sin() * eff[2];
                        let y2 = (TAU * voice.phase[1] + mod_from_4).sin() * eff[1];
                        let mod_to_1 = (y3 * op_key_scale[2] + y2 * op_key_scale[1]) * pm_scale;
                        let y1 = (TAU * voice.phase[0] + mod_to_1).sin() * eff[0];
                        pan_sample(y1, voice.pan_bias * spread_buf[i])
                    }
                    FmAlgorithm::DualPairs => {
                        let y3 =
                            (TAU * voice.phase[2] + y4 * pm_scale * op_key_scale[3]).sin() * eff[2];
                        let y2 = (TAU * voice.phase[1]).sin() * eff[1];
                        let y1 =
                            (TAU * voice.phase[0] + y2 * pm_scale * op_key_scale[1]).sin() * eff[0];
                        let spread = spread_buf[i];
                        let (l1, r1) = pan_sample(y1, (voice.pan_bias - 0.35) * spread);
                        let (l3, r3) = pan_sample(y3, (voice.pan_bias + 0.35) * spread);
                        (l1 + l3, r1 + r3)
                    }
                    FmAlgorithm::OneToThree => {
                        let mod_from_4 = y4 * pm_scale * op_key_scale[3];
                        let y3 = (TAU * voice.phase[2] + mod_from_4).sin() * eff[2];
                        let y2 = (TAU * voice.phase[1] + mod_from_4).sin() * eff[1];
                        let y1 = (TAU * voice.phase[0] + mod_from_4).sin() * eff[0];
                        let spread = spread_buf[i];
                        let (l1, r1) = pan_sample(y1, (voice.pan_bias - 0.4) * spread);
                        let (l2, r2) = pan_sample(y2, voice.pan_bias * spread);
                        let (l3, r3) = pan_sample(y3, (voice.pan_bias + 0.4) * spread);
                        (l1 + l2 + l3, r1 + r2 + r3)
                    }
                    FmAlgorithm::PairPlusTwoCarriers => {
                        let y3 =
                            (TAU * voice.phase[2] + y4 * pm_scale * op_key_scale[3]).sin() * eff[2];
                        let y2 = (TAU * voice.phase[1]).sin() * eff[1];
                        let y1 = (TAU * voice.phase[0]).sin() * eff[0];
                        let spread = spread_buf[i];
                        let (l1, r1) = pan_sample(y1, (voice.pan_bias - 0.4) * spread);
                        let (l2, r2) = pan_sample(y2, voice.pan_bias * spread);
                        let (l3, r3) = pan_sample(y3, (voice.pan_bias + 0.4) * spread);
                        (l1 + l2 + l3, r1 + r2 + r3)
                    }
                    FmAlgorithm::AllParallel => {
                        let y3 = (TAU * voice.phase[2]).sin() * eff[2];
                        let y2 = (TAU * voice.phase[1]).sin() * eff[1];
                        let y1 = (TAU * voice.phase[0]).sin() * eff[0];
                        let spread = spread_buf[i];
                        let (l1, r1) = pan_sample(y1, (voice.pan_bias - 0.45) * spread);
                        let (l2, r2) = pan_sample(y2, (voice.pan_bias - 0.15) * spread);
                        let (l3, r3) = pan_sample(y3, (voice.pan_bias + 0.15) * spread);
                        let (l4, r4) = pan_sample(y4, (voice.pan_bias + 0.45) * spread);
                        (l1 + l2 + l3 + l4, r1 + r2 + r3 + r4)
                    }
                };

                for op in 0..FM4_OPERATOR_COUNT {
                    voice.phase[op] = (voice.phase[op] + op_phase_inc[op]).fract();
                }

                let g = gain_buf[i];
                out_l[i] += raw_l * g;
                out_r[i] += raw_r * g;
            }
        }

        for i in start..clamped_end {
            let xl = out_l[i];
            let yl = flush_denormal(xl - self.dc_x_l + DC_BLOCKER_R * self.dc_y_l);
            self.dc_x_l = xl;
            self.dc_y_l = yl;

            let xr = out_r[i];
            let yr = flush_denormal(xr - self.dc_x_r + DC_BLOCKER_R * self.dc_y_r);
            self.dc_x_r = xr;
            self.dc_y_r = yr;

            out_l[i] = soft_limit(yl);
            out_r[i] = soft_limit(yr);
        }
    }

    fn select_slot(&self) -> usize {
        if let Some((idx, _)) = self.voices.iter().enumerate().find(|(_, v)| !v.active) {
            return idx;
        }
        let algorithm = self.params.algorithm;
        if let Some((idx, _)) = self
            .voices
            .iter()
            .enumerate()
            .filter(|(_, v)| v.is_releasing(algorithm))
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

pub fn render_fm4_offline(
    params: SynthFm4Params,
    sample_rate_hz: f64,
    seed: RenderSeed,
    total_frames: usize,
    note_events: &[FmNoteEvent],
    param_events: &[FmParamChangeEvent],
) -> FmOfflineRenderResult {
    render_fm4_with_block_size(
        params,
        sample_rate_hz,
        seed,
        total_frames,
        BLOCK_FRAMES,
        note_events,
        param_events,
    )
}

pub fn render_fm4_with_block_size(
    params: SynthFm4Params,
    sample_rate_hz: f64,
    seed: RenderSeed,
    total_frames: usize,
    chunk_frames: usize,
    note_events: &[FmNoteEvent],
    param_events: &[FmParamChangeEvent],
) -> FmOfflineRenderResult {
    let mut synth = SynthFm4::with_seed(params, sample_rate_hz, seed);
    let mut left = Vec::with_capacity(total_frames);
    let mut right = Vec::with_capacity(total_frames);
    let mut buf_l = [0.0_f64; BLOCK_FRAMES];
    let mut buf_r = [0.0_f64; BLOCK_FRAMES];
    let max_step = chunk_frames.clamp(1, BLOCK_FRAMES);

    let mut frame = 0usize;
    while frame < total_frames {
        let block_end = (frame + max_step).min(total_frames);
        let mut cursor = frame;
        while cursor < block_end {
            for ev in param_events {
                if ev.frame == cursor {
                    synth.set_float_param_by_hash(ev.param_hash, ev.value);
                }
            }
            for ev in note_events {
                if ev.frame == cursor {
                    match ev.kind {
                        FmNoteEventKind::NoteOn { pitch, velocity } => {
                            synth.note_on(pitch, velocity, ev.source);
                        }
                        FmNoteEventKind::NoteOff { pitch } => {
                            synth.note_off(pitch, ev.source);
                        }
                        FmNoteEventKind::AllNotesOff => {
                            synth.all_notes_off();
                        }
                    }
                }
            }

            let mut next_boundary = block_end;
            for ev in param_events {
                if ev.frame > cursor && ev.frame < next_boundary {
                    next_boundary = ev.frame;
                }
            }
            for ev in note_events {
                if ev.frame > cursor && ev.frame < next_boundary {
                    next_boundary = ev.frame;
                }
            }

            let local_start = cursor - frame;
            let local_end = next_boundary - frame;
            synth.render_range(&mut buf_l, &mut buf_r, local_start, local_end);
            for i in local_start..local_end {
                left.push(buf_l[i] as f32);
                right.push(buf_r[i] as f32);
            }
            cursor = next_boundary;
        }
        frame = block_end;
    }

    FmOfflineRenderResult { left, right }
}

#[inline]
fn pan_sample(sample: f64, pan: f64) -> (f64, f64) {
    let clamped = pan.clamp(-1.0, 1.0);
    let angle = (clamped + 1.0) * std::f64::consts::FRAC_PI_4;
    (
        sample * angle.cos() * std::f64::consts::SQRT_2,
        sample * angle.sin() * std::f64::consts::SQRT_2,
    )
}

#[inline]
fn soft_limit(sample: f64) -> f64 {
    if !sample.is_finite() {
        return 0.0;
    }
    let abs = sample.abs();
    if abs <= SOFT_CLIP_KNEE {
        sample
    } else {
        let excess = abs - SOFT_CLIP_KNEE;
        let shaped = SOFT_CLIP_KNEE + SOFT_CLIP_HEADROOM * (excess / SOFT_CLIP_HEADROOM).tanh();
        sample.signum() * shaped.min(0.999)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nodes::fm_synth::algorithm::all_fm_algorithms;
    use crate::nodes::fm_synth::descriptor::build_synth_fm4_descriptor;
    use crate::nodes::fm_synth::presets::all_fm_presets;

    #[test]
    fn descriptor_contains_all_global_and_operator_params() {
        let desc = build_synth_fm4_descriptor().expect("descriptor");
        assert_eq!(desc.kind.as_str(), "synth.fm4");
        assert_eq!(desc.params.len(), 5 + FM4_OPERATOR_COUNT * 11);
        assert!(desc.param("algorithm").is_some());
        assert!(desc.param("feedback").is_some());
        assert!(desc.param("op4_vel_sens").is_some());
        assert!(desc.param("op1_fixed_hz").is_some());
    }

    #[test]
    fn all_eight_algorithms_have_valid_topologies_and_carriers() {
        let algs = all_fm_algorithms();
        assert_eq!(algs.len(), 8);
        for (idx, &alg) in algs.iter().enumerate() {
            assert_eq!(alg.as_index(), idx);
            let topo = alg.topology();
            assert_eq!(topo.feedback_op, 4);
            assert!(alg.carrier_count() >= 1);
            for edge in topo.edges {
                assert!((1..=4).contains(&edge.source_op));
                assert!((1..=4).contains(&edge.target_op));
                assert!(edge.source_op > edge.target_op);
            }
        }
    }

    #[test]
    fn all_factory_presets_render_bounded_finite_audio() {
        let presets = all_fm_presets();
        assert!(presets.len() >= 7);
        for preset in presets {
            let mut synth = SynthFm4::new(preset.params, 48_000.0);
            synth.note_on(60, 110, NoteSource::Live);
            let mut out_l = [0.0_f64; BLOCK_FRAMES];
            let mut out_r = [0.0_f64; BLOCK_FRAMES];
            let mut peak = 0.0_f64;
            for _ in 0..64 {
                synth.render_range(&mut out_l, &mut out_r, 0, BLOCK_FRAMES);
                for i in 0..BLOCK_FRAMES {
                    assert!(out_l[i].is_finite() && out_r[i].is_finite());
                    peak = peak.max(out_l[i].abs()).max(out_r[i].abs());
                }
            }
            assert!(
                peak > 0.01 && peak <= 1.0,
                "preset {} peak={peak}",
                preset.id
            );
        }
    }
}

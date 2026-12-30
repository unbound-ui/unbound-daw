use std::f32::consts::PI;

use crate::smoother::flush_denormal;

use super::additive_rt::AdditiveVoiceState;
use super::mseg_rt::MsegBankState;
use super::operator_rt::{
    BandlimitedTables, OperatorBankState, OperatorModInputs, OperatorNoteContext,
};
use super::plan_dto::{
    ADDITIVE_HARMONIC_COUNT, FM_MAX_VOICES, FM_OPERATOR_COUNT, FmAdditiveCompiledPlan,
    MSEG_CHANNEL_COUNT, MsegTarget,
};

const STEAL_DECLICK_SAMPLES: u32 = 64;
const ATTACK_DECLICK_SAMPLES: u32 = 24;
const AMP_RELEASE_FALLBACK_SEC: f32 = 0.08;

#[derive(Clone, Copy, Debug)]
pub struct VoiceRenderContext {
    pub sample_rate: f32,
    pub pitch_bend_semitones: f32,
    pub mod_wheel: f32,
}

#[derive(Clone, Copy, Debug)]
struct FmVoice {
    active: bool,
    released: bool,
    note: u8,
    velocity: f32,
    age_samples: u64,
    release_env: f32,
    attack_ramp_samples: u32,
    last_out_l: f32,
    last_out_r: f32,
    declick_l: f32,
    declick_r: f32,
    declick_remaining: u32,
    operators: OperatorBankState,
    additive: AdditiveVoiceState,
    msegs: MsegBankState,
}

impl Default for FmVoice {
    fn default() -> Self {
        Self {
            active: false,
            released: false,
            note: 60,
            velocity: 1.0,
            age_samples: 0,
            release_env: 1.0,
            attack_ramp_samples: 0,
            last_out_l: 0.0,
            last_out_r: 0.0,
            declick_l: 0.0,
            declick_r: 0.0,
            declick_remaining: 0,
            operators: OperatorBankState::default(),
            additive: AdditiveVoiceState::default(),
            msegs: MsegBankState::default(),
        }
    }
}

impl FmVoice {
    fn reset(&mut self) {
        self.active = false;
        self.released = false;
        self.note = 60;
        self.velocity = 1.0;
        self.age_samples = 0;
        self.release_env = 1.0;
        self.attack_ramp_samples = 0;
        self.last_out_l = 0.0;
        self.last_out_r = 0.0;
        self.declick_l = 0.0;
        self.declick_r = 0.0;
        self.declick_remaining = 0;
        self.operators.reset();
        self.additive.reset();
        self.msegs = MsegBankState::default();
    }

    fn start_note(
        &mut self,
        plan: &FmAdditiveCompiledPlan,
        note: u8,
        velocity: f32,
        sample_rate: f32,
        pitch_bend_semitones: f32,
        stolen: bool,
    ) {
        if stolen && self.active {
            self.declick_l = self.last_out_l;
            self.declick_r = self.last_out_r;
            self.declick_remaining = STEAL_DECLICK_SAMPLES;
        }
        self.active = true;
        self.released = false;
        self.note = note.min(127);
        self.velocity = if velocity.is_finite() {
            velocity.clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.age_samples = 0;
        self.release_env = 1.0;
        self.attack_ramp_samples = 0;
        self.last_out_l = 0.0;
        self.last_out_r = 0.0;

        let f0 = midi_to_hz(self.note, pitch_bend_semitones);
        self.operators.note_on(plan);
        self.additive.note_on(&plan.additive, f0, sample_rate);
        self.msegs.trigger_all(&plan.mseg_channels);
    }

    fn trigger_note_off(&mut self, plan: &FmAdditiveCompiledPlan) {
        if self.active && !self.released {
            self.released = true;
            self.msegs.note_off_all(&plan.mseg_channels);
        }
    }

    fn render_sample(
        &mut self,
        tables: &BandlimitedTables,
        plan: &FmAdditiveCompiledPlan,
        ctx: VoiceRenderContext,
        op_peaks: &mut [f32; FM_OPERATOR_COUNT],
        harmonic_accum: &mut [f32; ADDITIVE_HARMONIC_COUNT],
    ) -> (f32, f32) {
        let sample_rate = ctx.sample_rate;
        let pitch_bend_semitones = ctx.pitch_bend_semitones;
        let mod_wheel = ctx.mod_wheel;
        let mut declick_out_l = 0.0_f32;
        let mut declick_out_r = 0.0_f32;
        if self.declick_remaining > 0 {
            let t = (self.declick_remaining as f32) / (STEAL_DECLICK_SAMPLES as f32);
            let win = 0.5 - 0.5 * (PI * t).cos();
            declick_out_l = self.declick_l * win;
            declick_out_r = self.declick_r * win;
            self.declick_remaining -= 1;
        }

        if !self.active {
            return (
                flush_denormal(declick_out_l as f64) as f32,
                flush_denormal(declick_out_r as f64) as f32,
            );
        }

        self.age_samples = self.age_samples.wrapping_add(1);
        let dt_sec = 1.0 / sample_rate.max(8000.0);
        let mseg_vals = self
            .msegs
            .step_all(&plan.mseg_channels, dt_sec, plan.tempo_bpm);

        let mut op_mods = OperatorModInputs {
            mod_wheel_scale: 1.0 + mod_wheel.clamp(0.0, 1.0) * 0.5,
            ..OperatorModInputs::default()
        };
        let mut master_mseg_gain = 1.0_f32;
        let mut has_master_mseg = false;
        let mut master_mseg_finished = true;
        let mut add_mix_mod = 1.0_f32;
        let mut prism_mod = plan.additive.prism_amount;
        let mut formant_mod = plan.additive.formant_shift_semitones;

        for ch in 0..MSEG_CHANNEL_COUNT {
            let cfg = &plan.mseg_channels[ch];
            if !cfg.enabled {
                continue;
            }
            let val = mseg_vals[ch];
            let depth = cfg.depth;
            match cfg.target {
                MsegTarget::OperatorLevel(op_idx) => {
                    let idx = (op_idx as usize).min(FM_OPERATOR_COUNT - 1);
                    op_mods.op_level_mul[idx] *= (1.0 - depth + depth * val).clamp(0.0, 2.0);
                }
                MsegTarget::OperatorPitch(op_idx) => {
                    let idx = (op_idx as usize).min(FM_OPERATOR_COUNT - 1);
                    op_mods.op_pitch_semitones[idx] += depth * val * 12.0;
                }
                MsegTarget::MatrixDepth { src, dst } => {
                    let s = (src as usize).min(FM_OPERATOR_COUNT - 1);
                    let d = (dst as usize).min(FM_OPERATOR_COUNT - 1);
                    op_mods.matrix_mod_add[s][d] += depth * val;
                }
                MsegTarget::AdditiveMix => {
                    add_mix_mod *= (1.0 - depth + depth * val).clamp(0.0, 2.0);
                }
                MsegTarget::HarmonicPrism => {
                    prism_mod = (prism_mod + depth * val).clamp(-1.0, 1.0);
                }
                MsegTarget::FormantShift => {
                    formant_mod = (formant_mod + depth * val * 12.0).clamp(-24.0, 24.0);
                }
                MsegTarget::MasterGain => {
                    has_master_mseg = true;
                    master_mseg_gain *= (val * depth.abs().clamp(0.0, 1.0)
                        + (1.0 - depth.abs().clamp(0.0, 1.0)))
                    .clamp(0.0, 1.0);
                    if !self.msegs.channels[ch].is_finished() {
                        master_mseg_finished = false;
                    }
                }
            }
        }

        let env_gain = if has_master_mseg {
            if self.released && master_mseg_finished && master_mseg_gain < 1e-4 {
                self.active = false;
                return (
                    flush_denormal(declick_out_l as f64) as f32,
                    flush_denormal(declick_out_r as f64) as f32,
                );
            }
            master_mseg_gain
        } else {
            if self.released {
                let decay = dt_sec / AMP_RELEASE_FALLBACK_SEC;
                self.release_env = (self.release_env - decay).max(0.0);
                if self.release_env <= 1e-5 {
                    self.active = false;
                    return (
                        flush_denormal(declick_out_l as f64) as f32,
                        flush_denormal(declick_out_r as f64) as f32,
                    );
                }
            }
            self.release_env
        };

        let attack_gain = if self.attack_ramp_samples < ATTACK_DECLICK_SAMPLES {
            self.attack_ramp_samples += 1;
            (self.attack_ramp_samples as f32) / (ATTACK_DECLICK_SAMPLES as f32)
        } else {
            1.0
        };

        let f0 = midi_to_hz(self.note, pitch_bend_semitones);
        let (fm_l, fm_r) = self.operators.process_sample(
            tables,
            plan,
            OperatorNoteContext {
                f0_hz: f0,
                midi_note: self.note,
                velocity: self.velocity,
                sample_rate,
            },
            &op_mods,
        );

        let add_sample = if plan.additive.enabled {
            self.additive.update_coefficients(
                &plan.additive,
                f0,
                sample_rate,
                prism_mod,
                formant_mod,
            );
            let s = self
                .additive
                .next_sample(plan.additive.mix_level * add_mix_mod * self.velocity);
            let eff = self.additive.effective_amps();
            let scale = env_gain * plan.additive.mix_level * add_mix_mod;
            for k in 0..ADDITIVE_HARMONIC_COUNT {
                let live = eff[k] * scale;
                if live > harmonic_accum[k] {
                    harmonic_accum[k] = live;
                }
            }
            s
        } else {
            0.0
        };

        let total_gain = env_gain * attack_gain;
        let voice_l = flush_denormal(((fm_l + add_sample) * total_gain) as f64) as f32;
        let voice_r = flush_denormal(((fm_r + add_sample) * total_gain) as f64) as f32;
        self.last_out_l = voice_l;
        self.last_out_r = voice_r;

        let op_lvls = self.operators.last_op_levels();
        for i in 0..FM_OPERATOR_COUNT {
            let v = op_lvls[i] * total_gain;
            if v > op_peaks[i] {
                op_peaks[i] = v;
            }
        }

        (
            flush_denormal((voice_l + declick_out_l) as f64) as f32,
            flush_denormal((voice_r + declick_out_r) as f64) as f32,
        )
    }

    fn steal_score(&self) -> f32 {
        let level = self.last_out_l.abs().max(self.last_out_r.abs());
        let rel_bonus = if self.released { -10.0 } else { 0.0 };
        let age_bonus = -((self.age_samples as f32) * 1e-6).min(5.0);
        rel_bonus + level + age_bonus
    }
}

#[derive(Clone, Copy, Debug)]
pub struct VoicePool {
    voices: [FmVoice; FM_MAX_VOICES],
}

impl Default for VoicePool {
    fn default() -> Self {
        Self {
            voices: [FmVoice::default(); FM_MAX_VOICES],
        }
    }
}

impl VoicePool {
    pub fn reset(&mut self) {
        for v in &mut self.voices {
            v.reset();
        }
    }

    pub fn note_on(
        &mut self,
        plan: &FmAdditiveCompiledPlan,
        note: u8,
        velocity: f32,
        sample_rate: f32,
        pitch_bend_semitones: f32,
    ) {
        let limit = (plan.polyphony_limit as usize).clamp(1, FM_MAX_VOICES);
        if let Some(free_idx) = (0..limit).find(|&i| !self.voices[i].active) {
            self.voices[free_idx].start_note(
                plan,
                note,
                velocity,
                sample_rate,
                pitch_bend_semitones,
                false,
            );
            return;
        }
        let mut victim = 0usize;
        let mut best_score = self.voices[0].steal_score();
        for (i, voice) in self.voices.iter().enumerate().take(limit).skip(1) {
            let s = voice.steal_score();
            if s < best_score {
                best_score = s;
                victim = i;
            }
        }
        self.voices[victim].start_note(
            plan,
            note,
            velocity,
            sample_rate,
            pitch_bend_semitones,
            true,
        );
    }

    pub fn note_off(&mut self, plan: &FmAdditiveCompiledPlan, note: u8) {
        let target = note.min(127);
        for v in &mut self.voices {
            if v.active && !v.released && v.note == target {
                v.trigger_note_off(plan);
            }
        }
    }

    pub fn all_notes_off(&mut self, plan: &FmAdditiveCompiledPlan) {
        for v in &mut self.voices {
            if v.active {
                v.trigger_note_off(plan);
            }
        }
    }

    pub fn active_count(&self) -> u8 {
        let mut count = 0u8;
        for v in &self.voices {
            if v.active {
                count = count.saturating_add(1);
            }
        }
        count
    }

    pub fn render_sample(
        &mut self,
        tables: &BandlimitedTables,
        plan: &FmAdditiveCompiledPlan,
        ctx: VoiceRenderContext,
        op_peaks: &mut [f32; FM_OPERATOR_COUNT],
        harmonic_accum: &mut [f32; ADDITIVE_HARMONIC_COUNT],
    ) -> (f32, f32) {
        let limit = (plan.polyphony_limit as usize).clamp(1, FM_MAX_VOICES);
        let mut sum_l = 0.0_f32;
        let mut sum_r = 0.0_f32;
        for v in self.voices.iter_mut().take(limit) {
            if !v.active && v.declick_remaining == 0 {
                continue;
            }
            let (vl, vr) = v.render_sample(tables, plan, ctx, op_peaks, harmonic_accum);
            sum_l += vl;
            sum_r += vr;
        }
        (
            flush_denormal(sum_l as f64) as f32,
            flush_denormal(sum_r as f64) as f32,
        )
    }
}

#[inline]
pub fn midi_to_hz(note: u8, pitch_bend_semitones: f32) -> f32 {
    let pb = if pitch_bend_semitones.is_finite() {
        pitch_bend_semitones.clamp(-48.0, 48.0)
    } else {
        0.0
    };
    let n = (note.min(127) as f32) + pb;
    (440.0 * 2.0_f32.powf((n - 69.0) / 12.0)).clamp(8.0, 22000.0)
}

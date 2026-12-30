use std::f32::consts::{PI, TAU};

use crate::DeterministicRng;
use crate::RenderSeed;

use super::limiter::sanitize_f32;
use super::plan_layout::{MAX_PARAMS_PER_NODE, MAX_PORTS_PER_NODE, ModularNodeKind};

#[derive(Debug, Clone)]
pub struct NodeRuntimeState {
    kind: ModularNodeKind,
    sample_rate_hz: f32,
    phase: f32,
    prev_sync: f32,
    prev_gate: f32,
    prev_trig: f32,
    env_level: f32,
    env_stage: u8,
    svf_ic1: f32,
    svf_ic2: f32,
    sh_held: f32,
    delay_mem: f32,
    rng: DeterministicRng,
}

impl NodeRuntimeState {
    pub fn new(kind: ModularNodeKind, sample_rate_hz: f32, seed: RenderSeed, salt: u64) -> Self {
        Self {
            kind,
            sample_rate_hz: sanitize_f32(sample_rate_hz).max(1.0),
            phase: 0.0,
            prev_sync: 0.0,
            prev_gate: 0.0,
            prev_trig: 0.0,
            env_level: 0.0,
            env_stage: 0,
            svf_ic1: 0.0,
            svf_ic2: 0.0,
            sh_held: 0.0,
            delay_mem: 0.0,
            rng: DeterministicRng::derive(seed, salt),
        }
    }

    pub fn reset(&mut self, sample_rate_hz: f32, seed: RenderSeed, salt: u64) {
        self.sample_rate_hz = sanitize_f32(sample_rate_hz).max(1.0);
        self.phase = 0.0;
        self.prev_sync = 0.0;
        self.prev_gate = 0.0;
        self.prev_trig = 0.0;
        self.env_level = 0.0;
        self.env_stage = 0;
        self.svf_ic1 = 0.0;
        self.svf_ic2 = 0.0;
        self.sh_held = 0.0;
        self.delay_mem = 0.0;
        self.rng = DeterministicRng::derive(seed, salt);
    }

    #[inline]
    pub fn process_sample(
        &mut self,
        inputs: &[f32; MAX_PORTS_PER_NODE],
        params: &[f32; MAX_PARAMS_PER_NODE],
        outputs: &mut [f32; MAX_PORTS_PER_NODE],
    ) {
        outputs.fill(0.0);
        match self.kind {
            ModularNodeKind::Vco => self.process_vco(inputs, params, outputs),
            ModularNodeKind::Vcf => self.process_vcf(inputs, params, outputs),
            ModularNodeKind::Adsr => self.process_adsr(inputs, params, outputs),
            ModularNodeKind::Lfo => self.process_lfo(inputs, params, outputs),
            ModularNodeKind::Vca => self.process_vca(inputs, params, outputs),
            ModularNodeKind::SampleAndHold => self.process_sh(inputs, params, outputs),
            ModularNodeKind::Mixer => self.process_mixer(inputs, params, outputs),
            ModularNodeKind::DelayOneSample => self.process_delay_one(inputs, params, outputs),
            ModularNodeKind::OutputSink => self.process_sink(inputs, params, outputs),
        }
        for out in outputs.iter_mut() {
            *out = sanitize_f32(*out);
        }
    }

    #[inline]
    fn process_vco(
        &mut self,
        inputs: &[f32; MAX_PORTS_PER_NODE],
        params: &[f32; MAX_PARAMS_PER_NODE],
        outputs: &mut [f32; MAX_PORTS_PER_NODE],
    ) {
        let base_freq = sanitize_f32(params[0]).clamp(1.0, 20000.0);
        let wave_idx = (sanitize_f32(params[1]).round() as i32).clamp(0, 3);
        let fm_depth = sanitize_f32(params[2]).clamp(-8.0, 8.0);
        let amp = sanitize_f32(params[3]).clamp(0.0, 4.0);

        let pitch_voct = sanitize_f32(inputs[0]).clamp(-6.0, 6.0);
        let fm_in = sanitize_f32(inputs[1]).clamp(-8.0, 8.0);
        let amp_mod = sanitize_f32(inputs[2]);
        let sync_in = sanitize_f32(inputs[3]);

        if self.prev_sync <= 0.0 && sync_in > 0.0 {
            self.phase = 0.0;
        }
        self.prev_sync = sync_in;

        let exp_freq = base_freq * 2.0_f32.powf(pitch_voct);
        let inst_freq =
            (exp_freq + fm_in * fm_depth * base_freq).clamp(0.5, self.sample_rate_hz * 0.48);
        self.phase += inst_freq / self.sample_rate_hz;
        self.phase = self.phase.rem_euclid(1.0);

        let raw_wave = match wave_idx {
            0 => (self.phase * TAU).sin(),
            1 => 4.0 * (self.phase - 0.5).abs() - 1.0,
            2 => 2.0 * self.phase - 1.0,
            _ => {
                if self.phase < 0.5 {
                    1.0
                } else {
                    -1.0
                }
            }
        };

        let gain = (amp + amp_mod).clamp(-4.0, 4.0);
        let sample = raw_wave * gain;
        outputs[0] = sample;
        outputs[1] = (self.phase * TAU).sin() * gain;
    }

    #[inline]
    fn process_vcf(
        &mut self,
        inputs: &[f32; MAX_PORTS_PER_NODE],
        params: &[f32; MAX_PARAMS_PER_NODE],
        outputs: &mut [f32; MAX_PORTS_PER_NODE],
    ) {
        let base_cutoff = sanitize_f32(params[0]).clamp(20.0, self.sample_rate_hz * 0.45);
        let base_res = sanitize_f32(params[1]).clamp(0.0, 0.99);
        let drive = sanitize_f32(params[2]).clamp(0.1, 8.0);
        let mode_idx = (sanitize_f32(params[3]).round() as i32).clamp(0, 3);

        let audio_in = sanitize_f32(inputs[0]);
        let cutoff_cv = sanitize_f32(inputs[1]).clamp(-6.0, 6.0);
        let res_cv = sanitize_f32(inputs[2]).clamp(-1.0, 1.0);

        let cutoff =
            (base_cutoff * 2.0_f32.powf(cutoff_cv)).clamp(20.0, self.sample_rate_hz * 0.45);
        let resonance = (base_res + res_cv).clamp(0.0, 0.985);
        let k = 2.0 - 2.0 * resonance;
        let g = (PI * cutoff / self.sample_rate_hz).tan().clamp(1e-5, 20.0);
        let a1 = 1.0 / (1.0 + g * (g + k));
        let a2 = g * a1;
        let a3 = g * a2;

        let driven = (audio_in * drive).tanh();
        let v3 = driven - self.svf_ic2;
        let v1 = a1 * self.svf_ic1 + a2 * v3;
        let v2 = self.svf_ic2 + a2 * self.svf_ic1 + a3 * v3;
        self.svf_ic1 = sanitize_f32(2.0 * v1 - self.svf_ic1);
        self.svf_ic2 = sanitize_f32(2.0 * v2 - self.svf_ic2);

        let lp = v2;
        let bp = v1;
        let hp = driven - k * v1 - v2;
        let notch = hp + lp;

        let primary = match mode_idx {
            0 => lp,
            1 => bp,
            2 => hp,
            _ => notch,
        };
        outputs[0] = primary;
        outputs[1] = bp;
    }

    #[inline]
    fn process_adsr(
        &mut self,
        inputs: &[f32; MAX_PORTS_PER_NODE],
        params: &[f32; MAX_PARAMS_PER_NODE],
        outputs: &mut [f32; MAX_PORTS_PER_NODE],
    ) {
        let attack_ms = sanitize_f32(params[0]).max(0.2);
        let decay_ms = sanitize_f32(params[1]).max(0.2);
        let sustain = sanitize_f32(params[2]).clamp(0.0, 1.0);
        let release_ms = sanitize_f32(params[3]).max(0.2);

        let gate = sanitize_f32(inputs[0]) > 0.5;
        let trig_now = sanitize_f32(inputs[1]);
        let trig_rising = self.prev_trig <= 0.5 && trig_now > 0.5;
        self.prev_trig = trig_now;

        let gate_rising = self.prev_gate <= 0.5 && gate;
        self.prev_gate = if gate { 1.0 } else { 0.0 };

        if gate_rising || trig_rising {
            self.env_stage = 1;
        } else if !gate && self.env_stage != 0 {
            self.env_stage = 4;
        }

        let atk_step = 1.0 / (attack_ms * 0.001 * self.sample_rate_hz).max(1.0);
        let dec_step = 1.0 / (decay_ms * 0.001 * self.sample_rate_hz).max(1.0);
        let rel_step = 1.0 / (release_ms * 0.001 * self.sample_rate_hz).max(1.0);

        match self.env_stage {
            1 => {
                self.env_level += atk_step;
                if self.env_level >= 1.0 {
                    self.env_level = 1.0;
                    self.env_stage = 2;
                }
            }
            2 => {
                self.env_level -= dec_step * (1.0 - sustain).max(0.001);
                if self.env_level <= sustain {
                    self.env_level = sustain;
                    self.env_stage = 3;
                }
            }
            3 => {
                self.env_level = sustain;
            }
            4 => {
                self.env_level -= rel_step * self.env_level.max(0.001);
                if self.env_level <= 1e-5 {
                    self.env_level = 0.0;
                    self.env_stage = 0;
                }
            }
            _ => {
                self.env_level = 0.0;
            }
        }

        outputs[0] = self.env_level;
        outputs[1] = if self.env_stage == 0 { 1.0 } else { 0.0 };
    }

    #[inline]
    fn process_lfo(
        &mut self,
        inputs: &[f32; MAX_PORTS_PER_NODE],
        params: &[f32; MAX_PARAMS_PER_NODE],
        outputs: &mut [f32; MAX_PORTS_PER_NODE],
    ) {
        let base_rate = sanitize_f32(params[0]).clamp(0.01, 200.0);
        let depth = sanitize_f32(params[1]).clamp(0.0, 4.0);
        let wave_idx = (sanitize_f32(params[2]).round() as i32).clamp(0, 3);
        let bipolar = sanitize_f32(params[3]) >= 0.5;

        let rate_cv = sanitize_f32(inputs[0]).clamp(-4.0, 4.0);
        let reset_in = sanitize_f32(inputs[1]);
        if self.prev_sync <= 0.5 && reset_in > 0.5 {
            self.phase = 0.0;
        }
        self.prev_sync = reset_in;

        let rate = (base_rate * 2.0_f32.powf(rate_cv)).clamp(0.01, 200.0);
        self.phase += rate / self.sample_rate_hz;
        self.phase = self.phase.rem_euclid(1.0);

        let uni = match wave_idx {
            0 => 0.5 * ((self.phase * TAU).sin() + 1.0),
            1 => 2.0 * (self.phase - 0.5).abs(),
            2 => self.phase,
            _ => {
                if self.phase < 0.5 {
                    1.0
                } else {
                    0.0
                }
            }
        };
        let shaped = if bipolar { uni * 2.0 - 1.0 } else { uni };
        outputs[0] = shaped * depth;
        outputs[1] = uni * depth;
    }

    #[inline]
    fn process_vca(
        &mut self,
        inputs: &[f32; MAX_PORTS_PER_NODE],
        params: &[f32; MAX_PARAMS_PER_NODE],
        outputs: &mut [f32; MAX_PORTS_PER_NODE],
    ) {
        let base_gain = sanitize_f32(params[0]).clamp(0.0, 4.0);
        let exp_mode = sanitize_f32(params[1]) >= 0.5;
        let bias = sanitize_f32(params[2]).clamp(-2.0, 2.0);

        let audio = sanitize_f32(inputs[0]);
        let cv = (sanitize_f32(inputs[1]) + bias).clamp(0.0, 4.0);
        let shaped_cv = if exp_mode { cv * cv } else { cv };
        let out = audio * base_gain * shaped_cv;
        outputs[0] = out;
        outputs[1] = out;
    }

    #[inline]
    fn process_sh(
        &mut self,
        inputs: &[f32; MAX_PORTS_PER_NODE],
        params: &[f32; MAX_PARAMS_PER_NODE],
        outputs: &mut [f32; MAX_PORTS_PER_NODE],
    ) {
        let gain = sanitize_f32(params[1]).clamp(-4.0, 4.0);
        let offset = sanitize_f32(params[2]).clamp(-4.0, 4.0);
        let noise = self.rng.next_f64_bipolar() as f32;

        let signal_in = sanitize_f32(inputs[0]);
        let trig_in = sanitize_f32(inputs[1]);
        let rising = self.prev_trig <= 0.5 && trig_in > 0.5;
        self.prev_trig = trig_in;

        if rising {
            let source = if signal_in.abs() > 1e-6 {
                signal_in
            } else {
                noise
            };
            self.sh_held = sanitize_f32(source);
        }

        outputs[0] = self.sh_held * gain + offset;
        outputs[1] = noise;
    }

    #[inline]
    fn process_mixer(
        &mut self,
        inputs: &[f32; MAX_PORTS_PER_NODE],
        params: &[f32; MAX_PARAMS_PER_NODE],
        outputs: &mut [f32; MAX_PORTS_PER_NODE],
    ) {
        let mut sum = 0.0_f32;
        for i in 0..MAX_PORTS_PER_NODE {
            let g = sanitize_f32(params[i]).clamp(-4.0, 4.0);
            sum += sanitize_f32(inputs[i]) * g;
        }
        outputs[0] = sum;
        outputs[1] = -sum;
    }

    #[inline]
    fn process_delay_one(
        &mut self,
        inputs: &[f32; MAX_PORTS_PER_NODE],
        params: &[f32; MAX_PARAMS_PER_NODE],
        outputs: &mut [f32; MAX_PORTS_PER_NODE],
    ) {
        let gain = sanitize_f32(params[0]).clamp(-4.0, 4.0);
        let bias = sanitize_f32(params[1]).clamp(-2.0, 2.0);
        let out = self.delay_mem;
        let next = (sanitize_f32(inputs[0]) + sanitize_f32(inputs[1])) * gain + bias;
        self.delay_mem = sanitize_f32(next);
        outputs[0] = out;
        outputs[1] = out;
    }

    #[inline]
    fn process_sink(
        &mut self,
        inputs: &[f32; MAX_PORTS_PER_NODE],
        params: &[f32; MAX_PARAMS_PER_NODE],
        outputs: &mut [f32; MAX_PORTS_PER_NODE],
    ) {
        let gain = sanitize_f32(params[0]).clamp(0.0, 4.0);
        let pan = sanitize_f32(params[1]).clamp(-1.0, 1.0);
        let angle = (pan + 1.0) * 0.25 * PI;
        let gl = angle.cos() * gain;
        let gr = angle.sin() * gain;
        outputs[0] = sanitize_f32(inputs[0]) * gl;
        outputs[1] = sanitize_f32(inputs[1]) * gr;
    }
}

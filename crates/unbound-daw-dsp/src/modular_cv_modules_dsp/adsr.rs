use crate::RenderSeed;
use crate::smoother::flush_denormal;

use super::{DEFAULT_SAMPLE_RATE_HZ, read_input, read_param, sanitize_sample_rate, write_output};

pub const ADSR_IN_GATE: usize = 0;
pub const ADSR_IN_TRIGGER: usize = 1;

pub const ADSR_PARAM_ATTACK_SEC: usize = 0;
pub const ADSR_PARAM_DECAY_SEC: usize = 1;
pub const ADSR_PARAM_SUSTAIN_LEVEL: usize = 2;
pub const ADSR_PARAM_RELEASE_SEC: usize = 3;
pub const ADSR_PARAM_CURVE: usize = 4;
pub const ADSR_PARAM_RETRIGGER: usize = 5;

pub const ADSR_OUT_ENV: usize = 0;
pub const ADSR_OUT_EOC: usize = 1;

const MIN_STAGE_SEC: f64 = 0.0005;
const MAX_STAGE_SEC: f64 = 10.0;
const GATE_THRESHOLD: f64 = 0.5;
const EXP_ATTACK_OVERSHOOT: f64 = 1.2;
const EXP_DECAY_UNDERSHOOT: f64 = 0.05;
const EXP_RELEASE_UNDERSHOOT: f64 = 0.05;
const LEVEL_EPSILON: f64 = 1e-6;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdsrStage {
    Idle,
    Attack,
    Decay,
    Sustain,
    Release,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdsrCurve {
    Linear = 0,
    Exponential = 1,
}

impl AdsrCurve {
    #[inline]
    pub fn from_param(value: f64) -> Self {
        if value >= 0.5 {
            Self::Exponential
        } else {
            Self::Linear
        }
    }
}

#[derive(Debug, Clone)]
pub struct AdsrCore {
    sample_rate: f64,
    stage: AdsrStage,
    level: f64,
    prev_gate_high: bool,
    prev_trigger_high: bool,
    eoc_pulse: bool,
}

impl Default for AdsrCore {
    fn default() -> Self {
        Self::new(DEFAULT_SAMPLE_RATE_HZ)
    }
}

impl AdsrCore {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            sample_rate: sanitize_sample_rate(sample_rate),
            stage: AdsrStage::Idle,
            level: 0.0,
            prev_gate_high: false,
            prev_trigger_high: false,
            eoc_pulse: false,
        }
    }

    pub fn reset(&mut self, sample_rate: f32, _seed: RenderSeed) {
        self.sample_rate = sanitize_sample_rate(sample_rate);
        self.stage = AdsrStage::Idle;
        self.level = 0.0;
        self.prev_gate_high = false;
        self.prev_trigger_high = false;
        self.eoc_pulse = false;
    }

    pub fn stage(&self) -> AdsrStage {
        self.stage
    }

    pub fn level(&self) -> f64 {
        self.level
    }

    pub fn eoc_triggered(&self) -> bool {
        self.eoc_pulse
    }

    #[inline]
    fn exp_coeff(time_sec: f64, sample_rate: f64, log_ratio: f64) -> f64 {
        let samples = (time_sec * sample_rate).max(1.0);
        (1.0 - (-log_ratio / samples).exp()).clamp(1e-6, 1.0)
    }

    pub fn process_sample(&mut self, inputs: &[f32], params: &[f32], outputs: &mut [f32]) {
        let attack_sec =
            read_param(params, ADSR_PARAM_ATTACK_SEC, 0.01).clamp(MIN_STAGE_SEC, MAX_STAGE_SEC);
        let decay_sec =
            read_param(params, ADSR_PARAM_DECAY_SEC, 0.1).clamp(MIN_STAGE_SEC, MAX_STAGE_SEC);
        let sustain = read_param(params, ADSR_PARAM_SUSTAIN_LEVEL, 0.7).clamp(0.0, 1.0);
        let release_sec =
            read_param(params, ADSR_PARAM_RELEASE_SEC, 0.2).clamp(MIN_STAGE_SEC, MAX_STAGE_SEC);
        let curve = AdsrCurve::from_param(read_param(params, ADSR_PARAM_CURVE, 0.0));
        let hard_retrigger = read_param(params, ADSR_PARAM_RETRIGGER, 0.0) >= 0.5;

        let gate_high = read_input(inputs, ADSR_IN_GATE) >= GATE_THRESHOLD;
        let trigger_high = read_input(inputs, ADSR_IN_TRIGGER) >= GATE_THRESHOLD;

        let gate_rising = gate_high && !self.prev_gate_high;
        let gate_falling = !gate_high && self.prev_gate_high;
        let trigger_rising = trigger_high && !self.prev_trigger_high;

        self.prev_gate_high = gate_high;
        self.prev_trigger_high = trigger_high;
        self.eoc_pulse = false;

        if gate_rising || trigger_rising {
            if hard_retrigger && trigger_rising {
                self.level = 0.0;
            }
            self.stage = AdsrStage::Attack;
        } else if gate_falling
            && matches!(
                self.stage,
                AdsrStage::Attack | AdsrStage::Decay | AdsrStage::Sustain
            )
        {
            self.stage = AdsrStage::Release;
        }

        match self.stage {
            AdsrStage::Idle => {
                self.level = 0.0;
            }
            AdsrStage::Attack => {
                match curve {
                    AdsrCurve::Linear => {
                        let step = 1.0 / (attack_sec * self.sample_rate).max(1.0);
                        self.level += step;
                    }
                    AdsrCurve::Exponential => {
                        let ratio = (EXP_ATTACK_OVERSHOOT / (EXP_ATTACK_OVERSHOOT - 1.0)).ln();
                        let coeff = Self::exp_coeff(attack_sec, self.sample_rate, ratio);
                        self.level += (EXP_ATTACK_OVERSHOOT - self.level) * coeff;
                    }
                }
                if self.level >= 1.0 - LEVEL_EPSILON {
                    self.level = 1.0;
                    self.stage = AdsrStage::Decay;
                }
            }
            AdsrStage::Decay => {
                if !gate_high {
                    self.stage = AdsrStage::Release;
                } else {
                    match curve {
                        AdsrCurve::Linear => {
                            let step = (1.0 - sustain).max(LEVEL_EPSILON)
                                / (decay_sec * self.sample_rate).max(1.0);
                            self.level -= step;
                        }
                        AdsrCurve::Exponential => {
                            let target = sustain - EXP_DECAY_UNDERSHOOT;
                            let span =
                                (1.0 - sustain + EXP_DECAY_UNDERSHOOT) / EXP_DECAY_UNDERSHOOT;
                            let coeff = Self::exp_coeff(decay_sec, self.sample_rate, span.ln());
                            self.level += (target - self.level) * coeff;
                        }
                    }
                    if self.level <= sustain + LEVEL_EPSILON {
                        self.level = sustain;
                        self.stage = AdsrStage::Sustain;
                    }
                }
            }
            AdsrStage::Sustain => {
                if !gate_high {
                    self.stage = AdsrStage::Release;
                } else {
                    self.level = sustain;
                }
            }
            AdsrStage::Release => {
                match curve {
                    AdsrCurve::Linear => {
                        let step = 1.0 / (release_sec * self.sample_rate).max(1.0);
                        self.level -= step;
                    }
                    AdsrCurve::Exponential => {
                        let target = -EXP_RELEASE_UNDERSHOOT;
                        let span = (1.0 + EXP_RELEASE_UNDERSHOOT) / EXP_RELEASE_UNDERSHOOT;
                        let coeff = Self::exp_coeff(release_sec, self.sample_rate, span.ln());
                        self.level += (target - self.level) * coeff;
                    }
                }
                if self.level <= LEVEL_EPSILON {
                    self.level = 0.0;
                    self.stage = AdsrStage::Idle;
                    self.eoc_pulse = true;
                }
            }
        }

        self.level = flush_denormal(self.level.clamp(0.0, 1.0));
        write_output(outputs, ADSR_OUT_ENV, self.level);
        if outputs.len() > ADSR_OUT_EOC {
            let eoc_val = if self.eoc_pulse { 1.0 } else { 0.0 };
            write_output(outputs, ADSR_OUT_EOC, eoc_val);
        }
    }
}

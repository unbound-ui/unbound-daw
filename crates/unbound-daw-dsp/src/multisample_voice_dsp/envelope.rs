use core::f64::consts::TAU;

use crate::multisample_voice_dsp::params::{AhdsrParams, sanitize_f64};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AhdsrStage {
    Idle,
    Attack,
    Hold,
    Decay,
    Sustain,
    Release,
}

#[inline]
fn apply_curve(progress: f64, curve: f64) -> f64 {
    let p = progress.clamp(0.0, 1.0);
    if curve.abs() < 1e-4 {
        return p;
    }
    let exp = if curve > 0.0 {
        1.0 + curve * 3.0
    } else {
        1.0 / (1.0 + (-curve) * 3.0)
    };
    p.powf(exp)
}

#[derive(Debug, Clone, Copy)]
pub struct AhdsrEnvelope {
    stage: AhdsrStage,
    level: f64,
    stage_pos: f64,
    release_start_level: f64,
    attack_start_level: f64,
    sample_rate_hz: f64,
}

impl AhdsrEnvelope {
    pub const fn new(sample_rate_hz: f64) -> Self {
        Self {
            stage: AhdsrStage::Idle,
            level: 0.0,
            stage_pos: 0.0,
            release_start_level: 0.0,
            attack_start_level: 0.0,
            sample_rate_hz,
        }
    }

    pub fn set_sample_rate(&mut self, sample_rate_hz: f64) {
        self.sample_rate_hz = sample_rate_hz.max(1.0);
    }

    pub fn reset(&mut self) {
        self.stage = AhdsrStage::Idle;
        self.level = 0.0;
        self.stage_pos = 0.0;
        self.release_start_level = 0.0;
        self.attack_start_level = 0.0;
    }

    pub const fn stage(&self) -> AhdsrStage {
        self.stage
    }

    pub const fn level(&self) -> f64 {
        self.level
    }

    pub const fn is_active(&self) -> bool {
        !matches!(self.stage, AhdsrStage::Idle)
    }

    pub fn trigger(&mut self, params: &AhdsrParams, retrigger_from_current: bool) {
        self.attack_start_level = if retrigger_from_current {
            sanitize_f64(self.level).clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.stage_pos = 0.0;
        if params.attack_ms <= 0.0 {
            self.level = 1.0;
            if params.hold_ms > 0.0 {
                self.stage = AhdsrStage::Hold;
            } else {
                self.stage = AhdsrStage::Decay;
            }
        } else {
            self.level = self.attack_start_level;
            self.stage = AhdsrStage::Attack;
        }
    }

    pub fn release(&mut self, params: &AhdsrParams) {
        if matches!(self.stage, AhdsrStage::Idle | AhdsrStage::Release) {
            return;
        }
        self.release_start_level = sanitize_f64(self.level).clamp(0.0, 1.0);
        self.stage_pos = 0.0;
        if params.release_ms <= 0.0 || self.release_start_level <= 1e-6 {
            self.level = 0.0;
            self.stage = AhdsrStage::Idle;
        } else {
            self.stage = AhdsrStage::Release;
        }
    }

    #[inline]
    pub fn next_sample(&mut self, params: &AhdsrParams) -> f64 {
        let sr = self.sample_rate_hz.max(1.0);
        let sustain = (params.sustain_level as f64).clamp(0.0, 1.0);
        let curve = (params.curve as f64).clamp(-1.0, 1.0);

        match self.stage {
            AhdsrStage::Idle => {
                self.level = 0.0;
                0.0
            }
            AhdsrStage::Attack => {
                let dur_samples = ((params.attack_ms as f64) * 0.001 * sr).max(1.0);
                self.stage_pos += 1.0;
                let progress = (self.stage_pos / dur_samples).clamp(0.0, 1.0);
                let shaped = apply_curve(progress, curve);
                self.level = self.attack_start_level + (1.0 - self.attack_start_level) * shaped;
                if progress >= 1.0 {
                    self.level = 1.0;
                    self.stage_pos = 0.0;
                    self.stage = if params.hold_ms > 0.0 {
                        AhdsrStage::Hold
                    } else if params.decay_ms > 0.0 {
                        AhdsrStage::Decay
                    } else {
                        AhdsrStage::Sustain
                    };
                }
                sanitize_f64(self.level)
            }
            AhdsrStage::Hold => {
                let dur_samples = ((params.hold_ms as f64) * 0.001 * sr).max(1.0);
                self.stage_pos += 1.0;
                self.level = 1.0;
                if self.stage_pos >= dur_samples {
                    self.stage_pos = 0.0;
                    self.stage = if params.decay_ms > 0.0 {
                        AhdsrStage::Decay
                    } else {
                        AhdsrStage::Sustain
                    };
                }
                1.0
            }
            AhdsrStage::Decay => {
                let dur_samples = ((params.decay_ms as f64) * 0.001 * sr).max(1.0);
                self.stage_pos += 1.0;
                let progress = (self.stage_pos / dur_samples).clamp(0.0, 1.0);
                let shaped = apply_curve(progress, curve);
                self.level = 1.0 + (sustain - 1.0) * shaped;
                if progress >= 1.0 {
                    self.level = sustain;
                    self.stage_pos = 0.0;
                    self.stage = AhdsrStage::Sustain;
                }
                sanitize_f64(self.level)
            }
            AhdsrStage::Sustain => {
                self.level = sanitize_f64(sustain);
                self.level
            }
            AhdsrStage::Release => {
                let dur_samples = ((params.release_ms as f64) * 0.001 * sr).max(1.0);
                self.stage_pos += 1.0;
                let progress = (self.stage_pos / dur_samples).clamp(0.0, 1.0);
                let shaped = apply_curve(progress, curve);
                self.level = self.release_start_level * (1.0 - shaped);
                if progress >= 1.0 || self.level <= 1e-6 {
                    self.level = 0.0;
                    self.stage_pos = 0.0;
                    self.stage = AhdsrStage::Idle;
                }
                sanitize_f64(self.level)
            }
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct SineLfo {
    phase: f64,
}

impl SineLfo {
    pub const fn new() -> Self {
        Self { phase: 0.0 }
    }

    pub fn reset(&mut self) {
        self.phase = 0.0;
    }

    #[inline]
    pub fn next_sample(&mut self, rate_hz: f64, sample_rate_hz: f64) -> f64 {
        let value = (self.phase * TAU).sin();
        let safe_rate = if rate_hz.is_finite() {
            rate_hz.clamp(0.0, 100.0)
        } else {
            0.0
        };
        let inc = safe_rate / sample_rate_hz.max(1.0);
        self.phase = (self.phase + inc).rem_euclid(1.0);
        sanitize_f64(value)
    }
}

impl Default for SineLfo {
    fn default() -> Self {
        Self::new()
    }
}

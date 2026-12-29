use std::f64::consts::PI;

use serde::{Deserialize, Serialize};

use crate::fx_delay_mod::common::{
    MAX_SMOOTHING_TAU_MS, MIN_SMOOTHING_TAU_MS, PhaseLfo, sanitize_sample, soft_limit,
    validate_freq_below_nyquist, validate_range, validate_sample_rate, validate_stereo_buffers,
};
use crate::fx_delay_mod::error::DelayModError;
use crate::smoother::{ParamSmoother, flush_denormal};

pub const MIN_PHASER_CENTER_HZ: f64 = 80.0;
pub const MAX_PHASER_CENTER_HZ: f64 = 8_000.0;
pub const MIN_PHASER_RATE_HZ: f64 = 0.05;
pub const MAX_PHASER_RATE_HZ: f64 = 10.0;
pub const MIN_PHASER_DEPTH: f64 = 0.0;
pub const MAX_PHASER_DEPTH: f64 = 1.0;
pub const MIN_PHASER_FEEDBACK: f64 = -0.95;
pub const MAX_PHASER_FEEDBACK: f64 = 0.95;
pub const MIN_PHASER_STEREO_PHASE_DEG: f64 = 0.0;
pub const MAX_PHASER_STEREO_PHASE_DEG: f64 = 180.0;
pub const MAX_PHASER_STAGES: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PhaserStages {
    Four,
    Six,
    Eight,
}

impl PhaserStages {
    pub const fn count(self) -> usize {
        match self {
            Self::Four => 4,
            Self::Six => 6,
            Self::Eight => 8,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct MultiStagePhaserConfig {
    pub stages: PhaserStages,
    pub center_freq_hz: f64,
    pub rate_hz: f64,
    pub depth: f64,
    pub feedback: f64,
    pub stereo_phase_deg: f64,
    pub dry_wet: f64,
    pub smoothing_tau_ms: f64,
}

impl MultiStagePhaserConfig {
    pub fn validate(&self, sample_rate_hz: f64) -> Result<(), DelayModError> {
        validate_sample_rate(sample_rate_hz)?;
        validate_freq_below_nyquist(
            "center_freq_hz",
            self.center_freq_hz,
            MIN_PHASER_CENTER_HZ,
            MAX_PHASER_CENTER_HZ,
            sample_rate_hz,
        )?;
        validate_range(
            "rate_hz",
            self.rate_hz,
            MIN_PHASER_RATE_HZ,
            MAX_PHASER_RATE_HZ,
        )?;
        validate_range("depth", self.depth, MIN_PHASER_DEPTH, MAX_PHASER_DEPTH)?;
        validate_range(
            "feedback",
            self.feedback,
            MIN_PHASER_FEEDBACK,
            MAX_PHASER_FEEDBACK,
        )?;
        validate_range(
            "stereo_phase_deg",
            self.stereo_phase_deg,
            MIN_PHASER_STEREO_PHASE_DEG,
            MAX_PHASER_STEREO_PHASE_DEG,
        )?;
        validate_range("dry_wet", self.dry_wet, 0.0, 1.0)?;
        validate_range(
            "smoothing_tau_ms",
            self.smoothing_tau_ms,
            MIN_SMOOTHING_TAU_MS,
            MAX_SMOOTHING_TAU_MS,
        )?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct FirstOrderAllpass {
    z1: f64,
}

impl FirstOrderAllpass {
    fn reset(&mut self) {
        self.z1 = 0.0;
    }

    #[inline]
    fn process(&mut self, input: f64, coeff: f64) -> f64 {
        let y = flush_denormal(coeff * input + self.z1);
        self.z1 = flush_denormal(input - coeff * y);
        y
    }
}

#[inline]
fn allpass_coeff(freq_hz: f64, sample_rate_hz: f64) -> f64 {
    let clamped_hz = freq_hz.clamp(20.0, 0.45 * sample_rate_hz);
    let t = (PI * clamped_hz / sample_rate_hz).tan();
    ((t - 1.0) / (t + 1.0)).clamp(-0.9999, 0.9999)
}

#[derive(Debug, Clone)]
pub struct MultiStagePhaser {
    sample_rate_hz: f64,
    config: MultiStagePhaserConfig,
    stages_l: [FirstOrderAllpass; MAX_PHASER_STAGES],
    stages_r: [FirstOrderAllpass; MAX_PHASER_STAGES],
    lfo: PhaseLfo,
    center_freq_smoother: ParamSmoother,
    rate_smoother: ParamSmoother,
    depth_smoother: ParamSmoother,
    feedback_smoother: ParamSmoother,
    stereo_phase_smoother: ParamSmoother,
    dry_wet_smoother: ParamSmoother,
    fb_l: f64,
    fb_r: f64,
}

impl MultiStagePhaser {
    pub fn new(config: MultiStagePhaserConfig, sample_rate_hz: f64) -> Result<Self, DelayModError> {
        config.validate(sample_rate_hz)?;
        let tau = config.smoothing_tau_ms;
        Ok(Self {
            sample_rate_hz,
            config,
            stages_l: [FirstOrderAllpass::default(); MAX_PHASER_STAGES],
            stages_r: [FirstOrderAllpass::default(); MAX_PHASER_STAGES],
            lfo: PhaseLfo::new(0.0),
            center_freq_smoother: ParamSmoother::new(config.center_freq_hz, tau, sample_rate_hz),
            rate_smoother: ParamSmoother::new(config.rate_hz, tau, sample_rate_hz),
            depth_smoother: ParamSmoother::new(config.depth, tau, sample_rate_hz),
            feedback_smoother: ParamSmoother::new(config.feedback, tau, sample_rate_hz),
            stereo_phase_smoother: ParamSmoother::new(
                config.stereo_phase_deg / 360.0,
                tau,
                sample_rate_hz,
            ),
            dry_wet_smoother: ParamSmoother::new(config.dry_wet, tau, sample_rate_hz),
            fb_l: 0.0,
            fb_r: 0.0,
        })
    }

    pub const fn config(&self) -> MultiStagePhaserConfig {
        self.config
    }

    pub fn reset(&mut self) {
        for stage in &mut self.stages_l {
            stage.reset();
        }
        for stage in &mut self.stages_r {
            stage.reset();
        }
        self.lfo.reset();
        self.center_freq_smoother.reset(self.config.center_freq_hz);
        self.rate_smoother.reset(self.config.rate_hz);
        self.depth_smoother.reset(self.config.depth);
        self.feedback_smoother.reset(self.config.feedback);
        self.stereo_phase_smoother
            .reset(self.config.stereo_phase_deg / 360.0);
        self.dry_wet_smoother.reset(self.config.dry_wet);
        self.fb_l = 0.0;
        self.fb_r = 0.0;
    }

    pub fn set_stages(&mut self, stages: PhaserStages) {
        self.config.stages = stages;
    }

    pub fn set_center_freq_hz(&mut self, center_freq_hz: f64) -> Result<(), DelayModError> {
        validate_freq_below_nyquist(
            "center_freq_hz",
            center_freq_hz,
            MIN_PHASER_CENTER_HZ,
            MAX_PHASER_CENTER_HZ,
            self.sample_rate_hz,
        )?;
        self.config.center_freq_hz = center_freq_hz;
        self.center_freq_smoother.set_target(center_freq_hz);
        Ok(())
    }

    pub fn set_rate_hz(&mut self, rate_hz: f64) -> Result<(), DelayModError> {
        validate_range("rate_hz", rate_hz, MIN_PHASER_RATE_HZ, MAX_PHASER_RATE_HZ)?;
        self.config.rate_hz = rate_hz;
        self.rate_smoother.set_target(rate_hz);
        Ok(())
    }

    pub fn set_depth(&mut self, depth: f64) -> Result<(), DelayModError> {
        validate_range("depth", depth, MIN_PHASER_DEPTH, MAX_PHASER_DEPTH)?;
        self.config.depth = depth;
        self.depth_smoother.set_target(depth);
        Ok(())
    }

    pub fn set_feedback(&mut self, feedback: f64) -> Result<(), DelayModError> {
        validate_range(
            "feedback",
            feedback,
            MIN_PHASER_FEEDBACK,
            MAX_PHASER_FEEDBACK,
        )?;
        self.config.feedback = feedback;
        self.feedback_smoother.set_target(feedback);
        Ok(())
    }

    pub fn set_stereo_phase_deg(&mut self, stereo_phase_deg: f64) -> Result<(), DelayModError> {
        validate_range(
            "stereo_phase_deg",
            stereo_phase_deg,
            MIN_PHASER_STEREO_PHASE_DEG,
            MAX_PHASER_STEREO_PHASE_DEG,
        )?;
        self.config.stereo_phase_deg = stereo_phase_deg;
        self.stereo_phase_smoother
            .set_target(stereo_phase_deg / 360.0);
        Ok(())
    }

    pub fn set_dry_wet(&mut self, dry_wet: f64) -> Result<(), DelayModError> {
        validate_range("dry_wet", dry_wet, 0.0, 1.0)?;
        self.config.dry_wet = dry_wet;
        self.dry_wet_smoother.set_target(dry_wet);
        Ok(())
    }

    #[inline]
    pub fn process_sample(&mut self, in_l: f64, in_r: f64) -> (f64, f64) {
        let dry_l = sanitize_sample(in_l);
        let dry_r = sanitize_sample(in_r);

        let center_hz = self.center_freq_smoother.next();
        let rate_hz = self.rate_smoother.next();
        let depth = self.depth_smoother.next();
        let feedback = self.feedback_smoother.next();
        let stereo_phase_cycles = self.stereo_phase_smoother.next();
        let dry_wet = self.dry_wet_smoother.next();

        let base_phase = self.lfo.advance(rate_hz, self.sample_rate_hz);
        let lfo_l = PhaseLfo::sine_at(base_phase);
        let lfo_r = PhaseLfo::sine_at(base_phase + stereo_phase_cycles);

        let sweep_octaves = 2.0 * depth;
        let freq_l = center_hz * (2.0_f64).powf(lfo_l * sweep_octaves);
        let freq_r = center_hz * (2.0_f64).powf(lfo_r * sweep_octaves);

        let active_stages = self.config.stages.count();
        let mut sig_l = soft_limit(dry_l + self.fb_l * feedback);
        let mut sig_r = soft_limit(dry_r + self.fb_r * feedback);

        let coeff_l = allpass_coeff(freq_l, self.sample_rate_hz);
        let coeff_r = allpass_coeff(freq_r, self.sample_rate_hz);

        for stage in &mut self.stages_l[..active_stages] {
            sig_l = stage.process(sig_l, coeff_l);
        }
        for stage in &mut self.stages_r[..active_stages] {
            sig_r = stage.process(sig_r, coeff_r);
        }

        self.fb_l = flush_denormal(sig_l);
        self.fb_r = flush_denormal(sig_r);

        let out_l = flush_denormal(dry_l * (1.0 - 0.5 * dry_wet) + sig_l * (0.5 * dry_wet));
        let out_r = flush_denormal(dry_r * (1.0 - 0.5 * dry_wet) + sig_r * (0.5 * dry_wet));
        (out_l, out_r)
    }

    pub fn process_block(
        &mut self,
        in_l: &[f64],
        in_r: &[f64],
        out_l: &mut [f64],
        out_r: &mut [f64],
    ) -> Result<(), DelayModError> {
        validate_stereo_buffers(in_l, in_r, out_l, out_r)?;
        for i in 0..in_l.len() {
            let (l, r) = self.process_sample(in_l[i], in_r[i]);
            out_l[i] = l;
            out_r[i] = r;
        }
        Ok(())
    }

    pub fn process_block_f32(
        &mut self,
        in_l: &[f32],
        in_r: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) -> Result<(), DelayModError> {
        validate_stereo_buffers(in_l, in_r, out_l, out_r)?;
        for i in 0..in_l.len() {
            let (l, r) = self.process_sample(f64::from(in_l[i]), f64::from(in_r[i]));
            out_l[i] = l as f32;
            out_r[i] = r as f32;
        }
        Ok(())
    }
}

use serde::{Deserialize, Serialize};

use crate::fx_delay_mod::common::{
    FractionalDelayLine, MAX_SMOOTHING_TAU_MS, MIN_SMOOTHING_TAU_MS, OnePoleHighPass, PhaseLfo,
    sanitize_sample, soft_limit, validate_freq_below_nyquist, validate_range, validate_sample_rate,
    validate_stereo_buffers,
};
use crate::fx_delay_mod::error::DelayModError;
use crate::smoother::{ParamSmoother, flush_denormal};

pub const MIN_CHORUS_RATE_HZ: f64 = 0.05;
pub const MAX_CHORUS_RATE_HZ: f64 = 8.0;
pub const MIN_CHORUS_DEPTH_MS: f64 = 0.0;
pub const MAX_CHORUS_DEPTH_MS: f64 = 12.0;
pub const MIN_CHORUS_BASE_DELAY_MS: f64 = 3.0;
pub const MAX_CHORUS_BASE_DELAY_MS: f64 = 30.0;
pub const MIN_CHORUS_FEEDBACK: f64 = -0.85;
pub const MAX_CHORUS_FEEDBACK: f64 = 0.85;
pub const MIN_CHORUS_HPF_HZ: f64 = 20.0;
pub const MAX_CHORUS_HPF_HZ: f64 = 1_000.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChorusVoiceCount {
    Two,
    Three,
    Four,
}

impl ChorusVoiceCount {
    pub const fn count(self) -> usize {
        match self {
            Self::Two => 2,
            Self::Three => 3,
            Self::Four => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct StereoChorusConfig {
    pub voices: ChorusVoiceCount,
    pub rate_hz: f64,
    pub depth_ms: f64,
    pub base_delay_ms: f64,
    pub stereo_spread: f64,
    pub feedback: f64,
    pub high_pass_hz: f64,
    pub dry_wet: f64,
    pub smoothing_tau_ms: f64,
}

impl StereoChorusConfig {
    pub fn validate(&self, sample_rate_hz: f64) -> Result<(), DelayModError> {
        validate_sample_rate(sample_rate_hz)?;
        validate_range(
            "rate_hz",
            self.rate_hz,
            MIN_CHORUS_RATE_HZ,
            MAX_CHORUS_RATE_HZ,
        )?;
        validate_range(
            "depth_ms",
            self.depth_ms,
            MIN_CHORUS_DEPTH_MS,
            MAX_CHORUS_DEPTH_MS,
        )?;
        validate_range(
            "base_delay_ms",
            self.base_delay_ms,
            MIN_CHORUS_BASE_DELAY_MS,
            MAX_CHORUS_BASE_DELAY_MS,
        )?;
        validate_range("stereo_spread", self.stereo_spread, 0.0, 1.0)?;
        validate_range(
            "feedback",
            self.feedback,
            MIN_CHORUS_FEEDBACK,
            MAX_CHORUS_FEEDBACK,
        )?;
        validate_freq_below_nyquist(
            "high_pass_hz",
            self.high_pass_hz,
            MIN_CHORUS_HPF_HZ,
            MAX_CHORUS_HPF_HZ,
            sample_rate_hz,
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

#[derive(Debug, Clone)]
pub struct StereoChorusEnsemble {
    sample_rate_hz: f64,
    config: StereoChorusConfig,
    delay_l: FractionalDelayLine,
    delay_r: FractionalDelayLine,
    hpf_l: OnePoleHighPass,
    hpf_r: OnePoleHighPass,
    lfo: PhaseLfo,
    rate_smoother: ParamSmoother,
    depth_smoother: ParamSmoother,
    base_delay_smoother: ParamSmoother,
    spread_smoother: ParamSmoother,
    feedback_smoother: ParamSmoother,
    dry_wet_smoother: ParamSmoother,
    fb_l: f64,
    fb_r: f64,
}

impl StereoChorusEnsemble {
    pub fn new(config: StereoChorusConfig, sample_rate_hz: f64) -> Result<Self, DelayModError> {
        config.validate(sample_rate_hz)?;
        let max_ms = MAX_CHORUS_BASE_DELAY_MS + MAX_CHORUS_DEPTH_MS + 4.0;
        let max_samples = ((max_ms * 0.001 * sample_rate_hz).ceil() as usize).max(16);
        let tau = config.smoothing_tau_ms;

        Ok(Self {
            sample_rate_hz,
            config,
            delay_l: FractionalDelayLine::new(max_samples),
            delay_r: FractionalDelayLine::new(max_samples),
            hpf_l: OnePoleHighPass::new(config.high_pass_hz, sample_rate_hz),
            hpf_r: OnePoleHighPass::new(config.high_pass_hz, sample_rate_hz),
            lfo: PhaseLfo::new(0.0),
            rate_smoother: ParamSmoother::new(config.rate_hz, tau, sample_rate_hz),
            depth_smoother: ParamSmoother::new(config.depth_ms, tau, sample_rate_hz),
            base_delay_smoother: ParamSmoother::new(config.base_delay_ms, tau, sample_rate_hz),
            spread_smoother: ParamSmoother::new(config.stereo_spread, tau, sample_rate_hz),
            feedback_smoother: ParamSmoother::new(config.feedback, tau, sample_rate_hz),
            dry_wet_smoother: ParamSmoother::new(config.dry_wet, tau, sample_rate_hz),
            fb_l: 0.0,
            fb_r: 0.0,
        })
    }

    pub const fn config(&self) -> StereoChorusConfig {
        self.config
    }

    pub fn reset(&mut self) {
        self.delay_l.reset();
        self.delay_r.reset();
        self.hpf_l.reset();
        self.hpf_r.reset();
        self.lfo.reset();
        self.rate_smoother.reset(self.config.rate_hz);
        self.depth_smoother.reset(self.config.depth_ms);
        self.base_delay_smoother.reset(self.config.base_delay_ms);
        self.spread_smoother.reset(self.config.stereo_spread);
        self.feedback_smoother.reset(self.config.feedback);
        self.dry_wet_smoother.reset(self.config.dry_wet);
        self.fb_l = 0.0;
        self.fb_r = 0.0;
    }

    pub fn set_voices(&mut self, voices: ChorusVoiceCount) {
        self.config.voices = voices;
    }

    pub fn set_rate_hz(&mut self, rate_hz: f64) -> Result<(), DelayModError> {
        validate_range("rate_hz", rate_hz, MIN_CHORUS_RATE_HZ, MAX_CHORUS_RATE_HZ)?;
        self.config.rate_hz = rate_hz;
        self.rate_smoother.set_target(rate_hz);
        Ok(())
    }

    pub fn set_depth_ms(&mut self, depth_ms: f64) -> Result<(), DelayModError> {
        validate_range(
            "depth_ms",
            depth_ms,
            MIN_CHORUS_DEPTH_MS,
            MAX_CHORUS_DEPTH_MS,
        )?;
        self.config.depth_ms = depth_ms;
        self.depth_smoother.set_target(depth_ms);
        Ok(())
    }

    pub fn set_base_delay_ms(&mut self, base_delay_ms: f64) -> Result<(), DelayModError> {
        validate_range(
            "base_delay_ms",
            base_delay_ms,
            MIN_CHORUS_BASE_DELAY_MS,
            MAX_CHORUS_BASE_DELAY_MS,
        )?;
        self.config.base_delay_ms = base_delay_ms;
        self.base_delay_smoother.set_target(base_delay_ms);
        Ok(())
    }

    pub fn set_stereo_spread(&mut self, stereo_spread: f64) -> Result<(), DelayModError> {
        validate_range("stereo_spread", stereo_spread, 0.0, 1.0)?;
        self.config.stereo_spread = stereo_spread;
        self.spread_smoother.set_target(stereo_spread);
        Ok(())
    }

    pub fn set_feedback(&mut self, feedback: f64) -> Result<(), DelayModError> {
        validate_range(
            "feedback",
            feedback,
            MIN_CHORUS_FEEDBACK,
            MAX_CHORUS_FEEDBACK,
        )?;
        self.config.feedback = feedback;
        self.feedback_smoother.set_target(feedback);
        Ok(())
    }

    pub fn set_high_pass_hz(&mut self, high_pass_hz: f64) -> Result<(), DelayModError> {
        validate_freq_below_nyquist(
            "high_pass_hz",
            high_pass_hz,
            MIN_CHORUS_HPF_HZ,
            MAX_CHORUS_HPF_HZ,
            self.sample_rate_hz,
        )?;
        self.config.high_pass_hz = high_pass_hz;
        self.hpf_l.set_cutoff(high_pass_hz, self.sample_rate_hz);
        self.hpf_r.set_cutoff(high_pass_hz, self.sample_rate_hz);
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

        let rate = self.rate_smoother.next();
        let depth_ms = self.depth_smoother.next();
        let base_ms = self.base_delay_smoother.next();
        let spread = self.spread_smoother.next();
        let feedback = self.feedback_smoother.next();
        let dry_wet = self.dry_wet_smoother.next();

        let base_phase = self.lfo.advance(rate, self.sample_rate_hz);
        let voice_count = self.config.voices.count();
        let inv_voices = 1.0 / (voice_count as f64);

        let write_l = soft_limit(dry_l + self.fb_l * feedback);
        let write_r = soft_limit(dry_r + self.fb_r * feedback);
        self.delay_l.write(write_l);
        self.delay_r.write(write_r);

        let mut acc_l = 0.0;
        let mut acc_r = 0.0;
        let mut weight_l = 0.0;
        let mut weight_r = 0.0;

        for v in 0..voice_count {
            let phase_offset = (v as f64) * inv_voices;
            let lfo_l = PhaseLfo::sine_at(base_phase + phase_offset);
            let lfo_r = PhaseLfo::sine_at(base_phase + phase_offset + 0.25 * spread);

            let tap_delay_l =
                ((base_ms + depth_ms * (0.5 + 0.5 * lfo_l)).max(0.5) * 0.001) * self.sample_rate_hz;
            let tap_delay_r =
                ((base_ms + depth_ms * (0.5 + 0.5 * lfo_r)).max(0.5) * 0.001) * self.sample_rate_hz;

            let sample_l = self.delay_l.read_hermite(tap_delay_l);
            let sample_r = self.delay_r.read_hermite(tap_delay_r);

            let pan = if voice_count == 1 {
                0.0
            } else {
                let norm = (v as f64) / ((voice_count - 1) as f64);
                (norm * 2.0 - 1.0) * spread
            };
            let gain_l = 0.5 * (1.0 - pan) + 0.5 * (1.0 - spread);
            let gain_r = 0.5 * (1.0 + pan) + 0.5 * (1.0 - spread);

            acc_l += sample_l * gain_l;
            acc_r += sample_r * gain_r;
            weight_l += gain_l;
            weight_r += gain_r;
        }

        let raw_wet_l = if weight_l > 1e-6 {
            acc_l / weight_l
        } else {
            acc_l * inv_voices
        };
        let raw_wet_r = if weight_r > 1e-6 {
            acc_r / weight_r
        } else {
            acc_r * inv_voices
        };

        let wet_l = self.hpf_l.process(raw_wet_l);
        let wet_r = self.hpf_r.process(raw_wet_r);

        self.fb_l = flush_denormal(wet_l);
        self.fb_r = flush_denormal(wet_r);

        let dry_gain = 1.0 - dry_wet;
        let out_l = flush_denormal(dry_l * dry_gain + wet_l * dry_wet);
        let out_r = flush_denormal(dry_r * dry_gain + wet_r * dry_wet);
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

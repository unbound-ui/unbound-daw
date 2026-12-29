use serde::{Deserialize, Serialize};

use crate::fx_delay_mod::common::{
    FractionalDelayLine, MAX_SMOOTHING_TAU_MS, MIN_SMOOTHING_TAU_MS, PhaseLfo, sanitize_sample,
    soft_limit, validate_range, validate_sample_rate, validate_stereo_buffers,
};
use crate::fx_delay_mod::error::DelayModError;
use crate::smoother::{ParamSmoother, flush_denormal};

pub const MIN_FLANGER_RATE_HZ: f64 = 0.05;
pub const MAX_FLANGER_RATE_HZ: f64 = 10.0;
pub const MIN_FLANGER_DEPTH_MS: f64 = 0.0;
pub const MAX_FLANGER_DEPTH_MS: f64 = 10.0;
pub const MIN_FLANGER_MANUAL_MS: f64 = 0.2;
pub const MAX_FLANGER_MANUAL_MS: f64 = 15.0;
pub const MIN_FLANGER_FEEDBACK: f64 = 0.0;
pub const MAX_FLANGER_FEEDBACK: f64 = 0.95;
pub const MIN_FLANGER_STEREO_PHASE_DEG: f64 = 0.0;
pub const MAX_FLANGER_STEREO_PHASE_DEG: f64 = 180.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FlangerMode {
    Classic,
    ThroughZero,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FeedbackPolarity {
    Positive,
    Negative,
}

impl FeedbackPolarity {
    pub const fn sign(self) -> f64 {
        match self {
            Self::Positive => 1.0,
            Self::Negative => -1.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct StereoFlangerConfig {
    pub mode: FlangerMode,
    pub polarity: FeedbackPolarity,
    pub rate_hz: f64,
    pub depth_ms: f64,
    pub manual_delay_ms: f64,
    pub feedback: f64,
    pub stereo_phase_deg: f64,
    pub dry_wet: f64,
    pub smoothing_tau_ms: f64,
}

impl StereoFlangerConfig {
    pub fn validate(&self, sample_rate_hz: f64) -> Result<(), DelayModError> {
        validate_sample_rate(sample_rate_hz)?;
        validate_range(
            "rate_hz",
            self.rate_hz,
            MIN_FLANGER_RATE_HZ,
            MAX_FLANGER_RATE_HZ,
        )?;
        validate_range(
            "depth_ms",
            self.depth_ms,
            MIN_FLANGER_DEPTH_MS,
            MAX_FLANGER_DEPTH_MS,
        )?;
        validate_range(
            "manual_delay_ms",
            self.manual_delay_ms,
            MIN_FLANGER_MANUAL_MS,
            MAX_FLANGER_MANUAL_MS,
        )?;
        validate_range(
            "feedback",
            self.feedback,
            MIN_FLANGER_FEEDBACK,
            MAX_FLANGER_FEEDBACK,
        )?;
        validate_range(
            "stereo_phase_deg",
            self.stereo_phase_deg,
            MIN_FLANGER_STEREO_PHASE_DEG,
            MAX_FLANGER_STEREO_PHASE_DEG,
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
pub struct StereoFlanger {
    sample_rate_hz: f64,
    config: StereoFlangerConfig,
    wet_delay_l: FractionalDelayLine,
    wet_delay_r: FractionalDelayLine,
    dry_ref_delay_l: FractionalDelayLine,
    dry_ref_delay_r: FractionalDelayLine,
    lfo: PhaseLfo,
    rate_smoother: ParamSmoother,
    depth_smoother: ParamSmoother,
    manual_smoother: ParamSmoother,
    signed_feedback_smoother: ParamSmoother,
    stereo_phase_smoother: ParamSmoother,
    dry_wet_smoother: ParamSmoother,
    through_zero_smoother: ParamSmoother,
    fb_l: f64,
    fb_r: f64,
}

impl StereoFlanger {
    pub fn new(config: StereoFlangerConfig, sample_rate_hz: f64) -> Result<Self, DelayModError> {
        config.validate(sample_rate_hz)?;
        let max_ms = MAX_FLANGER_MANUAL_MS + MAX_FLANGER_DEPTH_MS * 2.0 + 4.0;
        let max_samples = ((max_ms * 0.001 * sample_rate_hz).ceil() as usize).max(16);
        let tau = config.smoothing_tau_ms;
        let tz_init = match config.mode {
            FlangerMode::Classic => 0.0,
            FlangerMode::ThroughZero => 1.0,
        };
        let signed_fb = config.feedback * config.polarity.sign();

        Ok(Self {
            sample_rate_hz,
            config,
            wet_delay_l: FractionalDelayLine::new(max_samples),
            wet_delay_r: FractionalDelayLine::new(max_samples),
            dry_ref_delay_l: FractionalDelayLine::new(max_samples),
            dry_ref_delay_r: FractionalDelayLine::new(max_samples),
            lfo: PhaseLfo::new(0.0),
            rate_smoother: ParamSmoother::new(config.rate_hz, tau, sample_rate_hz),
            depth_smoother: ParamSmoother::new(config.depth_ms, tau, sample_rate_hz),
            manual_smoother: ParamSmoother::new(config.manual_delay_ms, tau, sample_rate_hz),
            signed_feedback_smoother: ParamSmoother::new(signed_fb, tau, sample_rate_hz),
            stereo_phase_smoother: ParamSmoother::new(
                config.stereo_phase_deg / 360.0,
                tau,
                sample_rate_hz,
            ),
            dry_wet_smoother: ParamSmoother::new(config.dry_wet, tau, sample_rate_hz),
            through_zero_smoother: ParamSmoother::new(tz_init, tau, sample_rate_hz),
            fb_l: 0.0,
            fb_r: 0.0,
        })
    }

    pub const fn config(&self) -> StereoFlangerConfig {
        self.config
    }

    pub fn reset(&mut self) {
        self.wet_delay_l.reset();
        self.wet_delay_r.reset();
        self.dry_ref_delay_l.reset();
        self.dry_ref_delay_r.reset();
        self.lfo.reset();
        self.rate_smoother.reset(self.config.rate_hz);
        self.depth_smoother.reset(self.config.depth_ms);
        self.manual_smoother.reset(self.config.manual_delay_ms);
        self.signed_feedback_smoother
            .reset(self.config.feedback * self.config.polarity.sign());
        self.stereo_phase_smoother
            .reset(self.config.stereo_phase_deg / 360.0);
        self.dry_wet_smoother.reset(self.config.dry_wet);
        let tz = match self.config.mode {
            FlangerMode::Classic => 0.0,
            FlangerMode::ThroughZero => 1.0,
        };
        self.through_zero_smoother.reset(tz);
        self.fb_l = 0.0;
        self.fb_r = 0.0;
    }

    pub fn set_mode(&mut self, mode: FlangerMode) {
        self.config.mode = mode;
        let target = match mode {
            FlangerMode::Classic => 0.0,
            FlangerMode::ThroughZero => 1.0,
        };
        self.through_zero_smoother.set_target(target);
    }

    pub fn set_polarity(&mut self, polarity: FeedbackPolarity) {
        self.config.polarity = polarity;
        self.signed_feedback_smoother
            .set_target(self.config.feedback * polarity.sign());
    }

    pub fn set_rate_hz(&mut self, rate_hz: f64) -> Result<(), DelayModError> {
        validate_range("rate_hz", rate_hz, MIN_FLANGER_RATE_HZ, MAX_FLANGER_RATE_HZ)?;
        self.config.rate_hz = rate_hz;
        self.rate_smoother.set_target(rate_hz);
        Ok(())
    }

    pub fn set_depth_ms(&mut self, depth_ms: f64) -> Result<(), DelayModError> {
        validate_range(
            "depth_ms",
            depth_ms,
            MIN_FLANGER_DEPTH_MS,
            MAX_FLANGER_DEPTH_MS,
        )?;
        self.config.depth_ms = depth_ms;
        self.depth_smoother.set_target(depth_ms);
        Ok(())
    }

    pub fn set_manual_delay_ms(&mut self, manual_delay_ms: f64) -> Result<(), DelayModError> {
        validate_range(
            "manual_delay_ms",
            manual_delay_ms,
            MIN_FLANGER_MANUAL_MS,
            MAX_FLANGER_MANUAL_MS,
        )?;
        self.config.manual_delay_ms = manual_delay_ms;
        self.manual_smoother.set_target(manual_delay_ms);
        Ok(())
    }

    pub fn set_feedback(&mut self, feedback: f64) -> Result<(), DelayModError> {
        validate_range(
            "feedback",
            feedback,
            MIN_FLANGER_FEEDBACK,
            MAX_FLANGER_FEEDBACK,
        )?;
        self.config.feedback = feedback;
        self.signed_feedback_smoother
            .set_target(feedback * self.config.polarity.sign());
        Ok(())
    }

    pub fn set_stereo_phase_deg(&mut self, stereo_phase_deg: f64) -> Result<(), DelayModError> {
        validate_range(
            "stereo_phase_deg",
            stereo_phase_deg,
            MIN_FLANGER_STEREO_PHASE_DEG,
            MAX_FLANGER_STEREO_PHASE_DEG,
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

        let rate = self.rate_smoother.next();
        let depth_ms = self.depth_smoother.next();
        let manual_ms = self.manual_smoother.next();
        let signed_fb = self.signed_feedback_smoother.next();
        let stereo_phase_cycles = self.stereo_phase_smoother.next();
        let dry_wet = self.dry_wet_smoother.next();
        let tz_mix = self.through_zero_smoother.next();

        let base_phase = self.lfo.advance(rate, self.sample_rate_hz);
        let lfo_l = PhaseLfo::triangle_at(base_phase);
        let lfo_r = PhaseLfo::triangle_at(base_phase + stereo_phase_cycles);

        let tz_center_ms = manual_ms.max(depth_ms + 0.5);
        let classic_delay_l_ms = manual_ms + depth_ms * (0.5 + 0.5 * lfo_l);
        let classic_delay_r_ms = manual_ms + depth_ms * (0.5 + 0.5 * lfo_r);
        let tz_delay_l_ms = (tz_center_ms + depth_ms * lfo_l).max(0.2);
        let tz_delay_r_ms = (tz_center_ms + depth_ms * lfo_r).max(0.2);

        let wet_delay_l_ms = classic_delay_l_ms * (1.0 - tz_mix) + tz_delay_l_ms * tz_mix;
        let wet_delay_r_ms = classic_delay_r_ms * (1.0 - tz_mix) + tz_delay_r_ms * tz_mix;

        let wet_delay_l_samples = (wet_delay_l_ms * 0.001 * self.sample_rate_hz).max(1.0);
        let wet_delay_r_samples = (wet_delay_r_ms * 0.001 * self.sample_rate_hz).max(1.0);
        let ref_delay_samples = (tz_center_ms * 0.001 * self.sample_rate_hz).max(1.0);

        let write_l = soft_limit(dry_l + self.fb_l * signed_fb);
        let write_r = soft_limit(dry_r + self.fb_r * signed_fb);
        self.wet_delay_l.write(write_l);
        self.wet_delay_r.write(write_r);
        self.dry_ref_delay_l.write(dry_l);
        self.dry_ref_delay_r.write(dry_r);

        let wet_l = self.wet_delay_l.read_hermite(wet_delay_l_samples);
        let wet_r = self.wet_delay_r.read_hermite(wet_delay_r_samples);
        let delayed_dry_l = self.dry_ref_delay_l.read_hermite(ref_delay_samples);
        let delayed_dry_r = self.dry_ref_delay_r.read_hermite(ref_delay_samples);

        self.fb_l = flush_denormal(wet_l);
        self.fb_r = flush_denormal(wet_r);

        let aligned_dry_l = dry_l * (1.0 - tz_mix) + delayed_dry_l * tz_mix;
        let aligned_dry_r = dry_r * (1.0 - tz_mix) + delayed_dry_r * tz_mix;

        let wet_polarity = if tz_mix > 0.5 && signed_fb < 0.0 {
            -1.0
        } else {
            1.0
        };
        let dry_gain = 1.0 - dry_wet;
        let out_l = flush_denormal(aligned_dry_l * dry_gain + wet_l * wet_polarity * dry_wet);
        let out_r = flush_denormal(aligned_dry_r * dry_gain + wet_r * wet_polarity * dry_wet);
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

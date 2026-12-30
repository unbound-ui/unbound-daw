use serde::{Deserialize, Serialize};

use super::crossfeed::{BauerMeierCrossfeed, CrossfeedConfig, CrossfeedPreset};
use super::speaker_sim::{MonitorSimMode, SpeakerSimConfig, SpeakerSimulator};
use super::{HeadphoneCrossfeedError, clamp_safe_output, sanitize_f32, validate_sample_rate};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, Default)]
pub struct HeadphoneSuiteConfig {
    pub crossfeed: CrossfeedConfig,
    pub speaker_sim: SpeakerSimConfig,
}

impl HeadphoneSuiteConfig {
    pub fn sanitized(self) -> Self {
        Self {
            crossfeed: self.crossfeed.sanitized(),
            speaker_sim: self.speaker_sim.sanitized(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct HeadphoneSuiteTelemetry {
    pub peak_left: f32,
    pub peak_right: f32,
    pub correlation: f32,
    pub safety_clamped_samples: u64,
}

#[derive(Debug, Clone)]
pub struct HeadphoneCrossfeedProcessor {
    sample_rate_hz: f64,
    config: HeadphoneSuiteConfig,
    crossfeed: BauerMeierCrossfeed,
    speaker_sim: SpeakerSimulator,
    telemetry: HeadphoneSuiteTelemetry,
}

impl HeadphoneCrossfeedProcessor {
    pub fn new(
        sample_rate_hz: f64,
        config: HeadphoneSuiteConfig,
    ) -> Result<Self, HeadphoneCrossfeedError> {
        let sr = validate_sample_rate(sample_rate_hz)?;
        let cfg = config.sanitized();
        let crossfeed = BauerMeierCrossfeed::new(sr, cfg.crossfeed)?;
        let speaker_sim = SpeakerSimulator::new(sr, cfg.speaker_sim)?;
        Ok(Self {
            sample_rate_hz: sr,
            config: cfg,
            crossfeed,
            speaker_sim,
            telemetry: HeadphoneSuiteTelemetry::default(),
        })
    }

    pub const fn sample_rate_hz(&self) -> f64 {
        self.sample_rate_hz
    }

    pub const fn config(&self) -> HeadphoneSuiteConfig {
        self.config
    }

    pub const fn telemetry(&self) -> HeadphoneSuiteTelemetry {
        self.telemetry
    }

    pub fn set_config(&mut self, config: HeadphoneSuiteConfig) {
        let cfg = config.sanitized();
        self.config = cfg;
        self.crossfeed.set_config(cfg.crossfeed);
        self.speaker_sim.set_config(cfg.speaker_sim);
    }

    pub fn set_crossfeed_preset(&mut self, preset: CrossfeedPreset) {
        self.config.crossfeed = CrossfeedConfig::from_preset(preset);
        self.crossfeed.set_config(self.config.crossfeed);
    }

    pub fn set_monitor_mode(&mut self, mode: MonitorSimMode) {
        self.config.speaker_sim.mode = mode;
        self.speaker_sim.set_mode(mode);
    }

    pub fn reset(&mut self) {
        self.crossfeed.reset();
        self.speaker_sim.reset();
        self.telemetry = HeadphoneSuiteTelemetry::default();
    }

    #[inline]
    pub fn process_sample(&mut self, left: f32, right: f32) -> (f32, f32) {
        let (cf_l, cf_r) = self.crossfeed.process_sample(left, right);
        let (sim_l, sim_r) = self.speaker_sim.process_sample(cf_l, cf_r);

        let safe_l = clamp_safe_output(sim_l);
        let safe_r = clamp_safe_output(sim_r);
        if (safe_l - sanitize_f32(sim_l)).abs() > 0.0 || (safe_r - sanitize_f32(sim_r)).abs() > 0.0
        {
            self.telemetry.safety_clamped_samples =
                self.telemetry.safety_clamped_samples.saturating_add(1);
        }
        (safe_l, safe_r)
    }

    pub fn process_block(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), HeadphoneCrossfeedError> {
        if left.len() != right.len() {
            return Err(HeadphoneCrossfeedError::StereoLengthMismatch {
                left: left.len(),
                right: right.len(),
            });
        }
        let mut peak_l: f32 = 0.0;
        let mut peak_r: f32 = 0.0;
        let mut sum_lr: f64 = 0.0;
        let mut sum_ll: f64 = 0.0;
        let mut sum_rr: f64 = 0.0;

        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (out_l, out_r) = self.process_sample(*l, *r);
            *l = out_l;
            *r = out_r;
            peak_l = peak_l.max(out_l.abs());
            peak_r = peak_r.max(out_r.abs());
            let fl = f64::from(out_l);
            let fr = f64::from(out_r);
            sum_lr += fl * fr;
            sum_ll += fl * fl;
            sum_rr += fr * fr;
        }

        let denom = (sum_ll * sum_rr).sqrt();
        let correlation = if denom > 1e-18 {
            (sum_lr / denom).clamp(-1.0, 1.0) as f32
        } else {
            0.0
        };
        self.telemetry.peak_left = peak_l;
        self.telemetry.peak_right = peak_r;
        self.telemetry.correlation = correlation;
        Ok(())
    }

    pub fn process_interleaved(
        &mut self,
        interleaved: &mut [f32],
    ) -> Result<(), HeadphoneCrossfeedError> {
        if !interleaved.len().is_multiple_of(2) {
            return Err(HeadphoneCrossfeedError::OddInterleavedLength(
                interleaved.len(),
            ));
        }
        let mut peak_l: f32 = 0.0;
        let mut peak_r: f32 = 0.0;
        let mut sum_lr: f64 = 0.0;
        let mut sum_ll: f64 = 0.0;
        let mut sum_rr: f64 = 0.0;

        for frame in interleaved.as_chunks_mut::<2>().0 {
            let (out_l, out_r) = self.process_sample(frame[0], frame[1]);
            frame[0] = out_l;
            frame[1] = out_r;
            peak_l = peak_l.max(out_l.abs());
            peak_r = peak_r.max(out_r.abs());
            let fl = f64::from(out_l);
            let fr = f64::from(out_r);
            sum_lr += fl * fr;
            sum_ll += fl * fl;
            sum_rr += fr * fr;
        }

        let denom = (sum_ll * sum_rr).sqrt();
        let correlation = if denom > 1e-18 {
            (sum_lr / denom).clamp(-1.0, 1.0) as f32
        } else {
            0.0
        };
        self.telemetry.peak_left = peak_l;
        self.telemetry.peak_right = peak_r;
        self.telemetry.correlation = correlation;
        Ok(())
    }
}

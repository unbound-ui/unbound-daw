use crate::BLOCK_FRAMES;
use crate::audio_restoration_dsp::config::{
    DeClickConfig, DeClipConfig, DeHumConfig, NoiseFingerprint, RestorationDspError,
    RestorationRackTelemetry, SpectralDeNoiseConfig, sanitize_f32_to_f64, sanitize_f64_to_f32,
    validate_sample_rate,
};
use crate::audio_restoration_dsp::de_click::DeClickProcessor;
use crate::audio_restoration_dsp::de_clip::DeClipProcessor;
use crate::audio_restoration_dsp::de_hum::DeHumProcessor;
use crate::audio_restoration_dsp::spectral_denoise::SpectralDeNoiseProcessor;

#[derive(Debug, Clone)]
struct ChannelChain {
    de_click: DeClickProcessor,
    de_clip: DeClipProcessor,
    de_hum: DeHumProcessor,
    de_noise: SpectralDeNoiseProcessor,
}

impl ChannelChain {
    fn new(sample_rate_hz: f64) -> Result<Self, RestorationDspError> {
        Ok(Self {
            de_click: DeClickProcessor::new(DeClickConfig::default())?,
            de_clip: DeClipProcessor::new(DeClipConfig::default())?,
            de_hum: DeHumProcessor::new(sample_rate_hz, DeHumConfig::default())?,
            de_noise: SpectralDeNoiseProcessor::new(
                sample_rate_hz,
                SpectralDeNoiseConfig::default(),
            )?,
        })
    }

    fn reset(&mut self) {
        self.de_click.reset();
        self.de_clip.reset();
        self.de_hum.reset();
        self.de_noise.reset();
    }

    #[inline]
    fn process_sample(&mut self, input: f64) -> f64 {
        let s1 = self.de_click.process_sample(input);
        let s2 = self.de_clip.process_sample(s1);
        let s3 = self.de_hum.process_sample(s2);
        self.de_noise.process_sample(s3)
    }
}

#[derive(Debug, Clone)]
pub struct AudioRestorationRack {
    sample_rate_hz: f64,
    left: ChannelChain,
    right: ChannelChain,
    frames_processed: u64,
}

impl AudioRestorationRack {
    pub fn new(sample_rate_hz: f64) -> Result<Self, RestorationDspError> {
        validate_sample_rate(sample_rate_hz)?;
        Ok(Self {
            sample_rate_hz,
            left: ChannelChain::new(sample_rate_hz)?,
            right: ChannelChain::new(sample_rate_hz)?,
            frames_processed: 0,
        })
    }

    pub fn sample_rate_hz(&self) -> f64 {
        self.sample_rate_hz
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
        self.frames_processed = 0;
    }

    pub fn set_de_click(&mut self, config: DeClickConfig) -> Result<(), RestorationDspError> {
        self.left.de_click.set_config(config.clone())?;
        self.right.de_click.set_config(config)?;
        Ok(())
    }

    pub fn set_de_clip(&mut self, config: DeClipConfig) -> Result<(), RestorationDspError> {
        self.left.de_clip.set_config(config.clone())?;
        self.right.de_clip.set_config(config)?;
        Ok(())
    }

    pub fn set_de_hum(&mut self, config: DeHumConfig) -> Result<(), RestorationDspError> {
        self.left.de_hum.set_config(config.clone())?;
        self.right.de_hum.set_config(config)?;
        Ok(())
    }

    pub fn set_de_noise(
        &mut self,
        config: SpectralDeNoiseConfig,
    ) -> Result<(), RestorationDspError> {
        self.left.de_noise.set_config(config.clone())?;
        self.right.de_noise.set_config(config)?;
        Ok(())
    }

    pub fn load_noise_fingerprint(
        &mut self,
        fingerprint: &NoiseFingerprint,
    ) -> Result<(), RestorationDspError> {
        self.left.de_noise.load_fingerprint(fingerprint)?;
        self.right.de_noise.load_fingerprint(fingerprint)?;
        Ok(())
    }

    pub fn export_noise_fingerprint(&self) -> NoiseFingerprint {
        self.left.de_noise.export_fingerprint()
    }

    pub fn process_block(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<RestorationRackTelemetry, RestorationDspError> {
        if left.len() != right.len() {
            return Err(RestorationDspError::ChannelLengthMismatch {
                left: left.len(),
                right: right.len(),
            });
        }

        let mut input_peak = 0.0_f64;
        let mut output_peak = 0.0_f64;
        let mut non_finite_count = 0_u64;
        let mut denormal_count = 0_u64;

        for (l_sample, r_sample) in left.iter_mut().zip(right.iter_mut()) {
            let (in_l, nf_in_l, dn_in_l) = sanitize_f32_to_f64(*l_sample);
            let (in_r, nf_in_r, dn_in_r) = sanitize_f32_to_f64(*r_sample);
            non_finite_count += u64::from(nf_in_l) + u64::from(nf_in_r);
            denormal_count += u64::from(dn_in_l) + u64::from(dn_in_r);

            input_peak = input_peak.max(in_l.abs()).max(in_r.abs());

            let out_l_f64 = self.left.process_sample(in_l);
            let out_r_f64 = self.right.process_sample(in_r);

            let (out_l, nf_out_l, dn_out_l) = sanitize_f64_to_f32(out_l_f64);
            let (out_r, nf_out_r, dn_out_r) = sanitize_f64_to_f32(out_r_f64);
            non_finite_count += u64::from(nf_out_l) + u64::from(nf_out_r);
            denormal_count += u64::from(dn_out_l) + u64::from(dn_out_r);

            output_peak = output_peak
                .max((out_l as f64).abs())
                .max((out_r as f64).abs());

            *l_sample = out_l;
            *r_sample = out_r;
        }

        self.frames_processed = self.frames_processed.saturating_add(left.len() as u64);

        Ok(self.snapshot_telemetry(input_peak, output_peak, non_finite_count, denormal_count))
    }

    pub fn render_offline_stereo(
        &mut self,
        input_left: &[f32],
        input_right: &[f32],
    ) -> Result<(Vec<f32>, Vec<f32>, RestorationRackTelemetry), RestorationDspError> {
        if input_left.len() != input_right.len() {
            return Err(RestorationDspError::ChannelLengthMismatch {
                left: input_left.len(),
                right: input_right.len(),
            });
        }

        let mut out_left = input_left.to_vec();
        let mut out_right = input_right.to_vec();
        let mut input_peak = 0.0_f64;
        let mut output_peak = 0.0_f64;
        let mut non_finite_count = 0_u64;
        let mut denormal_count = 0_u64;

        let mut offset = 0usize;
        let total = out_left.len();
        while offset < total {
            let end = (offset + BLOCK_FRAMES).min(total);
            let tel =
                self.process_block(&mut out_left[offset..end], &mut out_right[offset..end])?;
            input_peak = input_peak.max(tel.input_peak_linear);
            output_peak = output_peak.max(tel.output_peak_linear);
            non_finite_count = non_finite_count.saturating_add(tel.sanitized_non_finite_count);
            denormal_count = denormal_count.saturating_add(tel.denormal_flush_count);
            offset = end;
        }

        let summary =
            self.snapshot_telemetry(input_peak, output_peak, non_finite_count, denormal_count);
        Ok((out_left, out_right, summary))
    }

    fn snapshot_telemetry(
        &self,
        input_peak_linear: f64,
        output_peak_linear: f64,
        sanitized_non_finite_count: u64,
        denormal_flush_count: u64,
    ) -> RestorationRackTelemetry {
        RestorationRackTelemetry {
            frames_processed: self.frames_processed,
            clicks_detected: self
                .left
                .de_click
                .clicks_detected()
                .saturating_add(self.right.de_click.clicks_detected()),
            click_samples_repaired: self
                .left
                .de_click
                .samples_repaired()
                .saturating_add(self.right.de_click.samples_repaired()),
            clip_runs_detected: self
                .left
                .de_clip
                .clip_runs_detected()
                .saturating_add(self.right.de_clip.clip_runs_detected()),
            clip_samples_repaired: self
                .left
                .de_clip
                .samples_repaired()
                .saturating_add(self.right.de_clip.samples_repaired()),
            hum_detected_hz: self.left.de_hum.detected_hz(),
            hum_notch_gain_db: self.left.de_hum.notch_depth_db(),
            denoise_noise_frames: self.left.de_noise.noise_frames(),
            denoise_avg_gain: 0.5
                * (self.left.de_noise.last_avg_gain() + self.right.de_noise.last_avg_gain()),
            input_peak_linear,
            output_peak_linear,
            sanitized_non_finite_count,
            denormal_flush_count,
        }
    }
}

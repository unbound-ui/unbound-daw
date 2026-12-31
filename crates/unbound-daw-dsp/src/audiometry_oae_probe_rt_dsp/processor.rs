use super::config::{
    AudiometryOaeDspConfig, AudiometryOaeDspError, OaeProbeTelemetry, validate_config,
};
use super::oae_demod::{OaeDemodulator, sanitize_sample};
use super::stimulus::StimulusGenerator;

pub struct AudiometryOaeProbeRtProcessor {
    config: AudiometryOaeDspConfig,
    stimulus: StimulusGenerator,
    demod: OaeDemodulator,
    processed_samples: u64,
}

impl AudiometryOaeProbeRtProcessor {
    pub fn new(config: AudiometryOaeDspConfig) -> Result<Self, AudiometryOaeDspError> {
        validate_config(config)?;
        let stimulus = StimulusGenerator::new(
            config.sample_rate_hz,
            config.f1_hz,
            config.f2_hz,
            config.l1_amplitude,
            config.l2_amplitude,
        );
        let demod = OaeDemodulator::new(
            config.sample_rate_hz,
            config.f1_hz,
            config.f2_hz,
            config.envelope_smoothing_alpha,
        );
        Ok(Self {
            config,
            stimulus,
            demod,
            processed_samples: 0,
        })
    }

    pub fn config(&self) -> AudiometryOaeDspConfig {
        self.config
    }

    pub fn reset(&mut self) {
        self.stimulus.reset();
        self.demod.reset();
        self.processed_samples = 0;
    }

    pub fn process_block(
        &mut self,
        mic_in: &[f32],
        probe_out: &mut [f32],
    ) -> Result<OaeProbeTelemetry, AudiometryOaeDspError> {
        if mic_in.len() != probe_out.len() {
            return Err(AudiometryOaeDspError::BufferLengthMismatch);
        }
        let mut sanitized_sample_count = 0u32;
        let mut i = 0usize;
        while i < mic_in.len() {
            let (clean_in, was_sanitized) = sanitize_sample(mic_in[i]);
            if was_sanitized {
                sanitized_sample_count = sanitized_sample_count.saturating_add(1);
            }
            probe_out[i] = self.stimulus.next_sample();
            self.demod.process_sample(clean_in);
            self.processed_samples = self.processed_samples.saturating_add(1);
            i += 1;
        }
        let dp_level_dbfs = self.demod.dp_level_dbfs();
        let noise_floor_dbfs = self.demod.noise_floor_dbfs();
        let snr_db = dp_level_dbfs - noise_floor_dbfs;
        Ok(OaeProbeTelemetry {
            dp_freq_hz: self.demod.dp_freq_hz(),
            dp_level_dbfs,
            noise_floor_dbfs,
            snr_db,
            teoae_reproducibility: self.demod.teoae_reproducibility(),
            sanitized_sample_count,
            processed_samples: self.processed_samples,
        })
    }
}

use super::bandpass::OnePoleBandpass;
use super::config::{
    FaultDiagBlockMetrics, FaultDiagDspConfig, FaultDiagDspError, sanitize_sample, validate_config,
};
use super::envelope::EnvelopeDetector;
use super::stats::BlockStatsAccumulator;

#[derive(Debug, Clone, Copy)]
pub struct AcousticFaultDiagProcessor {
    config: FaultDiagDspConfig,
    bandpass: OnePoleBandpass,
    envelope: EnvelopeDetector,
}

impl AcousticFaultDiagProcessor {
    pub fn new(config: FaultDiagDspConfig) -> Result<Self, FaultDiagDspError> {
        validate_config(&config)?;
        let bandpass = OnePoleBandpass::new(
            config.sample_rate_hz,
            config.bandpass_low_hz,
            config.bandpass_high_hz,
        );
        let envelope = EnvelopeDetector::new(
            config.sample_rate_hz,
            config.envelope_lpf_hz,
            config.impact_threshold_linear,
        );
        Ok(Self {
            config,
            bandpass,
            envelope,
        })
    }

    pub fn config(&self) -> FaultDiagDspConfig {
        self.config
    }

    pub fn reset(&mut self) {
        self.bandpass.reset();
        self.envelope.reset();
    }

    pub fn process_block(
        &mut self,
        input: &[f32],
        envelope_out: &mut [f32],
    ) -> Result<FaultDiagBlockMetrics, FaultDiagDspError> {
        if input.len() != envelope_out.len() {
            return Err(FaultDiagDspError::BufferLengthMismatch);
        }
        let mut stats = BlockStatsAccumulator::default();
        for (&raw, dst) in input.iter().zip(envelope_out.iter_mut()) {
            let (clean, was_sanitized) = sanitize_sample(raw);
            let bandpassed = self.bandpass.process_sample(clean);
            let (env, triggered) = self.envelope.process_sample(bandpassed);
            *dst = env;
            stats.push(clean, was_sanitized, triggered);
        }
        Ok(stats.finalize(input))
    }
}

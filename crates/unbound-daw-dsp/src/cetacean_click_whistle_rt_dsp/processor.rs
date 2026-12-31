use super::click_detector::OdontoceteClickDetector;
use super::config::{
    CetaceanPamDspConfig, CetaceanPamDspError, CetaceanPamTelemetry, sanitize_pam_sample,
};
use super::moan_detector::MysticeteMoanDetector;

pub struct CetaceanClickWhistleRtProcessor {
    config: CetaceanPamDspConfig,
    click_detector: OdontoceteClickDetector,
    moan_detector: MysticeteMoanDetector,
    hold_remaining: u32,
    processed_samples: u64,
}

impl CetaceanClickWhistleRtProcessor {
    pub fn new(config: CetaceanPamDspConfig) -> Result<Self, CetaceanPamDspError> {
        config.validate()?;
        Ok(Self {
            config,
            click_detector: OdontoceteClickDetector::new(
                config.sample_rate_hz,
                config.click_tk_threshold,
            ),
            moan_detector: MysticeteMoanDetector::new(
                config.moan_low_alpha,
                config.noise_floor_alpha,
                config.moan_energy_ratio_threshold,
            ),
            hold_remaining: 0,
            processed_samples: 0,
        })
    }

    pub fn reset(&mut self) {
        self.click_detector.reset();
        self.moan_detector.reset();
        self.hold_remaining = 0;
        self.processed_samples = 0;
    }

    pub fn process_block(
        &mut self,
        samples: &[f32],
    ) -> Result<CetaceanPamTelemetry, CetaceanPamDspError> {
        if samples.is_empty() {
            return Err(CetaceanPamDspError::EmptyInputBuffer);
        }
        let mut telemetry = CetaceanPamTelemetry::default();
        let mut low_power_sum = 0.0_f32;
        for &raw in samples {
            let clean = sanitize_pam_sample(raw, &mut telemetry.sanitized_sample_count);
            let click_step = self.click_detector.step(clean);
            if click_step.tk_energy > telemetry.click_peak_tk {
                telemetry.click_peak_tk = click_step.tk_energy;
            }
            if click_step.triggered {
                telemetry.click_count_in_block = telemetry.click_count_in_block.saturating_add(1);
                if let Some(ici_ms) = click_step.estimated_ici_ms {
                    telemetry.estimated_ici_ms = ici_ms;
                }
                self.hold_remaining = self.config.shutdown_hold_samples;
            }
            low_power_sum += self.moan_detector.step_power(clean);
            self.processed_samples = self.processed_samples.saturating_add(1);
        }
        let moan_result = self
            .moan_detector
            .finalize_block(low_power_sum, samples.len());
        telemetry.moan_energy_ratio = moan_result.energy_ratio;
        telemetry.click_detected = telemetry.click_count_in_block > 0;
        telemetry.moan_detected = moan_result.detected;
        if telemetry.moan_detected {
            self.hold_remaining = self.config.shutdown_hold_samples;
        } else if self.hold_remaining > 0 {
            let block_len = u32::try_from(samples.len()).unwrap_or(u32::MAX);
            self.hold_remaining = self.hold_remaining.saturating_sub(block_len);
        }
        telemetry.exclusion_alert_active =
            telemetry.click_detected || telemetry.moan_detected || self.hold_remaining > 0;
        telemetry.processed_samples = self.processed_samples;
        Ok(telemetry)
    }
}

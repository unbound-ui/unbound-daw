use super::config::{
    ENVELOPE_RING_LEN, MAX_BLOCK_FRAMES, MAX_TRAIN_SPEED_MPS, MIN_SAMPLE_RATE_HZ,
    MIN_TRACK_OFFSET_M, RailWaysideDopplerError, SPEED_OF_SOUND_MPS, WaysideDopplerConfig,
    WaysideDopplerMetrics, sanitize_config, sanitize_sample, validate_config,
};
use super::filter::BandpassEnvelopeFilter;

pub struct RailWaysideDopplerProcessor {
    config: WaysideDopplerConfig,
    filter: BandpassEnvelopeFilter,
    elapsed_s: f32,
    total_impacts: u32,
    prev_bp_sign_positive: bool,
    last_zero_crossings: u32,
}

impl RailWaysideDopplerProcessor {
    pub fn new(config: WaysideDopplerConfig) -> Self {
        Self {
            config: sanitize_config(config),
            filter: BandpassEnvelopeFilter::new(),
            elapsed_s: 0.0,
            total_impacts: 0,
            prev_bp_sign_positive: true,
            last_zero_crossings: 0,
        }
    }

    pub fn reset(&mut self) {
        self.filter.reset();
        self.elapsed_s = 0.0;
        self.total_impacts = 0;
        self.prev_bp_sign_positive = true;
        self.last_zero_crossings = 0;
    }

    pub fn update_config(
        &mut self,
        config: WaysideDopplerConfig,
    ) -> Result<(), RailWaysideDopplerError> {
        validate_config(&config)?;
        self.config = config;
        Ok(())
    }

    pub fn config(&self) -> WaysideDopplerConfig {
        self.config
    }

    pub fn total_impacts(&self) -> u32 {
        self.total_impacts
    }

    pub fn envelope_history(&self) -> &[f32; ENVELOPE_RING_LEN] {
        self.filter.ring_snapshot()
    }

    pub fn estimate_corrugation_spatial_freq_cpm(&self, frames_processed: usize) -> f32 {
        let speed = self.config.train_speed_mps.clamp(0.0, MAX_TRAIN_SPEED_MPS);
        if frames_processed == 0 || speed <= 0.1 {
            return 0.0;
        }
        let sr = if self.config.sample_rate_hz > MIN_SAMPLE_RATE_HZ {
            self.config.sample_rate_hz
        } else {
            48_000.0
        };
        let duration_s = frames_processed as f32 / sr;
        if duration_s <= 0.0 {
            return 0.0;
        }
        let freq_hz = (self.last_zero_crossings as f32 * 0.5) / duration_s;
        sanitize_sample(freq_hz / speed)
    }

    pub fn process_block(
        &mut self,
        input: &[f32],
        output_demod: &mut [f32],
    ) -> WaysideDopplerMetrics {
        let frames = input.len().min(output_demod.len()).min(MAX_BLOCK_FRAMES);
        if frames == 0 {
            self.last_zero_crossings = 0;
            return WaysideDopplerMetrics {
                demodulated_freq_ratio: 1.0,
                envelope_rms: 0.0,
                peak_impact: 0.0,
                crest_factor: 0.0,
                impact_event_count: self.total_impacts,
                corrugation_energy_ratio: 0.0,
            };
        }

        let sr = if self.config.sample_rate_hz > MIN_SAMPLE_RATE_HZ {
            self.config.sample_rate_hz
        } else {
            48_000.0
        };
        let dt = 1.0 / sr;
        let v = self.config.train_speed_mps.clamp(0.0, MAX_TRAIN_SPEED_MPS);
        let d = self.config.track_offset_m.max(MIN_TRACK_OFFSET_M);
        let threshold = self.config.flat_impact_threshold.max(0.0);

        let mut sum_sq = 0.0_f32;
        let mut corr_sq = 0.0_f32;
        let mut peak = 0.0_f32;
        let mut ratio_acc = 0.0_f32;
        let mut zero_crossings = 0_u32;

        for idx in 0..frames {
            let bp = self.filter.step_bandpass(input[idx]);

            let bp_pos = bp >= 0.0;
            if bp_pos != self.prev_bp_sign_positive && bp != 0.0 {
                zero_crossings = zero_crossings.saturating_add(1);
                self.prev_bp_sign_positive = bp_pos;
            }

            let dist_along = v * self.elapsed_s;
            let slant = (dist_along * dist_along + d * d).sqrt();
            let v_radial = if slant > 0.0 {
                (v * dist_along) / slant
            } else {
                0.0
            };
            let doppler_ratio = (1.0 + v_radial / SPEED_OF_SOUND_MPS).clamp(0.5, 1.5);
            let demod = sanitize_sample(bp * doppler_ratio);
            output_demod[idx] = demod;

            let abs_val = demod.abs();
            let _ = self.filter.push_envelope(abs_val);

            if abs_val > threshold {
                self.total_impacts = self.total_impacts.saturating_add(1);
            }
            if abs_val > peak {
                peak = abs_val;
            }
            sum_sq = sanitize_sample(sum_sq + demod * demod);
            corr_sq = sanitize_sample(corr_sq + bp * bp);
            ratio_acc += doppler_ratio;
            self.elapsed_s = sanitize_sample(self.elapsed_s + dt);
        }

        self.last_zero_crossings = zero_crossings;
        let denom = frames as f32;
        let rms = sanitize_sample((sum_sq / denom).sqrt());
        let peak_clean = sanitize_sample(peak);
        let crest = if rms > 1.0e-6 {
            sanitize_sample(peak_clean / rms)
        } else {
            0.0
        };
        let corr_ratio = if sum_sq > 1.0e-8 {
            sanitize_sample((corr_sq / sum_sq).clamp(0.0, 4.0))
        } else {
            0.0
        };
        let mean_ratio = (ratio_acc / denom).clamp(0.5, 1.5);

        WaysideDopplerMetrics {
            demodulated_freq_ratio: sanitize_sample(mean_ratio),
            envelope_rms: rms,
            peak_impact: peak_clean,
            crest_factor: crest,
            impact_event_count: self.total_impacts,
            corrugation_energy_ratio: corr_ratio,
        }
    }
}

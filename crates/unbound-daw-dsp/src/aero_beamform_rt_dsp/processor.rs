use super::config::{
    AeroBeamformDspConfig, AeroBeamformDspError, AeroBeamformTelemetry, MAX_AERO_DELAY_SAMPLES,
    MAX_AERO_RT_CHANNELS,
};
use super::convected_beamformer::{
    flush_output_sample, ring_read_index, sanitize_sample, sanitize_weight,
};
use super::diagonal_removal::{compute_diagonal_removal_stats, compute_tonal_prominence_db};

pub struct AeroBeamformRtProcessor {
    config: AeroBeamformDspConfig,
    delay_lines: [[f32; MAX_AERO_DELAY_SAMPLES]; MAX_AERO_RT_CHANNELS],
    write_pos: usize,
    sample_cursor: u64,
}

impl AeroBeamformRtProcessor {
    pub fn new(config: AeroBeamformDspConfig) -> Result<Self, AeroBeamformDspError> {
        config.validate()?;
        Ok(Self {
            config,
            delay_lines: [[0.0; MAX_AERO_DELAY_SAMPLES]; MAX_AERO_RT_CHANNELS],
            write_pos: 0,
            sample_cursor: 0,
        })
    }

    pub const fn config(&self) -> AeroBeamformDspConfig {
        self.config
    }

    pub fn update_delays_and_weights(
        &mut self,
        delay_samples: [usize; MAX_AERO_RT_CHANNELS],
        channel_weights: [f32; MAX_AERO_RT_CHANNELS],
    ) -> Result<(), AeroBeamformDspError> {
        if delay_samples
            .iter()
            .take(self.config.channel_count)
            .any(|&d| d >= MAX_AERO_DELAY_SAMPLES)
        {
            return Err(AeroBeamformDspError::DelayOutOfRange);
        }
        self.config.delay_samples = delay_samples;
        self.config.channel_weights = channel_weights;
        Ok(())
    }

    pub fn reset(&mut self) {
        self.delay_lines = [[0.0; MAX_AERO_DELAY_SAMPLES]; MAX_AERO_RT_CHANNELS];
        self.write_pos = 0;
        self.sample_cursor = 0;
    }

    pub fn process_array_block(
        &mut self,
        mic_inputs: &[&[f32]],
        beam_out: &mut [f32],
    ) -> Result<AeroBeamformTelemetry, AeroBeamformDspError> {
        let ch_count = self.config.channel_count;
        if mic_inputs.len() != ch_count {
            return Err(AeroBeamformDspError::BufferLengthMismatch);
        }
        let len = beam_out.len();
        if mic_inputs.iter().any(|ch| ch.len() != len) {
            return Err(AeroBeamformDspError::BufferLengthMismatch);
        }
        if len == 0 {
            return Ok(AeroBeamformTelemetry {
                processed_samples: self.sample_cursor,
                ..AeroBeamformTelemetry::default()
            });
        }

        let mut weights = [0.0_f32; MAX_AERO_RT_CHANNELS];
        let mut delays = [0_usize; MAX_AERO_RT_CHANNELS];
        for ch in 0..ch_count {
            weights[ch] = sanitize_weight(self.config.channel_weights[ch]);
            delays[ch] = self.config.delay_samples[ch];
        }

        let mut full_energy = 0.0_f64;
        let mut diag_energy = 0.0_f64;
        let mut peak_pressure = 0.0_f32;
        let mut sanitized_count = 0_u32;

        for (sample_idx, out_slot) in beam_out.iter_mut().enumerate() {
            let mut sum = 0.0_f64;
            let mut diag_sq_sum = 0.0_f64;
            let wp = self.write_pos;

            for ch in 0..ch_count {
                let (clean, was_sanitized) = sanitize_sample(mic_inputs[ch][sample_idx]);
                if was_sanitized {
                    sanitized_count = sanitized_count.saturating_add(1);
                }
                self.delay_lines[ch][wp] = clean;

                let rp = ring_read_index(wp, delays[ch]);
                let delayed = self.delay_lines[ch][rp];
                let weighted = f64::from(weights[ch]) * f64::from(delayed);
                sum += weighted;
                diag_sq_sum += weighted * weighted;
            }

            let beam_sample = flush_output_sample(sum as f32);
            *out_slot = beam_sample;

            let beam_f64 = f64::from(beam_sample);
            full_energy += beam_f64 * beam_f64;
            diag_energy += diag_sq_sum;

            let abs_p = beam_sample.abs();
            if abs_p > peak_pressure {
                peak_pressure = abs_p;
            }

            self.write_pos = (wp + 1) & (MAX_AERO_DELAY_SAMPLES - 1);
        }

        self.sample_cursor = self.sample_cursor.saturating_add(len as u64);

        let dr_stats = compute_diagonal_removal_stats(
            full_energy,
            diag_energy,
            len,
            &weights[..ch_count],
            self.config.enable_diagonal_removal,
        );
        let beam_rms_pa = dr_stats.full_power.sqrt();
        let prominence_db = compute_tonal_prominence_db(beam_out);
        let threshold_db = if self.config.tone_prominence_threshold_db.is_finite() {
            self.config.tone_prominence_threshold_db
        } else {
            6.0
        };
        let tonal_alert_active =
            beam_rms_pa > 0.0 && prominence_db >= threshold_db && dr_stats.effective_power > 0.0;

        Ok(AeroBeamformTelemetry {
            beam_rms_pa,
            oaspl_db: dr_stats.oaspl_db,
            diagonal_removed_power: dr_stats.diagonal_removed_power,
            self_noise_power: dr_stats.self_noise_power,
            peak_pressure_pa: peak_pressure,
            tonal_alert_active,
            sanitized_sample_count: sanitized_count,
            processed_samples: self.sample_cursor,
        })
    }
}

pub fn process_offline_array(
    config: AeroBeamformDspConfig,
    mic_inputs: &[&[f32]],
    beam_out: &mut [f32],
) -> Result<AeroBeamformTelemetry, AeroBeamformDspError> {
    let mut processor = AeroBeamformRtProcessor::new(config)?;
    processor.process_array_block(mic_inputs, beam_out)
}

use super::config::{
    COALSEAM_DENORMAL_FLOOR, COALSEAM_RT_MAX_BLOCK_FRAMES, COALSEAM_SPECTRUM_BINS,
    CoalseamRtConfig, CoalseamRtDspError, CoalseamRtTelemetry, validate_config,
};
use super::filterbank::{
    compute_goertzel_spectrum, design_highpass, design_lowpass, flush_denormal,
    process_bandpass_cascade, process_biquad,
};

pub struct CoalseamMicroseismicRtProcessor {
    config: CoalseamRtConfig,
    roof_lp_state: [f32; 2],
    fracture_bp_state: [f32; 4],
    ae_hp_state: [f32; 2],
    sta_energy: f32,
    lta_energy: f32,
    energy_ring: [f32; COALSEAM_RT_MAX_BLOCK_FRAMES],
    ring_head: usize,
    band_power_ema: [f32; COALSEAM_SPECTRUM_BINS],
    sanitized_sample_count: u32,
    overrun_count: u64,
    processed_samples: u64,
}

impl CoalseamMicroseismicRtProcessor {
    pub fn new(config: CoalseamRtConfig) -> Result<Self, CoalseamRtDspError> {
        validate_config(&config)?;
        Ok(Self {
            config,
            roof_lp_state: [0.0; 2],
            fracture_bp_state: [0.0; 4],
            ae_hp_state: [0.0; 2],
            sta_energy: 0.0,
            lta_energy: 0.0,
            energy_ring: [0.0; COALSEAM_RT_MAX_BLOCK_FRAMES],
            ring_head: 0,
            band_power_ema: [0.0; COALSEAM_SPECTRUM_BINS],
            sanitized_sample_count: 0,
            overrun_count: 0,
            processed_samples: 0,
        })
    }

    pub fn reset(&mut self) {
        self.roof_lp_state = [0.0; 2];
        self.fracture_bp_state = [0.0; 4];
        self.ae_hp_state = [0.0; 2];
        self.sta_energy = 0.0;
        self.lta_energy = 0.0;
        self.energy_ring = [0.0; COALSEAM_RT_MAX_BLOCK_FRAMES];
        self.ring_head = 0;
        self.band_power_ema = [0.0; COALSEAM_SPECTRUM_BINS];
        self.sanitized_sample_count = 0;
        self.overrun_count = 0;
        self.processed_samples = 0;
    }

    pub fn process_block(
        &mut self,
        input: &[f32],
    ) -> Result<CoalseamRtTelemetry, CoalseamRtDspError> {
        if input.is_empty() {
            return Err(CoalseamRtDspError::EmptyInputBuffer);
        }

        let frame_count = if input.len() > COALSEAM_RT_MAX_BLOCK_FRAMES {
            self.overrun_count = self.overrun_count.saturating_add(1);
            COALSEAM_RT_MAX_BLOCK_FRAMES
        } else {
            input.len()
        };

        let roof_lp_coeffs = design_lowpass(
            self.config.sample_rate_hz,
            self.config.roof_low_band_high_hz,
        );
        let fracture_hp_coeffs = design_highpass(
            self.config.sample_rate_hz,
            self.config.roof_low_band_high_hz,
        );
        let fracture_lp_coeffs = design_lowpass(
            self.config.sample_rate_hz,
            self.config.fracture_band_high_hz,
        );
        let ae_hp_coeffs = design_highpass(
            self.config.sample_rate_hz,
            self.config.fracture_band_high_hz,
        );

        let mut sanitized_buf = [0.0_f32; COALSEAM_RT_MAX_BLOCK_FRAMES];
        let mut roof_sq_sum = 0.0_f32;
        let mut fracture_sq_sum = 0.0_f32;
        let mut ae_sq_sum = 0.0_f32;
        let mut block_energy_accum = 0.0_f32;

        let sta_alpha = self.config.sta_alpha;
        let sta_one_minus = 1.0 - sta_alpha;
        let lta_alpha = self.config.lta_alpha;
        let lta_one_minus = 1.0 - lta_alpha;
        let mut peak_sta_lta_ratio = 0.0_f32;

        for (idx, &raw) in input[..frame_count].iter().enumerate() {
            let sample = if !raw.is_finite()
                || raw.is_subnormal()
                || (raw != 0.0 && raw.abs() < COALSEAM_DENORMAL_FLOOR)
            {
                self.sanitized_sample_count = self.sanitized_sample_count.saturating_add(1);
                0.0
            } else {
                raw
            };
            sanitized_buf[idx] = sample;

            let roof_out = process_biquad(sample, roof_lp_coeffs, &mut self.roof_lp_state);
            let fracture_out = process_bandpass_cascade(
                sample,
                fracture_hp_coeffs,
                fracture_lp_coeffs,
                &mut self.fracture_bp_state,
            );
            let ae_out = process_biquad(sample, ae_hp_coeffs, &mut self.ae_hp_state);

            roof_sq_sum += roof_out * roof_out;
            fracture_sq_sum += fracture_out * fracture_out;
            ae_sq_sum += ae_out * ae_out;

            let inst_energy = flush_denormal(sample * sample);
            block_energy_accum += inst_energy;
            self.energy_ring[self.ring_head] = inst_energy;
            self.ring_head = (self.ring_head + 1) % COALSEAM_RT_MAX_BLOCK_FRAMES;

            self.sta_energy =
                flush_denormal(sta_one_minus * self.sta_energy + sta_alpha * inst_energy);
            self.lta_energy =
                flush_denormal(lta_one_minus * self.lta_energy + lta_alpha * inst_energy);

            let sample_ratio = self.sta_energy / self.lta_energy.max(COALSEAM_DENORMAL_FLOOR);
            if sample_ratio.is_finite() && sample_ratio > peak_sta_lta_ratio {
                peak_sta_lta_ratio = sample_ratio;
            }
        }

        self.processed_samples = self.processed_samples.saturating_add(frame_count as u64);

        let inv_n = 1.0 / (frame_count as f32);
        let roof_pressure_rms = (roof_sq_sum * inv_n).max(0.0).sqrt();
        let coal_fracture_rms = (fracture_sq_sum * inv_n).max(0.0).sqrt();
        let ae_precursor_rms = (ae_sq_sum * inv_n).max(0.0).sqrt();

        let sta_lta_ratio = if peak_sta_lta_ratio.is_finite() {
            peak_sta_lta_ratio
        } else {
            0.0
        };
        let burst_triggered = sta_lta_ratio >= self.config.sta_lta_trigger_ratio;

        let spectrum_bins_db = compute_goertzel_spectrum(
            &sanitized_buf[..frame_count],
            self.config.sample_rate_hz,
            (self.config.roof_low_band_high_hz * 0.1).max(1.0),
            self.config.ae_precursor_high_hz,
            &mut self.band_power_ema,
        );

        Ok(CoalseamRtTelemetry {
            roof_pressure_rms,
            coal_fracture_rms,
            ae_precursor_rms,
            sta_lta_ratio,
            burst_triggered,
            block_energy_accum,
            spectrum_bins_db,
            sanitized_sample_count: self.sanitized_sample_count,
            overrun_count: self.overrun_count,
            processed_samples: self.processed_samples,
        })
    }
}

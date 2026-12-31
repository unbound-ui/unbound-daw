use super::config::{
    CRYO_SPECTRUM_BINS, CryoRtDspConfig, CryoRtDspError, CryoRtTelemetry, validate_config,
};
use super::detector::{compute_spectral_features, is_tremor_active, power_to_dbfs, update_sta_lta};
use super::filterbank::{CryoFilterbankCoeffs, flush_denormal, sanitize_sample};

const SPECTRUM_EMA_ALPHA: f32 = 0.02;

pub struct CryoSeismicAcousticRtProcessor {
    config: CryoRtDspConfig,
    filters: CryoFilterbankCoeffs,
    calving_bp_state: [f32; 4],
    tremor_bp_state: [f32; 4],
    icequake_bp_state: [f32; 4],
    permafrost_hp_state: [f32; 4],
    spectrum_states: [[f32; 4]; CRYO_SPECTRUM_BINS],
    sta_energy: f32,
    lta_energy: f32,
    calving_energy_accumulator: f32,
    band_power_ema: [f32; CRYO_SPECTRUM_BINS],
    sanitized_sample_count: u32,
    processed_samples: u64,
}

impl CryoSeismicAcousticRtProcessor {
    pub fn new(config: CryoRtDspConfig) -> Result<Self, CryoRtDspError> {
        validate_config(&config)?;
        let filters = CryoFilterbankCoeffs::from_config(&config);
        Ok(Self {
            config,
            filters,
            calving_bp_state: [0.0; 4],
            tremor_bp_state: [0.0; 4],
            icequake_bp_state: [0.0; 4],
            permafrost_hp_state: [0.0; 4],
            spectrum_states: [[0.0; 4]; CRYO_SPECTRUM_BINS],
            sta_energy: 0.0,
            lta_energy: 0.0,
            calving_energy_accumulator: 0.0,
            band_power_ema: [0.0; CRYO_SPECTRUM_BINS],
            sanitized_sample_count: 0,
            processed_samples: 0,
        })
    }

    pub fn reset(&mut self) {
        self.calving_bp_state = [0.0; 4];
        self.tremor_bp_state = [0.0; 4];
        self.icequake_bp_state = [0.0; 4];
        self.permafrost_hp_state = [0.0; 4];
        self.spectrum_states = [[0.0; 4]; CRYO_SPECTRUM_BINS];
        self.sta_energy = 0.0;
        self.lta_energy = 0.0;
        self.calving_energy_accumulator = 0.0;
        self.band_power_ema = [0.0; CRYO_SPECTRUM_BINS];
        self.sanitized_sample_count = 0;
        self.processed_samples = 0;
    }

    pub fn process_block(
        &mut self,
        seismic_acoustic_in: &[f32],
    ) -> Result<CryoRtTelemetry, CryoRtDspError> {
        if seismic_acoustic_in.is_empty() {
            return Err(CryoRtDspError::EmptyInputBuffer);
        }

        let mut calving_sum_sq = 0.0_f64;
        let mut tremor_sum_sq = 0.0_f64;
        let mut icequake_sum_sq = 0.0_f64;
        let mut permafrost_sum_sq = 0.0_f64;
        let mut last_sta_lta_ratio = 0.0_f32;
        let mut impulse_detected = false;

        for &raw_sample in seismic_acoustic_in {
            let (sample, was_sanitized) = sanitize_sample(raw_sample);
            if was_sanitized {
                self.sanitized_sample_count = self.sanitized_sample_count.saturating_add(1);
            }

            let calving_out = self
                .filters
                .calving
                .process_sample(&mut self.calving_bp_state, sample);
            let tremor_out = self
                .filters
                .tremor
                .process_sample(&mut self.tremor_bp_state, sample);
            let icequake_out = self
                .filters
                .icequake
                .process_sample(&mut self.icequake_bp_state, sample);
            let permafrost_out = self
                .filters
                .permafrost
                .process_sample(&mut self.permafrost_hp_state, sample);

            let calving_sq = calving_out * calving_out;
            let tremor_sq = tremor_out * tremor_out;
            let icequake_sq = icequake_out * icequake_out;
            let permafrost_sq = permafrost_out * permafrost_out;

            calving_sum_sq += calving_sq as f64;
            tremor_sum_sq += tremor_sq as f64;
            icequake_sum_sq += icequake_sq as f64;
            permafrost_sum_sq += permafrost_sq as f64;

            self.calving_energy_accumulator =
                flush_denormal(self.calving_energy_accumulator + calving_sq);

            let ratio = update_sta_lta(
                icequake_sq,
                &mut self.sta_energy,
                &mut self.lta_energy,
                self.config.sta_alpha,
                self.config.lta_alpha,
            );
            last_sta_lta_ratio = ratio;
            if ratio >= self.config.sta_lta_trigger_threshold {
                impulse_detected = true;
            }

            for k in 0..CRYO_SPECTRUM_BINS {
                let bin_out =
                    self.filters.spectrum[k].process_sample(&mut self.spectrum_states[k], sample);
                let bin_sq = bin_out * bin_out;
                let updated = (1.0 - SPECTRUM_EMA_ALPHA) * self.band_power_ema[k]
                    + SPECTRUM_EMA_ALPHA * bin_sq;
                self.band_power_ema[k] = flush_denormal(updated);
            }

            self.processed_samples = self.processed_samples.saturating_add(1);
        }

        let inv_n = 1.0 / (seismic_acoustic_in.len() as f64);
        let calving_power = (calving_sum_sq * inv_n) as f32;
        let tremor_power = (tremor_sum_sq * inv_n) as f32;
        let icequake_power = (icequake_sum_sq * inv_n) as f32;
        let permafrost_power = (permafrost_sum_sq * inv_n) as f32;

        let (spectrum_bins_dbfs, spectral_centroid_hz, spectral_flatness) =
            compute_spectral_features(&self.band_power_ema, &self.filters.spectrum_centers_hz);
        let tremor_active = is_tremor_active(
            spectral_flatness,
            tremor_power,
            self.config.tremor_flatness_threshold,
        );

        Ok(CryoRtTelemetry {
            calving_band_rms_dbfs: power_to_dbfs(calving_power),
            tremor_band_rms_dbfs: power_to_dbfs(tremor_power),
            icequake_band_rms_dbfs: power_to_dbfs(icequake_power),
            permafrost_ae_rms_dbfs: power_to_dbfs(permafrost_power),
            sta_lta_ratio: last_sta_lta_ratio,
            spectral_centroid_hz,
            spectral_flatness,
            icequake_impulse_detected: impulse_detected,
            calving_energy_accumulator: self.calving_energy_accumulator,
            tremor_active,
            spectrum_bins_dbfs,
            sanitized_sample_count: self.sanitized_sample_count,
            processed_samples: self.processed_samples,
        })
    }
}

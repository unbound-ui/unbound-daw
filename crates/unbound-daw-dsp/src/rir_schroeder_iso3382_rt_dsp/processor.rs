use super::config::{
    DSP_OCTAVE_BANDS, ENERGY_EPSILON, FLOOR_DB, MAX_EDC_BINS, RirAnalyzerDspConfig,
    RirBandTelemetry, RirDspError, sanitize_sample, validate_config,
};
use super::octave_bank::OctaveBankCoeffs;
use super::schroeder::{compute_edc_curve_db, estimate_rt60_from_edc, rebin_energy_halves};

pub struct RirSchroederRtEngine {
    config: RirAnalyzerDspConfig,
    coeffs: OctaveBankCoeffs,
    biquad_z1: [f32; DSP_OCTAVE_BANDS],
    biquad_z2: [f32; DSP_OCTAVE_BANDS],
    total_energy: [f64; DSP_OCTAVE_BANDS],
    early_50_energy: [f64; DSP_OCTAVE_BANDS],
    early_80_energy: [f64; DSP_OCTAVE_BANDS],
    weighted_time_energy: [f64; DSP_OCTAVE_BANDS],
    peak_energy: [f64; DSP_OCTAVE_BANDS],
    bin_energy: [[f64; MAX_EDC_BINS]; DSP_OCTAVE_BANDS],
    bin_width_frames: u64,
    early_50_frames: u64,
    early_80_frames: u64,
    inv_sample_rate_s: f64,
    processed_frames: u64,
    sanitized_sample_count: u32,
}

impl RirSchroederRtEngine {
    pub fn new(config: RirAnalyzerDspConfig) -> Result<Self, RirDspError> {
        validate_config(config)?;
        let fs = f64::from(config.sample_rate_hz);
        let coeffs = OctaveBankCoeffs::from_sample_rate(config.sample_rate_hz);
        let early_50_frames = (f64::from(config.early_c50_ms) * 0.001 * fs).round() as u64;
        let early_80_frames = (f64::from(config.early_c80_ms) * 0.001 * fs).round() as u64;
        Ok(Self {
            config,
            coeffs,
            biquad_z1: [0.0; DSP_OCTAVE_BANDS],
            biquad_z2: [0.0; DSP_OCTAVE_BANDS],
            total_energy: [0.0; DSP_OCTAVE_BANDS],
            early_50_energy: [0.0; DSP_OCTAVE_BANDS],
            early_80_energy: [0.0; DSP_OCTAVE_BANDS],
            weighted_time_energy: [0.0; DSP_OCTAVE_BANDS],
            peak_energy: [0.0; DSP_OCTAVE_BANDS],
            bin_energy: [[0.0; MAX_EDC_BINS]; DSP_OCTAVE_BANDS],
            bin_width_frames: 1,
            early_50_frames,
            early_80_frames,
            inv_sample_rate_s: 1.0 / fs,
            processed_frames: 0,
            sanitized_sample_count: 0,
        })
    }

    pub fn reset(&mut self) {
        self.biquad_z1 = [0.0; DSP_OCTAVE_BANDS];
        self.biquad_z2 = [0.0; DSP_OCTAVE_BANDS];
        self.total_energy = [0.0; DSP_OCTAVE_BANDS];
        self.early_50_energy = [0.0; DSP_OCTAVE_BANDS];
        self.early_80_energy = [0.0; DSP_OCTAVE_BANDS];
        self.weighted_time_energy = [0.0; DSP_OCTAVE_BANDS];
        self.peak_energy = [0.0; DSP_OCTAVE_BANDS];
        self.bin_energy = [[0.0; MAX_EDC_BINS]; DSP_OCTAVE_BANDS];
        self.bin_width_frames = 1;
        self.processed_frames = 0;
        self.sanitized_sample_count = 0;
    }

    pub fn ingest_rir_block(&mut self, samples: &[f32]) -> Result<(), RirDspError> {
        if samples.is_empty() {
            return Err(RirDspError::EmptyInputBlock);
        }
        let max_bins_u64 = MAX_EDC_BINS as u64;
        for sample in samples {
            let clean = sanitize_sample(*sample, &mut self.sanitized_sample_count);
            let band_outputs =
                self.coeffs
                    .process_sample(clean, &mut self.biquad_z1, &mut self.biquad_z2);
            let frame_idx = self.processed_frames;
            while frame_idx / self.bin_width_frames >= max_bins_u64 {
                rebin_energy_halves(&mut self.bin_energy);
                self.bin_width_frames = self.bin_width_frames.saturating_mul(2);
            }
            let bin_idx = (frame_idx / self.bin_width_frames) as usize;
            let time_s = (frame_idx as f64) * self.inv_sample_rate_s;
            let in_c50 = frame_idx <= self.early_50_frames;
            let in_c80 = frame_idx <= self.early_80_frames;

            let mut band = 0usize;
            while band < DSP_OCTAVE_BANDS {
                let val = f64::from(band_outputs[band]);
                let energy = val * val;
                self.total_energy[band] += energy;
                if in_c50 {
                    self.early_50_energy[band] += energy;
                }
                if in_c80 {
                    self.early_80_energy[band] += energy;
                }
                self.weighted_time_energy[band] += time_s * energy;
                if energy > self.peak_energy[band] {
                    self.peak_energy[band] = energy;
                }
                self.bin_energy[band][bin_idx] += energy;
                band += 1;
            }
            self.processed_frames = frame_idx.saturating_add(1);
        }
        Ok(())
    }

    pub fn snapshot_telemetry(&self) -> RirBandTelemetry {
        let mut band_energy_dbfs = [FLOOR_DB; DSP_OCTAVE_BANDS];
        let mut estimated_edt_s = [0.0f32; DSP_OCTAVE_BANDS];
        let mut estimated_t20_s = [0.0f32; DSP_OCTAVE_BANDS];
        let mut estimated_t30_s = [0.0f32; DSP_OCTAVE_BANDS];
        let mut clarity_c80_db = [0.0f32; DSP_OCTAVE_BANDS];
        let mut definition_d50_ratio = [0.0f32; DSP_OCTAVE_BANDS];
        let mut center_time_ts_ms = [0.0f32; DSP_OCTAVE_BANDS];
        let mut peak_to_noise_inr_db = [0.0f32; DSP_OCTAVE_BANDS];
        let mut edc_curve_db = [[FLOOR_DB; MAX_EDC_BINS]; DSP_OCTAVE_BANDS];

        let frames_f64 = self.processed_frames.max(1) as f64;
        let used_bins = if self.processed_frames == 0 {
            0usize
        } else {
            (((self.processed_frames - 1) / self.bin_width_frames) as usize + 1).min(MAX_EDC_BINS)
        };
        let bin_dt_s = (self.bin_width_frames as f64) * self.inv_sample_rate_s;
        let noise_floor_db = f64::from(self.config.noise_floor_dbfs);

        let mut band = 0usize;
        while band < DSP_OCTAVE_BANDS {
            let total = self.total_energy[band];
            if total > ENERGY_EPSILON {
                let mean_energy = (total / frames_f64).max(1.0e-12);
                band_energy_dbfs[band] = ((10.0 * mean_energy.log10()) as f32).clamp(FLOOR_DB, 0.0);

                let early_80 = self.early_80_energy[band];
                let late_80 = (total - early_80).max(ENERGY_EPSILON);
                let c80_ratio = (early_80.max(ENERGY_EPSILON) / late_80).max(1.0e-12);
                clarity_c80_db[band] = ((10.0 * c80_ratio.log10()) as f32).clamp(-60.0, 60.0);

                definition_d50_ratio[band] =
                    ((self.early_50_energy[band] / total) as f32).clamp(0.0, 1.0);

                center_time_ts_ms[band] =
                    ((self.weighted_time_energy[band] / total) * 1000.0).max(0.0) as f32;
            }

            if self.peak_energy[band] > ENERGY_EPSILON {
                let peak_db = 10.0 * self.peak_energy[band].log10();
                peak_to_noise_inr_db[band] = ((peak_db - noise_floor_db) as f32).clamp(0.0, 120.0);
            }

            let curve = compute_edc_curve_db(&self.bin_energy[band], used_bins);
            edc_curve_db[band] = curve;
            estimated_edt_s[band] = estimate_rt60_from_edc(&curve, used_bins, bin_dt_s, 0.0, -10.0);
            estimated_t20_s[band] =
                estimate_rt60_from_edc(&curve, used_bins, bin_dt_s, -5.0, -25.0);
            estimated_t30_s[band] =
                estimate_rt60_from_edc(&curve, used_bins, bin_dt_s, -5.0, -35.0);
            band += 1;
        }

        RirBandTelemetry {
            band_energy_dbfs,
            estimated_edt_s,
            estimated_t20_s,
            estimated_t30_s,
            clarity_c80_db,
            definition_d50_ratio,
            center_time_ts_ms,
            peak_to_noise_inr_db,
            edc_curve_db,
            sanitized_sample_count: self.sanitized_sample_count,
        }
    }
}

use core::f32::consts::TAU;

use super::config::{
    CAMPBELL_FREQ_BINS, MAX_RT_TRACKED_ORDERS, NvhOrderDspConfig, NvhOrderDspError,
    NvhOrderTelemetry, SILENCE_FLOOR_DBFS, flush_nvh_denormal, sanitize_sample, validate_config,
};
use super::order_tracker::{
    compute_iq_lp_coeff, linear_amplitude_to_dbfs, map_freq_to_campbell_bin, order_frequency_hz,
};
use super::tacho::TachoTracker;

pub struct NvhOrderCampbellRtProcessor {
    config: NvhOrderDspConfig,
    tacho: TachoTracker,
    iq_lp_coeff: f32,
    phases_rad: [f32; MAX_RT_TRACKED_ORDERS],
    iq_real: [f32; MAX_RT_TRACKED_ORDERS],
    iq_imag: [f32; MAX_RT_TRACKED_ORDERS],
    iq_real_stage2: [f32; MAX_RT_TRACKED_ORDERS],
    iq_imag_stage2: [f32; MAX_RT_TRACKED_ORDERS],
    processed_samples: u64,
}

impl NvhOrderCampbellRtProcessor {
    pub fn new(config: NvhOrderDspConfig) -> Result<Self, NvhOrderDspError> {
        validate_config(&config)?;
        let tacho = TachoTracker::new(
            config.sample_rate_hz,
            config.tacho_pulses_per_rev,
            config.rpm_smoothing_alpha,
        );
        let iq_lp_coeff = compute_iq_lp_coeff(config.sample_rate_hz);
        Ok(Self {
            config,
            tacho,
            iq_lp_coeff,
            phases_rad: [0.0; MAX_RT_TRACKED_ORDERS],
            iq_real: [0.0; MAX_RT_TRACKED_ORDERS],
            iq_imag: [0.0; MAX_RT_TRACKED_ORDERS],
            iq_real_stage2: [0.0; MAX_RT_TRACKED_ORDERS],
            iq_imag_stage2: [0.0; MAX_RT_TRACKED_ORDERS],
            processed_samples: 0,
        })
    }

    pub fn reset(&mut self) {
        self.tacho.reset();
        self.phases_rad = [0.0; MAX_RT_TRACKED_ORDERS];
        self.iq_real = [0.0; MAX_RT_TRACKED_ORDERS];
        self.iq_imag = [0.0; MAX_RT_TRACKED_ORDERS];
        self.iq_real_stage2 = [0.0; MAX_RT_TRACKED_ORDERS];
        self.iq_imag_stage2 = [0.0; MAX_RT_TRACKED_ORDERS];
        self.processed_samples = 0;
    }

    pub fn process_block(
        &mut self,
        audio_in: &[f32],
        tacho_in: &[f32],
    ) -> Result<NvhOrderTelemetry, NvhOrderDspError> {
        if audio_in.len() != tacho_in.len() {
            return Err(NvhOrderDspError::BufferLengthMismatch);
        }

        let mut sanitized_sample_count: u32 = 0;
        let active_count = self.config.active_order_count;
        let sr = self.config.sample_rate_hz;
        let alpha = self.iq_lp_coeff;
        let one_minus_alpha = 1.0 - alpha;

        for idx in 0..audio_in.len() {
            let audio = sanitize_sample(audio_in[idx], &mut sanitized_sample_count);
            let tacho = sanitize_sample(tacho_in[idx], &mut sanitized_sample_count);
            let rpm = self.tacho.process_sample(tacho);

            for order_idx in 0..active_count {
                let order_ratio = self.config.tracked_orders[order_idx];
                let freq_hz = order_frequency_hz(rpm, order_ratio, sr);
                if freq_hz > 0.0 {
                    let phase_inc = TAU * freq_hz / sr;
                    let mut next_phase = self.phases_rad[order_idx] + phase_inc;
                    if next_phase >= TAU {
                        next_phase -= TAU;
                    }
                    self.phases_rad[order_idx] = next_phase;

                    let (sin_p, cos_p) = next_phase.sin_cos();
                    let mix_i = 2.0 * audio * cos_p;
                    let mix_q = -2.0 * audio * sin_p;

                    let s1_i = flush_nvh_denormal(
                        one_minus_alpha * self.iq_real[order_idx] + alpha * mix_i,
                    );
                    let s1_q = flush_nvh_denormal(
                        one_minus_alpha * self.iq_imag[order_idx] + alpha * mix_q,
                    );
                    self.iq_real[order_idx] = s1_i;
                    self.iq_imag[order_idx] = s1_q;

                    let s2_i = flush_nvh_denormal(
                        one_minus_alpha * self.iq_real_stage2[order_idx] + alpha * s1_i,
                    );
                    let s2_q = flush_nvh_denormal(
                        one_minus_alpha * self.iq_imag_stage2[order_idx] + alpha * s1_q,
                    );
                    self.iq_real_stage2[order_idx] = s2_i;
                    self.iq_imag_stage2[order_idx] = s2_q;
                } else {
                    self.iq_real[order_idx] =
                        flush_nvh_denormal(one_minus_alpha * self.iq_real[order_idx]);
                    self.iq_imag[order_idx] =
                        flush_nvh_denormal(one_minus_alpha * self.iq_imag[order_idx]);
                    self.iq_real_stage2[order_idx] =
                        flush_nvh_denormal(one_minus_alpha * self.iq_real_stage2[order_idx]);
                    self.iq_imag_stage2[order_idx] =
                        flush_nvh_denormal(one_minus_alpha * self.iq_imag_stage2[order_idx]);
                }
            }
            self.processed_samples = self.processed_samples.saturating_add(1);
        }

        let smoothed_rpm = self.tacho.smoothed_rpm();
        let mut order_levels_dbfs = [SILENCE_FLOOR_DBFS; MAX_RT_TRACKED_ORDERS];
        let mut campbell_slice_dbfs = [SILENCE_FLOOR_DBFS; CAMPBELL_FREQ_BINS];
        let mut dominant_order_index: usize = 0;
        let mut dominant_level_dbfs = SILENCE_FLOOR_DBFS;

        for order_idx in 0..active_count {
            let re = self.iq_real_stage2[order_idx];
            let im = self.iq_imag_stage2[order_idx];
            let amp = (re * re + im * im).sqrt();
            let level = linear_amplitude_to_dbfs(amp);
            order_levels_dbfs[order_idx] = level;

            if order_idx == 0 || level > dominant_level_dbfs {
                dominant_level_dbfs = level;
                dominant_order_index = order_idx;
            }

            let freq_hz =
                order_frequency_hz(smoothed_rpm, self.config.tracked_orders[order_idx], sr);
            if freq_hz > 0.0 {
                let bin = map_freq_to_campbell_bin(freq_hz, sr);
                if level > campbell_slice_dbfs[bin] {
                    campbell_slice_dbfs[bin] = level;
                }
            }
        }

        let whine_alert_active = dominant_level_dbfs >= self.config.whine_alert_threshold_dbfs;

        Ok(NvhOrderTelemetry {
            smoothed_rpm,
            order_levels_dbfs,
            campbell_slice_dbfs,
            dominant_order_index,
            dominant_level_dbfs,
            whine_alert_active,
            sanitized_sample_count,
            processed_samples: self.processed_samples,
        })
    }
}

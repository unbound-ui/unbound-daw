use super::config::{
    KILN_DENORMAL_FLOOR, KILN_RT_MAX_FRAMES, KILN_RT_SPECTRUM_BINS, KilnRtDspConfig,
    KilnRtDspError, KilnRtTelemetry, validate_config,
};
use super::filters::{
    BiquadCoeffs, build_spectrum_goertzel_coeffs, flush_denormal, goertzel_block_power,
    power_to_db, process_biquad_cascade, sanitize_sample,
};

const ENV_ATTACK_ALPHA: f32 = 0.45;
const ENV_RELEASE_ALPHA: f32 = 0.04;
const NOISE_FLOOR_MIN: f32 = 1.0e-4;
const PULSE_HYSTERESIS_RATIO: f32 = 0.5;
const SPECTRUM_EMA_ALPHA: f32 = 0.35;
const MAX_CREST_FACTOR: f32 = 1_000.0;

#[derive(Debug, Clone, Copy)]
pub struct KilnSpallBurnerRtProcessor {
    config: KilnRtDspConfig,
    spall_bp_state: [f32; 4],
    burner_lp_state: [f32; 4],
    spall_env: f32,
    spall_noise_floor: f32,
    in_spall_pulse: bool,
    band_power_ema: [f32; KILN_RT_SPECTRUM_BINS],
    sanitized_sample_count: u32,
    overrun_count: u64,
    processed_samples: u64,
    spall_hp_coeffs: BiquadCoeffs,
    spall_lp_coeffs: BiquadCoeffs,
    burner_lp_coeffs: BiquadCoeffs,
    spectrum_goertzel_coeffs: [f32; KILN_RT_SPECTRUM_BINS],
}

impl KilnSpallBurnerRtProcessor {
    pub fn new(config: KilnRtDspConfig) -> Result<Self, KilnRtDspError> {
        validate_config(&config)?;
        let spall_hp_coeffs = BiquadCoeffs::highpass(config.sample_rate_hz, config.spall_bp_low_hz);
        let spall_lp_coeffs = BiquadCoeffs::lowpass(config.sample_rate_hz, config.spall_bp_high_hz);
        let burner_lp_coeffs =
            BiquadCoeffs::lowpass(config.sample_rate_hz, config.burner_rumble_high_hz);
        let spectrum_goertzel_coeffs = build_spectrum_goertzel_coeffs(config.sample_rate_hz);

        Ok(Self {
            config,
            spall_bp_state: [0.0; 4],
            burner_lp_state: [0.0; 4],
            spall_env: 0.0,
            spall_noise_floor: NOISE_FLOOR_MIN,
            in_spall_pulse: false,
            band_power_ema: [0.0; KILN_RT_SPECTRUM_BINS],
            sanitized_sample_count: 0,
            overrun_count: 0,
            processed_samples: 0,
            spall_hp_coeffs,
            spall_lp_coeffs,
            burner_lp_coeffs,
            spectrum_goertzel_coeffs,
        })
    }

    pub fn reset(&mut self) {
        self.spall_bp_state = [0.0; 4];
        self.burner_lp_state = [0.0; 4];
        self.spall_env = 0.0;
        self.spall_noise_floor = NOISE_FLOOR_MIN;
        self.in_spall_pulse = false;
        self.band_power_ema = [0.0; KILN_RT_SPECTRUM_BINS];
        self.sanitized_sample_count = 0;
        self.overrun_count = 0;
        self.processed_samples = 0;
    }

    pub fn process_dual_block(
        &mut self,
        shell_ae_in: &[f32],
        burner_mic_in: &[f32],
    ) -> Result<KilnRtTelemetry, KilnRtDspError> {
        if shell_ae_in.is_empty() || shell_ae_in.len() != burner_mic_in.len() {
            return Err(KilnRtDspError::InvalidDualChannelBuffer);
        }

        let frames = if shell_ae_in.len() > KILN_RT_MAX_FRAMES {
            self.overrun_count = self.overrun_count.saturating_add(1);
            KILN_RT_MAX_FRAMES
        } else {
            shell_ae_in.len()
        };

        let mut burner_clean_buf = [0.0_f32; KILN_RT_MAX_FRAMES];
        let mut spall_sum_sq = 0.0_f32;
        let mut spall_peak = 0.0_f32;
        let mut spall_event_count_block = 0_u32;
        let mut burner_sum_sq = 0.0_f32;

        let alpha = self.config.noise_floor_alpha;
        let one_minus_alpha = 1.0 - alpha;

        let mut idx = 0_usize;
        while idx < frames {
            let (shell_clean, shell_sanitized) = sanitize_sample(shell_ae_in[idx]);
            let (burner_clean, burner_sanitized) = sanitize_sample(burner_mic_in[idx]);
            if shell_sanitized {
                self.sanitized_sample_count = self.sanitized_sample_count.saturating_add(1);
            }
            if burner_sanitized {
                self.sanitized_sample_count = self.sanitized_sample_count.saturating_add(1);
            }
            burner_clean_buf[idx] = burner_clean;

            let spall_bp = process_biquad_cascade(
                &self.spall_hp_coeffs,
                &self.spall_lp_coeffs,
                &mut self.spall_bp_state,
                shell_clean,
            );
            let spall_abs = spall_bp.abs();
            spall_sum_sq += spall_bp * spall_bp;
            if spall_abs > spall_peak {
                spall_peak = spall_abs;
            }

            if spall_abs > self.spall_env {
                self.spall_env = flush_denormal(
                    self.spall_env + ENV_ATTACK_ALPHA * (spall_abs - self.spall_env),
                );
            } else {
                self.spall_env = flush_denormal(
                    self.spall_env + ENV_RELEASE_ALPHA * (spall_abs - self.spall_env),
                );
            }

            let prev_floor_ref = self.spall_noise_floor.max(NOISE_FLOOR_MIN);
            if !self.in_spall_pulse {
                self.spall_noise_floor =
                    flush_denormal(self.spall_noise_floor * one_minus_alpha + spall_abs * alpha);
            } else {
                let slow_alpha = alpha * 0.25;
                let capped_input = spall_abs.min(prev_floor_ref * 1.5);
                self.spall_noise_floor = flush_denormal(
                    self.spall_noise_floor * (1.0 - slow_alpha) + capped_input * slow_alpha,
                );
            }

            let floor_ref = self.spall_noise_floor.max(NOISE_FLOOR_MIN);
            let trigger_level = floor_ref * self.config.spall_crest_threshold;
            let release_level = trigger_level * PULSE_HYSTERESIS_RATIO;

            if !self.in_spall_pulse && self.spall_env >= trigger_level {
                self.in_spall_pulse = true;
                spall_event_count_block = spall_event_count_block.saturating_add(1);
            } else if self.in_spall_pulse && self.spall_env <= release_level {
                self.in_spall_pulse = false;
            }

            let burner_lp = process_biquad_cascade(
                &self.burner_lp_coeffs,
                &self.burner_lp_coeffs,
                &mut self.burner_lp_state,
                burner_clean,
            );
            burner_sum_sq += burner_lp * burner_lp;

            idx += 1;
        }

        let inv_frames = 1.0 / (frames as f32);
        let spall_band_rms = flush_denormal((spall_sum_sq * inv_frames).sqrt());
        let spall_peak_impact = flush_denormal(spall_peak);
        let spall_crest_factor = if spall_band_rms > KILN_DENORMAL_FLOOR {
            (spall_peak_impact / spall_band_rms).min(MAX_CREST_FACTOR)
        } else {
            0.0
        };
        let burner_band_rms = flush_denormal((burner_sum_sq * inv_frames).sqrt());
        let burner_surge_flag = burner_band_rms >= self.config.burner_surge_rms_threshold;

        let active_burner = &burner_clean_buf[..frames];
        let mut spectrum_bins_db = [0.0_f32; KILN_RT_SPECTRUM_BINS];
        let mut bin = 0_usize;
        while bin < KILN_RT_SPECTRUM_BINS {
            let block_power =
                goertzel_block_power(active_burner, self.spectrum_goertzel_coeffs[bin]);
            let smoothed = flush_denormal(
                self.band_power_ema[bin] * (1.0 - SPECTRUM_EMA_ALPHA)
                    + block_power * SPECTRUM_EMA_ALPHA,
            );
            self.band_power_ema[bin] = smoothed;
            spectrum_bins_db[bin] = power_to_db(smoothed);
            bin += 1;
        }

        self.processed_samples = self.processed_samples.saturating_add(frames as u64);

        Ok(KilnRtTelemetry {
            spall_band_rms,
            spall_peak_impact,
            spall_crest_factor,
            spall_event_count_block,
            burner_band_rms,
            burner_surge_flag,
            spectrum_bins_db,
            sanitized_sample_count: self.sanitized_sample_count,
            overrun_count: self.overrun_count,
            processed_samples: self.processed_samples,
        })
    }
}

use super::config::{
    MAGQUENCH_DENORMAL_FLOOR, MAGQUENCH_RT_MAX_FRAMES, MAGQUENCH_RT_SPECTRUM_BINS,
    MagquenchRtConfig, MagquenchRtDspError, MagquenchRtTelemetry,
};
use super::filters::{
    BiquadCoeffs, build_goertzel_coeffs, design_highpass, design_lowpass, flush_denormal,
    linear_amp_to_db, power_to_db, process_cascade_4, sanitize_sample,
};

const ENV_ATTACK_ALPHA: f32 = 0.35;
const ENV_RELEASE_ALPHA: f32 = 0.04;
const SPECTRUM_EMA_ALPHA: f32 = 0.25;
const BURST_MIN_PEAK: f32 = 0.02;
const BURST_HYSTERESIS_RATIO: f32 = 0.5;

pub struct MagquenchRtProcessor {
    config: MagquenchRtConfig,
    ae_bp_state: [f32; 4],
    boiling_lp_state: [f32; 4],
    env_state: f32,
    floor_ema: f32,
    in_burst: bool,
    band_power_ema: [f32; MAGQUENCH_RT_SPECTRUM_BINS],
    sanitized_sample_count: u32,
    overrun_count: u64,
    processed_samples: u64,
    ae_hp_coeffs: BiquadCoeffs,
    ae_lp_coeffs: BiquadCoeffs,
    boiling_lp_coeffs: BiquadCoeffs,
    goertzel_coeffs: [f32; MAGQUENCH_RT_SPECTRUM_BINS],
}

impl MagquenchRtProcessor {
    pub fn new(config: MagquenchRtConfig) -> Result<Self, MagquenchRtDspError> {
        config.validate()?;
        let ae_hp_coeffs = design_highpass(config.sample_rate_hz, config.ae_bp_low_hz);
        let ae_lp_coeffs = design_lowpass(config.sample_rate_hz, config.ae_bp_high_hz);
        let boiling_lp_coeffs = design_lowpass(config.sample_rate_hz, config.boiling_band_high_hz);
        let goertzel_coeffs = build_goertzel_coeffs(config.sample_rate_hz);

        Ok(Self {
            config,
            ae_bp_state: [0.0; 4],
            boiling_lp_state: [0.0; 4],
            env_state: 0.0,
            floor_ema: 0.0,
            in_burst: false,
            band_power_ema: [0.0; MAGQUENCH_RT_SPECTRUM_BINS],
            sanitized_sample_count: 0,
            overrun_count: 0,
            processed_samples: 0,
            ae_hp_coeffs,
            ae_lp_coeffs,
            boiling_lp_coeffs,
            goertzel_coeffs,
        })
    }

    pub fn reset(&mut self) {
        self.ae_bp_state = [0.0; 4];
        self.boiling_lp_state = [0.0; 4];
        self.env_state = 0.0;
        self.floor_ema = 0.0;
        self.in_burst = false;
        self.band_power_ema = [0.0; MAGQUENCH_RT_SPECTRUM_BINS];
        self.sanitized_sample_count = 0;
        self.overrun_count = 0;
        self.processed_samples = 0;
    }

    pub fn process_dual_block(
        &mut self,
        coil_ae_a: &[f32],
        coil_ae_b: &[f32],
    ) -> Result<MagquenchRtTelemetry, MagquenchRtDspError> {
        if coil_ae_a.is_empty() || coil_ae_a.len() != coil_ae_b.len() {
            return Err(MagquenchRtDspError::InvalidDualChannelBuffer);
        }

        if coil_ae_a.len() > MAGQUENCH_RT_MAX_FRAMES {
            self.overrun_count = self.overrun_count.saturating_add(1);
        }
        let frames = coil_ae_a.len().min(MAGQUENCH_RT_MAX_FRAMES);

        let mut ae_filtered = [0.0_f32; MAGQUENCH_RT_MAX_FRAMES];
        let mut goertzel_s1 = [0.0_f32; MAGQUENCH_RT_SPECTRUM_BINS];
        let mut goertzel_s2 = [0.0_f32; MAGQUENCH_RT_SPECTRUM_BINS];

        let mut ae_sq_sum = 0.0_f32;
        let mut boil_sq_sum = 0.0_f32;
        let mut ae_peak = 0.0_f32;

        for idx in 0..frames {
            let (sa, bad_a) = sanitize_sample(coil_ae_a[idx]);
            let (sb, bad_b) = sanitize_sample(coil_ae_b[idx]);
            if bad_a {
                self.sanitized_sample_count = self.sanitized_sample_count.saturating_add(1);
            }
            if bad_b {
                self.sanitized_sample_count = self.sanitized_sample_count.saturating_add(1);
            }

            let combined = flush_denormal(0.5 * (sa + sb));
            let ae_sample = process_cascade_4(
                &self.ae_hp_coeffs,
                &self.ae_lp_coeffs,
                &mut self.ae_bp_state,
                combined,
            );
            let boil_sample = process_cascade_4(
                &self.boiling_lp_coeffs,
                &self.boiling_lp_coeffs,
                &mut self.boiling_lp_state,
                combined,
            );

            ae_filtered[idx] = ae_sample;
            ae_sq_sum += ae_sample * ae_sample;
            boil_sq_sum += boil_sample * boil_sample;
            let abs_ae = ae_sample.abs();
            if abs_ae > ae_peak {
                ae_peak = abs_ae;
            }

            for bin in 0..MAGQUENCH_RT_SPECTRUM_BINS {
                let s0 = flush_denormal(
                    combined + self.goertzel_coeffs[bin] * goertzel_s1[bin] - goertzel_s2[bin],
                );
                goertzel_s2[bin] = goertzel_s1[bin];
                goertzel_s1[bin] = s0;
            }
        }

        let inv_frames = 1.0 / (frames as f32);
        let ae_band_rms = flush_denormal((ae_sq_sum * inv_frames).sqrt());
        let ae_peak_amplitude = flush_denormal(ae_peak);
        let ae_crest_factor = if ae_band_rms > MAGQUENCH_DENORMAL_FLOOR {
            flush_denormal(ae_peak_amplitude / ae_band_rms)
        } else {
            0.0
        };

        let trigger_level = (ae_band_rms * self.config.burst_crest_threshold).max(BURST_MIN_PEAK);
        let release_level = trigger_level * BURST_HYSTERESIS_RATIO;
        let mut burst_count_block = 0_u32;

        for &ae_sample in ae_filtered.iter().take(frames) {
            let abs_ae = ae_sample.abs();
            let alpha = if abs_ae > self.env_state {
                ENV_ATTACK_ALPHA
            } else {
                ENV_RELEASE_ALPHA
            };
            self.env_state = flush_denormal(alpha * abs_ae + (1.0 - alpha) * self.env_state);

            if !self.in_burst && abs_ae >= trigger_level {
                self.in_burst = true;
                burst_count_block = burst_count_block.saturating_add(1);
            } else if self.in_burst && self.env_state < release_level {
                self.in_burst = false;
            }
        }

        let boil_rms = flush_denormal((boil_sq_sum * inv_frames).sqrt());
        let floor_alpha = self.config.floor_ema_alpha;
        self.floor_ema =
            flush_denormal(floor_alpha * boil_rms + (1.0 - floor_alpha) * self.floor_ema);
        let boiling_floor_db = linear_amp_to_db(self.floor_ema);
        let boiling_onset_flag = boiling_floor_db >= self.config.boiling_floor_threshold_db;

        let norm_scale = (inv_frames * inv_frames) * 2.0;
        let mut spectrum_bins_db = [0.0_f32; MAGQUENCH_RT_SPECTRUM_BINS];
        for bin in 0..MAGQUENCH_RT_SPECTRUM_BINS {
            let s1 = goertzel_s1[bin];
            let s2 = goertzel_s2[bin];
            let raw_power = (s1 * s1 + s2 * s2 - self.goertzel_coeffs[bin] * s1 * s2).max(0.0);
            let norm_power = flush_denormal(raw_power * norm_scale);
            self.band_power_ema[bin] = flush_denormal(
                SPECTRUM_EMA_ALPHA * norm_power
                    + (1.0 - SPECTRUM_EMA_ALPHA) * self.band_power_ema[bin],
            );
            spectrum_bins_db[bin] = power_to_db(self.band_power_ema[bin]);
        }

        self.processed_samples = self.processed_samples.saturating_add(frames as u64);

        Ok(MagquenchRtTelemetry {
            ae_band_rms,
            ae_peak_amplitude,
            ae_crest_factor,
            burst_count_block,
            boiling_floor_db,
            boiling_onset_flag,
            spectrum_bins_db,
            sanitized_sample_count: self.sanitized_sample_count,
            overrun_count: self.overrun_count,
            processed_samples: self.processed_samples,
        })
    }
}

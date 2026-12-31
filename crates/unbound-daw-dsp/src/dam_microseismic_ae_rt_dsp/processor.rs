use super::filter::{
    butterworth_highpass, butterworth_lowpass, compute_spectrum_bin_freqs, goertzel_bin_power,
    power_to_db, process_biquad, process_seepage_bandpass,
};
use super::types::{
    DAM_DENORMAL_FLOOR, DAM_RT_RING_CAPACITY, DAM_SEEPAGE_HIGH_HZ, DAM_SEEPAGE_LOW_HZ,
    DAM_SPECTRUM_BINS, DamRtDspConfig, DamRtDspError, DamRtTelemetry, flush_denormal,
    sanitize_sample, validate_config,
};

const AE_HIGHPASS_HZ: f32 = 20.0;
const BAND_EMA_ALPHA: f32 = 0.35;
const AE_ACTIVITY_THRESHOLD: f32 = 1.0e-6;

pub struct DamMicroseismicAeRtProcessor {
    config: DamRtDspConfig,
    seepage_bp_state: [f32; 4],
    ae_hp_state: [f32; 2],
    sta_energy: f32,
    lta_energy: f32,
    ring_energy: [f32; DAM_RT_RING_CAPACITY],
    ring_cursor: usize,
    band_ema: [f32; DAM_SPECTRUM_BINS],
    sanitized_sample_count: u32,
    processed_samples: u64,
}

impl DamMicroseismicAeRtProcessor {
    pub fn new(config: DamRtDspConfig) -> Result<Self, DamRtDspError> {
        validate_config(&config)?;
        Ok(Self {
            config,
            seepage_bp_state: [0.0; 4],
            ae_hp_state: [0.0; 2],
            sta_energy: 0.0,
            lta_energy: 0.0,
            ring_energy: [0.0; DAM_RT_RING_CAPACITY],
            ring_cursor: 0,
            band_ema: [0.0; DAM_SPECTRUM_BINS],
            sanitized_sample_count: 0,
            processed_samples: 0,
        })
    }

    pub fn reset(&mut self) {
        self.seepage_bp_state = [0.0; 4];
        self.ae_hp_state = [0.0; 2];
        self.sta_energy = 0.0;
        self.lta_energy = 0.0;
        self.ring_energy = [0.0; DAM_RT_RING_CAPACITY];
        self.ring_cursor = 0;
        self.band_ema = [0.0; DAM_SPECTRUM_BINS];
        self.sanitized_sample_count = 0;
        self.processed_samples = 0;
    }

    fn sum_recent_ring(&self, window_len: usize) -> f32 {
        let count = (self.processed_samples as usize)
            .min(window_len)
            .min(DAM_RT_RING_CAPACITY);
        let mut total = 0.0_f32;
        for offset in 1..=count {
            let idx = (self.ring_cursor + DAM_RT_RING_CAPACITY - offset) % DAM_RT_RING_CAPACITY;
            total += self.ring_energy[idx];
        }
        flush_denormal(total.max(0.0))
    }

    pub fn process_block(&mut self, samples: &[f32]) -> Result<DamRtTelemetry, DamRtDspError> {
        if samples.is_empty() {
            return Err(DamRtDspError::EmptyInputBuffer);
        }

        let fs = self.config.sample_rate_hz;
        let seepage_hp = butterworth_highpass(fs, DAM_SEEPAGE_LOW_HZ);
        let seepage_lp = butterworth_lowpass(fs, DAM_SEEPAGE_HIGH_HZ);
        let ae_hp = butterworth_highpass(fs, AE_HIGHPASS_HZ);

        let sta_len = self.config.sta_window_samples.min(DAM_RT_RING_CAPACITY);
        let lta_len = self.config.lta_window_samples;
        let use_ring_lta = lta_len <= DAM_RT_RING_CAPACITY;
        let lta_ema_alpha = 1.0 / (lta_len as f32);

        let mut seepage_sq_sum = 0.0_f32;
        let mut ae_sq_sum = 0.0_f32;
        let mut peak_sta_lta_ratio = 0.0_f32;

        let mut peak_ae_abs = 0.0_f32;
        let mut peak_ae_idx = 0_usize;
        let mut positive_crossings = 0_u32;
        let mut prev_ae = 0.0_f32;

        for (idx, &raw) in samples.iter().enumerate() {
            let (clean, sanitized) = sanitize_sample(raw);
            if sanitized {
                self.sanitized_sample_count = self.sanitized_sample_count.saturating_add(1);
            }

            let y_seep = process_seepage_bandpass(
                &seepage_hp,
                &seepage_lp,
                &mut self.seepage_bp_state,
                clean,
            );
            let y_ae = process_biquad(&ae_hp, &mut self.ae_hp_state, clean);

            seepage_sq_sum += y_seep * y_seep;
            let ae_energy = flush_denormal(y_ae * y_ae);
            ae_sq_sum += ae_energy;

            let ae_abs = y_ae.abs();
            if ae_abs > peak_ae_abs {
                peak_ae_abs = ae_abs;
                peak_ae_idx = idx;
            }
            if idx > 0 && prev_ae <= 0.0 && y_ae > AE_ACTIVITY_THRESHOLD {
                positive_crossings = positive_crossings.saturating_add(1);
            }
            prev_ae = y_ae;

            if self.processed_samples >= sta_len as u64 {
                let old_sta_idx =
                    (self.ring_cursor + DAM_RT_RING_CAPACITY - sta_len) % DAM_RT_RING_CAPACITY;
                self.sta_energy =
                    flush_denormal((self.sta_energy - self.ring_energy[old_sta_idx]).max(0.0));
            }
            if use_ring_lta && self.processed_samples >= lta_len as u64 {
                let old_lta_idx =
                    (self.ring_cursor + DAM_RT_RING_CAPACITY - lta_len) % DAM_RT_RING_CAPACITY;
                self.lta_energy =
                    flush_denormal((self.lta_energy - self.ring_energy[old_lta_idx]).max(0.0));
            }

            self.ring_energy[self.ring_cursor] = ae_energy;
            self.ring_cursor = (self.ring_cursor + 1) % DAM_RT_RING_CAPACITY;
            self.sta_energy = flush_denormal(self.sta_energy + ae_energy);

            if use_ring_lta {
                self.lta_energy = flush_denormal(self.lta_energy + ae_energy);
            } else if self.processed_samples == 0 {
                self.lta_energy = ae_energy;
            } else {
                self.lta_energy = flush_denormal(
                    self.lta_energy * (1.0 - lta_ema_alpha) + ae_energy * lta_ema_alpha,
                );
            }

            self.processed_samples = self.processed_samples.saturating_add(1);

            let sta_count = (self.processed_samples.min(sta_len as u64)) as f32;
            let sta_mean = self.sta_energy / sta_count;
            let lta_mean = if use_ring_lta {
                let lta_count = (self.processed_samples.min(lta_len as u64)) as f32;
                self.lta_energy / lta_count
            } else {
                self.lta_energy
            };

            let ratio = if lta_mean > DAM_DENORMAL_FLOOR {
                sta_mean / lta_mean
            } else if sta_mean > DAM_DENORMAL_FLOOR {
                self.config.trigger_ratio
            } else {
                0.0
            };

            if ratio.is_finite() && ratio > peak_sta_lta_ratio {
                peak_sta_lta_ratio = ratio;
            }
        }

        self.sta_energy = self.sum_recent_ring(sta_len);
        if use_ring_lta {
            self.lta_energy = self.sum_recent_ring(lta_len);
        }

        let sample_count_f32 = samples.len() as f32;
        let seepage_band_rms = flush_denormal((seepage_sq_sum / sample_count_f32).sqrt());
        let microseismic_rms = flush_denormal((ae_sq_sum / sample_count_f32).sqrt());

        let mut onset_idx = peak_ae_idx;
        if peak_ae_abs > AE_ACTIVITY_THRESHOLD {
            let onset_threshold = peak_ae_abs * 0.1;
            let mut probe_state = [0.0_f32; 2];
            for (idx, &raw) in samples.iter().enumerate() {
                let (clean, _) = sanitize_sample(raw);
                let y = process_biquad(&ae_hp, &mut probe_state, clean);
                if y.abs() >= onset_threshold {
                    onset_idx = idx;
                    break;
                }
            }
        }

        let ra_value_estimate = if peak_ae_abs > AE_ACTIVITY_THRESHOLD {
            let rise_samples = peak_ae_idx.saturating_sub(onset_idx).saturating_add(1) as f32;
            let rise_ms = (rise_samples / fs) * 1_000.0;
            flush_denormal(rise_ms / peak_ae_abs)
        } else {
            0.0
        };

        let duration_s = sample_count_f32 / fs;
        let af_khz_estimate = if duration_s > 0.0 && peak_ae_abs > AE_ACTIVITY_THRESHOLD {
            flush_denormal((positive_crossings as f32) / duration_s / 1_000.0)
        } else {
            0.0
        };

        let bin_freqs = compute_spectrum_bin_freqs(fs);
        let mut spectrum_bins_db = [0.0_f32; DAM_SPECTRUM_BINS];
        for idx in 0..DAM_SPECTRUM_BINS {
            let inst_power = goertzel_bin_power(samples, fs, bin_freqs[idx]);
            let smoothed = flush_denormal(
                self.band_ema[idx] * (1.0 - BAND_EMA_ALPHA) + inst_power * BAND_EMA_ALPHA,
            );
            self.band_ema[idx] = smoothed;
            spectrum_bins_db[idx] = power_to_db(smoothed);
        }

        Ok(DamRtTelemetry {
            seepage_band_rms,
            microseismic_rms,
            sta_lta_ratio: flush_denormal(peak_sta_lta_ratio),
            ra_value_estimate,
            af_khz_estimate,
            ae_event_triggered: peak_sta_lta_ratio >= self.config.trigger_ratio,
            seepage_piping_active: seepage_band_rms >= self.config.seepage_alert_rms,
            spectrum_bins_db,
            sanitized_sample_count: self.sanitized_sample_count,
            processed_samples: self.processed_samples,
        })
    }
}

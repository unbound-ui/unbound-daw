use core::f32::consts::PI;

use super::config::{
    BESS_AE_BAND_COUNT, BESS_AE_WINDOW_LEN, BESS_DENORMAL_FLOOR, BessRtDspConfig, BessRtDspError,
    BessRtDspMetrics, validate_config,
};

const MAX_RATIO_CAP: f32 = 1.0e6;
const HALF_WINDOW_BINS: usize = BESS_AE_WINDOW_LEN / 2;

pub struct BessVentBoilingRtProcessor {
    config: BessRtDspConfig,
    ring: [f32; BESS_AE_WINDOW_LEN],
    write_idx: usize,
    baseline_rms: f32,
    band_power_ema: [f32; BESS_AE_BAND_COUNT],
}

fn sanitize_sample(sample: f32) -> (f32, bool) {
    if !sample.is_finite() || sample.is_subnormal() {
        return (0.0, true);
    }
    if sample != 0.0 && sample.abs() < BESS_DENORMAL_FLOOR {
        return (0.0, true);
    }
    if sample == 0.0 {
        return (0.0, false);
    }
    (sample, false)
}

fn flush_denormal(value: f32) -> f32 {
    if !value.is_finite() || value.is_subnormal() || value.abs() < BESS_DENORMAL_FLOOR {
        0.0
    } else {
        value
    }
}

fn band_index_for_freq(freq_hz: f32, hf_low_hz: f32, nyquist_hz: f32) -> usize {
    let low_mid = hf_low_hz * 0.5;
    let high_mid = hf_low_hz + (nyquist_hz - hf_low_hz) * 0.5;
    if freq_hz < low_mid {
        0
    } else if freq_hz < hf_low_hz {
        1
    } else if freq_hz < high_mid {
        2
    } else {
        3
    }
}

impl BessVentBoilingRtProcessor {
    pub const fn new(config: BessRtDspConfig) -> Self {
        Self {
            config,
            ring: [0.0; BESS_AE_WINDOW_LEN],
            write_idx: 0,
            baseline_rms: 0.0,
            band_power_ema: [0.0; BESS_AE_BAND_COUNT],
        }
    }

    pub fn reset(&mut self) {
        self.ring = [0.0; BESS_AE_WINDOW_LEN];
        self.write_idx = 0;
        self.baseline_rms = 0.0;
        self.band_power_ema = [0.0; BESS_AE_BAND_COUNT];
    }

    pub fn process_block(&mut self, samples: &[f32]) -> Result<BessRtDspMetrics, BessRtDspError> {
        validate_config(&self.config)?;
        if samples.is_empty() {
            return Err(BessRtDspError::EmptyInputBuffer);
        }

        let mut sanitized_count = 0_u32;
        let mut sum = 0.0_f64;
        let mut sum_sq = 0.0_f64;
        let mut peak_abs = 0.0_f32;

        for &raw in samples {
            let (clean, was_sanitized) = sanitize_sample(raw);
            if was_sanitized {
                sanitized_count = sanitized_count.saturating_add(1);
            }
            self.ring[self.write_idx] = clean;
            self.write_idx += 1;
            if self.write_idx >= BESS_AE_WINDOW_LEN {
                self.write_idx = 0;
            }
            let c64 = f64::from(clean);
            sum += c64;
            sum_sq += c64 * c64;
            let abs_val = clean.abs();
            if abs_val > peak_abs {
                peak_abs = abs_val;
            }
        }

        let n_f64 = samples.len() as f64;
        let mean = sum / n_f64;
        let mean_sq = sum_sq / n_f64;
        let rms_energy = flush_denormal(mean_sq.max(0.0).sqrt() as f32);
        peak_abs = flush_denormal(peak_abs);

        let mut var_sum = 0.0_f64;
        let mut m4_sum = 0.0_f64;
        for &raw in samples {
            let (clean, _) = sanitize_sample(raw);
            let diff = f64::from(clean) - mean;
            let d2 = diff * diff;
            var_sum += d2;
            m4_sum += d2 * d2;
        }
        let variance = var_sum / n_f64;
        let kurtosis = if variance > f64::from(BESS_DENORMAL_FLOOR) {
            flush_denormal(((m4_sum / n_f64) / (variance * variance)) as f32)
        } else {
            0.0
        };

        let crest_factor = if rms_energy > BESS_DENORMAL_FLOOR {
            flush_denormal(peak_abs / rms_energy)
        } else {
            0.0
        };

        let mut windowed = [0.0_f32; BESS_AE_WINDOW_LEN];
        let denom = (BESS_AE_WINDOW_LEN - 1) as f32;
        for (idx, dst) in windowed.iter_mut().enumerate() {
            let ring_idx = (self.write_idx + idx) % BESS_AE_WINDOW_LEN;
            let w = 0.5 * (1.0 - (2.0 * PI * (idx as f32) / denom).cos());
            *dst = flush_denormal(self.ring[ring_idx] * w);
        }

        let mut band_energy = [0.0_f32; BESS_AE_BAND_COUNT];
        let sr = self.config.sample_rate_hz;
        let nyquist = sr * 0.5;
        let bin_hz = sr / (BESS_AE_WINDOW_LEN as f32);
        let norm_inv = 1.0 / (BESS_AE_WINDOW_LEN as f32 * BESS_AE_WINDOW_LEN as f32);

        for bin in 1..=HALF_WINDOW_BINS {
            let omega = 2.0 * PI * (bin as f32) / (BESS_AE_WINDOW_LEN as f32);
            let coeff = 2.0 * omega.cos();
            let mut s1 = 0.0_f32;
            let mut s2 = 0.0_f32;
            for &x in &windowed {
                let s0 = x + coeff * s1 - s2;
                s2 = s1;
                s1 = s0;
            }
            let power = (s1 * s1 + s2 * s2 - coeff * s1 * s2).max(0.0) * norm_inv;
            let freq = (bin as f32) * bin_hz;
            let band = band_index_for_freq(freq, self.config.boiling_hf_low_hz, nyquist);
            band_energy[band] += power;
        }

        let alpha = self.config.floor_ema_alpha;
        let inv_alpha = 1.0 - alpha;
        self.baseline_rms = flush_denormal(inv_alpha * self.baseline_rms + alpha * rms_energy);
        for (idx, e) in band_energy.iter_mut().enumerate() {
            *e = flush_denormal(*e);
            self.band_power_ema[idx] =
                flush_denormal(inv_alpha * self.band_power_ema[idx] + alpha * (*e));
        }

        let lf_energy = band_energy[0] + band_energy[1];
        let hf_energy = band_energy[2] + band_energy[3];
        let boiling_hf_lf_ratio = if lf_energy > BESS_DENORMAL_FLOOR {
            flush_denormal((hf_energy / lf_energy).min(MAX_RATIO_CAP))
        } else if hf_energy > BESS_DENORMAL_FLOOR {
            MAX_RATIO_CAP
        } else {
            0.0
        };

        let boiling_triggered = hf_energy > BESS_DENORMAL_FLOOR
            && boiling_hf_lf_ratio >= self.config.boiling_ratio_threshold;
        let valve_vent_triggered = crest_factor >= self.config.venting_crest_threshold
            && kurtosis >= self.config.venting_kurtosis_threshold;

        Ok(BessRtDspMetrics {
            rms_energy,
            peak_abs,
            crest_factor,
            kurtosis,
            band_energy,
            boiling_hf_lf_ratio,
            boiling_triggered,
            valve_vent_triggered,
            sanitized_sample_count: sanitized_count,
        })
    }
}

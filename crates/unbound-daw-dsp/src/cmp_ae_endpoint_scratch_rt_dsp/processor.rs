pub const CMP_AE_WINDOW_LEN: usize = 256;
pub const CMP_AE_BAND_COUNT: usize = 4;

const EPSILON: f32 = 1.0e-12;
const SCRATCH_MIN_RMS: f32 = 1.0e-6;
const CUSUM_MAX: f32 = 1.0e6;
const CUSUM_DRIFT_RATIO: f32 = 0.05;
const BASELINE_ADAPT_ALPHA: f32 = 0.02;
const BASELINE_ADAPT_BAND: f32 = 0.1;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CmpRtDspConfig {
    pub sample_rate_hz: f32,
    pub endpoint_cusum_threshold: f32,
    pub scratch_kurtosis_threshold: f32,
    pub scratch_crest_threshold: f32,
    pub hf_band_gain: f32,
}

impl Default for CmpRtDspConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            endpoint_cusum_threshold: 0.35,
            scratch_kurtosis_threshold: 8.0,
            scratch_crest_threshold: 4.5,
            hf_band_gain: 1.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CmpRtDspMetrics {
    pub rms_energy: f32,
    pub peak_abs: f32,
    pub crest_factor: f32,
    pub kurtosis: f32,
    pub band_energy: [f32; CMP_AE_BAND_COUNT],
    pub hf_lf_ratio: f32,
    pub cusum_stat: f32,
    pub endpoint_triggered: bool,
    pub scratch_triggered: bool,
    pub sanitized_sample_count: u32,
}

impl Default for CmpRtDspMetrics {
    fn default() -> Self {
        Self {
            rms_energy: 0.0,
            peak_abs: 0.0,
            crest_factor: 0.0,
            kurtosis: 0.0,
            band_energy: [0.0; CMP_AE_BAND_COUNT],
            hf_lf_ratio: 0.0,
            cusum_stat: 0.0,
            endpoint_triggered: false,
            scratch_triggered: false,
            sanitized_sample_count: 0,
        }
    }
}

pub struct CmpAeEndpointScratchProcessor {
    config: CmpRtDspConfig,
    ring: [f32; CMP_AE_WINDOW_LEN],
    write_idx: usize,
    baseline_rms: f32,
    cusum_pos: f32,
    cusum_neg: f32,
}

#[inline]
fn sanitize_sample(sample: f32) -> (f32, bool) {
    if !sample.is_finite() || sample.is_subnormal() {
        (0.0, true)
    } else {
        (sample, false)
    }
}

#[inline]
fn finite_or_zero(value: f32) -> f32 {
    if value.is_finite() { value } else { 0.0 }
}

#[inline]
fn positive_finite_or(value: f32, fallback: f32) -> f32 {
    if value.is_finite() && value > 0.0 {
        value
    } else {
        fallback
    }
}

#[inline]
fn clamp_alpha(cutoff_hz: f32, sample_rate_hz: f32) -> f32 {
    let ratio = (core::f32::consts::TAU * cutoff_hz / sample_rate_hz).clamp(0.01, 2.0);
    (ratio / (1.0 + ratio)).clamp(0.01, 0.99)
}

impl CmpAeEndpointScratchProcessor {
    pub const fn new(config: CmpRtDspConfig) -> Self {
        Self {
            config,
            ring: [0.0; CMP_AE_WINDOW_LEN],
            write_idx: 0,
            baseline_rms: 0.0,
            cusum_pos: 0.0,
            cusum_neg: 0.0,
        }
    }

    pub fn reset(&mut self) {
        self.ring = [0.0; CMP_AE_WINDOW_LEN];
        self.write_idx = 0;
        self.baseline_rms = 0.0;
        self.cusum_pos = 0.0;
        self.cusum_neg = 0.0;
    }

    pub fn process_block(&mut self, samples: &[f32]) -> CmpRtDspMetrics {
        if samples.is_empty() {
            return CmpRtDspMetrics::default();
        }

        let sample_rate = positive_finite_or(self.config.sample_rate_hz, 48_000.0);
        let hf_gain = positive_finite_or(self.config.hf_band_gain, 1.0);
        let endpoint_threshold = positive_finite_or(self.config.endpoint_cusum_threshold, f32::MAX);
        let kurtosis_threshold =
            positive_finite_or(self.config.scratch_kurtosis_threshold, f32::MAX);
        let crest_threshold = positive_finite_or(self.config.scratch_crest_threshold, f32::MAX);

        let a0 = clamp_alpha(sample_rate * 0.04, sample_rate);
        let a1 = clamp_alpha(sample_rate * 0.12, sample_rate);
        let a2 = clamp_alpha(sample_rate * 0.28, sample_rate);
        let mut lp0 = 0.0_f32;
        let mut lp1 = 0.0_f32;
        let mut lp2 = 0.0_f32;

        let mut band_sum_sq = [0.0_f32; CMP_AE_BAND_COUNT];
        let mut sum = 0.0_f32;
        let mut sum_sq = 0.0_f32;
        let mut peak_abs = 0.0_f32;
        let mut sanitized_count = 0_u32;

        for &raw in samples {
            let (clean, was_sanitized) = sanitize_sample(raw);
            if was_sanitized {
                sanitized_count = sanitized_count.saturating_add(1);
            }

            self.ring[self.write_idx] = clean;
            self.write_idx += 1;
            if self.write_idx >= CMP_AE_WINDOW_LEN {
                self.write_idx = 0;
            }

            sum += clean;
            sum_sq += clean * clean;
            let abs_val = clean.abs();
            if abs_val > peak_abs {
                peak_abs = abs_val;
            }

            lp0 += a0 * (clean - lp0);
            lp1 += a1 * (clean - lp1);
            lp2 += a2 * (clean - lp2);

            let b0 = lp0;
            let b1 = lp1 - lp0;
            let b2 = lp2 - lp1;
            let b3 = clean - lp2;

            band_sum_sq[0] += b0 * b0;
            band_sum_sq[1] += b1 * b1;
            band_sum_sq[2] += b2 * b2;
            band_sum_sq[3] += b3 * b3;
        }

        let count_f32 = samples.len() as f32;
        let mean = finite_or_zero(sum / count_f32);
        let rms_energy = finite_or_zero((sum_sq / count_f32).max(0.0).sqrt());
        let crest_factor = if rms_energy > EPSILON {
            finite_or_zero(peak_abs / rms_energy)
        } else {
            0.0
        };

        let mut m2_sum = 0.0_f32;
        let mut m4_sum = 0.0_f32;
        for &raw in samples {
            let (clean, _) = sanitize_sample(raw);
            let diff = clean - mean;
            let d2 = diff * diff;
            m2_sum += d2;
            m4_sum += d2 * d2;
        }

        let m2 = m2_sum / count_f32;
        let m4 = m4_sum / count_f32;
        let kurtosis = if m2 > EPSILON {
            finite_or_zero(m4 / (m2 * m2))
        } else {
            0.0
        };

        let mut band_energy = [
            finite_or_zero(band_sum_sq[0] / count_f32),
            finite_or_zero(band_sum_sq[1] / count_f32),
            finite_or_zero(band_sum_sq[2] / count_f32),
            finite_or_zero((band_sum_sq[3] / count_f32) * hf_gain),
        ];
        for energy in &mut band_energy {
            if energy.is_subnormal() || *energy < 0.0 {
                *energy = 0.0;
            }
        }

        let hf_energy = band_energy[2] + band_energy[3];
        let hf_lf_ratio = if band_energy[0] > EPSILON {
            finite_or_zero(hf_energy / band_energy[0])
        } else {
            finite_or_zero(hf_energy)
        };

        if self.baseline_rms == 0.0 && rms_energy > EPSILON {
            self.baseline_rms = rms_energy;
        } else if self.baseline_rms > EPSILON {
            let delta = rms_energy - self.baseline_rms;
            let drift = CUSUM_DRIFT_RATIO * self.baseline_rms;
            self.cusum_pos = finite_or_zero((self.cusum_pos + delta - drift).clamp(0.0, CUSUM_MAX));
            self.cusum_neg = finite_or_zero((self.cusum_neg - delta - drift).clamp(0.0, CUSUM_MAX));
            if delta.abs() <= BASELINE_ADAPT_BAND * self.baseline_rms {
                self.baseline_rms = finite_or_zero(
                    self.baseline_rms + BASELINE_ADAPT_ALPHA * (rms_energy - self.baseline_rms),
                );
            }
        }

        let cusum_stat = finite_or_zero(self.cusum_pos.max(self.cusum_neg));
        let endpoint_triggered = cusum_stat >= endpoint_threshold;
        let scratch_triggered = rms_energy > SCRATCH_MIN_RMS
            && kurtosis >= kurtosis_threshold
            && crest_factor >= crest_threshold;

        CmpRtDspMetrics {
            rms_energy,
            peak_abs: finite_or_zero(peak_abs),
            crest_factor,
            kurtosis,
            band_energy,
            hf_lf_ratio,
            cusum_stat,
            endpoint_triggered,
            scratch_triggered,
            sanitized_sample_count: sanitized_count,
        }
    }
}

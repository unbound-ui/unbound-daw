use core::f32::consts::PI;

use super::config::{
    UAV_RT_DENORMAL_FLOOR, UAV_RT_FFT_SIZE, UAV_RT_HARMONIC_BINS, UAV_RT_SPECTRUM_COLS,
    UavCombDoaDspConfig,
};

const MIN_POWER_FLOOR: f32 = 1.0e-12;
const HARMONIC_MATCH_THRESHOLD_DB: f32 = 6.0;
const MIN_MATCHED_HARMONICS_FOR_ALERT: u8 = 2;
const COARSE_STEPS: usize = 64;

#[derive(Debug, Clone, Copy)]
pub(crate) struct BiquadCoeffs {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
}

impl BiquadCoeffs {
    pub(crate) fn highpass(sample_rate_hz: f32, cutoff_hz: f32) -> Self {
        let omega = 2.0 * PI * (cutoff_hz / sample_rate_hz);
        let cos_w = omega.cos();
        let sin_w = omega.sin();
        let q = core::f32::consts::FRAC_1_SQRT_2;
        let alpha = sin_w / (2.0 * q);
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;
        let half_one_plus_cos = (1.0 + cos_w) * 0.5;
        Self {
            b0: half_one_plus_cos * inv_a0,
            b1: -(1.0 + cos_w) * inv_a0,
            b2: half_one_plus_cos * inv_a0,
            a1: (-2.0 * cos_w) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
        }
    }

    pub(crate) fn lowpass(sample_rate_hz: f32, cutoff_hz: f32) -> Self {
        let omega = 2.0 * PI * (cutoff_hz / sample_rate_hz);
        let cos_w = omega.cos();
        let sin_w = omega.sin();
        let q = core::f32::consts::FRAC_1_SQRT_2;
        let alpha = sin_w / (2.0 * q);
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;
        let half_one_minus_cos = (1.0 - cos_w) * 0.5;
        Self {
            b0: half_one_minus_cos * inv_a0,
            b1: (1.0 - cos_w) * inv_a0,
            b2: half_one_minus_cos * inv_a0,
            a1: (-2.0 * cos_w) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
        }
    }

    #[inline]
    pub(crate) fn process(self, x: f32, z1: &mut f32, z2: &mut f32) -> f32 {
        let y = self.b0 * x + *z1;
        let next_z1 = self.b1 * x - self.a1 * y + *z2;
        let next_z2 = self.b2 * x - self.a2 * y;
        *z1 = flush_denormal(next_z1);
        *z2 = flush_denormal(next_z2);
        flush_denormal(y)
    }
}

#[inline]
pub(crate) fn flush_denormal(value: f32) -> f32 {
    if !value.is_finite() || value.abs() < UAV_RT_DENORMAL_FLOOR {
        0.0
    } else {
        value
    }
}

#[inline]
pub(crate) fn sanitize_sample(sample: f32) -> (f32, bool) {
    if !sample.is_finite() || (sample.abs() < UAV_RT_DENORMAL_FLOOR && sample != 0.0) {
        (0.0, true)
    } else {
        (sample, false)
    }
}

pub(crate) fn build_hann_window() -> [f32; UAV_RT_FFT_SIZE] {
    let mut window = [0.0_f32; UAV_RT_FFT_SIZE];
    let denom = (UAV_RT_FFT_SIZE - 1) as f32;
    let mut idx = 0_usize;
    while idx < UAV_RT_FFT_SIZE {
        window[idx] = 0.5 * (1.0 - (2.0 * PI * (idx as f32) / denom).cos());
        idx += 1;
    }
    window
}

pub(crate) fn goertzel_power(windowed: &[f32; UAV_RT_FFT_SIZE], freq_hz: f32, fs_hz: f32) -> f32 {
    let omega = 2.0 * PI * (freq_hz / fs_hz);
    let coeff = 2.0 * omega.cos();
    let mut s1 = 0.0_f32;
    let mut s2 = 0.0_f32;
    for &sample in windowed {
        let s0 = sample + coeff * s1 - s2;
        s2 = s1;
        s1 = s0;
    }
    let power = s1 * s1 + s2 * s2 - coeff * s1 * s2;
    if power.is_finite() && power > 0.0 {
        let scale = 4.0 / ((UAV_RT_FFT_SIZE * UAV_RT_FFT_SIZE) as f32);
        power * scale
    } else {
        0.0
    }
}

pub(crate) struct CombDetectionResult {
    pub(crate) detected_bpf_hz: f32,
    pub(crate) comb_snr_db: f32,
    pub(crate) matched_harmonics: u8,
    pub(crate) uav_alert_active: bool,
    pub(crate) harmonic_levels_db: [f32; UAV_RT_HARMONIC_BINS],
    pub(crate) spectrum_preview_norm: [f32; UAV_RT_SPECTRUM_COLS],
}

fn evaluate_comb_score(
    windowed: &[f32; UAV_RT_FFT_SIZE],
    candidate_hz: f32,
    sample_rate_hz: f32,
    harmonic_count: usize,
    nyquist_hz: f32,
) -> (f32, f32, f32, [f32; UAV_RT_HARMONIC_BINS], usize) {
    let mut harmonic_powers = [0.0_f32; UAV_RT_HARMONIC_BINS];
    let mut harm_sum = 0.0_f32;
    let mut inter_sum = 0.0_f32;
    let mut valid_harmonics = 0_usize;
    let mut valid_inter = 0_usize;
    let mut k = 0_usize;
    while k < harmonic_count && k < UAV_RT_HARMONIC_BINS {
        let h_freq = candidate_hz * ((k + 1) as f32);
        if h_freq < nyquist_hz {
            let p = goertzel_power(windowed, h_freq, sample_rate_hz);
            harmonic_powers[k] = p;
            harm_sum += p;
            valid_harmonics += 1;
        }
        let mid_freq = candidate_hz * ((k as f32) + 1.5);
        if mid_freq < nyquist_hz {
            inter_sum += goertzel_power(windowed, mid_freq, sample_rate_hz);
            valid_inter += 1;
        }
        k += 1;
    }
    let harm_mean = if valid_harmonics > 0 {
        harm_sum / (valid_harmonics as f32)
    } else {
        0.0
    };
    let inter_mean = if valid_inter > 0 {
        inter_sum / (valid_inter as f32)
    } else {
        0.0
    };
    let ratio = (harm_mean + MIN_POWER_FLOOR) / (inter_mean + MIN_POWER_FLOOR);
    let score = harm_mean - 0.85 * inter_mean;
    (score, ratio, inter_mean, harmonic_powers, valid_harmonics)
}

pub(crate) fn detect_bpf_comb(
    windowed_ch0: &[f32; UAV_RT_FFT_SIZE],
    fft_re_0: &[f32; UAV_RT_FFT_SIZE],
    fft_im_0: &[f32; UAV_RT_FFT_SIZE],
    config: &UavCombDoaDspConfig,
) -> CombDetectionResult {
    let nyquist = config.sample_rate_hz * 0.5;
    let min_bpf = config.target_bpf_min_hz;
    let max_bpf = config.target_bpf_max_hz;
    let span = max_bpf - min_bpf;

    let mut best_bpf = min_bpf;
    let mut best_score = f32::NEG_INFINITY;
    let coarse_step = span / (COARSE_STEPS as f32);

    let mut i = 0_usize;
    while i <= COARSE_STEPS {
        let f = min_bpf + coarse_step * (i as f32);
        let (score, _, _, _, _) = evaluate_comb_score(
            windowed_ch0,
            f,
            config.sample_rate_hz,
            config.harmonic_count,
            nyquist,
        );
        if score > best_score {
            best_score = score;
            best_bpf = f;
        }
        i += 1;
    }

    let fine_low = (best_bpf - coarse_step).max(min_bpf);
    let fine_high = (best_bpf + coarse_step).min(max_bpf);
    let fine_steps = 16_usize;
    let fine_step = (fine_high - fine_low) / (fine_steps as f32);
    if fine_step > 0.0 {
        let mut j = 0_usize;
        while j <= fine_steps {
            let f = fine_low + fine_step * (j as f32);
            let (score, _, _, _, _) = evaluate_comb_score(
                windowed_ch0,
                f,
                config.sample_rate_hz,
                config.harmonic_count,
                nyquist,
            );
            if score > best_score {
                best_score = score;
                best_bpf = f;
            }
            j += 1;
        }
    }

    let (_, ratio, inter_mean, harmonic_powers, valid_harmonics) = evaluate_comb_score(
        windowed_ch0,
        best_bpf,
        config.sample_rate_hz,
        config.harmonic_count,
        nyquist,
    );

    let half_bins = UAV_RT_FFT_SIZE / 2;
    let mut mag_sq_sum = 0.0_f32;
    let mut bp_bin_count = 0_usize;
    let bin_hz = config.sample_rate_hz / (UAV_RT_FFT_SIZE as f32);
    let norm_fft = 4.0 / ((UAV_RT_FFT_SIZE * UAV_RT_FFT_SIZE) as f32);

    let mut b = 1_usize;
    while b < half_bins {
        let freq = (b as f32) * bin_hz;
        if freq >= config.bandpass_low_hz && freq <= config.bandpass_high_hz {
            let p = (fft_re_0[b] * fft_re_0[b] + fft_im_0[b] * fft_im_0[b]) * norm_fft;
            mag_sq_sum += p;
            bp_bin_count += 1;
        }
        b += 1;
    }
    let avg_bp_power = if bp_bin_count > 0 {
        mag_sq_sum / (bp_bin_count as f32)
    } else {
        MIN_POWER_FLOOR
    };

    let bg_floor = inter_mean.max(MIN_POWER_FLOOR);
    let mut harmonic_levels_db = [-120.0_f32; UAV_RT_HARMONIC_BINS];
    let mut matched = 0_u8;
    let mut k = 0_usize;
    while k < valid_harmonics && k < UAV_RT_HARMONIC_BINS {
        let p = harmonic_powers[k].max(MIN_POWER_FLOOR);
        harmonic_levels_db[k] = 10.0 * p.log10();
        let snr_k_db = 10.0 * (p / bg_floor).log10();
        if snr_k_db >= HARMONIC_MATCH_THRESHOLD_DB {
            matched = matched.saturating_add(1);
        }
        k += 1;
    }

    let inter_snr_db = 10.0 * ratio.max(1.0e-6).log10();
    let harm_mean_snr_db = {
        let mut s = 0.0_f32;
        let mut h = 0_usize;
        while h < valid_harmonics {
            s += harmonic_powers[h];
            h += 1;
        }
        let hm = if valid_harmonics > 0 {
            s / (valid_harmonics as f32)
        } else {
            MIN_POWER_FLOOR
        };
        10.0 * ((hm + MIN_POWER_FLOOR) / (avg_bp_power + MIN_POWER_FLOOR))
            .max(1.0e-6)
            .log10()
    };
    let comb_snr_db = if inter_snr_db.is_finite() && harm_mean_snr_db.is_finite() {
        inter_snr_db.min(harm_mean_snr_db + 6.0).max(-60.0)
    } else {
        0.0
    };

    let uav_alert_active =
        comb_snr_db >= config.comb_snr_alert_db && matched >= MIN_MATCHED_HARMONICS_FOR_ALERT;

    let spectrum_preview_norm = build_spectrum_preview(fft_re_0, fft_im_0, half_bins);

    CombDetectionResult {
        detected_bpf_hz: best_bpf,
        comb_snr_db,
        matched_harmonics: matched,
        uav_alert_active,
        harmonic_levels_db,
        spectrum_preview_norm,
    }
}

fn build_spectrum_preview(
    fft_re: &[f32; UAV_RT_FFT_SIZE],
    fft_im: &[f32; UAV_RT_FFT_SIZE],
    half_bins: usize,
) -> [f32; UAV_RT_SPECTRUM_COLS] {
    let mut cols = [0.0_f32; UAV_RT_SPECTRUM_COLS];
    let mut max_val = 0.0_f32;
    let mut c = 0_usize;
    while c < UAV_RT_SPECTRUM_COLS {
        let start = (c * half_bins) / UAV_RT_SPECTRUM_COLS;
        let end = (((c + 1) * half_bins) / UAV_RT_SPECTRUM_COLS)
            .max(start + 1)
            .min(half_bins);
        let mut peak = 0.0_f32;
        let mut b = start;
        while b < end {
            let mag = (fft_re[b] * fft_re[b] + fft_im[b] * fft_im[b]).sqrt();
            if mag > peak {
                peak = mag;
            }
            b += 1;
        }
        cols[c] = peak;
        if peak > max_val {
            max_val = peak;
        }
        c += 1;
    }
    if max_val > UAV_RT_DENORMAL_FLOOR {
        let inv = 1.0 / max_val;
        for col in &mut cols {
            *col = (*col * inv).clamp(0.0, 1.0);
        }
    }
    cols
}

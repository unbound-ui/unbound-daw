use std::f64::consts::PI;

use crate::fm_harmonic_resynth_planner::patch_dto::ADDITIVE_HARMONIC_COUNT;

const MAX_ANALYSIS_FFT_LEN: usize = 16_384;
const MIN_ANALYSIS_FFT_LEN: usize = 1_024;
const MIN_F0_HZ: f64 = 30.0;
const MAX_F0_HZ: f64 = 2_400.0;

#[derive(Clone, Debug, PartialEq)]
pub struct HarmonicAnalysisReport {
    pub detected_f0_hz: f32,
    pub harmonic_amplitudes: [f32; ADDITIVE_HARMONIC_COUNT],
    pub harmonic_phases_norm: [f32; ADDITIVE_HARMONIC_COUNT],
    pub spectral_centroid_hz: f32,
    pub odd_even_ratio: f32,
    pub energy_coverage_ratio: f32,
}

impl Default for HarmonicAnalysisReport {
    fn default() -> Self {
        Self {
            detected_f0_hz: 0.0,
            harmonic_amplitudes: [0.0_f32; ADDITIVE_HARMONIC_COUNT],
            harmonic_phases_norm: [0.0_f32; ADDITIVE_HARMONIC_COUNT],
            spectral_centroid_hz: 0.0,
            odd_even_ratio: 0.0,
            energy_coverage_ratio: 0.0,
        }
    }
}

pub fn analyze_and_extract_harmonics(
    mono_samples: &[f32],
    sample_rate: u32,
    hint_f0_hz: Option<f32>,
) -> HarmonicAnalysisReport {
    if mono_samples.is_empty() || sample_rate == 0 {
        return HarmonicAnalysisReport::default();
    }

    let analysis_len = mono_samples.len().min(MAX_ANALYSIS_FFT_LEN);
    let mut clean = Vec::with_capacity(analysis_len);
    let mut raw_energy = 0.0_f64;
    for &sample in mono_samples.iter().take(analysis_len) {
        let v = if sample.is_finite() {
            sample as f64
        } else {
            0.0
        };
        clean.push(v);
        raw_energy += v * v;
    }

    let mean_square = raw_energy / (analysis_len as f64);
    if mean_square <= 1e-18 || !mean_square.is_finite() {
        return HarmonicAnalysisReport::default();
    }

    let fft_len = choose_fft_len(analysis_len);
    let mut window = Vec::with_capacity(analysis_len);
    let mut window_sum = 0.0_f64;
    let denom = analysis_len.saturating_sub(1).max(1) as f64;
    for i in 0..analysis_len {
        let w = 0.5 * (1.0 - (2.0 * PI * (i as f64) / denom).cos());
        window.push(w);
        window_sum += w;
    }
    if window_sum <= 1e-12 {
        return HarmonicAnalysisReport::default();
    }

    let mut re = vec![0.0_f64; fft_len];
    let mut im = vec![0.0_f64; fft_len];
    for i in 0..analysis_len {
        re[i] = clean[i] * window[i];
    }

    radix2_fft(&mut re, &mut im, false);

    let half_bins = fft_len / 2;
    let mut mag = Vec::with_capacity(half_bins + 1);
    for k in 0..=half_bins {
        mag.push(re[k].hypot(im[k]));
    }

    let sr = sample_rate as f64;
    let detected_f0 = estimate_f0(&clean, &mag, fft_len, sr, hint_f0_hz);
    if detected_f0 <= 0.0 || !detected_f0.is_finite() {
        return HarmonicAnalysisReport::default();
    }

    let mut harmonic_amplitudes = [0.0_f32; ADDITIVE_HARMONIC_COUNT];
    let mut harmonic_phases_norm = [0.0_f32; ADDITIVE_HARMONIC_COUNT];

    let mut amp_sum = 0.0_f64;
    let mut weighted_freq_sum = 0.0_f64;
    let mut odd_energy = 0.0_f64;
    let mut even_energy = 0.0_f64;
    let mut harmonic_power_sum = 0.0_f64;

    let nyquist_limit = sr * 0.495;
    let scale = 2.0 / window_sum;

    for h_idx in 0..ADDITIVE_HARMONIC_COUNT {
        let k = (h_idx + 1) as f64;
        let fk = k * detected_f0;
        if fk >= nyquist_limit {
            break;
        }

        let (proj_re, proj_im) = exact_windowed_dft(&clean, &window, fk, sr);
        let amp = proj_re.hypot(proj_im) * scale;
        let amp_clamped = if amp.is_finite() && amp >= 0.0 {
            amp
        } else {
            0.0
        };

        let phase_rad = proj_im.atan2(proj_re) + 0.5 * PI;
        let phase_norm = (phase_rad / (2.0 * PI)).rem_euclid(1.0);
        let phase_clean = if phase_norm >= 1.0 || !phase_norm.is_finite() {
            0.0
        } else {
            phase_norm
        };

        harmonic_amplitudes[h_idx] = amp_clamped as f32;
        harmonic_phases_norm[h_idx] = phase_clean as f32;

        let h_power = 0.5 * amp_clamped * amp_clamped;
        harmonic_power_sum += h_power;
        amp_sum += amp_clamped;
        weighted_freq_sum += fk * amp_clamped;

        if (h_idx + 1) % 2 == 1 {
            odd_energy += h_power;
        } else {
            even_energy += h_power;
        }
    }

    let spectral_centroid_hz = if amp_sum > 1e-12 {
        (weighted_freq_sum / amp_sum) as f32
    } else {
        0.0
    };

    let total_oe = odd_energy + even_energy;
    let odd_even_ratio = if total_oe > 1e-18 {
        (odd_energy / total_oe).clamp(0.0, 1.0) as f32
    } else {
        0.0
    };

    let energy_coverage_ratio = (harmonic_power_sum / mean_square).clamp(0.0, 1.0) as f32;

    HarmonicAnalysisReport {
        detected_f0_hz: detected_f0 as f32,
        harmonic_amplitudes,
        harmonic_phases_norm,
        spectral_centroid_hz,
        odd_even_ratio,
        energy_coverage_ratio,
    }
}

fn choose_fft_len(sample_len: usize) -> usize {
    let mut n = MIN_ANALYSIS_FFT_LEN;
    while n < sample_len && n < MAX_ANALYSIS_FFT_LEN {
        n *= 2;
    }
    n.min(MAX_ANALYSIS_FFT_LEN)
}

fn estimate_f0(
    clean: &[f64],
    mag: &[f64],
    fft_len: usize,
    sr: f64,
    hint_f0_hz: Option<f32>,
) -> f64 {
    let bin_hz = sr / (fft_len as f64);
    let max_valid_f0 = (sr * 0.45).min(MAX_F0_HZ);

    if let Some(hint_f32) = hint_f0_hz {
        let hint = hint_f32 as f64;
        if hint.is_finite() && hint >= MIN_F0_HZ && hint <= max_valid_f0 {
            let low_hz = (hint * 0.94).max(MIN_F0_HZ);
            let high_hz = (hint * 1.06).min(max_valid_f0);
            let lo_bin = ((low_hz / bin_hz).floor() as usize).max(1);
            let hi_bin = ((high_hz / bin_hz).ceil() as usize).min(mag.len().saturating_sub(2));
            if hi_bin >= lo_bin {
                let mut best_bin = lo_bin;
                let mut best_mag = -1.0_f64;
                for (b, &m) in mag.iter().enumerate().take(hi_bin + 1).skip(lo_bin) {
                    if m > best_mag {
                        best_mag = m;
                        best_bin = b;
                    }
                }
                if best_mag > 1e-9 {
                    let refined_bin = parabolic_peak_bin(mag, best_bin);
                    let refined_hz = refined_bin * bin_hz;
                    if refined_hz >= low_hz && refined_hz <= high_hz {
                        return refined_hz;
                    }
                }
            }
            return hint;
        }
    }

    let acf_f0 = estimate_f0_autocorr(clean, sr, max_valid_f0);
    let hps_f0 = estimate_f0_hps(mag, bin_hz, max_valid_f0);

    let coarse = if acf_f0 > 0.0 && hps_f0 > 0.0 {
        let ratio = acf_f0 / hps_f0;
        if (0.92..=1.08).contains(&ratio) {
            acf_f0
        } else {
            let acf_score = harmonic_comb_score(mag, acf_f0, bin_hz);
            let hps_score = harmonic_comb_score(mag, hps_f0, bin_hz);
            if acf_score >= hps_score {
                acf_f0
            } else {
                hps_f0
            }
        }
    } else if acf_f0 > 0.0 {
        acf_f0
    } else {
        hps_f0
    };

    if coarse <= 0.0 {
        return 0.0;
    }

    let target_bin = (coarse / bin_hz).round() as usize;
    let lo_bin = target_bin.saturating_sub(2).max(1);
    let hi_bin = (target_bin + 2).min(mag.len().saturating_sub(2));
    if hi_bin >= lo_bin {
        let mut best_bin = lo_bin;
        let mut best_mag = -1.0_f64;
        for (b, &m) in mag.iter().enumerate().take(hi_bin + 1).skip(lo_bin) {
            if m > best_mag {
                best_mag = m;
                best_bin = b;
            }
        }
        if best_mag > 1e-9 {
            let refined = parabolic_peak_bin(mag, best_bin) * bin_hz;
            if refined >= MIN_F0_HZ && refined <= max_valid_f0 {
                return refined;
            }
        }
    }
    coarse
}

fn estimate_f0_autocorr(clean: &[f64], sr: f64, max_f0: f64) -> f64 {
    let n = clean.len();
    if n < 64 {
        return 0.0;
    }

    let mut acf_fft_len = 1_usize;
    while acf_fft_len < n * 2 {
        acf_fft_len *= 2;
    }
    if acf_fft_len > MAX_ANALYSIS_FFT_LEN * 2 {
        acf_fft_len = MAX_ANALYSIS_FFT_LEN * 2;
    }

    let used_n = n.min(acf_fft_len / 2);
    let mut re = vec![0.0_f64; acf_fft_len];
    let mut im = vec![0.0_f64; acf_fft_len];
    let mean = clean.iter().take(used_n).sum::<f64>() / (used_n as f64);
    for i in 0..used_n {
        re[i] = clean[i] - mean;
    }

    radix2_fft(&mut re, &mut im, false);
    for i in 0..acf_fft_len {
        let p = re[i] * re[i] + im[i] * im[i];
        re[i] = p;
        im[i] = 0.0;
    }
    radix2_fft(&mut re, &mut im, true);

    let r0 = re[0];
    if r0 <= 1e-18 || !r0.is_finite() {
        return 0.0;
    }

    let min_lag = ((sr / max_f0).floor() as usize).max(2);
    let max_lag = ((sr / MIN_F0_HZ).ceil() as usize).min(used_n / 2);
    if max_lag <= min_lag + 2 {
        return 0.0;
    }

    let mut global_peak = 0.0_f64;
    for &v in re.iter().take(max_lag).skip(min_lag) {
        if v > global_peak {
            global_peak = v;
        }
    }
    if global_peak <= r0 * 0.15 {
        return 0.0;
    }

    let threshold = global_peak * 0.85;
    let mut chosen_lag = 0_usize;
    for lag in (min_lag + 1)..max_lag {
        let prev = re[lag - 1];
        let curr = re[lag];
        let next = re[lag + 1];
        if curr >= prev && curr >= next && curr >= threshold {
            chosen_lag = lag;
            break;
        }
    }

    if chosen_lag == 0 {
        let mut best_val = -1.0_f64;
        for (lag, &v) in re.iter().enumerate().take(max_lag).skip(min_lag) {
            if v > best_val {
                best_val = v;
                chosen_lag = lag;
            }
        }
    }

    if chosen_lag == 0 {
        return 0.0;
    }

    let refined_lag = parabolic_peak_bin(&re, chosen_lag);
    if refined_lag > 0.0 {
        sr / refined_lag
    } else {
        0.0
    }
}

fn estimate_f0_hps(mag: &[f64], bin_hz: f64, max_f0: f64) -> f64 {
    let lo_bin = ((MIN_F0_HZ / bin_hz).ceil() as usize).max(1);
    let hi_bin = ((max_f0 / bin_hz).floor() as usize).min(mag.len() / 4);
    if hi_bin <= lo_bin {
        return 0.0;
    }

    let mut best_bin = lo_bin;
    let mut best_score = -1.0_f64;
    for b in lo_bin..=hi_bin {
        let m1 = mag[b];
        let m2 = mag[b * 2];
        let m3 = mag[b * 3];
        let score = m1 * m2 * m3;
        if score > best_score {
            best_score = score;
            best_bin = b;
        }
    }
    if best_score <= 0.0 {
        let mut peak_bin = lo_bin;
        let mut peak_mag = -1.0_f64;
        for (b, &m) in mag.iter().enumerate().take(hi_bin + 1).skip(lo_bin) {
            if m > peak_mag {
                peak_mag = m;
                peak_bin = b;
            }
        }
        return parabolic_peak_bin(mag, peak_bin) * bin_hz;
    }
    parabolic_peak_bin(mag, best_bin) * bin_hz
}

fn harmonic_comb_score(mag: &[f64], f0: f64, bin_hz: f64) -> f64 {
    if f0 <= 0.0 || bin_hz <= 0.0 {
        return 0.0;
    }
    let mut score = 0.0_f64;
    for h in 1..=6 {
        let b = ((f0 * (h as f64)) / bin_hz).round() as usize;
        if b >= mag.len() {
            break;
        }
        score += mag[b] / (h as f64).sqrt();
    }
    score
}

fn parabolic_peak_bin(values: &[f64], idx: usize) -> f64 {
    if idx == 0 || idx + 1 >= values.len() {
        return idx as f64;
    }
    let y0 = values[idx - 1];
    let y1 = values[idx];
    let y2 = values[idx + 1];
    let denom = y0 - 2.0 * y1 + y2;
    if denom.abs() < 1e-18 {
        return idx as f64;
    }
    let delta = (0.5 * (y0 - y2) / denom).clamp(-0.5, 0.5);
    (idx as f64) + delta
}

fn exact_windowed_dft(clean: &[f64], window: &[f64], freq_hz: f64, sr: f64) -> (f64, f64) {
    let omega = -2.0 * PI * freq_hz / sr;
    let step_cos = omega.cos();
    let step_sin = omega.sin();

    let mut cur_cos = 1.0_f64;
    let mut cur_sin = 0.0_f64;
    let mut sum_re = 0.0_f64;
    let mut sum_im = 0.0_f64;

    for (idx, (&x, &w)) in clean.iter().zip(window.iter()).enumerate() {
        let wx = x * w;
        sum_re += wx * cur_cos;
        sum_im += wx * cur_sin;

        if (idx & 255) == 255 {
            let angle = omega * ((idx + 1) as f64);
            cur_cos = angle.cos();
            cur_sin = angle.sin();
        } else {
            let next_cos = cur_cos * step_cos - cur_sin * step_sin;
            let next_sin = cur_sin * step_cos + cur_cos * step_sin;
            cur_cos = next_cos;
            cur_sin = next_sin;
        }
    }

    (sum_re, sum_im)
}

pub(crate) fn radix2_fft(re: &mut [f64], im: &mut [f64], inverse: bool) {
    let n = re.len();
    if n <= 1 || im.len() != n || !n.is_power_of_two() {
        return;
    }

    let mut j = 0_usize;
    for i in 1..n {
        let mut bit = n >> 1;
        while (j & bit) != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j ^= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }

    let sign = if inverse { 1.0_f64 } else { -1.0_f64 };
    let mut len = 2_usize;
    while len <= n {
        let half = len / 2;
        let angle = sign * 2.0 * PI / (len as f64);
        let w_len_re = angle.cos();
        let w_len_im = angle.sin();

        let mut start = 0_usize;
        while start < n {
            let mut w_re = 1.0_f64;
            let mut w_im = 0.0_f64;
            for k in 0..half {
                let u_idx = start + k;
                let v_idx = u_idx + half;
                let v_re = re[v_idx] * w_re - im[v_idx] * w_im;
                let v_im = re[v_idx] * w_im + im[v_idx] * w_re;
                let u_re = re[u_idx];
                let u_im = im[u_idx];

                re[u_idx] = u_re + v_re;
                im[u_idx] = u_im + v_im;
                re[v_idx] = u_re - v_re;
                im[v_idx] = u_im - v_im;

                let next_w_re = w_re * w_len_re - w_im * w_len_im;
                let next_w_im = w_re * w_len_im + w_im * w_len_re;
                w_re = next_w_re;
                w_im = next_w_im;
            }
            start += len;
        }
        len <<= 1;
    }

    if inverse {
        let inv_n = 1.0 / (n as f64);
        for (r, i) in re.iter_mut().zip(im.iter_mut()) {
            *r *= inv_n;
            *i *= inv_n;
        }
    }
}

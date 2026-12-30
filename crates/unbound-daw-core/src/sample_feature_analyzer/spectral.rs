use super::types::SpectralProfile;
use std::f64::consts::PI;

const FFT_SIZE: usize = 1024;
const MAX_SPECTRAL_FRAMES: usize = 64;
const LOW_BAND_CUTOFF_HZ: f64 = 250.0;
const HIGH_BAND_CUTOFF_HZ: f64 = 2_500.0;
const BRIGHTNESS_MIN_HZ: f64 = 100.0;
const BRIGHTNESS_MAX_HZ: f64 = 10_000.0;

pub fn analyze_spectral(mono: &[f64], sample_rate_hz: u32, crest_factor: f64) -> SpectralProfile {
    if mono.is_empty() {
        return SpectralProfile {
            centroid_hz: 0.0,
            brightness_norm: 0.0,
            spectral_flatness: 0.0,
            low_energy_ratio: 0.0,
            mid_energy_ratio: 0.0,
            high_energy_ratio: 0.0,
            punch_norm: 0.0,
        };
    }

    let fs = f64::from(sample_rate_hz);
    let hann = build_hann(FFT_SIZE);
    let half = FFT_SIZE / 2;
    let mut avg_power = vec![0.0_f64; half + 1];

    let num_frames = if mono.len() <= FFT_SIZE {
        1
    } else {
        let natural = (mono.len() - FFT_SIZE) / (FFT_SIZE / 2) + 1;
        natural.min(MAX_SPECTRAL_FRAMES)
    };

    let mut active_frames = 0_usize;
    let mut re = vec![0.0_f64; FFT_SIZE];
    let mut im = vec![0.0_f64; FFT_SIZE];

    for frame_idx in 0..num_frames {
        let start = if num_frames == 1 {
            0
        } else {
            (frame_idx * (mono.len() - FFT_SIZE)) / (num_frames - 1)
        };
        let mut energy = 0.0_f64;
        for i in 0..FFT_SIZE {
            let sample = mono.get(start + i).copied().unwrap_or(0.0);
            let w = sample * hann[i];
            re[i] = w;
            im[i] = 0.0;
            energy += w * w;
        }
        if energy <= 1e-14 {
            continue;
        }

        fft_in_place(&mut re, &mut im);
        for k in 0..=half {
            let p = re[k] * re[k] + im[k] * im[k];
            avg_power[k] += p;
        }
        active_frames += 1;
    }

    if active_frames == 0 {
        return SpectralProfile {
            centroid_hz: 0.0,
            brightness_norm: 0.0,
            spectral_flatness: 0.0,
            low_energy_ratio: 0.0,
            mid_energy_ratio: 0.0,
            high_energy_ratio: 0.0,
            punch_norm: 0.0,
        };
    }

    let inv_frames = 1.0 / (active_frames as f64);
    for p in &mut avg_power {
        *p *= inv_frames;
    }

    let bin_hz = fs / (FFT_SIZE as f64);
    let mut weighted_freq = 0.0_f64;
    let mut mag_sum = 0.0_f64;
    let mut low_e = 0.0_f64;
    let mut mid_e = 0.0_f64;
    let mut high_e = 0.0_f64;
    let mut log_power_sum = 0.0_f64;
    let mut arith_power_sum = 0.0_f64;
    let eps = 1e-18_f64;

    for (k, &power) in avg_power.iter().enumerate().skip(1) {
        let freq = (k as f64) * bin_hz;
        let mag = power.sqrt();
        weighted_freq += freq * mag;
        mag_sum += mag;

        if freq < LOW_BAND_CUTOFF_HZ {
            low_e += power;
        } else if freq < HIGH_BAND_CUTOFF_HZ {
            mid_e += power;
        } else {
            high_e += power;
        }

        let safe_p = power.max(eps);
        log_power_sum += safe_p.ln();
        arith_power_sum += safe_p;
    }

    let bin_count = half as f64;
    let centroid_hz = if mag_sum > 1e-12 {
        weighted_freq / mag_sum
    } else {
        0.0
    };

    let max_hz = BRIGHTNESS_MAX_HZ.min(fs * 0.5).max(BRIGHTNESS_MIN_HZ + 1.0);
    let brightness_norm = if centroid_hz <= 0.0 {
        0.0
    } else {
        ((centroid_hz.max(BRIGHTNESS_MIN_HZ).ln() - BRIGHTNESS_MIN_HZ.ln())
            / (max_hz.ln() - BRIGHTNESS_MIN_HZ.ln()))
        .clamp(0.0, 1.0)
    };

    let geom_mean = (log_power_sum / bin_count).exp();
    let arith_mean = arith_power_sum / bin_count;
    let spectral_flatness = if arith_mean > 1e-16 {
        (geom_mean / arith_mean).clamp(0.0, 1.0)
    } else {
        0.0
    };

    let total_band = low_e + mid_e + high_e;
    let (low_ratio, mid_ratio, high_ratio) = if total_band > 1e-18 {
        (low_e / total_band, mid_e / total_band, high_e / total_band)
    } else {
        (0.0, 0.0, 0.0)
    };

    let crest_norm = ((crest_factor - 1.4) / 6.0).clamp(0.0, 1.0);
    let impact_band = (low_ratio + 0.5 * high_ratio).clamp(0.0, 1.0);
    let punch_norm = (0.65 * crest_norm + 0.35 * impact_band).clamp(0.0, 1.0);

    SpectralProfile {
        centroid_hz: centroid_hz as f32,
        brightness_norm: brightness_norm as f32,
        spectral_flatness: spectral_flatness as f32,
        low_energy_ratio: low_ratio as f32,
        mid_energy_ratio: mid_ratio as f32,
        high_energy_ratio: high_ratio as f32,
        punch_norm: punch_norm as f32,
    }
}

fn build_hann(len: usize) -> Vec<f64> {
    let mut out = Vec::with_capacity(len);
    let denom = (len.saturating_sub(1)).max(1) as f64;
    for i in 0..len {
        out.push(0.5 * (1.0 - (2.0 * PI * (i as f64) / denom).cos()));
    }
    out
}

fn fft_in_place(re: &mut [f64], im: &mut [f64]) {
    let n = re.len();
    if n <= 1 || n != im.len() || !n.is_power_of_two() {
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

    let mut len = 2_usize;
    while len <= n {
        let half = len >> 1;
        let angle = -2.0 * PI / (len as f64);
        let w_len_re = angle.cos();
        let w_len_im = angle.sin();
        let mut start = 0_usize;
        while start < n {
            let mut w_re = 1.0_f64;
            let mut w_im = 0.0_f64;
            for k in 0..half {
                let u_idx = start + k;
                let v_idx = u_idx + half;
                let u_re = re[u_idx];
                let u_im = im[u_idx];
                let v_re = re[v_idx] * w_re - im[v_idx] * w_im;
                let v_im = re[v_idx] * w_im + im[v_idx] * w_re;
                re[u_idx] = u_re + v_re;
                im[u_idx] = u_im + v_im;
                re[v_idx] = u_re - v_re;
                im[v_idx] = u_im - v_im;
                let next_re = w_re * w_len_re - w_im * w_len_im;
                let next_im = w_re * w_len_im + w_im * w_len_re;
                w_re = next_re;
                w_im = next_im;
            }
            start += len;
        }
        len <<= 1;
    }
}

use std::f64::consts::TAU;

use unbound_daw_core::acoustic::{
    EnvelopeProfile, ExtendedAcousticFeatures, PitchEstimate, SILENCE_DBFS,
};
use unbound_daw_core::timebase::SampleRate;

use super::linear_to_dbfs;

const FFT_SIZE: usize = 2048;
const FFT_HOP: usize = 1024;
const YIN_THRESHOLD: f64 = 0.15;
const YIN_MIN_HZ: f64 = 40.0;
const YIN_MAX_HZ: f64 = 2_000.0;

pub(super) fn extract_extended_acoustic_features(
    mono: &[f64],
    sample_rate: SampleRate,
    peak_abs: f64,
    rms_abs: f64,
) -> ExtendedAcousticFeatures {
    let sr = f64::from(sample_rate.get());
    let (centroid, rolloff_85, rolloff_95, flatness) = compute_spectral_features(mono, sr);
    let envelope_profile = compute_envelope_profile(mono, sr, peak_abs, rms_abs);
    let pitch_estimate = compute_yin_pitch_estimate(mono, sr);

    ExtendedAcousticFeatures {
        spectral_centroid_hz: centroid,
        spectral_rolloff_85_hz: rolloff_85,
        spectral_rolloff_95_hz: rolloff_95,
        spectral_flatness: flatness,
        envelope_profile,
        pitch_estimate,
    }
}

fn compute_spectral_features(mono: &[f64], sample_rate_hz: f64) -> (f64, f64, f64, f64) {
    if mono.is_empty() {
        return (0.0, 0.0, 0.0, 0.0);
    }

    let mut hann = [0.0_f64; FFT_SIZE];
    let denom = (FFT_SIZE - 1) as f64;
    for (n, slot) in hann.iter_mut().enumerate() {
        *slot = 0.5 * (1.0 - (TAU * (n as f64) / denom).cos());
    }

    let mut re = [0.0_f64; FFT_SIZE];
    let mut im = [0.0_f64; FFT_SIZE];
    let half = FFT_SIZE / 2;
    let bin_hz = sample_rate_hz / (FFT_SIZE as f64);

    let mut total_weight = 0.0_f64;
    let mut centroid_acc = 0.0_f64;
    let mut rolloff_85_acc = 0.0_f64;
    let mut rolloff_95_acc = 0.0_f64;
    let mut flatness_acc = 0.0_f64;

    let mut starts = Vec::new();
    if mono.len() < FFT_SIZE {
        starts.push(0usize);
    } else {
        let mut s = 0usize;
        while s + FFT_SIZE <= mono.len() {
            starts.push(s);
            s += FFT_HOP;
        }
    }

    for start in starts {
        re.fill(0.0);
        im.fill(0.0);
        let available = (mono.len() - start).min(FFT_SIZE);
        for n in 0..available {
            re[n] = mono[start + n] * hann[n];
        }
        fft_radix2_in_place(&mut re, &mut im);

        let mut mag_sum = 0.0_f64;
        let mut power_sum = 0.0_f64;
        let mut weighted_freq = 0.0_f64;
        let mut log_power_sum = 0.0_f64;
        let mut powers = [0.0_f64; FFT_SIZE / 2 + 1];

        for k in 1..=half {
            let p = re[k] * re[k] + im[k] * im[k];
            let m = p.sqrt();
            powers[k] = p;
            mag_sum += m;
            power_sum += p;
            weighted_freq += (k as f64) * bin_hz * m;
            log_power_sum += p.max(1e-30).ln();
        }

        if mag_sum <= 1e-12 || power_sum <= 1e-24 {
            continue;
        }

        let frame_centroid = weighted_freq / mag_sum;
        let target_85 = power_sum * 0.85;
        let target_95 = power_sum * 0.95;
        let mut cum = 0.0_f64;
        let mut r85 = (half as f64) * bin_hz;
        let mut r95 = (half as f64) * bin_hz;
        let mut found_85 = false;
        for (k, &p) in powers.iter().enumerate().skip(1) {
            cum += p;
            if !found_85 && cum >= target_85 {
                r85 = (k as f64) * bin_hz;
                found_85 = true;
            }
            if cum >= target_95 {
                r95 = (k as f64) * bin_hz;
                break;
            }
        }

        let bin_count = half as f64;
        let geo_mean = (log_power_sum / bin_count).exp();
        let arith_mean = power_sum / bin_count;
        let frame_flatness = if arith_mean > 1e-30 {
            (geo_mean / arith_mean).clamp(0.0, 1.0)
        } else {
            0.0
        };

        total_weight += mag_sum;
        centroid_acc += frame_centroid * mag_sum;
        rolloff_85_acc += r85 * mag_sum;
        rolloff_95_acc += r95 * mag_sum;
        flatness_acc += frame_flatness * mag_sum;
    }

    if total_weight <= 1e-12 {
        return (0.0, 0.0, 0.0, 0.0);
    }
    (
        centroid_acc / total_weight,
        rolloff_85_acc / total_weight,
        rolloff_95_acc / total_weight,
        (flatness_acc / total_weight).clamp(0.0, 1.0),
    )
}

fn fft_radix2_in_place(re: &mut [f64; FFT_SIZE], im: &mut [f64; FFT_SIZE]) {
    let n = FFT_SIZE;
    let mut j = 0usize;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j ^= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }

    let mut len = 2usize;
    while len <= n {
        let half = len >> 1;
        let angle = -TAU / (len as f64);
        let wlen_re = angle.cos();
        let wlen_im = angle.sin();

        let mut i = 0usize;
        while i < n {
            let mut w_re = 1.0_f64;
            let mut w_im = 0.0_f64;
            for k in 0..half {
                let u_re = re[i + k];
                let u_im = im[i + k];
                let t_re = re[i + k + half] * w_re - im[i + k + half] * w_im;
                let t_im = re[i + k + half] * w_im + im[i + k + half] * w_re;
                re[i + k] = u_re + t_re;
                im[i + k] = u_im + t_im;
                re[i + k + half] = u_re - t_re;
                im[i + k + half] = u_im - t_im;

                let next_w_re = w_re * wlen_re - w_im * wlen_im;
                w_im = w_re * wlen_im + w_im * wlen_re;
                w_re = next_w_re;
            }
            i += len;
        }
        len <<= 1;
    }
}

fn compute_envelope_profile(
    mono: &[f64],
    sample_rate_hz: f64,
    peak_abs: f64,
    rms_abs: f64,
) -> EnvelopeProfile {
    let crest_factor_db = if peak_abs > 0.0 && rms_abs > 0.0 {
        (linear_to_dbfs(peak_abs) - linear_to_dbfs(rms_abs)).max(0.0)
    } else {
        0.0
    };

    if mono.is_empty() {
        return EnvelopeProfile {
            attack_time_ms: 0.0,
            decay_time_ms: 0.0,
            crest_factor_db,
            envelope_rms_curve: [0.0; 16],
        };
    }

    let win = ((0.01 * sample_rate_hz).round() as usize).max(1);
    let frame_ms = (win as f64) * 1_000.0 / sample_rate_hz;
    let num_frames = mono.len().div_ceil(win);
    let mut rms_frames = Vec::with_capacity(num_frames);

    let mut peak_rms = 0.0_f64;
    let mut peak_idx = 0usize;
    for f in 0..num_frames {
        let start = f * win;
        let end = (start + win).min(mono.len());
        let mut sq = 0.0_f64;
        for &s in &mono[start..end] {
            sq += s * s;
        }
        let rms = (sq / ((end - start) as f64)).sqrt();
        if rms > peak_rms {
            peak_rms = rms;
            peak_idx = f;
        }
        rms_frames.push(rms);
    }

    let (attack_time_ms, decay_time_ms) = if peak_rms > 1e-12 {
        let onset_thresh = peak_rms * 0.01;
        let reach_thresh = peak_rms * 0.90;
        let onset_idx = rms_frames[..=peak_idx]
            .iter()
            .position(|&v| v >= onset_thresh)
            .unwrap_or(0);
        let reach_idx = rms_frames[onset_idx..=peak_idx]
            .iter()
            .position(|&v| v >= reach_thresh)
            .map_or(peak_idx, |rel| onset_idx + rel);
        let attack_ms = ((reach_idx.saturating_sub(onset_idx)) as f64) * frame_ms;

        let decay_thresh = peak_rms * 0.251_188_643_150_958;
        let decay_idx = if peak_idx + 1 < rms_frames.len() {
            rms_frames[peak_idx + 1..]
                .iter()
                .position(|&v| v <= decay_thresh)
                .map_or(rms_frames.len() - 1, |rel| peak_idx + 1 + rel)
        } else {
            peak_idx
        };
        let decay_ms = ((decay_idx.saturating_sub(peak_idx)) as f64) * frame_ms;
        (attack_ms, decay_ms)
    } else {
        (0.0, 0.0)
    };

    let mut raw_slots = [0.0_f64; 16];
    let mut max_slot = 0.0_f64;
    for (slot_idx, slot) in raw_slots.iter_mut().enumerate() {
        let s_start = (slot_idx * mono.len()) / 16;
        let s_end = (((slot_idx + 1) * mono.len()) / 16)
            .max(s_start + 1)
            .min(mono.len());
        if s_start < s_end {
            let mut sq = 0.0_f64;
            for &v in &mono[s_start..s_end] {
                sq += v * v;
            }
            let r = (sq / ((s_end - s_start) as f64)).sqrt();
            *slot = r;
            if r > max_slot {
                max_slot = r;
            }
        }
    }

    let mut envelope_rms_curve = [0.0_f64; 16];
    if max_slot > 1e-12 {
        for (dst, &src) in envelope_rms_curve.iter_mut().zip(raw_slots.iter()) {
            *dst = (src / max_slot).clamp(0.0, 1.0);
        }
    }

    EnvelopeProfile {
        attack_time_ms,
        decay_time_ms,
        crest_factor_db,
        envelope_rms_curve,
    }
}

fn compute_yin_pitch_estimate(mono: &[f64], sample_rate_hz: f64) -> PitchEstimate {
    if mono.len() < 64 {
        return PitchEstimate {
            fundamental_hz: None,
            confidence: 0.0,
            voiced_ratio: 0.0,
        };
    }

    let tau_min = ((sample_rate_hz / YIN_MAX_HZ).floor() as usize).max(2);
    let tau_max = ((sample_rate_hz / YIN_MIN_HZ).ceil() as usize).min(1_200);
    if tau_max <= tau_min + 2 || FFT_SIZE <= tau_max + 32 {
        return PitchEstimate {
            fundamental_hz: None,
            confidence: 0.0,
            voiced_ratio: 0.0,
        };
    }
    let diff_window = FFT_SIZE - tau_max;

    let mut starts = Vec::new();
    if mono.len() < FFT_SIZE {
        starts.push(0usize);
    } else {
        let mut s = 0usize;
        while s + FFT_SIZE <= mono.len() {
            starts.push(s);
            s += FFT_HOP;
        }
    }

    let mut frame_buf = [0.0_f64; FFT_SIZE];
    let mut diff = vec![0.0_f64; tau_max + 1];
    let mut cmndf = vec![0.0_f64; tau_max + 1];

    let mut voiced_estimates: Vec<(f64, f64, f64)> = Vec::new();
    let total_frames = starts.len();

    for start in starts {
        frame_buf.fill(0.0);
        let avail = (mono.len() - start).min(FFT_SIZE);
        frame_buf[..avail].copy_from_slice(&mono[start..start + avail]);

        let mut energy = 0.0_f64;
        for &s in &frame_buf[..avail] {
            energy += s * s;
        }
        let rms = (energy / (avail as f64)).sqrt();
        if rms < 1e-4 {
            continue;
        }

        diff[0] = 0.0;
        cmndf[0] = 1.0;
        let mut running_sum = 0.0_f64;
        for tau in 1..=tau_max {
            let mut sum = 0.0_f64;
            for j in 0..diff_window {
                let d = frame_buf[j] - frame_buf[j + tau];
                sum += d * d;
            }
            diff[tau] = sum;
            running_sum += sum;
            cmndf[tau] = if running_sum > 1e-20 {
                sum * (tau as f64) / running_sum
            } else {
                1.0
            };
        }

        let mut chosen_tau: Option<usize> = None;
        let mut tau = tau_min;
        while tau <= tau_max {
            if cmndf[tau] < YIN_THRESHOLD {
                while tau < tau_max && cmndf[tau + 1] < cmndf[tau] {
                    tau += 1;
                }
                chosen_tau = Some(tau);
                break;
            }
            tau += 1;
        }

        if let Some(best_tau) = chosen_tau {
            let refined_tau = if best_tau > 1 && best_tau < tau_max {
                let y0 = cmndf[best_tau - 1];
                let y1 = cmndf[best_tau];
                let y2 = cmndf[best_tau + 1];
                let denom = 2.0 * (y0 - 2.0 * y1 + y2);
                let delta = if denom.abs() > 1e-12 {
                    ((y0 - y2) / denom).clamp(-0.5, 0.5)
                } else {
                    0.0
                };
                (best_tau as f64) + delta
            } else {
                best_tau as f64
            };
            if refined_tau > 0.0 {
                let f0 = sample_rate_hz / refined_tau;
                let conf = (1.0 - cmndf[best_tau]).clamp(0.0, 1.0);
                if (YIN_MIN_HZ..=YIN_MAX_HZ).contains(&f0) {
                    voiced_estimates.push((f0, energy, conf));
                }
            }
        }
    }

    if voiced_estimates.is_empty() || total_frames == 0 {
        return PitchEstimate {
            fundamental_hz: None,
            confidence: 0.0,
            voiced_ratio: 0.0,
        };
    }

    let voiced_ratio = ((voiced_estimates.len() as f64) / (total_frames as f64)).clamp(0.0, 1.0);
    let total_energy: f64 = voiced_estimates.iter().map(|e| e.1).sum();
    let confidence = if total_energy > 1e-20 {
        voiced_estimates.iter().map(|e| e.2 * e.1).sum::<f64>() / total_energy
    } else {
        0.0
    }
    .clamp(0.0, 1.0);

    voiced_estimates.sort_by(|a, b| a.0.total_cmp(&b.0));
    let half_energy = total_energy * 0.5;
    let mut acc = 0.0_f64;
    let mut median_hz = voiced_estimates[voiced_estimates.len() / 2].0;
    for &(f0, e, _) in &voiced_estimates {
        acc += e;
        if acc >= half_energy {
            median_hz = f0;
            break;
        }
    }

    PitchEstimate {
        fundamental_hz: Some(median_hz),
        confidence,
        voiced_ratio,
    }
}

pub(super) fn compute_bs1770_4_integrated_lufs(
    kw_prefix: &[f64],
    frame_count: usize,
    sample_rate: SampleRate,
) -> (f64, bool) {
    let sr = f64::from(sample_rate.get());
    let block_len = ((0.4 * sr).round() as usize).max(1);
    let hop_len = ((0.1 * sr).round() as usize).max(1);

    if frame_count < block_len {
        let mean_power = kw_prefix[frame_count] / (frame_count as f64);
        let lufs = if mean_power > 0.0 && mean_power.is_finite() {
            (-0.691 + 10.0 * mean_power.log10()).max(SILENCE_DBFS)
        } else {
            SILENCE_DBFS
        };
        return (lufs, false);
    }

    let mut block_powers = Vec::new();
    let mut start = 0usize;
    while start + block_len <= frame_count {
        let power = (kw_prefix[start + block_len] - kw_prefix[start]) / (block_len as f64);
        block_powers.push(power);
        start += hop_len;
    }

    let mut abs_sum = 0.0_f64;
    let mut abs_count = 0usize;
    for &p in &block_powers {
        if p > 0.0 && (-0.691 + 10.0 * p.log10()) > -70.0 {
            abs_sum += p;
            abs_count += 1;
        }
    }

    if abs_count == 0 {
        return (SILENCE_DBFS, true);
    }

    let abs_mean = abs_sum / (abs_count as f64);
    let rel_threshold_lufs = -0.691 + 10.0 * abs_mean.log10() - 10.0;

    let mut rel_sum = 0.0_f64;
    let mut rel_count = 0usize;
    for &p in &block_powers {
        if p > 0.0 {
            let l = -0.691 + 10.0 * p.log10();
            if l > -70.0 && l > rel_threshold_lufs {
                rel_sum += p;
                rel_count += 1;
            }
        }
    }

    if rel_count == 0 {
        return (SILENCE_DBFS, true);
    }

    let rel_mean = rel_sum / (rel_count as f64);
    let integrated = (-0.691 + 10.0 * rel_mean.log10()).max(SILENCE_DBFS);
    (integrated, true)
}

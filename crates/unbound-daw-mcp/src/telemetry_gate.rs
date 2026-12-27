use std::f64::consts::PI;

use serde::{Deserialize, Serialize};
use unbound_daw_core::timebase::SampleRate;
use unbound_daw_dsp::telemetry::{
    DetailedAcousticReport as DspDetailedAcousticReport, analyze_stereo_slices_detailed,
};

pub use unbound_daw_core::acoustic::{
    AcousticDelta, AcousticGatePolicy, AcousticGateProfile, AcousticGateVerdict,
    AcousticPolicyError, AcousticReport, BandAssertion, BandAssertions, BandEnergies,
    BandEnergyDeltas, CLEAN_MIX_MAX_LUFS, CLEAN_MIX_MAX_TRUE_PEAK_DBTP, CLEAN_MIX_MIN_LUFS,
    DEFAULT_MAX_DC_OFFSET, DEFAULT_MIN_RMS_DBFS, DetailedAcousticReport, EnvelopeProfile,
    ExtendedAcousticFeatures, GateFinding, GateFindingSeverity, GateVerdictStatus, PitchEstimate,
    SATURATED_MAX_CLIP_RATIO, SATURATED_MAX_LUFS, SATURATED_MAX_TRUE_PEAK_DBTP, SATURATED_MIN_LUFS,
    SILENCE_DBFS, SpectralBandProfile, compute_acoustic_delta,
};

pub const DEFAULT_MAX_RENDER_DURATION_SECS: f64 = 60.0;

const FFT_SIZE: usize = 1024;
const SPECTRAL_FRAME_BUDGET: usize = 8;
const PITCH_WINDOW_SIZE: usize = 2048;
const PITCH_FRAME_BUDGET: usize = 4;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TelemetryRenderOutcome {
    pub target: String,
    pub sample_rate_hz: u32,
    pub seed: u64,
    pub start_tick: u64,
    pub end_tick: u64,
    pub report: DetailedAcousticReport,
    pub verdict: AcousticGateVerdict,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PreviewAcousticComparison {
    pub sample_rate_hz: u32,
    pub seed: u64,
    pub start_tick: u64,
    pub end_tick: u64,
    pub baseline_a: DetailedAcousticReport,
    pub baseline_verdict: AcousticGateVerdict,
    pub candidate_b: DetailedAcousticReport,
    pub candidate_verdict: AcousticGateVerdict,
    pub delta: AcousticDelta,
}

pub fn evaluate_acoustic_gate(
    report: &DetailedAcousticReport,
    policy: &AcousticGatePolicy,
) -> AcousticGateVerdict {
    policy.evaluate(report)
}

pub fn adapt_dsp_detailed_report(
    dsp_report: DspDetailedAcousticReport,
    sample_rate: SampleRate,
    acoustic_features: Option<ExtendedAcousticFeatures>,
) -> DetailedAcousticReport {
    let total_samples = dsp_report.core.frame_count.saturating_mul(2);
    let clip_ratio = if total_samples == 0 {
        0.0
    } else {
        (dsp_report.core.clip_sample_count as f64) / (total_samples as f64)
    };
    DetailedAcousticReport {
        core: AcousticReport {
            frame_count: dsp_report.core.frame_count,
            peak_abs: dsp_report.core.peak_abs,
            peak_dbfs: dsp_report.core.peak_dbfs,
            rms_abs: dsp_report.core.rms_abs,
            rms_dbfs: dsp_report.core.rms_dbfs,
            dc_offset_l: dsp_report.core.dc_offset_l,
            dc_offset_r: dsp_report.core.dc_offset_r,
            clip_sample_count: dsp_report.core.clip_sample_count,
            nan_inf_count: dsp_report.core.nan_inf_count,
            band_energies: BandEnergies {
                low_dbfs: dsp_report.core.band_energies.low_dbfs,
                mid_dbfs: dsp_report.core.band_energies.mid_dbfs,
                high_dbfs: dsp_report.core.band_energies.high_dbfs,
            },
            approx_lufs: dsp_report.core.approx_lufs,
            max_step_delta: dsp_report.core.max_step_delta,
        },
        sample_rate_hz: sample_rate.get(),
        integrated_lufs: dsp_report.integrated_lufs,
        lufs_gated: dsp_report.lufs_gated,
        true_peak_abs: dsp_report.true_peak_abs,
        true_peak_dbtp: dsp_report.true_peak_dbtp,
        clip_ratio,
        spectral_bands: SpectralBandProfile {
            sub_bass_dbfs: dsp_report.spectral_bands.sub_bass_dbfs,
            bass_dbfs: dsp_report.spectral_bands.bass_dbfs,
            low_mid_dbfs: dsp_report.spectral_bands.low_mid_dbfs,
            high_mid_dbfs: dsp_report.spectral_bands.high_mid_dbfs,
            presence_dbfs: dsp_report.spectral_bands.presence_dbfs,
            brilliance_dbfs: dsp_report.spectral_bands.brilliance_dbfs,
        },
        acoustic_features,
    }
}

pub fn analyze_stereo_detailed_report(
    left: &[f32],
    right: &[f32],
    sample_rate: SampleRate,
) -> DetailedAcousticReport {
    let dsp_report = analyze_stereo_slices_detailed(left, right, sample_rate);
    let features = extract_extended_acoustic_features(left, right, sample_rate);
    adapt_dsp_detailed_report(dsp_report, sample_rate, features)
}

pub fn extract_extended_acoustic_features(
    left: &[f32],
    right: &[f32],
    sample_rate: SampleRate,
) -> Option<ExtendedAcousticFeatures> {
    let frame_count = left.len().min(right.len());
    if frame_count == 0 {
        return None;
    }

    let mut mono = Vec::with_capacity(frame_count);
    for i in 0..frame_count {
        let l = f64::from(left[i]);
        let r = f64::from(right[i]);
        let cl = if l.is_finite() { l } else { 0.0 };
        let cr = if r.is_finite() { r } else { 0.0 };
        mono.push(0.5 * (cl + cr));
    }

    let sr = f64::from(sample_rate.get());
    let envelope_profile = compute_envelope_profile(&mono, sr);
    let (spectral_centroid_hz, spectral_rolloff_85_hz, spectral_rolloff_95_hz, spectral_flatness) =
        compute_spectral_features(&mono, sr);
    let pitch_estimate = compute_pitch_estimate(&mono, sr);

    Some(ExtendedAcousticFeatures {
        spectral_centroid_hz,
        spectral_rolloff_85_hz,
        spectral_rolloff_95_hz,
        spectral_flatness,
        envelope_profile,
        pitch_estimate,
    })
}

fn compute_envelope_profile(mono: &[f64], sr: f64) -> EnvelopeProfile {
    let n = mono.len();
    let mut curve = [0.0_f64; 16];
    let mut overall_sq = 0.0_f64;
    let mut peak_abs = 0.0_f64;
    for &s in mono {
        let a = s.abs();
        if a > peak_abs {
            peak_abs = a;
        }
        overall_sq += s * s;
    }
    let overall_rms = (overall_sq / (n as f64)).sqrt();
    let crest_factor_db = if overall_rms > 1e-12 && peak_abs > 1e-12 {
        20.0 * (peak_abs / overall_rms).log10()
    } else {
        0.0
    };

    for (seg, slot) in curve.iter_mut().enumerate() {
        let start = seg * n / 16;
        let end = ((seg + 1) * n / 16).max(start + 1).min(n);
        if start < end {
            let mut sum_sq = 0.0_f64;
            for &s in &mono[start..end] {
                sum_sq += s * s;
            }
            *slot = (sum_sq / ((end - start) as f64)).sqrt();
        }
    }

    let hop = ((0.005 * sr).round() as usize).max(1);
    let win = ((0.010 * sr).round() as usize).max(1).min(n);
    let mut env_frames = Vec::new();
    let mut pos = 0usize;
    while pos < n {
        let end = (pos + win).min(n);
        let mut sq = 0.0_f64;
        for &s in &mono[pos..end] {
            sq += s * s;
        }
        env_frames.push((sq / ((end - pos) as f64)).sqrt());
        pos += hop;
    }

    let mut peak_idx = 0usize;
    let mut peak_env = 0.0_f64;
    for (idx, &val) in env_frames.iter().enumerate() {
        if val > peak_env {
            peak_env = val;
            peak_idx = idx;
        }
    }

    let hop_ms = (hop as f64) * 1000.0 / sr;
    let (attack_time_ms, decay_time_ms) = if peak_env <= 1e-9 || env_frames.is_empty() {
        (0.0, 0.0)
    } else {
        let low_thresh = 0.1 * peak_env;
        let high_thresh = 0.9 * peak_env;
        let attack_start = env_frames[..=peak_idx]
            .iter()
            .position(|&v| v >= low_thresh)
            .unwrap_or(0);
        let attack_end = env_frames[attack_start..=peak_idx]
            .iter()
            .position(|&v| v >= high_thresh)
            .map_or(peak_idx, |offset| attack_start + offset);
        let decay_end = env_frames[peak_idx..]
            .iter()
            .position(|&v| v <= low_thresh)
            .map_or(env_frames.len().saturating_sub(1), |offset| {
                peak_idx + offset
            });
        (
            (attack_end.saturating_sub(attack_start) as f64) * hop_ms,
            (decay_end.saturating_sub(peak_idx) as f64) * hop_ms,
        )
    };

    EnvelopeProfile {
        attack_time_ms,
        decay_time_ms,
        crest_factor_db,
        envelope_rms_curve: curve,
    }
}

fn compute_spectral_features(mono: &[f64], sr: f64) -> (f64, f64, f64, f64) {
    let n = mono.len();
    let half_bins = FFT_SIZE / 2;
    let mut power_acc = vec![0.0_f64; half_bins + 1];
    let frame_starts: Vec<usize> = if n <= FFT_SIZE {
        vec![0]
    } else {
        let count = SPECTRAL_FRAME_BUDGET.min((n / (FFT_SIZE / 2)).max(1));
        let max_start = n - FFT_SIZE;
        if count <= 1 {
            vec![0]
        } else {
            (0..count)
                .map(|i| i * max_start / (count - 1))
                .collect()
        }
    };

    let mut re = vec![0.0_f64; FFT_SIZE];
    let mut im = vec![0.0_f64; FFT_SIZE];
    let denom = (FFT_SIZE - 1) as f64;

    for &start in &frame_starts {
        for k in 0..FFT_SIZE {
            let sample = mono.get(start + k).copied().unwrap_or(0.0);
            let window = 0.5 * (1.0 - (2.0 * PI * (k as f64) / denom).cos());
            re[k] = sample * window;
            im[k] = 0.0;
        }
        fft_radix2_in_place(&mut re, &mut im);
        for bin in 0..=half_bins {
            power_acc[bin] += re[bin] * re[bin] + im[bin] * im[bin];
        }
    }

    let inv_frames = 1.0 / (frame_starts.len() as f64);
    let bin_hz = sr / (FFT_SIZE as f64);
    let mut total_power = 0.0_f64;
    let mut weighted_freq = 0.0_f64;
    let mut log_sum = 0.0_f64;
    let mut active_bins = 0usize;

    for (bin, p) in power_acc.iter_mut().enumerate().skip(1) {
        *p *= inv_frames;
        let power = *p;
        total_power += power;
        weighted_freq += (bin as f64) * bin_hz * power;
        log_sum += (power + 1e-24).ln();
        active_bins += 1;
    }

    if total_power <= 1e-20 || active_bins == 0 {
        return (0.0, 0.0, 0.0, 0.0);
    }

    let centroid_hz = weighted_freq / total_power;
    let target_85 = 0.85 * total_power;
    let target_95 = 0.95 * total_power;
    let mut cum = 0.0_f64;
    let mut rolloff_85_hz = 0.0_f64;
    let mut rolloff_95_hz = 0.0_f64;
    let mut found_85 = false;
    let mut found_95 = false;

    for (bin, &power) in power_acc.iter().enumerate().skip(1) {
        cum += power;
        let freq = (bin as f64) * bin_hz;
        if !found_85 && cum >= target_85 {
            rolloff_85_hz = freq;
            found_85 = true;
        }
        if !found_95 && cum >= target_95 {
            rolloff_95_hz = freq;
            found_95 = true;
            break;
        }
    }

    let geo_mean = (log_sum / (active_bins as f64)).exp();
    let arith_mean = total_power / (active_bins as f64);
    let flatness = if arith_mean > 1e-24 {
        (geo_mean / arith_mean).clamp(0.0, 1.0)
    } else {
        0.0
    };

    (centroid_hz, rolloff_85_hz, rolloff_95_hz, flatness)
}

fn fft_radix2_in_place(re: &mut [f64], im: &mut [f64]) {
    let n = re.len();
    let mut j = 0usize;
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

    let mut len = 2usize;
    while len <= n {
        let half = len / 2;
        let ang = -2.0 * PI / (len as f64);
        let wlen_re = ang.cos();
        let wlen_im = ang.sin();
        let mut i = 0usize;
        while i < n {
            let mut w_re = 1.0_f64;
            let mut w_im = 0.0_f64;
            for k in 0..half {
                let u_re = re[i + k];
                let u_im = im[i + k];
                let v_re = re[i + k + half] * w_re - im[i + k + half] * w_im;
                let v_im = re[i + k + half] * w_im + im[i + k + half] * w_re;
                re[i + k] = u_re + v_re;
                im[i + k] = u_im + v_im;
                re[i + k + half] = u_re - v_re;
                im[i + k + half] = u_im - v_im;
                let next_re = w_re * wlen_re - w_im * wlen_im;
                w_im = w_re * wlen_im + w_im * wlen_re;
                w_re = next_re;
            }
            i += len;
        }
        len <<= 1;
    }
}

fn compute_pitch_estimate(mono: &[f64], sr: f64) -> PitchEstimate {
    let n = mono.len();
    let win = PITCH_WINDOW_SIZE.min(n);
    let min_lag = ((sr / 2000.0).floor() as usize).max(2);
    let max_lag = ((sr / 50.0).ceil() as usize).min(win / 2);
    if max_lag <= min_lag + 1 {
        return PitchEstimate {
            fundamental_hz: None,
            confidence: 0.0,
            voiced_ratio: 0.0,
        };
    }

    let starts: Vec<usize> = if n <= win {
        vec![0]
    } else {
        let count = PITCH_FRAME_BUDGET;
        let max_start = n - win;
        (0..count)
            .map(|i| i * max_start / (count - 1))
            .collect()
    };

    let mut best_conf = 0.0_f64;
    let mut best_f0: Option<f64> = None;
    let mut voiced_frames = 0usize;

    for &start in &starts {
        let slice = &mono[start..start + win];
        let mut energy = 0.0_f64;
        for &s in slice {
            energy += s * s;
        }
        if energy <= 1e-12 {
            continue;
        }

        let mut corr_best = -1.0_f64;
        let mut lag_best = min_lag;
        let mut prev_corr = 0.0_f64;
        let mut best_prev = 0.0_f64;
        let mut best_next = 0.0_f64;
        let mut capture_next = false;

        for lag in min_lag..=max_lag {
            let mut acc = 0.0_f64;
            let limit = win - lag;
            for i in 0..limit {
                acc += slice[i] * slice[i + lag];
            }
            let norm = acc / energy;
            if capture_next {
                best_next = norm;
                capture_next = false;
            }
            if norm > corr_best {
                corr_best = norm;
                lag_best = lag;
                best_prev = prev_corr;
                best_next = norm;
                capture_next = true;
            }
            prev_corr = norm;
        }

        let conf = corr_best.clamp(0.0, 1.0);
        if conf >= 0.45 {
            voiced_frames += 1;
        }
        if conf > best_conf {
            best_conf = conf;
            if conf >= 0.35 {
                let denom = best_prev - 2.0 * corr_best + best_next;
                let shift = if denom.abs() > 1e-12 {
                    (0.5 * (best_prev - best_next) / denom).clamp(-0.5, 0.5)
                } else {
                    0.0
                };
                let refined_lag = (lag_best as f64) + shift;
                if refined_lag > 1.0 {
                    best_f0 = Some(sr / refined_lag);
                }
            }
        }
    }

    PitchEstimate {
        fundamental_hz: best_f0,
        confidence: best_conf,
        voiced_ratio: (voiced_frames as f64) / (starts.len() as f64),
    }
}

use std::f64::consts::TAU;
use std::path::{Component, Path};

use serde::{Deserialize, Serialize};
use unbound_daw_core::acoustic::{SILENCE_DBFS, SpectralBandProfile};
use unbound_daw_core::timebase::SampleRate;
use unbound_daw_dsp::telemetry::analyze_stereo_slices_detailed;
use unbound_daw_dsp::wav_import::{ReferenceWavImportConfig, import_reference_wav};

use crate::error::McpError;

const MAX_REFERENCE_SAMPLES: usize = 48_000 * 30;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AudioFeatureVector {
    pub sample_rate_hz: u32,
    pub duration_secs: f64,
    pub rms_dbfs: f64,
    pub peak_dbfs: f64,
    pub integrated_lufs: f64,
    pub attack_time_ms: f64,
    pub decay_time_ms: f64,
    pub crest_factor_db: f64,
    pub sustain_ratio: f64,
    pub transient_ratio: f64,
    pub spectral_centroid_hz: f64,
    pub spectral_rolloff_85_hz: f64,
    pub spectral_flatness: f64,
    pub spectral_bands: SpectralBandProfile,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fundamental_hz: Option<f64>,
    pub fundamental_confidence: f64,
    pub pitch_stability_cents: f64,
    pub pitch_trajectory_hz: Vec<f64>,
    pub harmonic_ratio: f64,
    pub inharmonicity_ratio: f64,
    pub temporal_evolution: f64,
    pub envelope_curve: [f64; 16],
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ResidualBreakdown {
    pub total_distance: f64,
    pub spectral_residual: f64,
    pub envelope_residual: f64,
    pub harmonic_residual: f64,
    pub pitch_residual: f64,
    pub temporal_residual: f64,
}

fn validate_safe_wav_path(path: &Path) -> Result<(), McpError> {
    if path.as_os_str().is_empty() {
        return Err(McpError::invalid_field(
            "reference_wav_path",
            "path must not be empty",
        ));
    }
    for component in path.components() {
        if matches!(component, Component::ParentDir) {
            return Err(McpError::invalid_field(
                "reference_wav_path",
                "path must not contain parent directory traversal ('..')",
            ));
        }
    }
    Ok(())
}

pub fn load_target_audio(
    wav_path: Option<&Path>,
    samples: Option<&[f32]>,
    sample_rate_hz: u32,
) -> Result<(Vec<f32>, SampleRate), McpError> {
    match (wav_path, samples) {
        (Some(path), None) => {
            validate_safe_wav_path(path)?;
            let target_sr = SampleRate::new(sample_rate_hz)?;
            let config = ReferenceWavImportConfig {
                target_sample_rate: target_sr,
                ..ReferenceWavImportConfig::default()
            };
            let imported = import_reference_wav(path, &config)
                .map_err(|err| McpError::invalid_field("reference_wav_path", err.to_string()))?;
            if imported.mono_samples.is_empty() {
                return Err(McpError::invalid_field(
                    "reference_wav_path",
                    "imported audio contains zero samples",
                ));
            }
            Ok((imported.mono_samples, target_sr))
        }
        (None, Some(slice)) => {
            if slice.is_empty() {
                return Err(McpError::invalid_field(
                    "reference_samples",
                    "reference_samples must not be empty",
                ));
            }
            if slice.len() > MAX_REFERENCE_SAMPLES {
                return Err(McpError::invalid_field(
                    "reference_samples",
                    format!("reference_samples exceeds max length {MAX_REFERENCE_SAMPLES}"),
                ));
            }
            if slice.iter().any(|s| !s.is_finite()) {
                return Err(McpError::invalid_field(
                    "reference_samples",
                    "reference_samples must contain only finite numbers",
                ));
            }
            let sr = SampleRate::new(sample_rate_hz)?;
            Ok((slice.to_vec(), sr))
        }
        (Some(_), Some(_)) => Err(McpError::invalid_params(
            "provide either reference_wav_path or reference_samples, not both",
        )),
        (None, None) => Err(McpError::invalid_params(
            "either reference_wav_path or reference_samples is required",
        )),
    }
}

fn slice_rms(samples: &[f32]) -> f64 {
    if samples.is_empty() {
        return 0.0;
    }
    let sum_sq: f64 = samples
        .iter()
        .map(|&s| {
            let v = f64::from(s);
            v * v
        })
        .sum();
    (sum_sq / samples.len() as f64).sqrt()
}

fn goertzel_power(samples: &[f32], freq_hz: f64, sample_rate_hz: f64) -> f64 {
    if samples.is_empty() || freq_hz <= 0.0 || freq_hz >= 0.49 * sample_rate_hz {
        return 0.0;
    }
    let omega = TAU * freq_hz / sample_rate_hz;
    let coeff = 2.0 * omega.cos();
    let mut s_prev = 0.0_f64;
    let mut s_prev2 = 0.0_f64;
    let n = samples.len() as f64;
    for (idx, &sample) in samples.iter().enumerate() {
        let hann = 0.5 * (1.0 - (TAU * idx as f64 / n).cos());
        let x = f64::from(sample) * hann;
        let s = x + coeff * s_prev - s_prev2;
        s_prev2 = s_prev;
        s_prev = s;
    }
    let power = s_prev * s_prev + s_prev2 * s_prev2 - coeff * s_prev * s_prev2;
    power.max(0.0)
}

fn estimate_window_f0(window: &[f32], sample_rate_hz: f64) -> Option<f64> {
    if window.len() < 256 || slice_rms(window) < 1e-4 {
        return None;
    }
    let min_lag = ((sample_rate_hz / 2_000.0).floor() as usize).max(8);
    let max_lag = ((sample_rate_hz / 40.0).ceil() as usize).min(window.len() / 2);
    if min_lag >= max_lag {
        return None;
    }
    let mut energy = 0.0_f64;
    for &s in window {
        let v = f64::from(s);
        energy += v * v;
    }
    if energy <= 1e-9 {
        return None;
    }
    let mut best_lag = 0usize;
    let mut best_corr = 0.0_f64;
    for lag in min_lag..=max_lag {
        let mut dot = 0.0_f64;
        let len = window.len() - lag;
        for i in 0..len {
            dot += f64::from(window[i]) * f64::from(window[i + lag]);
        }
        let norm = dot / energy;
        if norm > best_corr {
            best_corr = norm;
            best_lag = lag;
        }
    }
    if best_lag > 0 && best_corr >= 0.32 {
        Some(sample_rate_hz / best_lag as f64)
    } else {
        None
    }
}

fn estimate_harmonic_ratio(samples: &[f32], f0_hz: Option<f64>, sample_rate_hz: f64) -> f64 {
    let Some(f0) = f0_hz else {
        return 0.0;
    };
    if !f0.is_finite() || f0 < 25.0 || samples.len() < 256 {
        return 0.0;
    }
    let slice_len = samples.len().min(4096);
    let offset = (samples.len().saturating_sub(slice_len)) / 4;
    let seg = &samples[offset..offset + slice_len];
    let nyquist = 0.48 * sample_rate_hz;
    let mut harmonic_energy = 0.0_f64;
    let mut inharmonic_energy = 0.0_f64;
    for k in 1..=8 {
        let hf = f0 * k as f64;
        if hf < nyquist {
            harmonic_energy += goertzel_power(seg, hf, sample_rate_hz);
        }
        let inf = f0 * (k as f64 + 0.5);
        if inf < nyquist {
            inharmonic_energy += goertzel_power(seg, inf, sample_rate_hz);
        }
    }
    let total = harmonic_energy + inharmonic_energy;
    if total <= 1e-12 {
        0.0
    } else {
        (harmonic_energy / total).clamp(0.0, 1.0)
    }
}

fn estimate_segment_centroid(samples: &[f32], sample_rate_hz: f64) -> f64 {
    if samples.len() < 64 {
        return 0.0;
    }
    let report = analyze_stereo_slices_detailed(
        samples,
        samples,
        SampleRate::new(sample_rate_hz.round() as u32).unwrap_or(SampleRate::new(48_000).unwrap()),
    );
    report
        .acoustic_features
        .map_or(0.0, |f| f.spectral_centroid_hz)
}

pub fn extract_audio_features(mono: &[f32], sample_rate: SampleRate) -> AudioFeatureVector {
    let sr_hz = f64::from(sample_rate.get());
    let duration_secs = mono.len() as f64 / sr_hz;
    let report = analyze_stereo_slices_detailed(mono, mono, sample_rate);
    let ext = report.acoustic_features;

    let (attack_time_ms, decay_time_ms, crest_factor_db, envelope_curve) = match ext {
        Some(f) => (
            f.envelope_profile.attack_time_ms,
            f.envelope_profile.decay_time_ms,
            f.envelope_profile.crest_factor_db,
            f.envelope_profile.envelope_rms_curve,
        ),
        None => (0.0, 0.0, 0.0, [0.0; 16]),
    };

    let (spectral_centroid_hz, spectral_rolloff_85_hz, spectral_flatness) = match ext {
        Some(f) => (
            f.spectral_centroid_hz,
            f.spectral_rolloff_85_hz,
            f.spectral_flatness,
        ),
        None => (0.0, 0.0, 1.0),
    };

    let (mut fundamental_hz, mut fundamental_confidence) = match ext {
        Some(f) => (f.pitch_estimate.fundamental_hz, f.pitch_estimate.confidence),
        None => (None, 0.0),
    };

    let mut pitch_trajectory_hz = Vec::new();
    let num_windows = 6usize;
    let win_len = (mono.len() / num_windows).clamp(256, 2048);
    if mono.len() >= win_len {
        let step =
            (mono.len().saturating_sub(win_len) / num_windows.saturating_sub(1).max(1)).max(1);
        for w in 0..num_windows {
            let start = (w * step).min(mono.len() - win_len);
            if let Some(f0) = estimate_window_f0(&mono[start..start + win_len], sr_hz) {
                pitch_trajectory_hz.push(f0);
            }
        }
    }

    if fundamental_hz.is_none() && !pitch_trajectory_hz.is_empty() {
        let mut sorted = pitch_trajectory_hz.clone();
        sorted.sort_by(|a, b| a.total_cmp(b));
        fundamental_hz = Some(sorted[sorted.len() / 2]);
        fundamental_confidence = 0.55;
    }

    let pitch_stability_cents = if pitch_trajectory_hz.len() >= 2 {
        let median = {
            let mut sorted = pitch_trajectory_hz.clone();
            sorted.sort_by(|a, b| a.total_cmp(b));
            sorted[sorted.len() / 2]
        };
        let var: f64 = pitch_trajectory_hz
            .iter()
            .map(|&f| {
                let cents = 1_200.0 * (f / median.max(1.0)).log2();
                cents * cents
            })
            .sum::<f64>()
            / pitch_trajectory_hz.len() as f64;
        var.sqrt()
    } else {
        0.0
    };

    let harmonic_ratio = estimate_harmonic_ratio(mono, fundamental_hz, sr_hz);
    let inharmonicity_ratio = (1.0 - harmonic_ratio).clamp(0.0, 1.0);

    let peak_env = envelope_curve
        .iter()
        .copied()
        .fold(0.0_f64, f64::max)
        .max(1e-9);
    let late_env = (envelope_curve[10] + envelope_curve[11] + envelope_curve[12]) / 3.0;
    let sustain_ratio = (late_env / peak_env).clamp(0.0, 1.0);

    let early_frames = ((0.04 * sr_hz) as usize).clamp(1, mono.len().max(1));
    let early_rms = slice_rms(&mono[..early_frames.min(mono.len())]);
    let body_rms = slice_rms(mono).max(1e-9);
    let transient_ratio = ((early_rms / body_rms) / 2.5).clamp(0.0, 1.0);

    let temporal_evolution = if mono.len() >= 512 {
        let third = mono.len() / 3;
        let c_early = estimate_segment_centroid(&mono[..third], sr_hz);
        let c_late = estimate_segment_centroid(&mono[third..third * 2], sr_hz);
        if c_early > 20.0 && c_late > 20.0 {
            ((c_early / c_late).log2().abs() / 2.5).clamp(0.0, 1.0)
        } else {
            0.0
        }
    } else {
        0.0
    };

    AudioFeatureVector {
        sample_rate_hz: sample_rate.get(),
        duration_secs,
        rms_dbfs: report.core.rms_dbfs,
        peak_dbfs: report.core.peak_dbfs,
        integrated_lufs: report.integrated_lufs,
        attack_time_ms,
        decay_time_ms,
        crest_factor_db,
        sustain_ratio,
        transient_ratio,
        spectral_centroid_hz,
        spectral_rolloff_85_hz,
        spectral_flatness,
        spectral_bands: report.spectral_bands,
        fundamental_hz,
        fundamental_confidence,
        pitch_stability_cents,
        pitch_trajectory_hz,
        harmonic_ratio,
        inharmonicity_ratio,
        temporal_evolution,
        envelope_curve,
    }
}

fn band_array(bands: &SpectralBandProfile) -> [f64; 6] {
    [
        bands.sub_bass_dbfs,
        bands.bass_dbfs,
        bands.low_mid_dbfs,
        bands.high_mid_dbfs,
        bands.presence_dbfs,
        bands.brilliance_dbfs,
    ]
}

fn normalize_bands(bands: &SpectralBandProfile) -> [f64; 6] {
    let raw = band_array(bands);
    let mean = raw.iter().sum::<f64>() / 6.0;
    let mut out = [0.0_f64; 6];
    for (idx, &val) in raw.iter().enumerate() {
        out[idx] = val - mean;
    }
    out
}

pub fn compute_feature_residuals(
    target: &AudioFeatureVector,
    candidate: &AudioFeatureVector,
) -> ResidualBreakdown {
    if candidate.rms_dbfs <= SILENCE_DBFS + 12.0 {
        return ResidualBreakdown {
            total_distance: 1.0,
            spectral_residual: 1.0,
            envelope_residual: 1.0,
            harmonic_residual: 1.0,
            pitch_residual: 1.0,
            temporal_residual: 1.0,
        };
    }

    let t_bands = normalize_bands(&target.spectral_bands);
    let c_bands = normalize_bands(&candidate.spectral_bands);
    let band_diff = t_bands
        .iter()
        .zip(c_bands.iter())
        .map(|(a, b)| (a - b).abs())
        .sum::<f64>()
        / 6.0;
    let band_res = (band_diff / 18.0).clamp(0.0, 1.0);

    let centroid_res =
        if target.spectral_centroid_hz > 20.0 && candidate.spectral_centroid_hz > 20.0 {
            ((target.spectral_centroid_hz / candidate.spectral_centroid_hz)
                .log2()
                .abs()
                / 2.5)
                .clamp(0.0, 1.0)
        } else {
            0.5
        };
    let flatness_res = (target.spectral_flatness - candidate.spectral_flatness)
        .abs()
        .clamp(0.0, 1.0);
    let spectral_residual =
        (0.45 * band_res + 0.40 * centroid_res + 0.15 * flatness_res).clamp(0.0, 1.0);

    let attack_res =
        ((target.attack_time_ms + 5.0).ln() - (candidate.attack_time_ms + 5.0).ln()).abs() / 3.2;
    let decay_res =
        ((target.decay_time_ms + 15.0).ln() - (candidate.decay_time_ms + 15.0).ln()).abs() / 3.2;
    let sustain_res = (target.sustain_ratio - candidate.sustain_ratio).abs();
    let t_peak = target
        .envelope_curve
        .iter()
        .copied()
        .fold(0.0_f64, f64::max)
        .max(1e-9);
    let c_peak = candidate
        .envelope_curve
        .iter()
        .copied()
        .fold(0.0_f64, f64::max)
        .max(1e-9);
    let curve_res = target
        .envelope_curve
        .iter()
        .zip(candidate.envelope_curve.iter())
        .map(|(a, b)| (a / t_peak - b / c_peak).abs())
        .sum::<f64>()
        / 16.0;
    let envelope_residual = (0.30 * attack_res.min(1.0)
        + 0.20 * decay_res.min(1.0)
        + 0.20 * sustain_res.min(1.0)
        + 0.30 * curve_res.min(1.0))
    .clamp(0.0, 1.0);

    let harmonic_residual = (target.harmonic_ratio - candidate.harmonic_ratio)
        .abs()
        .clamp(0.0, 1.0);

    let pitch_residual = match (target.fundamental_hz, candidate.fundamental_hz) {
        (Some(tf), Some(cf)) if tf > 20.0 && cf > 20.0 => {
            let octaves = (tf / cf).log2().abs();
            let mod_oct = (octaves - octaves.round()).abs();
            (mod_oct * 4.0).clamp(0.0, 1.0)
        }
        (Some(_), None) => 0.75,
        (None, Some(_)) => 0.35,
        _ => 0.0,
    };

    let temporal_residual = (target.temporal_evolution - candidate.temporal_evolution)
        .abs()
        .clamp(0.0, 1.0);

    let total_distance = (0.38 * spectral_residual
        + 0.32 * envelope_residual
        + 0.14 * harmonic_residual
        + 0.10 * pitch_residual
        + 0.06 * temporal_residual)
        .clamp(0.0, 1.0);

    ResidualBreakdown {
        total_distance,
        spectral_residual,
        envelope_residual,
        harmonic_residual,
        pitch_residual,
        temporal_residual,
    }
}

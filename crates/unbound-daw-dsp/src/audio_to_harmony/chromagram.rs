use serde::{Deserialize, Serialize};

use super::cqt::{CQT_MIN_MIDI, CQT_SEMITONE_COUNT, CqtSpectrogram};
use super::{HarmonyAnalysisError, compare_f64_deterministic, sanitize_f64};

pub const CHROMA_BINS: usize = 12;
const HARMONIC_SEMITONE_OFFSETS: [usize; 4] = [0, 12, 19, 24];

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum TuningMode {
    Auto,
    FixedCents { cents: f64 },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChromagramConfig {
    pub tuning_mode: TuningMode,
    pub silence_threshold_dbfs: f64,
    pub harmonic_count: usize,
    pub harmonic_decay: f64,
    pub log_compression_gamma: f64,
}

impl Default for ChromagramConfig {
    fn default() -> Self {
        Self {
            tuning_mode: TuningMode::Auto,
            silence_threshold_dbfs: -55.0,
            harmonic_count: 4,
            harmonic_decay: 0.6,
            log_compression_gamma: 10.0,
        }
    }
}

impl ChromagramConfig {
    pub fn validate(&self) -> Result<(), HarmonyAnalysisError> {
        if let TuningMode::FixedCents { cents } = self.tuning_mode
            && (!cents.is_finite() || cents < -50.0 || cents > 50.0)
        {
            return Err(HarmonyAnalysisError::InvalidParameter {
                name: "tuning_cents",
                reason: "must be finite and within [-50.0, 50.0]",
            });
        }
        if !self.silence_threshold_dbfs.is_finite()
            || self.silence_threshold_dbfs < -120.0
            || self.silence_threshold_dbfs > 0.0
        {
            return Err(HarmonyAnalysisError::InvalidParameter {
                name: "silence_threshold_dbfs",
                reason: "must be finite and within [-120.0, 0.0]",
            });
        }
        if self.harmonic_count == 0 || self.harmonic_count > HARMONIC_SEMITONE_OFFSETS.len() {
            return Err(HarmonyAnalysisError::InvalidParameter {
                name: "harmonic_count",
                reason: "must be in 1..=4",
            });
        }
        if !self.harmonic_decay.is_finite()
            || self.harmonic_decay < 0.0
            || self.harmonic_decay > 1.0
        {
            return Err(HarmonyAnalysisError::InvalidParameter {
                name: "harmonic_decay",
                reason: "must be finite and within [0.0, 1.0]",
            });
        }
        if !self.log_compression_gamma.is_finite() || self.log_compression_gamma <= 0.0 {
            return Err(HarmonyAnalysisError::InvalidParameter {
                name: "log_compression_gamma",
                reason: "must be finite and > 0.0",
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChromaFrame {
    pub center_sample: usize,
    pub chroma: [f64; CHROMA_BINS],
    pub is_silent: bool,
    pub rms_dbfs: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Chromagram {
    pub sample_rate_hz: u32,
    pub hop_size: usize,
    pub estimated_tuning_cents: f64,
    pub frames: Vec<ChromaFrame>,
}

pub fn estimate_tuning_cents(spectrogram: &CqtSpectrogram, silence_threshold_dbfs: f64) -> f64 {
    if spectrogram.bins_per_semitone != 3 {
        return 0.0;
    }

    let mut deviations: Vec<f64> = Vec::new();

    for frame in &spectrogram.frames {
        if frame.rms_dbfs < silence_threshold_dbfs || frame.magnitudes.len() < 3 {
            continue;
        }
        let mut frame_max = 0.0_f64;
        for &m in &frame.magnitudes {
            if m.is_finite() && m > frame_max {
                frame_max = m;
            }
        }
        if frame_max <= 1.0e-9 {
            continue;
        }
        let peak_floor = frame_max * 0.25;

        for idx in 1..(frame.magnitudes.len() - 1) {
            let left = sanitize_f64(frame.magnitudes[idx - 1], 0.0);
            let center = sanitize_f64(frame.magnitudes[idx], 0.0);
            let right = sanitize_f64(frame.magnitudes[idx + 1], 0.0);
            if center >= peak_floor && center >= left && center >= right {
                let denom = left - 2.0 * center + right;
                let delta = if denom.abs() > 1.0e-12 {
                    (0.5 * (left - right) / denom).clamp(-0.5, 0.5)
                } else {
                    0.0
                };
                let fine_pos = idx as f64 + delta;
                let semitone_pos = (fine_pos - 1.0) / 3.0;
                let deviation_semitones = semitone_pos - semitone_pos.round();
                let deviation_cents = (deviation_semitones * 100.0).clamp(-50.0, 50.0);
                if deviation_cents.is_finite() {
                    deviations.push(deviation_cents);
                }
            }
        }
    }

    if deviations.is_empty() {
        return 0.0;
    }

    deviations.sort_by(|a, b| compare_f64_deterministic(*a, *b));
    let mid = deviations.len() / 2;
    let median = if deviations.len().is_multiple_of(2) {
        0.5 * (deviations[mid - 1] + deviations[mid])
    } else {
        deviations[mid]
    };
    sanitize_f64(median, 0.0).clamp(-50.0, 50.0)
}

pub fn extract_chromagram(
    spectrogram: &CqtSpectrogram,
    config: &ChromagramConfig,
) -> Result<Chromagram, HarmonyAnalysisError> {
    config.validate()?;
    let tuning_cents = match config.tuning_mode {
        TuningMode::Auto => estimate_tuning_cents(spectrogram, config.silence_threshold_dbfs),
        TuningMode::FixedCents { cents } => cents.clamp(-50.0, 50.0),
    };

    let mut harmonic_weights = [0.0_f64; 4];
    for (idx, slot) in harmonic_weights
        .iter_mut()
        .enumerate()
        .take(config.harmonic_count)
    {
        *slot = config.harmonic_decay.powi(idx as i32);
    }

    let bps = spectrogram.bins_per_semitone;
    let bin_shift = (tuning_cents / 100.0) * (bps as f64);
    let mut frames = Vec::with_capacity(spectrogram.frames.len());

    for cqt_frame in &spectrogram.frames {
        if cqt_frame.rms_dbfs < config.silence_threshold_dbfs {
            frames.push(ChromaFrame {
                center_sample: cqt_frame.center_sample,
                chroma: [0.0; CHROMA_BINS],
                is_silent: true,
                rms_dbfs: cqt_frame.rms_dbfs,
            });
            continue;
        }

        let mut semitone_mags = [0.0_f64; CQT_SEMITONE_COUNT];
        let mut max_mag = 0.0_f64;

        for (semi_idx, slot) in semitone_mags.iter_mut().enumerate() {
            let base_bin = if bps == 3 {
                (semi_idx * 3 + 1) as f64
            } else {
                semi_idx as f64
            };
            let sampled = sample_interpolated(&cqt_frame.magnitudes, base_bin + bin_shift);
            *slot = sampled;
            if sampled > max_mag {
                max_mag = sampled;
            }
        }

        if max_mag <= 1.0e-12 {
            frames.push(ChromaFrame {
                center_sample: cqt_frame.center_sample,
                chroma: [0.0; CHROMA_BINS],
                is_silent: true,
                rms_dbfs: cqt_frame.rms_dbfs,
            });
            continue;
        }

        let inv_max = 1.0 / max_mag;
        let mut chroma = [0.0_f64; CHROMA_BINS];

        for semi_idx in 0..CQT_SEMITONE_COUNT {
            let base_mag = semitone_mags[semi_idx] * inv_max;
            let mut harmonic_sum = 0.0_f64;
            for h_idx in 0..config.harmonic_count {
                let target_semi = semi_idx + HARMONIC_SEMITONE_OFFSETS[h_idx];
                if target_semi < CQT_SEMITONE_COUNT {
                    let norm_mag = semitone_mags[target_semi] * inv_max;
                    harmonic_sum += harmonic_weights[h_idx] * norm_mag;
                }
            }
            let weighted_energy = base_mag * harmonic_sum;
            let compressed = (1.0 + config.log_compression_gamma * weighted_energy).ln();
            let pitch_class = (usize::from(CQT_MIN_MIDI) + semi_idx) % CHROMA_BINS;
            chroma[pitch_class] += sanitize_f64(compressed, 0.0);
        }

        let normalized = l2_normalize_chroma(chroma);
        let is_silent = normalized.iter().all(|&v| v == 0.0);
        frames.push(ChromaFrame {
            center_sample: cqt_frame.center_sample,
            chroma: normalized,
            is_silent,
            rms_dbfs: cqt_frame.rms_dbfs,
        });
    }

    Ok(Chromagram {
        sample_rate_hz: spectrogram.sample_rate_hz,
        hop_size: spectrogram.hop_size,
        estimated_tuning_cents: tuning_cents,
        frames,
    })
}

pub fn l2_normalize_chroma(mut chroma: [f64; CHROMA_BINS]) -> [f64; CHROMA_BINS] {
    let mut sum_sq = 0.0_f64;
    for slot in &mut chroma {
        let v = sanitize_f64(*slot, 0.0).max(0.0);
        *slot = v;
        sum_sq += v * v;
    }
    let norm = sum_sq.sqrt();
    if norm <= 1.0e-12 || !norm.is_finite() {
        return [0.0; CHROMA_BINS];
    }
    for slot in &mut chroma {
        *slot /= norm;
    }
    chroma
}

fn sample_interpolated(values: &[f64], pos: f64) -> f64 {
    if values.is_empty() || !pos.is_finite() {
        return 0.0;
    }
    let max_pos = (values.len() - 1) as f64;
    let clamped = pos.clamp(0.0, max_pos);
    let idx0 = clamped.floor() as usize;
    let idx1 = (idx0 + 1).min(values.len() - 1);
    let frac = clamped - (idx0 as f64);
    let v0 = sanitize_f64(values[idx0], 0.0);
    let v1 = sanitize_f64(values[idx1], 0.0);
    v0 + frac * (v1 - v0)
}

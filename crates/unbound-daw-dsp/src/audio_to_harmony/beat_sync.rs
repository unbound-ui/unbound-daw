use serde::{Deserialize, Serialize};
use unbound_daw_core::tempo_map::TempoMap;
use unbound_daw_core::timebase::{PPQ, RoundingMode, SampleRate, Tick};

use super::chromagram::{CHROMA_BINS, Chromagram, l2_normalize_chroma};
use super::cqt::CqtSpectrogram;
use super::{HarmonyAnalysisError, compare_f64_deterministic, sanitize_f64};

const MIN_AUTO_BPM: f64 = 60.0;
const MAX_AUTO_BPM: f64 = 180.0;
const PREFERRED_BPM: f64 = 120.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BeatSubdivision {
    Beat,
    HalfBeat,
}

impl BeatSubdivision {
    pub const fn ticks_per_step(self) -> u64 {
        match self {
            Self::Beat => PPQ,
            Self::HalfBeat => PPQ / 2,
        }
    }

    pub const fn divisor(self) -> f64 {
        match self {
            Self::Beat => 1.0,
            Self::HalfBeat => 2.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BeatChromaFrame {
    pub beat_index: usize,
    pub start_sample: usize,
    pub end_sample: usize,
    pub start_sec: f64,
    pub end_sec: f64,
    pub chroma: [f64; CHROMA_BINS],
    pub is_silent: bool,
    pub rms_dbfs: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BeatSyncChromagram {
    pub sample_rate_hz: u32,
    pub estimated_bpm: f64,
    pub beats: Vec<BeatChromaFrame>,
}

pub fn build_tempo_map_beat_boundaries(
    tempo_map: &TempoMap,
    sample_rate_hz: u32,
    total_samples: usize,
    subdivision: BeatSubdivision,
) -> Result<(Vec<usize>, f64), HarmonyAnalysisError> {
    if total_samples == 0 {
        return Err(HarmonyAnalysisError::EmptyAudio);
    }
    let Ok(sr) = SampleRate::new(sample_rate_hz) else {
        return Err(HarmonyAnalysisError::UnsupportedSampleRate(sample_rate_hz));
    };
    let step_ticks = subdivision.ticks_per_step();
    let mut boundaries = Vec::new();
    boundaries.push(0usize);
    let mut tick_val = step_ticks;
    let max_steps = 100_000usize;

    for _ in 0..max_steps {
        let Ok(frame) = tempo_map.tick_to_sample(Tick::new(tick_val), sr, RoundingMode::Nearest)
        else {
            return Err(HarmonyAnalysisError::InvalidBeatBoundaries);
        };
        let sample = frame.get() as usize;
        if sample >= total_samples {
            break;
        }
        if sample > boundaries[boundaries.len() - 1] {
            boundaries.push(sample);
        }
        tick_val = tick_val.saturating_add(step_ticks);
    }

    if boundaries[boundaries.len() - 1] < total_samples {
        boundaries.push(total_samples);
    }

    let initial_bpm = sanitize_f64(tempo_map.bpm_at(Tick::ZERO), PREFERRED_BPM);
    Ok((boundaries, initial_bpm))
}

pub fn build_auto_beat_boundaries(
    spectrogram: &CqtSpectrogram,
    total_samples: usize,
    subdivision: BeatSubdivision,
) -> Result<(Vec<usize>, f64), HarmonyAnalysisError> {
    if total_samples == 0 || spectrogram.frames.is_empty() {
        return Err(HarmonyAnalysisError::EmptyAudio);
    }

    let flux = compute_low_mid_flux(spectrogram);
    let frame_rate_hz = f64::from(spectrogram.sample_rate_hz) / (spectrogram.hop_size as f64);
    let min_lag = ((60.0 / MAX_AUTO_BPM) * frame_rate_hz).floor().max(1.0) as usize;
    let max_lag = ((60.0 / MIN_AUTO_BPM) * frame_rate_hz).ceil().max(2.0) as usize;

    let mut best_lag = ((60.0 / PREFERRED_BPM) * frame_rate_hz).round().max(1.0) as usize;
    let mut best_score = f64::NEG_INFINITY;

    if flux.len() > min_lag + 2 {
        let clamped_max_lag = max_lag.min(flux.len() / 2);
        for lag in min_lag..=clamped_max_lag {
            let mut corr = 0.0_f64;
            let count = flux.len() - lag;
            for i in 0..count {
                corr += flux[i] * flux[i + lag];
            }
            let mean_corr = corr / (count as f64);
            let candidate_bpm = 60.0 * frame_rate_hz / (lag as f64);
            let log_ratio = (candidate_bpm / PREFERRED_BPM).ln();
            let tempo_prior = (-0.5 * (log_ratio / 0.45).powi(2)).exp();
            let score = sanitize_f64(mean_corr * tempo_prior, f64::NEG_INFINITY);
            if compare_f64_deterministic(score, best_score).is_gt() {
                best_score = score;
                best_lag = lag;
            }
        }
    }

    let estimated_bpm =
        (60.0 * frame_rate_hz / (best_lag as f64)).clamp(MIN_AUTO_BPM, MAX_AUTO_BPM);
    let step_samples = ((60.0 / estimated_bpm) * f64::from(spectrogram.sample_rate_hz)
        / subdivision.divisor())
    .round()
    .max(1.0) as usize;

    let mut boundaries = Vec::new();
    let mut pos = 0usize;
    while pos < total_samples {
        boundaries.push(pos);
        pos = pos.saturating_add(step_samples);
    }
    if boundaries.is_empty() || boundaries[boundaries.len() - 1] < total_samples {
        boundaries.push(total_samples);
    }

    Ok((boundaries, estimated_bpm))
}

pub fn aggregate_beat_sync_chromagram(
    chromagram: &Chromagram,
    beat_boundaries: &[usize],
    estimated_bpm: f64,
) -> Result<BeatSyncChromagram, HarmonyAnalysisError> {
    if beat_boundaries.len() < 2 {
        return Err(HarmonyAnalysisError::InvalidBeatBoundaries);
    }
    for window in beat_boundaries.windows(2) {
        if window[1] <= window[0] {
            return Err(HarmonyAnalysisError::InvalidBeatBoundaries);
        }
    }

    let sr_f64 = f64::from(chromagram.sample_rate_hz);
    let mut beats = Vec::with_capacity(beat_boundaries.len() - 1);

    for (beat_index, pair) in beat_boundaries.windows(2).enumerate() {
        let start_sample = pair[0];
        let end_sample = pair[1];
        let mut active_frames = Vec::new();
        let mut total_in_beat = 0usize;
        let mut rms_sum = 0.0_f64;

        for frame in &chromagram.frames {
            if frame.center_sample >= start_sample && frame.center_sample < end_sample {
                total_in_beat += 1;
                rms_sum += frame.rms_dbfs;
                if !frame.is_silent {
                    active_frames.push(&frame.chroma);
                }
            }
        }

        if total_in_beat == 0 && !chromagram.frames.is_empty() {
            let mid = start_sample + (end_sample - start_sample) / 2;
            let nearest = chromagram
                .frames
                .iter()
                .min_by_key(|f| f.center_sample.abs_diff(mid));
            if let Some(frame) = nearest {
                total_in_beat = 1;
                rms_sum = frame.rms_dbfs;
                if !frame.is_silent {
                    active_frames.push(&frame.chroma);
                }
            }
        }

        let mean_rms = if total_in_beat > 0 {
            rms_sum / (total_in_beat as f64)
        } else {
            -120.0
        };

        let is_silent = active_frames.is_empty() || active_frames.len() * 2 < total_in_beat;
        let chroma = if is_silent {
            [0.0; CHROMA_BINS]
        } else {
            let mut median_chroma = [0.0_f64; CHROMA_BINS];
            let mut scratch = Vec::with_capacity(active_frames.len());
            for (pc, slot) in median_chroma.iter_mut().enumerate() {
                scratch.clear();
                for frame_chroma in &active_frames {
                    scratch.push(sanitize_f64(frame_chroma[pc], 0.0));
                }
                scratch.sort_by(|a, b| compare_f64_deterministic(*a, *b));
                let mid = scratch.len() / 2;
                *slot = if scratch.len().is_multiple_of(2) {
                    0.5 * (scratch[mid - 1] + scratch[mid])
                } else {
                    scratch[mid]
                };
            }
            l2_normalize_chroma(median_chroma)
        };

        beats.push(BeatChromaFrame {
            beat_index,
            start_sample,
            end_sample,
            start_sec: (start_sample as f64) / sr_f64,
            end_sec: (end_sample as f64) / sr_f64,
            chroma,
            is_silent,
            rms_dbfs: mean_rms,
        });
    }

    Ok(BeatSyncChromagram {
        sample_rate_hz: chromagram.sample_rate_hz,
        estimated_bpm: sanitize_f64(estimated_bpm, PREFERRED_BPM),
        beats,
    })
}

fn compute_low_mid_flux(spectrogram: &CqtSpectrogram) -> Vec<f64> {
    if spectrogram.frames.is_empty() {
        return Vec::new();
    }
    let low_mid_bins = (36 * spectrogram.bins_per_semitone).min(spectrogram.total_bins());
    let mut flux = Vec::with_capacity(spectrogram.frames.len());
    flux.push(0.0);

    for pair in spectrogram.frames.windows(2) {
        let prev = &pair[0].magnitudes;
        let curr = &pair[1].magnitudes;
        let limit = low_mid_bins.min(prev.len()).min(curr.len());
        let mut diff_sum = 0.0_f64;
        for i in 0..limit {
            let p = sanitize_f64(prev[i], 0.0);
            let c = sanitize_f64(curr[i], 0.0);
            let d = c - p;
            if d > 0.0 {
                diff_sum += d;
            }
        }
        flux.push(diff_sum);
    }
    flux
}

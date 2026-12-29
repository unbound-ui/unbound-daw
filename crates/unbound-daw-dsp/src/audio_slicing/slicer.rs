use thiserror::Error;
use unbound_daw_core::audio_clip::{
    MAX_AUDIO_ASSET_SAMPLE_RATE_HZ, MIN_AUDIO_ASSET_SAMPLE_RATE_HZ,
};
use unbound_daw_core::audio_slicing::{
    AudioSlicePlan, AudioSlicingError, AutoCrossfadeConfig, MAX_SLICES_PER_PLAN, SliceMarker,
    SliceMarkerId, SliceMode, validate_auto_crossfade_config, validate_slice_mode,
};
use unbound_daw_core::id::{AudioAssetId, AudioClipId};
use unbound_daw_core::model::ModelError;
use unbound_daw_core::patch::ValueError;
use unbound_daw_core::sampler_mastering::SamplerMasteringError;
use unbound_daw_core::timebase::{RoundingMode, SampleRate, Tick, Timebase, TimebaseError};

use crate::stretch::{StretchError, TransientDetectorConfig, detect_transients};

const ZERO_CROSSING_EPS: f64 = 1e-6;

#[derive(Debug, Error)]
pub enum AudioSlicingDspError {
    #[error(transparent)]
    Core(#[from] AudioSlicingError),
    #[error(transparent)]
    Stretch(#[from] StretchError),
    #[error(transparent)]
    SamplerMastering(#[from] SamplerMasteringError),
    #[error(transparent)]
    Timebase(#[from] TimebaseError),
    #[error(transparent)]
    Model(#[from] ModelError),
    #[error(transparent)]
    Value(#[from] ValueError),
    #[error("stereo channel length mismatch: left {left_len}, right {right_len}")]
    ChannelLengthMismatch { left_len: usize, right_len: usize },
    #[error("invalid sample rate {sample_rate_hz} Hz")]
    InvalidSampleRate { sample_rate_hz: u32 },
    #[error(
        "slice range {start_frame}..{end_frame} out of bounds for buffer length {total_frames}"
    )]
    SliceOutOfBounds {
        start_frame: usize,
        end_frame: usize,
        total_frames: usize,
    },
    #[error("output buffer too short: expected at least {expected}, got {actual}")]
    OutputBufferTooShort { expected: usize, actual: usize },
}

pub fn validate_stereo_and_rate(
    left: &[f32],
    right: &[f32],
    sample_rate_hz: u32,
) -> Result<(), AudioSlicingDspError> {
    if left.len() != right.len() {
        return Err(AudioSlicingDspError::ChannelLengthMismatch {
            left_len: left.len(),
            right_len: right.len(),
        });
    }
    if !(MIN_AUDIO_ASSET_SAMPLE_RATE_HZ..=MAX_AUDIO_ASSET_SAMPLE_RATE_HZ).contains(&sample_rate_hz)
    {
        return Err(AudioSlicingDspError::InvalidSampleRate { sample_rate_hz });
    }
    Ok(())
}

pub fn find_nearest_zero_crossing(
    left: &[f32],
    right: &[f32],
    target_frame: usize,
    max_window_frames: usize,
) -> (usize, bool) {
    let len = left.len().min(right.len());
    if len == 0 {
        return (0, false);
    }
    let clamped_target = target_frame.min(len - 1);
    if max_window_frames == 0 || len < 2 {
        return (
            clamped_target,
            mono_sample(left, right, clamped_target).abs() <= ZERO_CROSSING_EPS,
        );
    }

    let lo = clamped_target.saturating_sub(max_window_frames);
    let hi = (clamped_target.saturating_add(max_window_frames)).min(len - 1);

    let mut best_frame = clamped_target;
    let mut best_dist = usize::MAX;
    let mut best_amp = f64::INFINITY;
    let mut found = false;

    for idx in lo..=hi {
        let cur = mono_sample(left, right, idx);
        let is_crossing = cur.abs() <= ZERO_CROSSING_EPS
            || (idx > 0 && mono_sample(left, right, idx - 1) * cur <= 0.0);
        if !is_crossing {
            continue;
        }
        let dist = idx.abs_diff(clamped_target);
        let amp = cur.abs();
        if !found || dist < best_dist || (dist == best_dist && amp < best_amp) {
            found = true;
            best_frame = idx;
            best_dist = dist;
            best_amp = amp;
        }
    }

    (best_frame, found)
}

pub fn slice_audio_buffer(
    left: &[f32],
    right: &[f32],
    sample_rate_hz: u32,
    timebase: Timebase,
    mode: &SliceMode,
    crossfade: &AutoCrossfadeConfig,
) -> Result<Vec<SliceMarker>, AudioSlicingDspError> {
    validate_stereo_and_rate(left, right, sample_rate_hz)?;
    validate_slice_mode(mode)?;
    validate_auto_crossfade_config(crossfade)?;

    let total_frames = left.len();
    if total_frames == 0 {
        return Ok(Vec::new());
    }

    let snap_window = crossfade.snap_to_zero_crossing_frames as usize;

    match *mode {
        SliceMode::Transient {
            sensitivity,
            min_gap_ms,
            max_slices,
        } => {
            let mut det_cfg = TransientDetectorConfig::new(sample_rate_hz)?;
            det_cfg.sensitivity = sensitivity;
            det_cfg.min_gap_ms = min_gap_ms;
            let mut detected = detect_transients(left, right, &det_cfg)?;
            if detected.is_empty() {
                return Ok(Vec::new());
            }

            let cap = usize::from(max_slices).min(MAX_SLICES_PER_PLAN);
            if detected.len() > cap {
                detected.sort_by(|a, b| {
                    b.strength
                        .total_cmp(&a.strength)
                        .then_with(|| a.sample_frame.cmp(&b.sample_frame))
                });
                detected.truncate(cap);
                detected.sort_by_key(|m| m.sample_frame);
            }

            let mut starts: Vec<(usize, f64, bool)> = Vec::with_capacity(detected.len());
            for m in detected {
                let raw_frame = m.sample_frame.min(total_frames - 1);
                let (snapped_frame, snapped) = if raw_frame == 0 {
                    (0, true)
                } else {
                    find_nearest_zero_crossing(left, right, raw_frame, snap_window)
                };
                if let Some(last) = starts.last_mut()
                    && snapped_frame <= last.0
                {
                    if m.strength > last.1 {
                        last.1 = m.strength;
                    }
                    continue;
                }
                starts.push((snapped_frame, m.strength, snapped));
            }

            build_markers_from_starts(&starts, total_frames)
        }
        SliceMode::BeatGrid { division } => {
            let sr = SampleRate::new(sample_rate_hz)?;
            let step_ticks = division.ticks_per_division();
            let mut starts: Vec<(usize, f64, bool)> = Vec::new();
            let mut tick = 0_u64;

            while starts.len() < MAX_SLICES_PER_PLAN {
                let sample = timebase
                    .tick_to_sample(Tick::new(tick), sr, RoundingMode::Nearest)?
                    .get() as usize;
                if sample >= total_frames {
                    break;
                }
                let (snapped_frame, snapped) = if sample == 0 {
                    (0, true)
                } else {
                    find_nearest_zero_crossing(left, right, sample, snap_window)
                };
                if starts
                    .last()
                    .is_none_or(|(prev, _, _)| snapped_frame > *prev)
                {
                    starts.push((snapped_frame, 1.0, snapped));
                }
                tick = tick.saturating_add(step_ticks);
            }

            if starts.is_empty() {
                starts.push((0, 1.0, true));
            }

            build_markers_from_starts(&starts, total_frames)
        }
        SliceMode::EqualDivisions { divisions } => {
            let count = usize::from(divisions).min(total_frames);
            let mut starts: Vec<(usize, f64, bool)> = Vec::with_capacity(count);
            for i in 0..count {
                let nominal = (i * total_frames) / count;
                let (snapped_frame, snapped) = if i == 0 {
                    (0, true)
                } else {
                    let prev_start = starts.last().map_or(0, |s| s.0);
                    let next_nominal = (((i + 1) * total_frames) / count).min(total_frames);
                    let max_left = nominal.saturating_sub(prev_start + 1);
                    let max_right = next_nominal.saturating_sub(nominal + 1);
                    let effective_window = snap_window.min(max_left).min(max_right);
                    find_nearest_zero_crossing(left, right, nominal, effective_window)
                };
                if starts
                    .last()
                    .is_none_or(|(prev, _, _)| snapped_frame > *prev)
                {
                    starts.push((snapped_frame, 1.0, snapped));
                }
            }

            build_markers_from_starts(&starts, total_frames)
        }
    }
}

#[expect(clippy::too_many_arguments)]
pub fn build_audio_slice_plan(
    clip_id: AudioClipId,
    asset_id: AudioAssetId,
    left: &[f32],
    right: &[f32],
    sample_rate_hz: u32,
    timebase: Timebase,
    mode: SliceMode,
    crossfade: AutoCrossfadeConfig,
) -> Result<AudioSlicePlan, AudioSlicingDspError> {
    let markers = slice_audio_buffer(left, right, sample_rate_hz, timebase, &mode, &crossfade)?;
    Ok(AudioSlicePlan {
        clip_id,
        asset_id,
        mode,
        crossfade,
        markers,
    })
}

fn build_markers_from_starts(
    starts: &[(usize, f64, bool)],
    total_frames: usize,
) -> Result<Vec<SliceMarker>, AudioSlicingDspError> {
    let mut markers = Vec::with_capacity(starts.len());
    for (idx, &(start, strength, snapped)) in starts.iter().enumerate() {
        let end = starts
            .get(idx + 1)
            .map_or(total_frames, |&(next_start, _, _)| next_start);
        if start >= end {
            continue;
        }
        let id = SliceMarkerId::new((markers.len() as u64) + 1)?;
        markers.push(SliceMarker {
            id,
            start_frame: start as u64,
            end_frame: end as u64,
            strength: if strength.is_finite() && strength >= 0.0 {
                strength
            } else {
                0.0
            },
            snapped_zero_crossing: snapped,
        });
    }
    Ok(markers)
}

fn mono_sample(left: &[f32], right: &[f32], idx: usize) -> f64 {
    let l = f64::from(left[idx]);
    let r = f64::from(right[idx]);
    let sl = if l.is_finite() { l } else { 0.0 };
    let sr = if r.is_finite() { r } else { 0.0 };
    0.5 * (sl + sr)
}

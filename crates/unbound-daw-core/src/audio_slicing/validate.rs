use std::collections::BTreeSet;

use crate::audio_clip::AudioClip;
use crate::id::{AudioClipId, TrackId};
use crate::model::Project;
use crate::sampler_mastering::{
    MAX_CHOKE_FADE_MS, MAX_MIDI_KEY, MAX_MIDI_VELOCITY, MAX_SAMPLER_POLYPHONY, MIN_CHOKE_FADE_MS,
    MIN_MIDI_VELOCITY, MIN_SAMPLER_POLYPHONY,
};

use super::types::{
    AudioSlicePlan, AudioSlicingError, AutoCrossfadeConfig, MAX_AUTO_CROSSFADE_OVERLAP_MS,
    MAX_DRUM_PAD_SLICES, MAX_EDGE_FADE_MS, MAX_EQUAL_DIVISIONS, MAX_SLICES_PER_PLAN,
    MAX_STRIP_DURATION_MS, MAX_STRIP_PAD_MS, MAX_STRIP_THRESHOLD_DB, MAX_TRANSIENT_GAP_MS,
    MAX_TRANSIENT_SENSITIVITY, MAX_ZERO_CROSSING_SNAP_FRAMES, MIN_EQUAL_DIVISIONS,
    MIN_STRIP_THRESHOLD_DB, MIN_TRANSIENT_GAP_MS, MIN_TRANSIENT_SENSITIVITY,
    ProjectAudioSlicingState, SliceMarker, SliceMode, SliceToDrumPadSpec, SlicedAudioRegion,
    StripSilenceConfig,
};

fn validate_finite_in_range(
    field: &'static str,
    value: f64,
    min: f64,
    max: f64,
) -> Result<(), AudioSlicingError> {
    if !value.is_finite() {
        return Err(AudioSlicingError::NonFiniteFloat { field, value });
    }
    if value < min || value > max {
        return Err(AudioSlicingError::FloatOutOfRange {
            field,
            value,
            min,
            max,
        });
    }
    Ok(())
}

pub fn ensure_track_not_frozen(
    project: &Project,
    track_id: TrackId,
) -> Result<(), AudioSlicingError> {
    let track = project
        .tracks
        .get(&track_id)
        .ok_or(AudioSlicingError::TrackNotFound(track_id))?;
    if track.freeze_state.is_frozen() {
        return Err(AudioSlicingError::TrackFrozenWriteProtected(track_id));
    }
    Ok(())
}

pub fn find_audio_clip_with_track(
    project: &Project,
    clip_id: AudioClipId,
) -> Option<(TrackId, &AudioClip)> {
    for (&track_id, track) in &project.tracks {
        if let Some(clip) = track.audio_clips.get(&clip_id) {
            return Some((track_id, clip));
        }
    }
    None
}

pub fn validate_slice_mode(mode: &SliceMode) -> Result<(), AudioSlicingError> {
    match *mode {
        SliceMode::Transient {
            sensitivity,
            min_gap_ms,
            max_slices,
        } => {
            validate_finite_in_range(
                "sensitivity",
                sensitivity,
                MIN_TRANSIENT_SENSITIVITY,
                MAX_TRANSIENT_SENSITIVITY,
            )?;
            validate_finite_in_range(
                "min_gap_ms",
                min_gap_ms,
                MIN_TRANSIENT_GAP_MS,
                MAX_TRANSIENT_GAP_MS,
            )?;
            if max_slices == 0 || usize::from(max_slices) > MAX_SLICES_PER_PLAN {
                return Err(AudioSlicingError::InvalidMaxSlices { max_slices });
            }
            Ok(())
        }
        SliceMode::BeatGrid { .. } => Ok(()),
        SliceMode::EqualDivisions { divisions } => {
            if !(MIN_EQUAL_DIVISIONS..=MAX_EQUAL_DIVISIONS).contains(&divisions) {
                return Err(AudioSlicingError::InvalidEqualDivisions { divisions });
            }
            Ok(())
        }
    }
}

pub fn validate_auto_crossfade_config(
    config: &AutoCrossfadeConfig,
) -> Result<(), AudioSlicingError> {
    validate_finite_in_range(
        "overlap_ms",
        config.overlap_ms,
        0.0,
        MAX_AUTO_CROSSFADE_OVERLAP_MS,
    )?;
    if config.snap_to_zero_crossing_frames > MAX_ZERO_CROSSING_SNAP_FRAMES {
        return Err(AudioSlicingError::InvalidSnapFrames {
            frames: config.snap_to_zero_crossing_frames,
        });
    }
    Ok(())
}

pub fn validate_strip_silence_config(config: &StripSilenceConfig) -> Result<(), AudioSlicingError> {
    validate_finite_in_range(
        "open_threshold_db",
        config.open_threshold_db,
        MIN_STRIP_THRESHOLD_DB,
        MAX_STRIP_THRESHOLD_DB,
    )?;
    validate_finite_in_range(
        "close_threshold_db",
        config.close_threshold_db,
        MIN_STRIP_THRESHOLD_DB,
        MAX_STRIP_THRESHOLD_DB,
    )?;
    if config.close_threshold_db > config.open_threshold_db {
        return Err(AudioSlicingError::InvertedStripThresholds {
            open_threshold_db: config.open_threshold_db,
            close_threshold_db: config.close_threshold_db,
        });
    }
    validate_finite_in_range(
        "min_active_ms",
        config.min_active_ms,
        0.0,
        MAX_STRIP_DURATION_MS,
    )?;
    validate_finite_in_range(
        "min_silence_ms",
        config.min_silence_ms,
        0.0,
        MAX_STRIP_DURATION_MS,
    )?;
    validate_finite_in_range("pre_pad_ms", config.pre_pad_ms, 0.0, MAX_STRIP_PAD_MS)?;
    validate_finite_in_range("post_pad_ms", config.post_pad_ms, 0.0, MAX_STRIP_PAD_MS)?;
    validate_finite_in_range("edge_fade_ms", config.edge_fade_ms, 0.0, MAX_EDGE_FADE_MS)?;
    Ok(())
}

pub fn validate_slice_to_drum_pad_spec(spec: &SliceToDrumPadSpec) -> Result<(), AudioSlicingError> {
    if spec.max_pads == 0 || usize::from(spec.max_pads) > MAX_DRUM_PAD_SLICES {
        return Err(AudioSlicingError::InvalidDrumPadMaxPads {
            max_pads: spec.max_pads,
        });
    }
    let highest_key = u16::from(spec.base_midi_key) + u16::from(spec.max_pads) - 1;
    if highest_key > u16::from(MAX_MIDI_KEY) {
        return Err(AudioSlicingError::InvalidDrumPadBaseKey {
            base_midi_key: spec.base_midi_key,
            max_pads: spec.max_pads,
        });
    }
    if !(MIN_MIDI_VELOCITY..=MAX_MIDI_VELOCITY).contains(&spec.midi_velocity) {
        return Err(AudioSlicingError::InvalidDrumPadVelocity {
            velocity: spec.midi_velocity,
        });
    }
    if !(MIN_SAMPLER_POLYPHONY..=MAX_SAMPLER_POLYPHONY).contains(&spec.max_polyphony) {
        return Err(AudioSlicingError::InvalidDrumPadPolyphony {
            max_polyphony: spec.max_polyphony,
        });
    }
    validate_finite_in_range(
        "choke_fade_ms",
        spec.choke_fade_ms,
        MIN_CHOKE_FADE_MS,
        MAX_CHOKE_FADE_MS,
    )?;
    validate_finite_in_range("edge_fade_ms", spec.edge_fade_ms, 0.0, MAX_EDGE_FADE_MS)?;
    Ok(())
}

pub fn validate_slice_markers(
    clip_id: AudioClipId,
    markers: &[SliceMarker],
    asset_frame_count: u64,
) -> Result<(), AudioSlicingError> {
    if markers.is_empty() {
        return Err(AudioSlicingError::EmptySliceMarkers);
    }
    if markers.len() > MAX_SLICES_PER_PLAN {
        return Err(AudioSlicingError::TooManySliceMarkers {
            count: markers.len(),
            max: MAX_SLICES_PER_PLAN,
        });
    }

    let mut seen_ids = BTreeSet::new();
    let mut prev_range: Option<(u64, u64)> = None;

    for marker in markers {
        if !seen_ids.insert(marker.id) {
            return Err(AudioSlicingError::DuplicateSliceMarkerId {
                clip_id,
                marker_id: marker.id,
            });
        }
        if marker.start_frame >= marker.end_frame {
            return Err(AudioSlicingError::InvalidSliceMarkerRange {
                marker_id: marker.id,
                start_frame: marker.start_frame,
                end_frame: marker.end_frame,
            });
        }
        if marker.end_frame > asset_frame_count {
            return Err(AudioSlicingError::SliceMarkerExceedsAsset {
                marker_id: marker.id,
                end_frame: marker.end_frame,
                asset_frame_count,
            });
        }
        if !marker.strength.is_finite() || marker.strength < 0.0 {
            return Err(AudioSlicingError::FloatOutOfRange {
                field: "strength",
                value: marker.strength,
                min: 0.0,
                max: f64::MAX,
            });
        }
        if let Some((prev_start, prev_end)) = prev_range
            && (marker.start_frame < prev_end || marker.start_frame <= prev_start)
        {
            return Err(AudioSlicingError::SliceMarkersNotMonotonic {
                prev_start,
                prev_end,
                next_start: marker.start_frame,
            });
        }
        prev_range = Some((marker.start_frame, marker.end_frame));
    }

    Ok(())
}

pub fn validate_sliced_audio_regions(
    regions: &[SlicedAudioRegion],
    asset_frame_count: u64,
) -> Result<(), AudioSlicingError> {
    let mut prev_end: Option<u64> = None;
    for region in regions {
        if region.start_frame >= region.end_frame {
            return Err(AudioSlicingError::InvalidSlicedRegion {
                start_frame: region.start_frame,
                end_frame: region.end_frame,
            });
        }
        if region.end_frame > asset_frame_count {
            return Err(AudioSlicingError::SlicedRegionExceedsAsset {
                end_frame: region.end_frame,
                asset_frame_count,
            });
        }
        if !region.peak_db.is_finite() {
            return Err(AudioSlicingError::NonFiniteFloat {
                field: "peak_db",
                value: region.peak_db,
            });
        }
        if let Some(prev) = prev_end
            && region.start_frame < prev
        {
            return Err(AudioSlicingError::SliceMarkersNotMonotonic {
                prev_start: 0,
                prev_end: prev,
                next_start: region.start_frame,
            });
        }
        prev_end = Some(region.end_frame);
    }
    Ok(())
}

pub fn validate_audio_slice_plan(
    project: &Project,
    plan: &AudioSlicePlan,
) -> Result<(), AudioSlicingError> {
    let (_, clip) = find_audio_clip_with_track(project, plan.clip_id)
        .ok_or(AudioSlicingError::ClipNotFoundInProject(plan.clip_id))?;
    if clip.asset_id != plan.asset_id {
        return Err(AudioSlicingError::ClipAssetMismatch {
            clip_id: plan.clip_id,
            expected: clip.asset_id,
            actual: plan.asset_id,
        });
    }
    let asset =
        project
            .audio_assets
            .get(&plan.asset_id)
            .ok_or(AudioSlicingError::AudioAssetNotFound {
                clip_id: plan.clip_id,
                asset_id: plan.asset_id,
            })?;
    validate_slice_mode(&plan.mode)?;
    validate_auto_crossfade_config(&plan.crossfade)?;
    validate_slice_markers(plan.clip_id, &plan.markers, asset.frame_count)?;
    Ok(())
}

pub fn validate_project_audio_slicing(
    project: &Project,
    state: &ProjectAudioSlicingState,
) -> Result<(), AudioSlicingError> {
    for (&clip_id, plan) in &state.plans {
        if clip_id != plan.clip_id {
            return Err(AudioSlicingError::SlicePlanKeyMismatch {
                key: clip_id,
                plan_clip_id: plan.clip_id,
            });
        }
        validate_audio_slice_plan(project, plan)?;
    }
    for (&clip_id, config) in &state.strip_silence_configs {
        if find_audio_clip_with_track(project, clip_id).is_none() {
            return Err(AudioSlicingError::ClipNotFoundInProject(clip_id));
        }
        validate_strip_silence_config(config)?;
    }
    Ok(())
}

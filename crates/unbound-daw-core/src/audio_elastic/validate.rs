use std::collections::BTreeSet;

use crate::audio_clip::{AudioAssetRef, AudioClip};
use crate::id::{AudioClipId, TrackId};
use crate::model::{Project, Track};

use super::types::{
    AudioElasticError, ClipFadeEnvelope, CrossfadeOverlap, MAX_ELASTIC_STRETCH_RATIO,
    MAX_FADE_CURVATURE, MAX_TRANSIENT_CONFIDENCE, MIN_ELASTIC_STRETCH_RATIO, MIN_FADE_CURVATURE,
    MIN_TRANSIENT_CONFIDENCE, ProjectAudioElasticState, TransientMarker, WarpMarker, WarpMarkerId,
};

pub fn ensure_track_not_frozen(
    project: &Project,
    track_id: TrackId,
) -> Result<(), AudioElasticError> {
    let track = project
        .tracks
        .get(&track_id)
        .ok_or(AudioElasticError::TrackNotFound(track_id))?;
    if track.freeze_state.is_frozen() {
        return Err(AudioElasticError::TrackFrozenWriteProtected { track_id });
    }
    Ok(())
}

pub fn validate_clip_fade_envelope(
    clip: &AudioClip,
    envelope: &ClipFadeEnvelope,
) -> Result<(), AudioElasticError> {
    let in_curv = envelope.fade_in_curvature.get();
    if !in_curv.is_finite() || !(MIN_FADE_CURVATURE..=MAX_FADE_CURVATURE).contains(&in_curv) {
        return Err(AudioElasticError::InvalidCurvature { value: in_curv });
    }
    let out_curv = envelope.fade_out_curvature.get();
    if !out_curv.is_finite() || !(MIN_FADE_CURVATURE..=MAX_FADE_CURVATURE).contains(&out_curv) {
        return Err(AudioElasticError::InvalidCurvature { value: out_curv });
    }
    let total_fade = envelope
        .fade_in_ticks
        .checked_add(envelope.fade_out_ticks)
        .ok_or(AudioElasticError::FadeExceedsClipDuration {
            clip_id: clip.id,
            fade_in_ticks: envelope.fade_in_ticks,
            fade_out_ticks: envelope.fade_out_ticks,
            clip_duration_ticks: clip.duration.get(),
        })?;
    if total_fade > clip.duration.get() {
        return Err(AudioElasticError::FadeExceedsClipDuration {
            clip_id: clip.id,
            fade_in_ticks: envelope.fade_in_ticks,
            fade_out_ticks: envelope.fade_out_ticks,
            clip_duration_ticks: clip.duration.get(),
        });
    }
    Ok(())
}

pub fn validate_crossfade_overlap(
    track: &Track,
    crossfade: &CrossfadeOverlap,
) -> Result<(), AudioElasticError> {
    if crossfade.leading_clip_id == crossfade.trailing_clip_id {
        return Err(AudioElasticError::InvalidCrossfadeSameClip {
            clip_id: crossfade.leading_clip_id,
        });
    }
    let curv = crossfade.curvature.get();
    if !curv.is_finite() || !(MIN_FADE_CURVATURE..=MAX_FADE_CURVATURE).contains(&curv) {
        return Err(AudioElasticError::InvalidCurvature { value: curv });
    }
    let leading = track.audio_clips.get(&crossfade.leading_clip_id).ok_or(
        AudioElasticError::ClipNotFound {
            track_id: track.id,
            clip_id: crossfade.leading_clip_id,
        },
    )?;
    let trailing = track.audio_clips.get(&crossfade.trailing_clip_id).ok_or(
        AudioElasticError::ClipNotFound {
            track_id: track.id,
            clip_id: crossfade.trailing_clip_id,
        },
    )?;
    if leading.start > trailing.start {
        return Err(AudioElasticError::InvalidCrossfadeOrder {
            leading_clip_id: crossfade.leading_clip_id,
            trailing_clip_id: crossfade.trailing_clip_id,
        });
    }
    let leading_start = leading.start.get();
    let leading_end = leading_start.saturating_add(leading.duration.get());
    let trailing_start = trailing.start.get();
    let trailing_end = trailing_start.saturating_add(trailing.duration.get());
    let overlap_start = crossfade.overlap_start.get();
    let overlap_end = overlap_start.saturating_add(crossfade.overlap_duration.get());

    if leading_end < trailing_start {
        return Err(AudioElasticError::CrossfadeOutOfOverlapBounds {
            leading_clip_id: crossfade.leading_clip_id,
            trailing_clip_id: crossfade.trailing_clip_id,
            overlap_start,
            overlap_end,
            valid_start: trailing_start,
            valid_end: leading_end,
        });
    }

    if leading_end == trailing_start {
        let seam = leading_end;
        if overlap_start < leading_start
            || overlap_start >= seam
            || overlap_end <= seam
            || overlap_end > trailing_end
        {
            return Err(AudioElasticError::CrossfadeOutOfOverlapBounds {
                leading_clip_id: crossfade.leading_clip_id,
                trailing_clip_id: crossfade.trailing_clip_id,
                overlap_start,
                overlap_end,
                valid_start: leading_start,
                valid_end: trailing_end,
            });
        }
        return Ok(());
    }

    let valid_start = leading_start.max(trailing_start);
    let valid_end = leading_end.min(trailing_end);
    if valid_start >= valid_end || overlap_start < valid_start || overlap_end > valid_end {
        return Err(AudioElasticError::CrossfadeOutOfOverlapBounds {
            leading_clip_id: crossfade.leading_clip_id,
            trailing_clip_id: crossfade.trailing_clip_id,
            overlap_start,
            overlap_end,
            valid_start,
            valid_end,
        });
    }
    Ok(())
}

pub fn validate_transients(
    clip: &AudioClip,
    asset: &AudioAssetRef,
    transients: &[TransientMarker],
) -> Result<(), AudioElasticError> {
    let mut prev_frame: Option<u64> = None;
    for marker in transients {
        let confidence = marker.confidence.get();
        if !confidence.is_finite()
            || !(MIN_TRANSIENT_CONFIDENCE..=MAX_TRANSIENT_CONFIDENCE).contains(&confidence)
        {
            return Err(AudioElasticError::InvalidTransientConfidence { value: confidence });
        }
        if marker.source_frame >= asset.frame_count {
            return Err(AudioElasticError::TransientOutOfBounds {
                clip_id: clip.id,
                source_frame: marker.source_frame,
                asset_frame_count: asset.frame_count,
            });
        }
        if let Some(previous_frame) = prev_frame
            && marker.source_frame <= previous_frame
        {
            return Err(AudioElasticError::NonMonotonicTransients {
                clip_id: clip.id,
                previous_frame,
                current_frame: marker.source_frame,
            });
        }
        prev_frame = Some(marker.source_frame);
    }
    Ok(())
}

pub fn validate_warp_markers(
    clip: &AudioClip,
    asset: &AudioAssetRef,
    markers: &[WarpMarker],
) -> Result<(), AudioElasticError> {
    let mut seen_ids: BTreeSet<WarpMarkerId> = BTreeSet::new();
    for marker in markers {
        if !seen_ids.insert(marker.id) {
            return Err(AudioElasticError::DuplicateWarpMarkerId {
                clip_id: clip.id,
                marker_id: marker.id,
            });
        }
        if marker.source_frame > asset.frame_count {
            return Err(AudioElasticError::WarpMarkerSourceOutOfBounds {
                clip_id: clip.id,
                marker_id: marker.id,
                source_frame: marker.source_frame,
                asset_frame_count: asset.frame_count,
            });
        }
        if marker.target_tick.get() > clip.duration.get() {
            return Err(AudioElasticError::WarpMarkerTargetOutOfBounds {
                clip_id: clip.id,
                marker_id: marker.id,
                target_tick: marker.target_tick.get(),
                clip_duration_ticks: clip.duration.get(),
            });
        }
    }

    for pair in markers.windows(2) {
        let prev = &pair[0];
        let curr = &pair[1];
        if curr.source_frame <= prev.source_frame {
            return Err(AudioElasticError::NonMonotonicWarpSource {
                clip_id: clip.id,
                previous_source_frame: prev.source_frame,
                current_source_frame: curr.source_frame,
            });
        }
        if curr.target_tick <= prev.target_tick {
            return Err(AudioElasticError::NonMonotonicWarpTargetTick {
                clip_id: clip.id,
                previous_target_tick: prev.target_tick.get(),
                current_target_tick: curr.target_tick.get(),
            });
        }
        if curr.target_frame <= prev.target_frame {
            return Err(AudioElasticError::NonMonotonicWarpTargetFrame {
                clip_id: clip.id,
                previous_target_frame: prev.target_frame,
                current_target_frame: curr.target_frame,
            });
        }
        let source_delta = (curr.source_frame - prev.source_frame) as f64;
        let target_delta = (curr.target_frame - prev.target_frame) as f64;
        let ratio = target_delta / source_delta;
        if !ratio.is_finite()
            || !(MIN_ELASTIC_STRETCH_RATIO..=MAX_ELASTIC_STRETCH_RATIO).contains(&ratio)
        {
            return Err(AudioElasticError::StretchRatioOutOfRange {
                clip_id: clip.id,
                from_marker: prev.id,
                to_marker: curr.id,
                ratio,
                min_ratio: MIN_ELASTIC_STRETCH_RATIO,
                max_ratio: MAX_ELASTIC_STRETCH_RATIO,
            });
        }
    }
    Ok(())
}

pub fn find_clip_with_track(
    project: &Project,
    clip_id: AudioClipId,
) -> Option<(&Track, &AudioClip)> {
    for track in project.tracks.values() {
        if let Some(clip) = track.audio_clips.get(&clip_id) {
            return Some((track, clip));
        }
    }
    None
}

pub fn validate_project_audio_elastic(
    project: &Project,
    state: &ProjectAudioElasticState,
) -> Result<(), AudioElasticError> {
    for (&clip_id, clip_state) in &state.clip_states {
        let (_, clip) =
            find_clip_with_track(project, clip_id).ok_or(AudioElasticError::ClipNotFound {
                track_id: TrackId::new(0),
                clip_id,
            })?;
        let asset = project.audio_assets.get(&clip.asset_id).ok_or(
            AudioElasticError::AudioAssetNotFound {
                clip_id,
                asset_id: clip.asset_id,
            },
        )?;
        if let Some(envelope) = &clip_state.fade_envelope {
            validate_clip_fade_envelope(clip, envelope)?;
        }
        validate_transients(clip, asset, &clip_state.transients)?;
        validate_warp_markers(clip, asset, &clip_state.warp_markers)?;
    }

    let mut seen_pairs: BTreeSet<(AudioClipId, AudioClipId)> = BTreeSet::new();
    for crossfade in &state.crossfades {
        if !seen_pairs.insert(crossfade.pair_key()) {
            return Err(AudioElasticError::DuplicateCrossfade {
                leading_clip_id: crossfade.leading_clip_id,
                trailing_clip_id: crossfade.trailing_clip_id,
            });
        }
        let (track, _) = find_clip_with_track(project, crossfade.leading_clip_id).ok_or(
            AudioElasticError::ClipNotFound {
                track_id: TrackId::new(0),
                clip_id: crossfade.leading_clip_id,
            },
        )?;
        validate_crossfade_overlap(track, crossfade)?;
    }
    Ok(())
}

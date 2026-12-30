use std::collections::BTreeMap;

use crate::id::TrackId;

use super::types::{
    MAX_CLEAN_GAIN_DB, MIN_CLEAN_GAIN_DB, VocalCleanSegmentOverride, VocalGroupId, VocalSegmentId,
    VocalSegmentKind, VocalWorkbenchError, validate_finite_in_range,
};

pub fn validate_clean_segment(
    segment: &VocalCleanSegmentOverride,
) -> Result<(), VocalWorkbenchError> {
    if segment.start_frame >= segment.end_frame {
        return Err(VocalWorkbenchError::InvalidFrameRange {
            start_frame: segment.start_frame,
            end_frame: segment.end_frame,
        });
    }
    validate_finite_in_range(
        "gain_db",
        segment.gain_db,
        MIN_CLEAN_GAIN_DB,
        MAX_CLEAN_GAIN_DB,
    )?;
    Ok(())
}

pub fn validate_clean_segments(
    segments: &[VocalCleanSegmentOverride],
) -> Result<(), VocalWorkbenchError> {
    for segment in segments {
        validate_clean_segment(segment)?;
    }
    for pair in segments.windows(2) {
        let Some(prev) = pair.first() else {
            continue;
        };
        let Some(next) = pair.get(1) else {
            continue;
        };
        if prev.end_frame > next.start_frame {
            return Err(VocalWorkbenchError::OverlappingCleanSegments {
                first: prev.segment_id,
                second: next.segment_id,
            });
        }
    }
    Ok(())
}

pub fn upsert_clean_segment(
    segments: &mut Vec<VocalCleanSegmentOverride>,
    segment: VocalCleanSegmentOverride,
) -> Result<(), VocalWorkbenchError> {
    validate_clean_segment(&segment)?;
    let mut candidate = segments.clone();
    if let Some(pos) = candidate
        .iter()
        .position(|existing| existing.segment_id == segment.segment_id)
    {
        if let Some(slot) = candidate.get_mut(pos) {
            *slot = segment;
        }
    } else {
        candidate.push(segment);
    }
    candidate.sort_by_key(|s| (s.start_frame, s.end_frame, s.segment_id));
    validate_clean_segments(&candidate)?;
    *segments = candidate;
    Ok(())
}

pub fn set_clean_segment_gain(
    segments: &mut [VocalCleanSegmentOverride],
    group_id: VocalGroupId,
    track_id: TrackId,
    segment_id: VocalSegmentId,
    gain_db: f32,
    bypassed: bool,
) -> Result<(), VocalWorkbenchError> {
    let valid_gain =
        validate_finite_in_range("gain_db", gain_db, MIN_CLEAN_GAIN_DB, MAX_CLEAN_GAIN_DB)?;
    let Some(target) = segments.iter_mut().find(|s| s.segment_id == segment_id) else {
        return Err(VocalWorkbenchError::SegmentNotFound {
            group_id,
            track_id,
            segment_id,
        });
    };
    target.gain_db = valid_gain;
    target.bypassed = bypassed;
    Ok(())
}

pub fn effective_clean_gain_linear(segment: &VocalCleanSegmentOverride) -> f32 {
    if segment.bypassed {
        return 1.0;
    }
    let clamped = segment.gain_db.clamp(MIN_CLEAN_GAIN_DB, MAX_CLEAN_GAIN_DB);
    10.0_f32.powf(clamped / 20.0)
}

pub fn summarize_clean_segment_counts(
    segments: &[VocalCleanSegmentOverride],
) -> BTreeMap<VocalSegmentKind, usize> {
    let mut counts = BTreeMap::new();
    for segment in segments {
        *counts.entry(segment.kind).or_insert(0) += 1;
    }
    counts
}

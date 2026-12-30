use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::id::TrackId;
use crate::timebase::SampleFrame;

use super::error::VocalPitchBlobModelError;
use super::types::MAX_Q12;

pub const MAX_WARP_MS: u16 = 2000;
pub const MIN_WARP_PITCH_OFFSET_CENTS: i16 = -2400;
pub const MAX_WARP_PITCH_OFFSET_CENTS: i16 = 2400;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TimeAlignWarpPoint {
    pub source_frame: SampleFrame,
    pub target_frame: SampleFrame,
    pub pitch_offset_cents: i16,
}

impl TimeAlignWarpPoint {
    pub fn clamp_valid(&mut self) {
        self.pitch_offset_cents = self
            .pitch_offset_cents
            .clamp(MIN_WARP_PITCH_OFFSET_CENTS, MAX_WARP_PITCH_OFFSET_CENTS);
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MultitrackAlignConfig {
    pub guide_track_id: Option<TrackId>,
    pub follow_track_ids: BTreeSet<TrackId>,
    pub time_tightness_q12: u16,
    pub pitch_tightness_q12: u16,
    pub max_warp_ms: u16,
    pub warp_anchors_by_track: BTreeMap<TrackId, Vec<TimeAlignWarpPoint>>,
}

impl Default for MultitrackAlignConfig {
    fn default() -> Self {
        Self {
            guide_track_id: None,
            follow_track_ids: BTreeSet::new(),
            time_tightness_q12: 3276,
            pitch_tightness_q12: 2048,
            max_warp_ms: 250,
            warp_anchors_by_track: BTreeMap::new(),
        }
    }
}

impl MultitrackAlignConfig {
    pub fn clamp_valid(&mut self) {
        self.time_tightness_q12 = self.time_tightness_q12.min(MAX_Q12);
        self.pitch_tightness_q12 = self.pitch_tightness_q12.min(MAX_Q12);
        self.max_warp_ms = self.max_warp_ms.min(MAX_WARP_MS);
        for anchors in self.warp_anchors_by_track.values_mut() {
            for point in anchors.iter_mut() {
                point.clamp_valid();
            }
            anchors.sort_by_key(|point| (point.source_frame.get(), point.target_frame.get()));
            let mut monotonic: Vec<TimeAlignWarpPoint> = Vec::with_capacity(anchors.len());
            for point in anchors.drain(..) {
                let keep = match monotonic.last() {
                    None => true,
                    Some(prev) => {
                        point.source_frame.get() > prev.source_frame.get()
                            && point.target_frame.get() > prev.target_frame.get()
                    }
                };
                if keep {
                    monotonic.push(point);
                }
            }
            *anchors = monotonic;
        }
    }

    pub fn validate(&self) -> Result<(), VocalPitchBlobModelError> {
        for (&track_id, anchors) in &self.warp_anchors_by_track {
            let mut prev_anchor: Option<TimeAlignWarpPoint> = None;
            for (index, &anchor) in anchors.iter().enumerate() {
                if let Some(prev) = prev_anchor
                    && (anchor.source_frame.get() <= prev.source_frame.get()
                        || anchor.target_frame.get() <= prev.target_frame.get())
                {
                    return Err(VocalPitchBlobModelError::NonMonotonicWarpAnchors {
                        track_id,
                        anchor_index: index,
                    });
                }
                prev_anchor = Some(anchor);
            }
        }
        Ok(())
    }
}

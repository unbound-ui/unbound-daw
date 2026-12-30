use crate::id::TrackId;

use super::types::{
    DEFAULT_MAX_WARP_MS, MAX_FORMANT_PRESERVE, MAX_MAX_WARP_MS, MAX_TIGHTNESS,
    MIN_FORMANT_PRESERVE, MIN_MAX_WARP_MS, MIN_TIGHTNESS, VocalAlignTrackConfig,
    VocalWorkbenchError, WarpAnchorPoint, validate_finite_in_range,
};

impl VocalAlignTrackConfig {
    pub fn new(track_id: TrackId) -> Self {
        Self {
            track_id,
            enabled: true,
            time_tightness: 0.85,
            pitch_tightness: 0.0,
            formant_preserve: 1.0,
            max_warp_ms: DEFAULT_MAX_WARP_MS,
            anchors: Vec::new(),
        }
    }

    pub fn validate(&self) -> Result<(), VocalWorkbenchError> {
        validate_finite_in_range(
            "time_tightness",
            self.time_tightness,
            MIN_TIGHTNESS,
            MAX_TIGHTNESS,
        )?;
        validate_finite_in_range(
            "pitch_tightness",
            self.pitch_tightness,
            MIN_TIGHTNESS,
            MAX_TIGHTNESS,
        )?;
        validate_finite_in_range(
            "formant_preserve",
            self.formant_preserve,
            MIN_FORMANT_PRESERVE,
            MAX_FORMANT_PRESERVE,
        )?;
        validate_finite_in_range(
            "max_warp_ms",
            self.max_warp_ms,
            MIN_MAX_WARP_MS,
            MAX_MAX_WARP_MS,
        )?;
        validate_warp_anchors(&self.anchors)
    }

    pub fn set_params(
        &mut self,
        time_tightness: f32,
        pitch_tightness: f32,
        formant_preserve: f32,
    ) -> Result<(), VocalWorkbenchError> {
        let time_tightness = validate_finite_in_range(
            "time_tightness",
            time_tightness,
            MIN_TIGHTNESS,
            MAX_TIGHTNESS,
        )?;
        let pitch_tightness = validate_finite_in_range(
            "pitch_tightness",
            pitch_tightness,
            MIN_TIGHTNESS,
            MAX_TIGHTNESS,
        )?;
        let formant_preserve = validate_finite_in_range(
            "formant_preserve",
            formant_preserve,
            MIN_FORMANT_PRESERVE,
            MAX_FORMANT_PRESERVE,
        )?;
        self.time_tightness = time_tightness;
        self.pitch_tightness = pitch_tightness;
        self.formant_preserve = formant_preserve;
        Ok(())
    }

    pub fn set_max_warp_ms(&mut self, max_warp_ms: f32) -> Result<(), VocalWorkbenchError> {
        self.max_warp_ms =
            validate_finite_in_range("max_warp_ms", max_warp_ms, MIN_MAX_WARP_MS, MAX_MAX_WARP_MS)?;
        Ok(())
    }

    pub fn replace_anchors(
        &mut self,
        anchors: Vec<WarpAnchorPoint>,
    ) -> Result<(), VocalWorkbenchError> {
        validate_warp_anchors(&anchors)?;
        self.anchors = anchors;
        Ok(())
    }

    pub fn upsert_anchor(&mut self, anchor: WarpAnchorPoint) -> Result<(), VocalWorkbenchError> {
        let mut candidate = self.anchors.clone();
        match candidate.binary_search_by_key(&anchor.guide_frame, |p| p.guide_frame) {
            Ok(idx) => {
                if let Some(slot) = candidate.get_mut(idx) {
                    *slot = anchor;
                }
            }
            Err(idx) => {
                candidate.insert(idx, anchor);
            }
        }
        validate_warp_anchors(&candidate)?;
        self.anchors = candidate;
        Ok(())
    }

    pub fn remove_anchor(&mut self, guide_frame: u64) -> bool {
        if let Ok(idx) = self
            .anchors
            .binary_search_by_key(&guide_frame, |p| p.guide_frame)
        {
            self.anchors.remove(idx);
            true
        } else {
            false
        }
    }

    pub fn transient_locked_anchor_count(&self) -> usize {
        self.anchors
            .iter()
            .filter(|anchor| anchor.is_transient_locked)
            .count()
    }

    pub fn evaluate_dub_frame(&self, guide_frame: u64) -> f64 {
        let guide_f64 = guide_frame as f64;
        if !self.enabled || self.anchors.is_empty() {
            return guide_f64;
        }
        let warped = interpolate_anchors(&self.anchors, guide_frame);
        let alpha = f64::from(self.time_tightness.clamp(MIN_TIGHTNESS, MAX_TIGHTNESS));
        (1.0 - alpha) * guide_f64 + alpha * warped
    }
}

pub fn validate_warp_anchors(anchors: &[WarpAnchorPoint]) -> Result<(), VocalWorkbenchError> {
    for (idx, pair) in anchors.windows(2).enumerate() {
        let Some(prev) = pair.first() else {
            continue;
        };
        let Some(next) = pair.get(1) else {
            continue;
        };
        if next.guide_frame <= prev.guide_frame || next.dub_frame < prev.dub_frame {
            return Err(VocalWorkbenchError::NonMonotonicAnchors { index: idx + 1 });
        }
    }
    Ok(())
}

fn interpolate_anchors(anchors: &[WarpAnchorPoint], guide_frame: u64) -> f64 {
    let Some(first) = anchors.first() else {
        return guide_frame as f64;
    };
    if guide_frame <= first.guide_frame {
        let delta = first.guide_frame - guide_frame;
        return first.dub_frame.saturating_sub(delta) as f64;
    }
    let Some(last) = anchors.last() else {
        return guide_frame as f64;
    };
    if guide_frame >= last.guide_frame {
        let delta = guide_frame - last.guide_frame;
        return last.dub_frame.saturating_add(delta) as f64;
    }
    match anchors.binary_search_by_key(&guide_frame, |p| p.guide_frame) {
        Ok(idx) => anchors
            .get(idx)
            .map_or(guide_frame as f64, |p| p.dub_frame as f64),
        Err(right_idx) => {
            let Some(left) = right_idx.checked_sub(1).and_then(|i| anchors.get(i)) else {
                return guide_frame as f64;
            };
            let Some(right) = anchors.get(right_idx) else {
                return guide_frame as f64;
            };
            let span = right.guide_frame.saturating_sub(left.guide_frame);
            if span == 0 {
                return left.dub_frame as f64;
            }
            let ratio = (guide_frame - left.guide_frame) as f64 / span as f64;
            let left_dub = left.dub_frame as f64;
            let right_dub = right.dub_frame as f64;
            left_dub + (right_dub - left_dub) * ratio
        }
    }
}

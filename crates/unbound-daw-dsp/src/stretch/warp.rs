use serde::{Deserialize, Serialize};

use super::StretchError;
use super::transient::TransientMarker;

pub const MIN_WARP_RATIO: f64 = 0.25;
pub const MAX_WARP_RATIO: f64 = 4.0;
const MIN_MARKER_STEP_FRAMES: f64 = 1.0;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct WarpMarker {
    pub source_frame: f64,
    pub target_frame: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct WarpMap {
    source_len: usize,
    target_len: usize,
    markers: Vec<WarpMarker>,
}

impl WarpMap {
    pub fn from_uniform_ratio(source_len: usize, stretch_ratio: f64) -> Result<Self, StretchError> {
        if source_len == 0 {
            return Err(StretchError::EmptySource);
        }
        if !stretch_ratio.is_finite() || !(MIN_WARP_RATIO..=MAX_WARP_RATIO).contains(&stretch_ratio)
        {
            return Err(StretchError::InvalidRatio {
                ratio: stretch_ratio,
            });
        }
        let target_len = ((source_len as f64) * stretch_ratio).round().max(1.0) as usize;
        let markers = vec![
            WarpMarker {
                source_frame: 0.0,
                target_frame: 0.0,
            },
            WarpMarker {
                source_frame: source_len as f64,
                target_frame: target_len as f64,
            },
        ];
        Ok(Self {
            source_len,
            target_len,
            markers,
        })
    }

    pub fn from_markers(
        source_len: usize,
        mut markers: Vec<WarpMarker>,
    ) -> Result<Self, StretchError> {
        if source_len == 0 {
            return Err(StretchError::EmptySource);
        }
        if markers.len() < 2 {
            return Err(StretchError::InvalidWarpMarkers {
                reason: "at least two warp markers are required".to_string(),
            });
        }

        let src_limit = source_len as f64;
        for (idx, m) in markers.iter().enumerate() {
            if !m.source_frame.is_finite() || !m.target_frame.is_finite() {
                return Err(StretchError::InvalidWarpMarkers {
                    reason: format!("marker {idx} contains non-finite coordinates"),
                });
            }
            if m.source_frame < 0.0 || m.target_frame < 0.0 {
                return Err(StretchError::InvalidWarpMarkers {
                    reason: format!("marker {idx} has negative coordinates"),
                });
            }
            if m.source_frame > src_limit {
                return Err(StretchError::InvalidWarpMarkers {
                    reason: format!(
                        "marker {idx} source_frame {} exceeds source_len {source_len}",
                        m.source_frame
                    ),
                });
            }
        }

        for pair in markers.windows(2) {
            let a = pair[0];
            let b = pair[1];
            let ds = b.source_frame - a.source_frame;
            let dt = b.target_frame - a.target_frame;
            if ds <= 0.0 || dt <= 0.0 {
                return Err(StretchError::InvalidWarpMarkers {
                    reason: "warp markers must be strictly increasing in both source and target"
                        .to_string(),
                });
            }
            let seg_ratio = dt / ds;
            if !(MIN_WARP_RATIO..=MAX_WARP_RATIO).contains(&seg_ratio) {
                return Err(StretchError::InvalidRatio { ratio: seg_ratio });
            }
        }

        if markers[0].source_frame > 0.0 || markers[0].target_frame > 0.0 {
            return Err(StretchError::InvalidWarpMarkers {
                reason: "first warp marker must anchor at (0.0, 0.0)".to_string(),
            });
        }

        if let Some(last) = markers.last()
            && (src_limit - last.source_frame).abs() > 1e-6
        {
            let prev = markers[markers.len() - 2];
            let tail_ratio =
                (last.target_frame - prev.target_frame) / (last.source_frame - prev.source_frame);
            let extra_src = src_limit - last.source_frame;
            markers.push(WarpMarker {
                source_frame: src_limit,
                target_frame: last.target_frame + extra_src * tail_ratio,
            });
        }

        let target_len = markers
            .last()
            .map_or(1, |m| m.target_frame.round().max(1.0) as usize);

        Ok(Self {
            source_len,
            target_len,
            markers,
        })
    }

    pub fn from_transients_aligned_to_grid(
        source_len: usize,
        transients: &[TransientMarker],
        grid_step_frames: f64,
        stretch_ratio: f64,
        max_snap_frames: f64,
    ) -> Result<Self, StretchError> {
        if source_len == 0 {
            return Err(StretchError::EmptySource);
        }
        if !stretch_ratio.is_finite() || !(MIN_WARP_RATIO..=MAX_WARP_RATIO).contains(&stretch_ratio)
        {
            return Err(StretchError::InvalidRatio {
                ratio: stretch_ratio,
            });
        }
        if !grid_step_frames.is_finite() || grid_step_frames <= 0.0 {
            return Err(StretchError::InvalidParameter {
                name: "grid_step_frames",
                value: grid_step_frames,
            });
        }
        if !max_snap_frames.is_finite() || max_snap_frames < 0.0 {
            return Err(StretchError::InvalidParameter {
                name: "max_snap_frames",
                value: max_snap_frames,
            });
        }

        let src_limit = source_len as f64;
        let target_limit = (src_limit * stretch_ratio).round().max(1.0);
        let mut markers = Vec::with_capacity(transients.len() + 2);
        markers.push(WarpMarker {
            source_frame: 0.0,
            target_frame: 0.0,
        });

        for marker in transients {
            let src_pos = marker.sample_frame as f64;
            if src_pos <= MIN_MARKER_STEP_FRAMES || src_pos >= src_limit - MIN_MARKER_STEP_FRAMES {
                continue;
            }
            let raw_target = src_pos * stretch_ratio;
            let nearest_grid = (raw_target / grid_step_frames).round() * grid_step_frames;
            let delta = nearest_grid - raw_target;
            let snapped_target = if delta.abs() <= max_snap_frames {
                nearest_grid
            } else {
                raw_target
            };

            let prev = markers[markers.len() - 1];
            let ds = src_pos - prev.source_frame;
            let dt = snapped_target - prev.target_frame;
            let rem_src = src_limit - src_pos;
            let rem_tgt = target_limit - snapped_target;
            if ds < MIN_MARKER_STEP_FRAMES
                || dt < MIN_MARKER_STEP_FRAMES
                || rem_src < MIN_MARKER_STEP_FRAMES
                || rem_tgt < MIN_MARKER_STEP_FRAMES
            {
                continue;
            }

            let seg_ratio = dt / ds;
            let tail_ratio = rem_tgt / rem_src;
            if (MIN_WARP_RATIO..=MAX_WARP_RATIO).contains(&seg_ratio)
                && (MIN_WARP_RATIO..=MAX_WARP_RATIO).contains(&tail_ratio)
            {
                markers.push(WarpMarker {
                    source_frame: src_pos,
                    target_frame: snapped_target,
                });
            }
        }

        markers.push(WarpMarker {
            source_frame: src_limit,
            target_frame: target_limit,
        });

        Self::from_markers(source_len, markers)
    }

    pub const fn source_len(&self) -> usize {
        self.source_len
    }

    pub const fn target_len(&self) -> usize {
        self.target_len
    }

    pub fn markers(&self) -> &[WarpMarker] {
        &self.markers
    }

    pub fn map_target_to_source(&self, target_frame: f64) -> (f64, f64) {
        let last_idx = self.markers.len() - 1;
        if !target_frame.is_finite() || target_frame <= 0.0 {
            let a = self.markers[0];
            let b = self.markers[1];
            let ratio = (b.target_frame - a.target_frame) / (b.source_frame - a.source_frame);
            return (0.0, ratio);
        }
        let end = self.markers[last_idx];
        if target_frame >= end.target_frame {
            let a = self.markers[last_idx - 1];
            let ratio = (end.target_frame - a.target_frame) / (end.source_frame - a.source_frame);
            return (end.source_frame, ratio);
        }

        let pos = self
            .markers
            .partition_point(|m| m.target_frame <= target_frame);
        let seg_idx = pos.saturating_sub(1).min(last_idx - 1);
        let a = self.markers[seg_idx];
        let b = self.markers[seg_idx + 1];
        let dt = b.target_frame - a.target_frame;
        let ds = b.source_frame - a.source_frame;
        let frac = ((target_frame - a.target_frame) / dt).clamp(0.0, 1.0);
        let src = a.source_frame + frac * ds;
        (src, dt / ds)
    }

    pub fn map_source_to_target(&self, source_frame: f64) -> f64 {
        let last_idx = self.markers.len() - 1;
        if !source_frame.is_finite() || source_frame <= 0.0 {
            return 0.0;
        }
        let end = self.markers[last_idx];
        if source_frame >= end.source_frame {
            return end.target_frame;
        }

        let pos = self
            .markers
            .partition_point(|m| m.source_frame <= source_frame);
        let seg_idx = pos.saturating_sub(1).min(last_idx - 1);
        let a = self.markers[seg_idx];
        let b = self.markers[seg_idx + 1];
        let ds = b.source_frame - a.source_frame;
        let dt = b.target_frame - a.target_frame;
        let frac = ((source_frame - a.source_frame) / ds).clamp(0.0, 1.0);
        a.target_frame + frac * dt
    }
}

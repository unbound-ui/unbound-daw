use serde::{Deserialize, Serialize};
use unbound_daw_core::audio_elastic::{MAX_ELASTIC_STRETCH_RATIO, MIN_ELASTIC_STRETCH_RATIO};

use crate::stretch::{StretchError, WarpMap, WarpMarker};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct LegacyWarpAnchor {
    pub source_frame: f64,
    pub target_frame: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CanonicalWarpAnchor {
    pub source_frame: f64,
    pub target_frame: f64,
}

pub struct WarpContractBridge;

impl WarpContractBridge {
    pub fn from_legacy_anchors(
        source_len: usize,
        legacy: &[LegacyWarpAnchor],
    ) -> Result<Vec<CanonicalWarpAnchor>, StretchError> {
        if source_len == 0 {
            return Err(StretchError::EmptySource);
        }
        let mut sorted: Vec<CanonicalWarpAnchor> = legacy
            .iter()
            .filter(|a| a.source_frame.is_finite() && a.target_frame.is_finite())
            .map(|a| CanonicalWarpAnchor {
                source_frame: a.source_frame.clamp(0.0, source_len as f64),
                target_frame: a.target_frame.max(0.0),
            })
            .collect();
        sorted.sort_by(|a, b| a.source_frame.total_cmp(&b.source_frame));

        let mut normalized: Vec<CanonicalWarpAnchor> = Vec::with_capacity(sorted.len() + 2);
        normalized.push(CanonicalWarpAnchor {
            source_frame: 0.0,
            target_frame: 0.0,
        });

        for anchor in sorted {
            let prev = normalized[normalized.len() - 1];
            let ds = anchor.source_frame - prev.source_frame;
            if ds < 1.0 {
                continue;
            }
            let min_dt = (ds * MIN_ELASTIC_STRETCH_RATIO).max(1.0);
            let max_dt = ds * MAX_ELASTIC_STRETCH_RATIO;
            let dt = (anchor.target_frame - prev.target_frame).clamp(min_dt, max_dt);
            normalized.push(CanonicalWarpAnchor {
                source_frame: anchor.source_frame,
                target_frame: prev.target_frame + dt,
            });
        }

        let last = normalized[normalized.len() - 1];
        if (last.source_frame - (source_len as f64)).abs() >= 1.0 {
            let ds = (source_len as f64) - last.source_frame;
            let min_dt = (ds * MIN_ELASTIC_STRETCH_RATIO).max(1.0);
            let max_dt = ds * MAX_ELASTIC_STRETCH_RATIO;
            let dt = ds.clamp(min_dt, max_dt);
            normalized.push(CanonicalWarpAnchor {
                source_frame: source_len as f64,
                target_frame: last.target_frame + dt,
            });
        }

        Ok(normalized)
    }

    #[must_use]
    pub fn to_legacy_anchors(canonical: &[CanonicalWarpAnchor]) -> Vec<LegacyWarpAnchor> {
        canonical
            .iter()
            .map(|a| LegacyWarpAnchor {
                source_frame: a.source_frame,
                target_frame: a.target_frame,
            })
            .collect()
    }

    pub fn to_warp_map(
        source_len: usize,
        canonical: &[CanonicalWarpAnchor],
    ) -> Result<WarpMap, StretchError> {
        let markers: Vec<WarpMarker> = canonical
            .iter()
            .map(|a| WarpMarker {
                source_frame: a.source_frame,
                target_frame: a.target_frame,
            })
            .collect();
        WarpMap::from_markers(source_len, markers)
    }

    #[must_use]
    pub fn from_warp_map(map: &WarpMap) -> Vec<CanonicalWarpAnchor> {
        map.markers()
            .iter()
            .map(|m| CanonicalWarpAnchor {
                source_frame: m.source_frame,
                target_frame: m.target_frame,
            })
            .collect()
    }
}

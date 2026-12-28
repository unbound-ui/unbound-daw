use serde::{Deserialize, Serialize};

use crate::id::{AudioAssetId, AudioClipId, TrackId};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum BusEvent {
    TrackFrozen {
        track_id: TrackId,
        asset_id: AudioAssetId,
        sha256_hex: String,
    },
    TrackUnfrozen {
        track_id: TrackId,
    },
    TrackBouncedInPlace {
        source_track_id: TrackId,
        target_track_id: TrackId,
        clip_id: AudioClipId,
        sha256_hex: String,
    },
}

use serde::{Deserialize, Serialize};

use crate::id::{AudioAssetId, TrackId};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FreezeAssetMeta {
    pub asset_id: AudioAssetId,
    pub sha256_hex: String,
    pub sample_rate: u32,
    pub channels: u16,
    pub frame_count: u64,
    pub tail_frames: u64,
    pub source_revision: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TrackFreezeState {
    #[default]
    Unfrozen,
    Frozen(FreezeAssetMeta),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BounceTargetMode {
    ReplaceClipsInPlace,
    NewAudioTrackMuteSource,
}

fn canonical_f32_bits(value: f32) -> u32 {
    if value == 0.0 {
        0.0_f32.to_bits()
    } else {
        value.to_bits()
    }
}

fn option_f32_eq(lhs: Option<f32>, rhs: Option<f32>) -> bool {
    match (lhs, rhs) {
        (Some(a), Some(b)) => canonical_f32_bits(a) == canonical_f32_bits(b),
        (None, None) => true,
        _ => false,
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BounceInPlaceOptions {
    pub track_id: TrackId,
    pub range_ticks: Option<(u64, u64)>,
    pub tail_seconds: f32,
    pub target_mode: BounceTargetMode,
    pub normalize_peak_dbfs: Option<f32>,
}

impl PartialEq for BounceInPlaceOptions {
    fn eq(&self, other: &Self) -> bool {
        self.track_id == other.track_id
            && self.range_ticks == other.range_ticks
            && canonical_f32_bits(self.tail_seconds) == canonical_f32_bits(other.tail_seconds)
            && self.target_mode == other.target_mode
            && option_f32_eq(self.normalize_peak_dbfs, other.normalize_peak_dbfs)
    }
}

impl Eq for BounceInPlaceOptions {}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StemTelemetryReport {
    pub track_id: TrackId,
    pub rms_dbfs: f32,
    pub lufs_integrated: f32,
    pub true_peak_dbtp: f32,
    pub active_dsp_nodes: u32,
    pub estimated_cpu_saving_ratio: f32,
    pub freeze_recommended: bool,
}

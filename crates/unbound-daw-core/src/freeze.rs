use serde::{Deserialize, Serialize};

use crate::audio_clip::{
    AudioAssetRef, MAX_AUDIO_ASSET_CHANNELS, MAX_AUDIO_ASSET_SAMPLE_RATE_HZ,
    MIN_AUDIO_ASSET_CHANNELS, MIN_AUDIO_ASSET_SAMPLE_RATE_HZ,
};
use crate::id::{AudioAssetId, TrackId};
use crate::model::ModelError;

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

impl FreezeAssetMeta {
    pub fn is_valid_sha256_hex(hex: &str) -> bool {
        hex.len() == 64 && hex.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
    }

    pub fn validate_against_asset(&self, asset: &AudioAssetRef) -> Result<(), ModelError> {
        if !Self::is_valid_sha256_hex(&self.sha256_hex) {
            return Err(ModelError::InvalidAudioAssetMeta {
                asset_id: self.asset_id,
                reason: "freeze asset sha256_hex must be 64 lowercase hex characters".to_string(),
            });
        }
        if !(MIN_AUDIO_ASSET_SAMPLE_RATE_HZ..=MAX_AUDIO_ASSET_SAMPLE_RATE_HZ)
            .contains(&self.sample_rate)
            || self.sample_rate != asset.sample_rate_hz
        {
            return Err(ModelError::InvalidAudioAssetMeta {
                asset_id: self.asset_id,
                reason: format!(
                    "freeze sample_rate {} does not match asset sample_rate_hz {}",
                    self.sample_rate, asset.sample_rate_hz
                ),
            });
        }
        if !(MIN_AUDIO_ASSET_CHANNELS..=MAX_AUDIO_ASSET_CHANNELS).contains(&self.channels)
            || self.channels != asset.channels
        {
            return Err(ModelError::InvalidAudioAssetMeta {
                asset_id: self.asset_id,
                reason: format!(
                    "freeze channels {} does not match asset channels {}",
                    self.channels, asset.channels
                ),
            });
        }
        if self.frame_count == 0 || self.frame_count != asset.frame_count {
            return Err(ModelError::InvalidAudioAssetMeta {
                asset_id: self.asset_id,
                reason: format!(
                    "freeze frame_count {} does not match asset frame_count {}",
                    self.frame_count, asset.frame_count
                ),
            });
        }
        if self.tail_frames > self.frame_count {
            return Err(ModelError::InvalidAudioAssetMeta {
                asset_id: self.asset_id,
                reason: format!(
                    "freeze tail_frames {} exceeds frame_count {}",
                    self.tail_frames, self.frame_count
                ),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TrackFreezeState {
    #[default]
    Unfrozen,
    Frozen(FreezeAssetMeta),
}

impl TrackFreezeState {
    pub const fn is_frozen(&self) -> bool {
        matches!(self, Self::Frozen(_))
    }

    pub const fn meta(&self) -> Option<&FreezeAssetMeta> {
        match self {
            Self::Unfrozen => None,
            Self::Frozen(meta) => Some(meta),
        }
    }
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

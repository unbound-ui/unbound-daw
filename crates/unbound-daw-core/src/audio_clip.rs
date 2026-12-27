use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::id::{AudioAssetId, AudioClipId};
use crate::model::{GainDb, ModelError};
use crate::patch::NonEmptyString;
use crate::tempo_map::{AudioStretchMode, StretchRatioMilli};
use crate::timebase::{BpmMilli, Tick, TickDuration, TickRange};

pub const MIN_AUDIO_ASSET_SAMPLE_RATE_HZ: u32 = 8_000;
pub const MAX_AUDIO_ASSET_SAMPLE_RATE_HZ: u32 = 192_000;
pub const MIN_AUDIO_ASSET_CHANNELS: u16 = 1;
pub const MAX_AUDIO_ASSET_CHANNELS: u16 = 8;
pub const WAVEFORM_PYRAMID_BUCKET_SIZES: [u32; 4] = [64, 256, 1024, 4096];

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum AudioFadeCurve {
    #[default]
    Linear,
    EqualPower,
    Exponential,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AudioAssetRef {
    pub id: AudioAssetId,
    pub name: NonEmptyString,
    pub relative_path: String,
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub frame_count: u64,
    pub content_fnv1a_64: u64,
    #[serde(flatten)]
    pub extra_fields: BTreeMap<String, serde_json::Value>,
}

impl AudioAssetRef {
    pub fn validate(&self) -> Result<(), ModelError> {
        if !(MIN_AUDIO_ASSET_SAMPLE_RATE_HZ..=MAX_AUDIO_ASSET_SAMPLE_RATE_HZ)
            .contains(&self.sample_rate_hz)
        {
            return Err(ModelError::InvalidAudioAssetMeta {
                asset_id: self.id,
                reason: format!(
                    "sample_rate_hz {} out of range {}..={}",
                    self.sample_rate_hz,
                    MIN_AUDIO_ASSET_SAMPLE_RATE_HZ,
                    MAX_AUDIO_ASSET_SAMPLE_RATE_HZ
                ),
            });
        }
        if !(MIN_AUDIO_ASSET_CHANNELS..=MAX_AUDIO_ASSET_CHANNELS).contains(&self.channels) {
            return Err(ModelError::InvalidAudioAssetMeta {
                asset_id: self.id,
                reason: format!(
                    "channels {} out of range {}..={}",
                    self.channels, MIN_AUDIO_ASSET_CHANNELS, MAX_AUDIO_ASSET_CHANNELS
                ),
            });
        }
        if self.frame_count == 0 {
            return Err(ModelError::InvalidAudioAssetMeta {
                asset_id: self.id,
                reason: "frame_count must be greater than zero".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AudioClip {
    pub id: AudioClipId,
    pub asset_id: AudioAssetId,
    pub name: NonEmptyString,
    pub start: Tick,
    pub duration: TickDuration,
    #[serde(default)]
    pub source_offset_frames: u64,
    pub gain_db: GainDb,
    #[serde(default)]
    pub fade_in_ticks: u64,
    #[serde(default)]
    pub fade_out_ticks: u64,
    #[serde(default)]
    pub fade_curve: AudioFadeCurve,
    #[serde(default)]
    pub muted: bool,
    #[serde(default)]
    pub stretch_mode: AudioStretchMode,
    #[serde(default)]
    pub stretch_ratio_milli: StretchRatioMilli,
    #[serde(default)]
    pub source_bpm_milli: Option<BpmMilli>,
    #[serde(flatten)]
    pub extra_fields: BTreeMap<String, serde_json::Value>,
}

impl AudioClip {
    pub fn tick_range(&self) -> Result<TickRange, ModelError> {
        TickRange::from_start_and_duration(self.start, self.duration).map_err(ModelError::from)
    }

    pub fn validate(&self, asset: &AudioAssetRef) -> Result<(), ModelError> {
        let _ = self.tick_range()?;
        if self.source_offset_frames >= asset.frame_count {
            return Err(ModelError::AudioClipSourceOffsetOutOfBounds {
                clip_id: self.id,
                asset_id: self.asset_id,
                source_offset_frames: self.source_offset_frames,
                asset_frame_count: asset.frame_count,
            });
        }
        if self.fade_in_ticks.saturating_add(self.fade_out_ticks) > self.duration.get() {
            return Err(ModelError::InvalidAudioClipFades {
                clip_id: self.id,
                fade_in_ticks: self.fade_in_ticks,
                fade_out_ticks: self.fade_out_ticks,
                duration_ticks: self.duration.get(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct WaveformPeakBucket {
    pub min_l: f32,
    pub max_l: f32,
    pub min_r: f32,
    pub max_r: f32,
}

impl WaveformPeakBucket {
    pub fn mono_min_max(self) -> (f32, f32) {
        (self.min_l.min(self.min_r), self.max_l.max(self.max_r))
    }
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct WaveformPeakLevel {
    pub frames_per_bucket: u32,
    pub buckets: Vec<WaveformPeakBucket>,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct WaveformPeaks {
    pub source_sample_rate_hz: u32,
    pub source_frame_count: u64,
    pub channels: u16,
    pub levels: Vec<WaveformPeakLevel>,
}

impl WaveformPeaks {
    pub fn is_empty(&self) -> bool {
        self.source_frame_count == 0 || self.levels.is_empty()
    }
}

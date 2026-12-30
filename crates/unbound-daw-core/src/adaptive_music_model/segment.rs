use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::id::AudioAssetId;
use crate::timebase::{MAX_BPM_MILLI, MIN_BPM_MILLI};

use super::error::AdaptiveMusicError;
use super::rtpc::{RtpcId, RtpcLayerBinding, RtpcParameterSpec};

pub const MAX_VERTICAL_LAYERS_PER_SEGMENT: usize = 16;
pub const MAX_CUSTOM_CUES_PER_SEGMENT: usize = 32;
pub const MIN_LAYER_GAIN_DB: f64 = -96.0;
pub const MAX_LAYER_GAIN_DB: f64 = 24.0;
pub const MIN_LAYER_PAN: f64 = -1.0;
pub const MAX_LAYER_PAN: f64 = 1.0;
pub const MIN_TIME_SIG_NUMERATOR: u8 = 1;
pub const MAX_TIME_SIG_NUMERATOR: u8 = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct SegmentId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct VerticalLayerId(pub u32);

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VerticalTrackLayer {
    pub id: VerticalLayerId,
    pub name_zh: String,
    pub asset_id: AudioAssetId,
    pub base_gain_db: f64,
    pub pan: f64,
    pub muted: bool,
    pub soloed: bool,
    pub rtpc_binding: Option<RtpcLayerBinding>,
}

impl VerticalTrackLayer {
    pub fn validate(
        &self,
        segment_id: SegmentId,
        rtpc_params: &BTreeMap<RtpcId, RtpcParameterSpec>,
    ) -> Result<(), AdaptiveMusicError> {
        if self.name_zh.trim().is_empty() {
            return Err(AdaptiveMusicError::EmptyVerticalLayerName {
                segment_id,
                layer_id: self.id,
            });
        }
        if !self.base_gain_db.is_finite() {
            return Err(AdaptiveMusicError::NonFiniteValue {
                field: "vertical_layer.base_gain_db",
            });
        }
        if !(MIN_LAYER_GAIN_DB..=MAX_LAYER_GAIN_DB).contains(&self.base_gain_db) {
            return Err(AdaptiveMusicError::ValueOutOfRange {
                field: "vertical_layer.base_gain_db",
                value: self.base_gain_db,
                min: MIN_LAYER_GAIN_DB,
                max: MAX_LAYER_GAIN_DB,
            });
        }
        if !self.pan.is_finite() {
            return Err(AdaptiveMusicError::NonFiniteValue {
                field: "vertical_layer.pan",
            });
        }
        if !(MIN_LAYER_PAN..=MAX_LAYER_PAN).contains(&self.pan) {
            return Err(AdaptiveMusicError::ValueOutOfRange {
                field: "vertical_layer.pan",
                value: self.pan,
                min: MIN_LAYER_PAN,
                max: MAX_LAYER_PAN,
            });
        }
        if let Some(binding) = &self.rtpc_binding {
            if !rtpc_params.contains_key(&binding.rtpc_id) {
                return Err(AdaptiveMusicError::UnknownRtpcReference {
                    segment_id,
                    layer_id: self.id,
                    rtpc_id: binding.rtpc_id,
                });
            }
            binding.validate()?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CustomCueMarker {
    pub cue_tag_id: u32,
    pub label_zh: String,
    pub tick: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MusicSegmentSpec {
    pub id: SegmentId,
    pub name_zh: String,
    pub bpm_milli: u32,
    pub time_sig_numerator: u8,
    pub time_sig_denominator: u8,
    pub total_length_ticks: u64,
    pub entry_cue_tick: u64,
    pub exit_cue_tick: u64,
    pub loop_enabled: bool,
    pub custom_cues: Vec<CustomCueMarker>,
    pub vertical_layers: Vec<VerticalTrackLayer>,
}

impl MusicSegmentSpec {
    pub fn validate(
        &self,
        rtpc_params: &BTreeMap<RtpcId, RtpcParameterSpec>,
    ) -> Result<(), AdaptiveMusicError> {
        if self.name_zh.trim().is_empty() {
            return Err(AdaptiveMusicError::EmptySegmentName {
                segment_id: self.id,
            });
        }
        if !(MIN_BPM_MILLI..=MAX_BPM_MILLI).contains(&self.bpm_milli) {
            return Err(AdaptiveMusicError::InvalidSegmentBpm {
                segment_id: self.id,
                bpm_milli: self.bpm_milli,
            });
        }
        let valid_denominator = matches!(self.time_sig_denominator, 1 | 2 | 4 | 8 | 16 | 32);
        if !(MIN_TIME_SIG_NUMERATOR..=MAX_TIME_SIG_NUMERATOR).contains(&self.time_sig_numerator)
            || !valid_denominator
        {
            return Err(AdaptiveMusicError::InvalidTimeSignature {
                segment_id: self.id,
                numerator: self.time_sig_numerator,
                denominator: self.time_sig_denominator,
            });
        }
        if self.entry_cue_tick >= self.exit_cue_tick || self.exit_cue_tick > self.total_length_ticks
        {
            return Err(AdaptiveMusicError::InvalidSegmentCueWindow {
                segment_id: self.id,
                entry_cue_tick: self.entry_cue_tick,
                exit_cue_tick: self.exit_cue_tick,
                total_length_ticks: self.total_length_ticks,
            });
        }
        if self.custom_cues.len() > MAX_CUSTOM_CUES_PER_SEGMENT {
            return Err(AdaptiveMusicError::CustomCueLimitExceeded {
                segment_id: self.id,
                count: self.custom_cues.len(),
                max: MAX_CUSTOM_CUES_PER_SEGMENT,
            });
        }
        let mut seen_cues = BTreeSet::new();
        for cue in &self.custom_cues {
            if !seen_cues.insert(cue.cue_tag_id) {
                return Err(AdaptiveMusicError::DuplicateCustomCueTag {
                    segment_id: self.id,
                    cue_tag_id: cue.cue_tag_id,
                });
            }
            if cue.label_zh.trim().is_empty() {
                return Err(AdaptiveMusicError::EmptyCustomCueLabel {
                    segment_id: self.id,
                    cue_tag_id: cue.cue_tag_id,
                });
            }
            if cue.tick > self.total_length_ticks {
                return Err(AdaptiveMusicError::CustomCueOutOfBounds {
                    segment_id: self.id,
                    cue_tag_id: cue.cue_tag_id,
                    tick: cue.tick,
                    total_length_ticks: self.total_length_ticks,
                });
            }
        }
        if self.vertical_layers.len() > MAX_VERTICAL_LAYERS_PER_SEGMENT {
            return Err(AdaptiveMusicError::VerticalLayerLimitExceeded {
                segment_id: self.id,
                count: self.vertical_layers.len(),
                max: MAX_VERTICAL_LAYERS_PER_SEGMENT,
            });
        }
        let mut seen_layers = BTreeSet::new();
        for layer in &self.vertical_layers {
            if !seen_layers.insert(layer.id) {
                return Err(AdaptiveMusicError::DuplicateVerticalLayerId {
                    segment_id: self.id,
                    layer_id: layer.id,
                });
            }
            layer.validate(self.id, rtpc_params)?;
        }
        Ok(())
    }

    pub fn pre_entry_ticks(&self) -> u64 {
        self.entry_cue_tick
    }

    pub fn body_length_ticks(&self) -> u64 {
        self.exit_cue_tick.saturating_sub(self.entry_cue_tick)
    }

    pub fn post_exit_ticks(&self) -> u64 {
        self.total_length_ticks.saturating_sub(self.exit_cue_tick)
    }

    pub fn has_custom_cue(&self, cue_tag_id: u32) -> bool {
        self.custom_cues
            .iter()
            .any(|cue| cue.cue_tag_id == cue_tag_id)
    }

    pub fn effective_layer_audible(&self, layer_id: VerticalLayerId) -> bool {
        let any_solo = self.vertical_layers.iter().any(|layer| layer.soloed);
        let Some(target) = self
            .vertical_layers
            .iter()
            .find(|layer| layer.id == layer_id)
        else {
            return false;
        };
        if any_solo {
            target.soloed
        } else {
            !target.muted
        }
    }
}

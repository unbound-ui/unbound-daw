use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::id::AudioAssetId;

use super::bleed_config::{PhaseAlignConfig, SuppressedBleedConfig};
use super::{MAX_TRIGGER_SLOTS, SCHEMA_VERSION};

pub const MIN_VELOCITY: u8 = 1;
pub const MAX_VELOCITY: u8 = 127;
pub const MIN_GAIN_DB_MILLI: i32 = -60_000;
pub const MAX_GAIN_DB_MILLI: i32 = 12_000;
pub const MIN_PAN_MILLI: i16 = -1_000;
pub const MAX_PAN_MILLI: i16 = 1_000;
pub const MIN_FINE_DELAY_SAMPLES: f32 = -256.0;
pub const MAX_FINE_DELAY_SAMPLES: f32 = 256.0;
pub const MIN_TUNE_SEMITONES_MILLI: i32 = -24_000;
pub const MAX_TUNE_SEMITONES_MILLI: i32 = 24_000;
pub const MIN_TUNE_CENTS: i32 = -2_400;
pub const MAX_TUNE_CENTS: i32 = 2_400;
pub const MIN_ATTACK_MS: f32 = 0.0;
pub const MAX_ATTACK_MS: f32 = 500.0;
pub const MIN_DECAY_MS: f32 = 1.0;
pub const MAX_DECAY_MS: f32 = 5_000.0;
pub const MIN_SUSTAIN_LEVEL: f32 = 0.0;
pub const MAX_SUSTAIN_LEVEL: f32 = 1.0;
pub const MIN_RETRIGGER_HOLDOFF_MS: f32 = 0.5;
pub const MAX_RETRIGGER_HOLDOFF_MS: f32 = 200.0;
pub const MIN_RETRIGGER_SLOPE_DB_PER_MS: f32 = 0.0;
pub const MAX_RETRIGGER_SLOPE_DB_PER_MS: f32 = 6.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DrumPieceKind {
    Kick,
    SnareTop,
    SnareBottom,
    RackTom,
    FloorTom,
    HiHat,
    Crash,
    Ride,
    OverheadLeft,
    OverheadRight,
    Room,
    Percussion,
}

impl DrumPieceKind {
    pub const fn default_midi_note(self) -> u8 {
        match self {
            Self::Kick => 36,
            Self::SnareTop => 38,
            Self::SnareBottom => 40,
            Self::RackTom => 48,
            Self::FloorTom => 43,
            Self::HiHat => 42,
            Self::Crash => 49,
            Self::Ride => 51,
            Self::OverheadLeft => 55,
            Self::OverheadRight => 57,
            Self::Room => 59,
            Self::Percussion => 56,
        }
    }

    pub const fn display_name_zh(self) -> &'static str {
        match self {
            Self::Kick => "底鼓",
            Self::SnareTop => "军鼓上麦",
            Self::SnareBottom => "军鼓底麦",
            Self::RackTom => "悬挂嗵鼓",
            Self::FloorTom => "落地嗵鼓",
            Self::HiHat => "踩镲",
            Self::Crash => "吊镲",
            Self::Ride => "叮叮镲",
            Self::OverheadLeft => "顶麦左",
            Self::OverheadRight => "顶麦右",
            Self::Room => "房间麦",
            Self::Percussion => "打击乐",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RoundRobinMode {
    Sequential,
    NoRepeatDeterministic,
    AlternatingLeftRight,
    WeightedCycle,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VelocityLayerSlot {
    pub min_velocity: u8,
    pub max_velocity: u8,
    pub rr_asset_ids: Vec<AudioAssetId>,
    pub gain_db_milli: i32,
    pub tune_cents: i32,
}

impl VelocityLayerSlot {
    pub fn full_range_empty() -> Self {
        Self {
            min_velocity: MIN_VELOCITY,
            max_velocity: MAX_VELOCITY,
            rr_asset_ids: Vec::new(),
            gain_db_milli: 0,
            tune_cents: 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TriggerSampleSlot {
    pub slot_index: u8,
    pub enabled: bool,
    pub name: String,
    pub gain_db_milli: i32,
    pub pan_milli: i16,
    pub polarity_inverted: bool,
    pub fine_delay_samples: f32,
    pub tune_semitones_milli: i32,
    pub attack_ms: f32,
    pub decay_ms: f32,
    pub sustain_level: f32,
    pub mute: bool,
    pub solo: bool,
    pub rr_mode: RoundRobinMode,
    pub velocity_layers: Vec<VelocityLayerSlot>,
}

impl TriggerSampleSlot {
    pub fn new_default(slot_index: u8, name: impl Into<String>) -> Self {
        Self {
            slot_index,
            enabled: slot_index == 0,
            name: name.into(),
            gain_db_milli: 0,
            pan_milli: 0,
            polarity_inverted: false,
            fine_delay_samples: 0.0,
            tune_semitones_milli: 0,
            attack_ms: 0.2,
            decay_ms: 280.0,
            sustain_level: 0.0,
            mute: false,
            solo: false,
            rr_mode: RoundRobinMode::NoRepeatDeterministic,
            velocity_layers: vec![VelocityLayerSlot::full_range_empty()],
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DrumTriggerChannel {
    pub channel_id: u32,
    pub name: String,
    pub piece_kind: DrumPieceKind,
    pub enabled: bool,
    pub slots: Vec<TriggerSampleSlot>,
    pub bleed_config: SuppressedBleedConfig,
    pub phase_config: PhaseAlignConfig,
    pub retrigger_holdoff_ms: f32,
    pub retrigger_mask_slope_db_per_ms: f32,
}

impl DrumTriggerChannel {
    pub fn new_preset(channel_id: u32, piece_kind: DrumPieceKind) -> Self {
        let mut slots = Vec::with_capacity(MAX_TRIGGER_SLOTS);
        for index in 0..MAX_TRIGGER_SLOTS {
            let slot_index = index as u8;
            let name = format!("{} 采样槽 {}", piece_kind.display_name_zh(), index + 1);
            slots.push(TriggerSampleSlot::new_default(slot_index, name));
        }
        let mut bleed_config = SuppressedBleedConfig::default();
        match piece_kind {
            DrumPieceKind::Kick => {
                bleed_config.target_hpf_hz = 35.0;
                bleed_config.target_lpf_hz = 6_500.0;
                bleed_config.threshold_db = -20.0;
            }
            DrumPieceKind::SnareTop | DrumPieceKind::SnareBottom => {
                bleed_config.target_hpf_hz = 110.0;
                bleed_config.target_lpf_hz = 14_000.0;
                bleed_config.threshold_db = -22.0;
            }
            DrumPieceKind::RackTom | DrumPieceKind::FloorTom => {
                bleed_config.target_hpf_hz = 60.0;
                bleed_config.target_lpf_hz = 9_000.0;
                bleed_config.threshold_db = -24.0;
            }
            DrumPieceKind::HiHat | DrumPieceKind::Crash | DrumPieceKind::Ride => {
                bleed_config.target_hpf_hz = 1_200.0;
                bleed_config.target_lpf_hz = 18_000.0;
                bleed_config.threshold_db = -26.0;
            }
            _ => {}
        }
        Self {
            channel_id,
            name: piece_kind.display_name_zh().to_owned(),
            piece_kind,
            enabled: true,
            slots,
            bleed_config,
            phase_config: PhaseAlignConfig::default(),
            retrigger_holdoff_ms: 18.0,
            retrigger_mask_slope_db_per_ms: 0.45,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DrumTriggerStudioState {
    pub schema_version: u32,
    pub channels: BTreeMap<u32, DrumTriggerChannel>,
}

impl Default for DrumTriggerStudioState {
    fn default() -> Self {
        Self::new()
    }
}

impl DrumTriggerStudioState {
    pub fn new() -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            channels: BTreeMap::new(),
        }
    }

    pub fn with_standard_kit_preset() -> Self {
        let mut state = Self::new();
        let pieces = [
            (1, DrumPieceKind::Kick),
            (2, DrumPieceKind::SnareTop),
            (3, DrumPieceKind::SnareBottom),
            (4, DrumPieceKind::RackTom),
            (5, DrumPieceKind::FloorTom),
            (6, DrumPieceKind::HiHat),
            (7, DrumPieceKind::OverheadLeft),
            (8, DrumPieceKind::OverheadRight),
        ];
        for (channel_id, kind) in pieces {
            state
                .channels
                .insert(channel_id, DrumTriggerChannel::new_preset(channel_id, kind));
        }
        if let Some(snare_top) = state.channels.get_mut(&2) {
            snare_top.bleed_config.sidechain_channel_ids.insert(1, 0.8);
            snare_top.bleed_config.sidechain_channel_ids.insert(6, 0.65);
        }
        if let Some(rack_tom) = state.channels.get_mut(&4) {
            rack_tom.bleed_config.sidechain_channel_ids.insert(2, 0.7);
            rack_tom.bleed_config.sidechain_channel_ids.insert(6, 0.5);
        }
        if let Some(floor_tom) = state.channels.get_mut(&5) {
            floor_tom.bleed_config.sidechain_channel_ids.insert(1, 0.75);
            floor_tom.bleed_config.sidechain_channel_ids.insert(2, 0.6);
        }
        state
    }
}

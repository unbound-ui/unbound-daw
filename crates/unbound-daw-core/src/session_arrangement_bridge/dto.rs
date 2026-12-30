use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::audio_clip::AudioFadeCurve;
use crate::id::{AudioAssetId, ClipId, TrackId};
use crate::model::GainDb;
use crate::tempo_map::{AudioStretchMode, StretchRatioMilli};
use crate::timebase::{BpmMilli, PPQ, Tick, TickDuration};

pub const BRIDGE_SCHEMA_VERSION_V1: u32 = 1;
pub const DEFAULT_CROSSFADE_TICKS: u64 = 48;
pub const MAX_CROSSFADE_TICKS: u64 = PPQ * 4;
pub const DEFAULT_UNCLOSED_TAIL_TICKS: u64 = PPQ * 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct SlotCoordinate {
    pub track_id: TrackId,
    pub scene_index: u16,
}

impl SlotCoordinate {
    pub const fn new(track_id: TrackId, scene_index: u16) -> Self {
        Self {
            track_id,
            scene_index,
        }
    }
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum LaunchQuantizeDto {
    None,
    Sixteenth,
    Eighth,
    Quarter,
    Half,
    #[default]
    Bar1,
    Bar2,
    Bar4,
    Bar8,
    Global,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MidiNoteTemplate {
    pub start_offset: Tick,
    pub duration: TickDuration,
    pub pitch_raw: u8,
    pub velocity_raw: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SlotMediaSource {
    Midi {
        source_clip_id: ClipId,
        clip_name: String,
        loop_enabled: bool,
        loop_start_ticks: u64,
        loop_length_ticks: u64,
        notes: Vec<MidiNoteTemplate>,
    },
    Audio {
        asset_id: AudioAssetId,
        clip_name: String,
        loop_enabled: bool,
        loop_start_frames: u64,
        loop_length_frames: u64,
        loop_length_ticks: u64,
        gain_db: GainDb,
        fade_curve: AudioFadeCurve,
        stretch_mode: AudioStretchMode,
        stretch_ratio_milli: StretchRatioMilli,
        source_bpm_milli: Option<BpmMilli>,
    },
}

impl SlotMediaSource {
    pub fn clip_name(&self) -> &str {
        match self {
            Self::Midi { clip_name, .. } | Self::Audio { clip_name, .. } => clip_name,
        }
    }

    pub const fn loop_enabled(&self) -> bool {
        match self {
            Self::Midi { loop_enabled, .. } | Self::Audio { loop_enabled, .. } => *loop_enabled,
        }
    }

    pub const fn loop_length_ticks(&self) -> u64 {
        match self {
            Self::Midi {
                loop_length_ticks, ..
            }
            | Self::Audio {
                loop_length_ticks, ..
            } => *loop_length_ticks,
        }
    }

    pub const fn loop_start_ticks(&self) -> u64 {
        match self {
            Self::Midi {
                loop_start_ticks, ..
            } => *loop_start_ticks,
            Self::Audio { .. } => 0,
        }
    }

    pub const fn loop_start_frames(&self) -> u64 {
        match self {
            Self::Midi { .. } => 0,
            Self::Audio {
                loop_start_frames, ..
            } => *loop_start_frames,
        }
    }

    pub const fn loop_length_frames(&self) -> u64 {
        match self {
            Self::Midi { .. } => 0,
            Self::Audio {
                loop_length_frames, ..
            } => *loop_length_frames,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct SlotCatalog {
    pub entries: BTreeMap<SlotCoordinate, SlotMediaSource>,
}

impl SlotCatalog {
    pub fn new() -> Self {
        Self {
            entries: BTreeMap::new(),
        }
    }

    pub fn insert(&mut self, slot: SlotCoordinate, source: SlotMediaSource) {
        self.entries.insert(slot, source);
    }

    pub fn get(&self, slot: SlotCoordinate) -> Option<&SlotMediaSource> {
        self.entries.get(&slot)
    }
}

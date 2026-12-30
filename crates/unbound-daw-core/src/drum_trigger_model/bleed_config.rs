use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

pub const MIN_FILTER_HZ: f32 = 20.0;
pub const MAX_FILTER_HZ: f32 = 22_000.0;
pub const MIN_THRESHOLD_DB: f32 = -96.0;
pub const MAX_THRESHOLD_DB: f32 = 0.0;
pub const MIN_HYSTERESIS_DB: f32 = 0.0;
pub const MAX_HYSTERESIS_DB: f32 = 24.0;
pub const MIN_BLEED_REJECTION_DB: f32 = 0.0;
pub const MAX_BLEED_REJECTION_DB: f32 = 48.0;
pub const MIN_SIDECHAIN_WEIGHT: f32 = 0.0;
pub const MAX_SIDECHAIN_WEIGHT: f32 = 2.0;
pub const MAX_LOOKAHEAD_SAMPLES: u16 = 128;
pub const MIN_SEARCH_SAMPLES: u16 = 16;
pub const MAX_SEARCH_SAMPLES: u16 = 256;
pub const MIN_MANUAL_OFFSET_SAMPLES: f32 = -256.0;
pub const MAX_MANUAL_OFFSET_SAMPLES: f32 = 256.0;
pub const MIN_DRY_WET_MIX: f32 = 0.0;
pub const MAX_DRY_WET_MIX: f32 = 1.0;
pub const MIN_DYNAMICS_PRESERVE: f32 = 0.0;
pub const MAX_DYNAMICS_PRESERVE: f32 = 1.0;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BandFilterConfig {
    pub low_cutoff_hz: f32,
    pub high_cutoff_hz: f32,
    pub low_weight: f32,
    pub mid_weight: f32,
    pub high_weight: f32,
}

impl Default for BandFilterConfig {
    fn default() -> Self {
        Self {
            low_cutoff_hz: 180.0,
            high_cutoff_hz: 4_200.0,
            low_weight: 1.0,
            mid_weight: 1.0,
            high_weight: 0.75,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BleedSidechainRule {
    pub source_channel_id: u32,
    pub weight: f32,
    pub band_mask: BandFilterConfig,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SuppressedBleedConfig {
    pub enabled: bool,
    pub target_hpf_hz: f32,
    pub target_lpf_hz: f32,
    pub threshold_db: f32,
    pub hysteresis_db: f32,
    pub bleed_rejection_ratio_db: f32,
    pub sidechain_channel_ids: BTreeMap<u32, f32>,
    pub band_filter: BandFilterConfig,
    pub sidechain_rules: Vec<BleedSidechainRule>,
    pub lookahead_samples: u16,
}

impl Default for SuppressedBleedConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            target_hpf_hz: 45.0,
            target_lpf_hz: 12_000.0,
            threshold_db: -24.0,
            hysteresis_db: 4.0,
            bleed_rejection_ratio_db: 12.0,
            sidechain_channel_ids: BTreeMap::new(),
            band_filter: BandFilterConfig::default(),
            sidechain_rules: Vec::new(),
            lookahead_samples: 32,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PhaseAlignMode {
    AutoCrossCorr,
    ManualSamples,
    Disabled,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PhaseAlignConfig {
    pub mode: PhaseAlignMode,
    pub max_search_samples: u16,
    pub manual_offset_samples: f32,
    pub master_polarity_inverted: bool,
    pub dry_wet_mix: f32,
    pub dynamics_preserve: f32,
}

impl Default for PhaseAlignConfig {
    fn default() -> Self {
        Self {
            mode: PhaseAlignMode::AutoCrossCorr,
            max_search_samples: 96,
            manual_offset_samples: 0.0,
            master_polarity_inverted: false,
            dry_wet_mix: 0.5,
            dynamics_preserve: 0.8,
        }
    }
}

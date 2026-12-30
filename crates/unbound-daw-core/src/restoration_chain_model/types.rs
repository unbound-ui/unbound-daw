use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

pub const RESTORATION_CHAIN_EXTENSION_KEY: &str = "restoration_chain_v1";
pub const RESTORATION_CHAIN_SCHEMA_VERSION: u32 = 1;
pub const MAX_HUM_HARMONICS: usize = 10;
pub const MAX_AR_ORDER: usize = 16;
pub const MIN_AR_ORDER: usize = 2;
pub const MAX_CLICK_LEN_SAMPLES: usize = 64;
pub const NOISE_PROFILE_BANDS: usize = 64;
pub const MAX_BATCH_PRESETS: usize = 32;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeClickParams {
    pub enabled: bool,
    pub sensitivity: f64,
    pub max_click_len_samples: usize,
    pub ar_order: usize,
    pub preserve_transients: f64,
}

impl Default for DeClickParams {
    fn default() -> Self {
        Self {
            enabled: false,
            sensitivity: 0.5,
            max_click_len_samples: 16,
            ar_order: 8,
            preserve_transients: 0.65,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeClipParams {
    pub enabled: bool,
    pub threshold_linear: f64,
    pub auto_threshold: bool,
    pub makeup_headroom_db: f64,
    pub ar_blend: f64,
}

impl Default for DeClipParams {
    fn default() -> Self {
        Self {
            enabled: false,
            threshold_linear: 0.98,
            auto_threshold: true,
            makeup_headroom_db: -1.0,
            ar_blend: 0.85,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeHumParams {
    pub enabled: bool,
    pub base_freq_hz: f64,
    pub harmonic_count: usize,
    pub notch_q: f64,
    pub max_depth_db: f64,
    pub dynamic_tracking: bool,
    pub adaptive_freq_track: bool,
    pub odd_harmonics_only: bool,
}

impl Default for DeHumParams {
    fn default() -> Self {
        Self {
            enabled: false,
            base_freq_hz: 50.0,
            harmonic_count: 6,
            notch_q: 35.0,
            max_depth_db: 24.0,
            dynamic_tracking: true,
            adaptive_freq_track: true,
            odd_harmonics_only: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeNoiseParams {
    pub enabled: bool,
    pub reduction_db: f64,
    pub sensitivity_db: f64,
    pub dd_alpha: f64,
    pub freq_smoothing: f64,
    pub learn_mode: bool,
}

impl Default for DeNoiseParams {
    fn default() -> Self {
        Self {
            enabled: false,
            reduction_db: 12.0,
            sensitivity_db: 0.0,
            dd_alpha: 0.96,
            freq_smoothing: 0.35,
            learn_mode: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NoiseFingerprintMetadata {
    pub sample_rate_hz: f64,
    pub learned_frames: u32,
    pub band_floor_db: Vec<f64>,
    pub profile_label_zh: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum RestorationModuleOrder {
    DeClick,
    DeClip,
    DeHum,
    DeNoise,
}

impl RestorationModuleOrder {
    pub const ALL: [Self; 4] = [Self::DeClick, Self::DeClip, Self::DeHum, Self::DeNoise];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::DeClick => "DeClick",
            Self::DeClip => "DeClip",
            Self::DeHum => "DeHum",
            Self::DeNoise => "DeNoise",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RestorationBatchPreset {
    pub preset_id: String,
    pub name_zh: String,
    pub description_zh: String,
    pub category_zh: String,
    pub de_click: DeClickParams,
    pub de_clip: DeClipParams,
    pub de_hum: DeHumParams,
    pub de_noise: DeNoiseParams,
    pub dry_wet_mix: f64,
    pub output_trim_db: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RestorationChainConfig {
    pub schema_version: u32,
    pub bypass: bool,
    pub dry_wet_mix: f64,
    pub output_trim_db: f64,
    pub processing_order: Vec<RestorationModuleOrder>,
    pub de_click: DeClickParams,
    pub de_clip: DeClipParams,
    pub de_hum: DeHumParams,
    pub de_noise: DeNoiseParams,
    pub noise_fingerprint: Option<NoiseFingerprintMetadata>,
    pub active_preset_id: Option<String>,
    pub custom_presets: BTreeMap<String, RestorationBatchPreset>,
}

impl Default for RestorationChainConfig {
    fn default() -> Self {
        Self {
            schema_version: RESTORATION_CHAIN_SCHEMA_VERSION,
            bypass: false,
            dry_wet_mix: 1.0,
            output_trim_db: 0.0,
            processing_order: RestorationModuleOrder::ALL.to_vec(),
            de_click: DeClickParams::default(),
            de_clip: DeClipParams::default(),
            de_hum: DeHumParams::default(),
            de_noise: DeNoiseParams::default(),
            noise_fingerprint: None,
            active_preset_id: None,
            custom_presets: BTreeMap::new(),
        }
    }
}

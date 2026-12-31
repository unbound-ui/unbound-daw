use std::collections::BTreeMap;

pub const ECO_INDEX_EXTRA_FIELD_KEY: &str = "bioacoustic.eco_index.v1";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SoundscapeHealthGrade {
    Pristine,
    Healthy,
    ModerateDisturbance,
    HighDisturbance,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum EcoAlertKind {
    AnthrophonySurge,
    BiophonyDrop,
    BroadbandSaturation,
    SilenceDropout,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SoundscapeBandConfig {
    pub anthrophony_min_hz: f32,
    pub anthrophony_max_hz: f32,
    pub biophony_min_hz: f32,
    pub biophony_max_hz: f32,
    pub adi_step_hz: f32,
    pub adi_threshold_dbfs: f32,
    pub aci_cluster_frames: usize,
}

impl Default for SoundscapeBandConfig {
    fn default() -> Self {
        Self {
            anthrophony_min_hz: 1000.0,
            anthrophony_max_hz: 2000.0,
            biophony_min_hz: 2000.0,
            biophony_max_hz: 8000.0,
            adi_step_hz: 1000.0,
            adi_threshold_dbfs: -50.0,
            aci_cluster_frames: 5,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EcoIndexSnapshot {
    pub window_start_ms: u64,
    pub window_end_ms: u64,
    pub aci_value: f32,
    pub adi_shannon: f32,
    pub ndsi_value: f32,
    pub biophony_index: f32,
    pub spectral_entropy_norm: f32,
    pub biophony_energy_dbfs: f32,
    pub anthrophony_energy_dbfs: f32,
    pub grade: SoundscapeHealthGrade,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EcoAlertThreshold {
    pub max_anthrophony_dbfs: f32,
    pub min_ndsi: f32,
    pub min_spectral_entropy: f32,
    pub min_biophony_dbfs: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EcoAlertEvent {
    pub timestamp_ms: u64,
    pub kind: EcoAlertKind,
    pub measured_value: f32,
    pub threshold_value: f32,
    pub message_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EcoIndexError {
    pub code: &'static str,
    pub message_zh: String,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct EcoSoundscapeLedger {
    pub config: SoundscapeBandConfig,
    pub thresholds: Option<EcoAlertThreshold>,
    pub snapshots: BTreeMap<u64, EcoIndexSnapshot>,
    pub alerts: Vec<EcoAlertEvent>,
    pub checksum_fnv1a64: u64,
}

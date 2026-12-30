use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::id::{PatchNodeId, TrackId};

pub const MIX_DOCTOR_REPORT_SCHEMA_V1: u32 = 1;
pub const MIX_DOCTOR_BAND_COUNT: usize = 24;

pub const MIX_DOCTOR_BAND_CENTERS_HZ: [f64; MIX_DOCTOR_BAND_COUNT] = [
    31.5, 45.0, 63.0, 80.0, 100.0, 125.0, 160.0, 200.0, 250.0, 315.0, 400.0, 500.0, 630.0, 800.0,
    1_000.0, 1_250.0, 1_600.0, 2_000.0, 2_500.0, 3_150.0, 4_000.0, 5_000.0, 8_000.0, 16_000.0,
];

#[derive(Debug, Clone, PartialEq, Error)]
pub enum MixDoctorError {
    #[error("metric '{field}' must be finite, got {value}")]
    NonFiniteMetric { field: &'static str, value: f64 },
    #[error("invalid patch parameter '{field}': {reason}")]
    InvalidPatchParameter { field: &'static str, reason: String },
    #[error("reversible patch '{patch_id}' has mismatched forward/reverse operation counts")]
    NonReversiblePatch { patch_id: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MixSeverity {
    Info,
    Warning,
    Critical,
}

impl MixSeverity {
    pub const fn weight(self) -> u8 {
        match self {
            Self::Info => 1,
            Self::Warning => 2,
            Self::Critical => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MixDiagnosticCategory {
    FrequencyMasking,
    LowFreqPhaseCancellation,
    DynamicsHeadroom,
    Harshness,
    LoudnessDeviation,
    SpectralBalance,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CommercialGenreProfile {
    Streaming,
    Club,
    Broadcast,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MaskingCollisionInput {
    pub dominant_track: TrackId,
    pub masked_track: TrackId,
    pub band_index: usize,
    pub center_hz: f64,
    pub severity: f64,
    pub recommended_cut_db: f64,
    pub recommended_q: f64,
    #[serde(default)]
    pub masked_eq_node_id: Option<PatchNodeId>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TrackMixContext {
    pub track_id: TrackId,
    pub current_gain_db: f64,
    pub current_pan: f64,
    #[serde(default)]
    pub eq_node_id: Option<PatchNodeId>,
    #[serde(default)]
    pub compressor_node_id: Option<PatchNodeId>,
    #[serde(default)]
    pub imager_node_id: Option<PatchNodeId>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MixDoctorMetricsInput {
    pub band_energies_dbfs: [f64; MIX_DOCTOR_BAND_COUNT],
    pub integrated_lufs: f64,
    pub max_short_term_lufs: f64,
    pub true_peak_dbtp: f64,
    pub sample_peak_dbfs: f64,
    pub rms_dbfs: f64,
    pub crest_factor_db: f64,
    pub full_band_correlation: f64,
    pub low_freq_correlation: f64,
    pub low_freq_mono_loss_db: f64,
    pub harsh_band_dbfs: f64,
    pub harshness_ratio_db: f64,
    pub peak_harsh_hz: f64,
    pub harshness_score: f64,
    #[serde(default)]
    pub masking_collisions: Vec<MaskingCollisionInput>,
    #[serde(default)]
    pub track_contexts: BTreeMap<TrackId, TrackMixContext>,
    #[serde(default)]
    pub master_track_id: Option<TrackId>,
    #[serde(default)]
    pub master_limiter_node_id: Option<PatchNodeId>,
    #[serde(default)]
    pub master_eq_node_id: Option<PatchNodeId>,
    #[serde(default)]
    pub master_imager_node_id: Option<PatchNodeId>,
}

impl MixDoctorMetricsInput {
    pub fn validate(&self) -> Result<(), MixDoctorError> {
        for &db in &self.band_energies_dbfs {
            ensure_finite("band_energies_dbfs", db)?;
        }
        ensure_finite("integrated_lufs", self.integrated_lufs)?;
        ensure_finite("max_short_term_lufs", self.max_short_term_lufs)?;
        ensure_finite("true_peak_dbtp", self.true_peak_dbtp)?;
        ensure_finite("sample_peak_dbfs", self.sample_peak_dbfs)?;
        ensure_finite("rms_dbfs", self.rms_dbfs)?;
        ensure_finite("crest_factor_db", self.crest_factor_db)?;
        ensure_finite("full_band_correlation", self.full_band_correlation)?;
        ensure_finite("low_freq_correlation", self.low_freq_correlation)?;
        ensure_finite("low_freq_mono_loss_db", self.low_freq_mono_loss_db)?;
        ensure_finite("harsh_band_dbfs", self.harsh_band_dbfs)?;
        ensure_finite("harshness_ratio_db", self.harshness_ratio_db)?;
        ensure_finite("peak_harsh_hz", self.peak_harsh_hz)?;
        ensure_finite("harshness_score", self.harshness_score)?;
        for collision in &self.masking_collisions {
            ensure_finite("masking_collision.center_hz", collision.center_hz)?;
            ensure_finite("masking_collision.severity", collision.severity)?;
            ensure_finite(
                "masking_collision.recommended_cut_db",
                collision.recommended_cut_db,
            )?;
            ensure_finite("masking_collision.recommended_q", collision.recommended_q)?;
        }
        for ctx in self.track_contexts.values() {
            ensure_finite("track_context.current_gain_db", ctx.current_gain_db)?;
            ensure_finite("track_context.current_pan", ctx.current_pan)?;
        }
        Ok(())
    }
}

pub(crate) fn ensure_finite(field: &'static str, value: f64) -> Result<(), MixDoctorError> {
    if value.is_finite() {
        Ok(())
    } else {
        Err(MixDoctorError::NonFiniteMetric { field, value })
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MixIssueFinding {
    pub finding_id: String,
    pub category: MixDiagnosticCategory,
    pub severity: MixSeverity,
    pub score: f64,
    pub affected_tracks: Vec<TrackId>,
    pub center_hz: Option<f64>,
    pub measured_value: f64,
    pub target_min: f64,
    pub target_max: f64,
    pub unit: String,
    pub title: String,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MixDoctorSummary {
    pub integrated_lufs: f64,
    pub true_peak_dbtp: f64,
    pub crest_factor_db: f64,
    pub low_freq_correlation: f64,
    pub harshness_ratio_db: f64,
    pub masking_collision_count: usize,
    pub critical_count: usize,
    pub warning_count: usize,
    pub info_count: usize,
}

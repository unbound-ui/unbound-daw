use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::acoustic::{
    AcousticGateVerdict, DetailedAcousticReport, GateVerdictStatus, SpectralBandProfile,
};
use crate::diff::DiffOverlaySnapshot;
use crate::id::{
    AutoMixSessionId, BusId, PatchNodeId, PreviewSessionId, ProjectRevision, SendId, TrackId,
};
use crate::patch::ParamValue;
use crate::preview::PreviewSlot;

pub const DEFAULT_AUTOMIX_TARGET_LUFS: f64 = -14.0;
pub const MIN_AUTOMIX_TARGET_LUFS: f64 = -36.0;
pub const MAX_AUTOMIX_TARGET_LUFS: f64 = -3.0;
pub const DEFAULT_AUTOMIX_LUFS_TOLERANCE_DB: f64 = 0.5;
pub const MAX_AUTOMIX_LUFS_TOLERANCE_DB: f64 = 6.0;
pub const DEFAULT_AUTOMIX_MAX_TRUE_PEAK_DBTP: f64 = -1.0;
pub const MIN_AUTOMIX_MAX_TRUE_PEAK_DBTP: f64 = -12.0;
pub const MAX_AUTOMIX_MAX_TRUE_PEAK_DBTP: f64 = -0.1;
pub const DEFAULT_AUTOMIX_LOUDNESS_WEIGHT: f64 = 1.0;
pub const DEFAULT_AUTOMIX_MASKING_PENALTY_WEIGHT: f64 = 0.6;
pub const DEFAULT_AUTOMIX_DYNAMICS_WEIGHT: f64 = 0.4;
pub const DEFAULT_AUTOMIX_REGULARIZATION_WEIGHT: f64 = 0.15;

#[derive(Debug, Clone, PartialEq, Error)]
pub enum AutoMixConfigError {
    #[error("target_integrated_lufs {0} must be finite and within -36.0..=-3.0")]
    InvalidTargetIntegratedLufs(f64),
    #[error("lufs_tolerance_db {0} must be finite and within (0.0, 6.0]")]
    InvalidLufsToleranceDb(f64),
    #[error("max_true_peak_dbtp {0} must be finite and within -12.0..=-0.1")]
    InvalidMaxTruePeakDbtp(f64),
    #[error("invalid crest factor bounds: min={min:?}, max={max:?}")]
    InvalidCrestFactorBounds { min: Option<f64>, max: Option<f64> },
    #[error("weight '{field}' value {value} must be finite and non-negative")]
    InvalidWeight { field: &'static str, value: f64 },
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum AutoMixTrackRole {
    Lead,
    Vocal,
    Drums,
    Bass,
    Harmony,
    Pad,
    Fx,
    #[default]
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpectralBandKind {
    SubBass,
    Bass,
    LowMid,
    HighMid,
    Presence,
    Brilliance,
}

fn default_target_integrated_lufs() -> f64 {
    DEFAULT_AUTOMIX_TARGET_LUFS
}

fn default_lufs_tolerance_db() -> f64 {
    DEFAULT_AUTOMIX_LUFS_TOLERANCE_DB
}

fn default_max_true_peak_dbtp() -> f64 {
    DEFAULT_AUTOMIX_MAX_TRUE_PEAK_DBTP
}

fn default_loudness_weight() -> f64 {
    DEFAULT_AUTOMIX_LOUDNESS_WEIGHT
}

fn default_masking_penalty_weight() -> f64 {
    DEFAULT_AUTOMIX_MASKING_PENALTY_WEIGHT
}

fn default_dynamics_weight() -> f64 {
    DEFAULT_AUTOMIX_DYNAMICS_WEIGHT
}

fn default_regularization_weight() -> f64 {
    DEFAULT_AUTOMIX_REGULARIZATION_WEIGHT
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AutoMixTarget {
    #[serde(default = "default_target_integrated_lufs")]
    pub target_integrated_lufs: f64,
    #[serde(default = "default_lufs_tolerance_db")]
    pub lufs_tolerance_db: f64,
    #[serde(default = "default_max_true_peak_dbtp")]
    pub max_true_peak_dbtp: f64,
    #[serde(default)]
    pub min_crest_factor_db: Option<f64>,
    #[serde(default)]
    pub max_crest_factor_db: Option<f64>,
    #[serde(default = "default_loudness_weight")]
    pub loudness_weight: f64,
    #[serde(default = "default_masking_penalty_weight")]
    pub masking_penalty_weight: f64,
    #[serde(default = "default_dynamics_weight")]
    pub dynamics_weight: f64,
    #[serde(default = "default_regularization_weight")]
    pub regularization_weight: f64,
    #[serde(default)]
    pub track_roles: BTreeMap<TrackId, AutoMixTrackRole>,
}

impl Default for AutoMixTarget {
    fn default() -> Self {
        Self {
            target_integrated_lufs: DEFAULT_AUTOMIX_TARGET_LUFS,
            lufs_tolerance_db: DEFAULT_AUTOMIX_LUFS_TOLERANCE_DB,
            max_true_peak_dbtp: DEFAULT_AUTOMIX_MAX_TRUE_PEAK_DBTP,
            min_crest_factor_db: None,
            max_crest_factor_db: None,
            loudness_weight: DEFAULT_AUTOMIX_LOUDNESS_WEIGHT,
            masking_penalty_weight: DEFAULT_AUTOMIX_MASKING_PENALTY_WEIGHT,
            dynamics_weight: DEFAULT_AUTOMIX_DYNAMICS_WEIGHT,
            regularization_weight: DEFAULT_AUTOMIX_REGULARIZATION_WEIGHT,
            track_roles: BTreeMap::new(),
        }
    }
}

impl AutoMixTarget {
    pub fn validate(&self) -> Result<(), AutoMixConfigError> {
        if !self.target_integrated_lufs.is_finite()
            || !(MIN_AUTOMIX_TARGET_LUFS..=MAX_AUTOMIX_TARGET_LUFS)
                .contains(&self.target_integrated_lufs)
        {
            return Err(AutoMixConfigError::InvalidTargetIntegratedLufs(
                self.target_integrated_lufs,
            ));
        }
        if !self.lufs_tolerance_db.is_finite()
            || self.lufs_tolerance_db <= 0.0
            || self.lufs_tolerance_db > MAX_AUTOMIX_LUFS_TOLERANCE_DB
        {
            return Err(AutoMixConfigError::InvalidLufsToleranceDb(
                self.lufs_tolerance_db,
            ));
        }
        if !self.max_true_peak_dbtp.is_finite()
            || !(MIN_AUTOMIX_MAX_TRUE_PEAK_DBTP..=MAX_AUTOMIX_MAX_TRUE_PEAK_DBTP)
                .contains(&self.max_true_peak_dbtp)
        {
            return Err(AutoMixConfigError::InvalidMaxTruePeakDbtp(
                self.max_true_peak_dbtp,
            ));
        }
        if let Some(min) = self.min_crest_factor_db
            && (!min.is_finite() || min < 0.0)
        {
            return Err(AutoMixConfigError::InvalidCrestFactorBounds {
                min: self.min_crest_factor_db,
                max: self.max_crest_factor_db,
            });
        }
        if let Some(max) = self.max_crest_factor_db
            && (!max.is_finite() || max <= 0.0)
        {
            return Err(AutoMixConfigError::InvalidCrestFactorBounds {
                min: self.min_crest_factor_db,
                max: self.max_crest_factor_db,
            });
        }
        if let (Some(min), Some(max)) = (self.min_crest_factor_db, self.max_crest_factor_db)
            && min > max
        {
            return Err(AutoMixConfigError::InvalidCrestFactorBounds {
                min: Some(min),
                max: Some(max),
            });
        }
        for (field, value) in [
            ("loudness_weight", self.loudness_weight),
            ("masking_penalty_weight", self.masking_penalty_weight),
            ("dynamics_weight", self.dynamics_weight),
            ("regularization_weight", self.regularization_weight),
        ] {
            if !value.is_finite() || value < 0.0 {
                return Err(AutoMixConfigError::InvalidWeight { field, value });
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AutoMixStage {
    #[default]
    Idle,
    AnalyzingStems,
    Optimizing,
    ReadyForReview,
    PreviewingCandidate,
    Applied,
    RolledBack,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AutoMixMaskingFinding {
    pub track_a: TrackId,
    pub track_b: TrackId,
    pub band: SpectralBandKind,
    pub severity: f64,
    pub overlap_db: f64,
    pub track_a_energy_dbfs: f64,
    pub track_b_energy_dbfs: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AutoMixAdjustmentScope {
    TrackGain,
    TrackPan,
    TrackEqParam,
    TrackSendGain,
    BusGain,
    BusFxParam,
    MasterFxParam,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AutoMixTrackAdjustment {
    pub scope: AutoMixAdjustmentScope,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub track_id: Option<TrackId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bus_id: Option<BusId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub send_id: Option<SendId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub node_id: Option<PatchNodeId>,
    pub param_key: String,
    pub before: ParamValue,
    pub after: ParamValue,
    pub reason_code: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AutoMixTrackStemSummary {
    pub track_id: TrackId,
    pub role: AutoMixTrackRole,
    pub integrated_lufs: f64,
    pub spectral_bands: SpectralBandProfile,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AutoMixCandidateView {
    pub candidate_index: usize,
    pub iteration: usize,
    pub loss: f64,
    pub baseline_loss: f64,
    pub improvement_ratio: f64,
    pub confidence: f64,
    pub total_masking_score: f64,
    pub baseline_masking_score: f64,
    pub gate_status: GateVerdictStatus,
    pub feasible: bool,
    pub adjustments: Vec<AutoMixTrackAdjustment>,
    pub masking_findings: Vec<AutoMixMaskingFinding>,
    pub report: DetailedAcousticReport,
    pub verdict: AcousticGateVerdict,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct AutoMixProgress {
    pub completed_iterations: usize,
    pub max_iterations: usize,
    pub elapsed_render_secs: f64,
    pub max_total_render_secs: f64,
    pub current_loss: Option<f64>,
    pub best_loss: Option<f64>,
    pub best_confidence: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AutoMixSessionSnapshot {
    pub session_id: AutoMixSessionId,
    pub base_revision: ProjectRevision,
    pub stage: AutoMixStage,
    pub target: AutoMixTarget,
    pub active_slot: Option<PreviewSlot>,
    pub preview_session_id: Option<PreviewSessionId>,
    pub progress: AutoMixProgress,
    pub baseline_report: Option<DetailedAcousticReport>,
    pub baseline_masking_findings: Vec<AutoMixMaskingFinding>,
    pub track_stems: Vec<AutoMixTrackStemSummary>,
    pub best_candidate: Option<AutoMixCandidateView>,
    pub candidates: Vec<AutoMixCandidateView>,
    pub diff_overlay: Option<DiffOverlaySnapshot>,
    pub stop_reason: Option<String>,
    pub error_code: Option<String>,
    pub error_message: Option<String>,
    pub applied_revision: Option<ProjectRevision>,
    pub rolled_back_to_revision: Option<ProjectRevision>,
}

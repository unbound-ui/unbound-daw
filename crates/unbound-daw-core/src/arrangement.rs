use std::num::NonZeroU64;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::acoustic::{
    AcousticDelta, BandEnergies, BandEnergyDeltas, ExportAcousticSummary, GateFinding,
    SpectralBandProfile,
};
use crate::automix::{AutoMixTrackRole, SpectralBandKind};
use crate::bus::Command;
use crate::id::{ProjectRevision, TrackId};
use crate::patch::ParamValue;

pub const MAX_MASTERING_TRUE_PEAK_CEILING_DBTP: f64 = -1.0;

#[derive(Debug, Clone, PartialEq, Error)]
pub enum ArrangementError {
    #[error("proposal id must be non-zero")]
    ZeroProposalId,
    #[error(
        "mastering true_peak_ceiling_dbtp {0} must be finite and <= {MAX_MASTERING_TRUE_PEAK_CEILING_DBTP}"
    )]
    InvalidTruePeakCeilingDbtp(f64),
    #[error("mastering target_lufs {0} must be finite")]
    InvalidTargetLufs(f64),
    #[error("reference_hash must not be empty")]
    EmptyReferenceHash,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ProposalId(NonZeroU64);

impl ProposalId {
    pub fn new(value: u64) -> Result<Self, ArrangementError> {
        NonZeroU64::new(value)
            .map(Self)
            .ok_or(ArrangementError::ZeroProposalId)
    }

    pub const fn from_non_zero(value: NonZeroU64) -> Self {
        Self(value)
    }

    pub const fn get(self) -> u64 {
        self.0.get()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProposalKind {
    Arrangement,
    Mastering,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProposalStatus {
    #[default]
    Draft,
    Previewed,
    Committed,
    RolledBack,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ReferenceSectionEnvelope {
    pub start_bar: u32,
    pub end_bar: u32,
    pub rms_lufs: f64,
    pub crest_db: f64,
    pub band_energies: BandEnergies,
    pub density_score_milli: u16,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReferenceAcousticProfile {
    pub source_hash: String,
    pub sample_rate_hz: u32,
    pub duration_secs: f64,
    pub integrated_lufs: f64,
    pub true_peak_dbtp: f64,
    pub lra_lu: f64,
    pub spectral_profile: SpectralBandProfile,
    pub sections: Vec<ReferenceSectionEnvelope>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub estimated_bpm_milli: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum ArrangementAction {
    SetTrackMute {
        muted: bool,
    },
    AdjustTrackGainDb {
        delta_db: f64,
    },
    SetTrackPan {
        pan: f64,
    },
    SetHighPassCutoffHz {
        cutoff_hz: f64,
    },
    SetLowPassCutoffHz {
        cutoff_hz: f64,
    },
    CarveSpectralBand {
        band: SpectralBandKind,
        gain_delta_db: f64,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ArrangementTrackSuggestion {
    pub track_id: TrackId,
    pub role: AutoMixTrackRole,
    pub actions: Vec<ArrangementAction>,
    pub rationale: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ArrangementProposalDiff {
    pub proposal_id: ProposalId,
    pub base_revision: ProjectRevision,
    pub reference_hash: String,
    pub suggestions: Vec<ArrangementTrackSuggestion>,
    pub commands: Vec<Command>,
    pub expected_band_deltas: BandEnergyDeltas,
    pub safety_findings: Vec<GateFinding>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MasteringParamChange {
    pub param_key: String,
    pub before: ParamValue,
    pub after: ParamValue,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MasteringStageProposal {
    pub stage_name: String,
    pub node_kind: String,
    pub changes: Vec<MasteringParamChange>,
    pub rationale: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MasteringProposalDiff {
    pub proposal_id: ProposalId,
    pub base_revision: ProjectRevision,
    pub reference_hash: String,
    pub stages: Vec<MasteringStageProposal>,
    pub commands: Vec<Command>,
    pub target_lufs: f64,
    pub true_peak_ceiling_dbtp: f64,
    pub safety_findings: Vec<GateFinding>,
}

impl MasteringProposalDiff {
    pub fn validate(&self) -> Result<(), ArrangementError> {
        if self.reference_hash.trim().is_empty() {
            return Err(ArrangementError::EmptyReferenceHash);
        }
        if !self.target_lufs.is_finite() {
            return Err(ArrangementError::InvalidTargetLufs(self.target_lufs));
        }
        if !self.true_peak_ceiling_dbtp.is_finite()
            || self.true_peak_ceiling_dbtp > MAX_MASTERING_TRUE_PEAK_CEILING_DBTP
        {
            return Err(ArrangementError::InvalidTruePeakCeilingDbtp(
                self.true_peak_ceiling_dbtp,
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProposalAbPreviewMetrics {
    pub proposal_id: ProposalId,
    pub baseline: ExportAcousticSummary,
    pub candidate: ExportAcousticSummary,
    pub delta: AcousticDelta,
    pub gate_passed: bool,
    pub findings: Vec<GateFinding>,
}

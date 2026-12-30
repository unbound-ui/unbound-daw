use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::BroadcastLoudnessError;
use super::standards::{LoudnessStandardId, LoudnessTargetProfile, NormalizationMode};

pub const SILENCE_LUFS_FLOOR: f64 = -70.0;
pub const MIN_VALID_LUFS: f64 = -144.0;
pub const MAX_VALID_LUFS: f64 = 12.0;
pub const MIN_VALID_TRUE_PEAK_DBTP: f64 = -144.0;
pub const MAX_VALID_TRUE_PEAK_DBTP: f64 = 24.0;
pub const MIN_VALID_LRA_LU: f64 = 0.0;
pub const MAX_VALID_LRA_LU: f64 = 70.0;
pub const MIN_VALID_PLR_LU: f64 = 0.0;
pub const MAX_VALID_PLR_LU: f64 = 70.0;
pub const BOUNDARY_EPSILON: f64 = 1e-9;

pub(crate) fn normalize_zero(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}

pub(crate) fn round_thousandths(value: f64) -> f64 {
    if !value.is_finite() {
        return 0.0;
    }
    normalize_zero((value * 1000.0).round() / 1000.0)
}

fn sanitize_bounded(value: f64, min: f64, max: f64) -> (f64, bool) {
    if value.is_nan() {
        return (normalize_zero(min), true);
    }
    if value == f64::NEG_INFINITY {
        return (normalize_zero(min), true);
    }
    if value == f64::INFINITY {
        return (normalize_zero(max), true);
    }
    (normalize_zero(value.clamp(min, max)), false)
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct LoudnessMeasurement {
    pub integrated_lufs: f64,
    pub true_peak_dbtp: f64,
    pub lra_lu: f64,
    pub plr_lu: f64,
    #[serde(default)]
    pub momentary_max_lufs: Option<f64>,
    #[serde(default)]
    pub short_term_max_lufs: Option<f64>,
    #[serde(default)]
    pub dialogue_gated_lufs: Option<f64>,
}

impl LoudnessMeasurement {
    pub const fn new(integrated_lufs: f64, true_peak_dbtp: f64, lra_lu: f64, plr_lu: f64) -> Self {
        Self {
            integrated_lufs,
            true_peak_dbtp,
            lra_lu,
            plr_lu,
            momentary_max_lufs: None,
            short_term_max_lufs: None,
            dialogue_gated_lufs: None,
        }
    }

    pub const fn with_dialogue_gated_lufs(mut self, dialogue_gated_lufs: f64) -> Self {
        self.dialogue_gated_lufs = Some(dialogue_gated_lufs);
        self
    }

    pub const fn with_window_peaks(
        mut self,
        momentary_max_lufs: f64,
        short_term_max_lufs: f64,
    ) -> Self {
        self.momentary_max_lufs = Some(momentary_max_lufs);
        self.short_term_max_lufs = Some(short_term_max_lufs);
        self
    }

    pub fn sanitized(&self) -> Self {
        let (integrated_lufs, _) =
            sanitize_bounded(self.integrated_lufs, MIN_VALID_LUFS, MAX_VALID_LUFS);
        let (true_peak_dbtp, _) = sanitize_bounded(
            self.true_peak_dbtp,
            MIN_VALID_TRUE_PEAK_DBTP,
            MAX_VALID_TRUE_PEAK_DBTP,
        );
        let (lra_lu, _) = sanitize_bounded(self.lra_lu, MIN_VALID_LRA_LU, MAX_VALID_LRA_LU);
        let (plr_lu, _) = sanitize_bounded(self.plr_lu, MIN_VALID_PLR_LU, MAX_VALID_PLR_LU);
        let momentary_max_lufs = self
            .momentary_max_lufs
            .map(|v| sanitize_bounded(v, MIN_VALID_LUFS, MAX_VALID_LUFS).0);
        let short_term_max_lufs = self
            .short_term_max_lufs
            .map(|v| sanitize_bounded(v, MIN_VALID_LUFS, MAX_VALID_LUFS).0);
        let dialogue_gated_lufs = self
            .dialogue_gated_lufs
            .map(|v| sanitize_bounded(v, MIN_VALID_LUFS, MAX_VALID_LUFS).0);
        Self {
            integrated_lufs,
            true_peak_dbtp,
            lra_lu,
            plr_lu,
            momentary_max_lufs,
            short_term_max_lufs,
            dialogue_gated_lufs,
        }
    }

    pub fn validate(&self) -> Result<(), BroadcastLoudnessError> {
        if !self.integrated_lufs.is_finite() {
            return Err(BroadcastLoudnessError::NonFiniteValue {
                field: "integrated_lufs",
            });
        }
        if !self.true_peak_dbtp.is_finite() {
            return Err(BroadcastLoudnessError::NonFiniteValue {
                field: "true_peak_dbtp",
            });
        }
        if !self.lra_lu.is_finite() {
            return Err(BroadcastLoudnessError::NonFiniteValue { field: "lra_lu" });
        }
        if !self.plr_lu.is_finite() {
            return Err(BroadcastLoudnessError::NonFiniteValue { field: "plr_lu" });
        }
        if let Some(v) = self.momentary_max_lufs
            && !v.is_finite()
        {
            return Err(BroadcastLoudnessError::NonFiniteValue {
                field: "momentary_max_lufs",
            });
        }
        if let Some(v) = self.short_term_max_lufs
            && !v.is_finite()
        {
            return Err(BroadcastLoudnessError::NonFiniteValue {
                field: "short_term_max_lufs",
            });
        }
        if let Some(v) = self.dialogue_gated_lufs
            && !v.is_finite()
        {
            return Err(BroadcastLoudnessError::NonFiniteValue {
                field: "dialogue_gated_lufs",
            });
        }
        if self.lra_lu < MIN_VALID_LRA_LU {
            return Err(BroadcastLoudnessError::OutOfRange {
                field: "lra_lu",
                detail: format!("must be >= {MIN_VALID_LRA_LU}"),
            });
        }
        if self.plr_lu < MIN_VALID_PLR_LU {
            return Err(BroadcastLoudnessError::OutOfRange {
                field: "plr_lu",
                detail: format!("must be >= {MIN_VALID_PLR_LU}"),
            });
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ComplianceStatus {
    Pass,
    Warning,
    NonCompliant,
}

impl ComplianceStatus {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Pass => "PASS",
            Self::Warning => "WARNING",
            Self::NonCompliant => "NON_COMPLIANT",
        }
    }

    pub const fn escalate(self, other: Self) -> Self {
        match (self, other) {
            (Self::NonCompliant, _) | (_, Self::NonCompliant) => Self::NonCompliant,
            (Self::Warning, _) | (_, Self::Warning) => Self::Warning,
            (Self::Pass, Self::Pass) => Self::Pass,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ComplianceIssue {
    NonFiniteMeasurement,
    SignalBelowAbsoluteGate,
    LoudnessAboveTarget,
    LoudnessBelowTarget,
    TruePeakExceedsCeiling,
    PostNormalizationPeakExceedsCeiling,
    LraBelowRecommended,
    LraAboveRecommended,
    PlrBelowRecommended,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlatformPenaltyEvaluation {
    pub standard: LoudnessStandardId,
    pub effective_lufs: f64,
    pub target_lufs: f64,
    pub loudness_delta_lu: f64,
    pub penalty_db: f64,
    pub recommended_trim_db: f64,
    pub true_peak_dbtp: f64,
    pub max_true_peak_dbtp: f64,
    pub true_peak_headroom_db: f64,
    pub projected_true_peak_dbtp: f64,
    pub lra_lu: f64,
    pub plr_lu: f64,
    pub dynamic_headroom_lu: f64,
    pub status: ComplianceStatus,
    pub issues: BTreeSet<ComplianceIssue>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LoudnessPenaltyMatrix {
    pub measurement: LoudnessMeasurement,
    pub evaluations: BTreeMap<LoudnessStandardId, PlatformPenaltyEvaluation>,
}

impl LoudnessPenaltyMatrix {
    pub fn get(&self, standard: LoudnessStandardId) -> Option<&PlatformPenaltyEvaluation> {
        self.evaluations.get(&standard)
    }

    pub fn pass_count(&self) -> usize {
        self.evaluations
            .values()
            .filter(|eval| eval.status == ComplianceStatus::Pass)
            .count()
    }

    pub fn warning_count(&self) -> usize {
        self.evaluations
            .values()
            .filter(|eval| eval.status == ComplianceStatus::Warning)
            .count()
    }

    pub fn non_compliant_count(&self) -> usize {
        self.evaluations
            .values()
            .filter(|eval| eval.status == ComplianceStatus::NonCompliant)
            .count()
    }

    pub fn most_penalized(&self) -> Option<&PlatformPenaltyEvaluation> {
        let mut selected: Option<&PlatformPenaltyEvaluation> = None;
        for eval in self.evaluations.values() {
            match selected {
                None => selected = Some(eval),
                Some(current) => {
                    if eval.penalty_db < current.penalty_db - BOUNDARY_EPSILON {
                        selected = Some(eval);
                    }
                }
            }
        }
        selected
    }
}

pub struct LoudnessPenaltyEvaluator;

impl LoudnessPenaltyEvaluator {
    pub fn evaluate(
        standard: LoudnessStandardId,
        measurement: &LoudnessMeasurement,
    ) -> PlatformPenaltyEvaluation {
        let profile = standard.profile();
        Self::evaluate_profile(&profile, measurement)
    }

    pub fn evaluate_profile(
        profile: &LoudnessTargetProfile,
        measurement: &LoudnessMeasurement,
    ) -> PlatformPenaltyEvaluation {
        let raw_effective_lufs = if profile.dialogue_gated {
            measurement
                .dialogue_gated_lufs
                .unwrap_or(measurement.integrated_lufs)
        } else {
            measurement.integrated_lufs
        };

        let (effective_lufs, nf_lufs) =
            sanitize_bounded(raw_effective_lufs, MIN_VALID_LUFS, MAX_VALID_LUFS);
        let (true_peak_dbtp, nf_tp) = sanitize_bounded(
            measurement.true_peak_dbtp,
            MIN_VALID_TRUE_PEAK_DBTP,
            MAX_VALID_TRUE_PEAK_DBTP,
        );
        let (lra_lu, nf_lra) =
            sanitize_bounded(measurement.lra_lu, MIN_VALID_LRA_LU, MAX_VALID_LRA_LU);
        let (plr_lu, nf_plr) =
            sanitize_bounded(measurement.plr_lu, MIN_VALID_PLR_LU, MAX_VALID_PLR_LU);
        let nf_extra = measurement
            .momentary_max_lufs
            .is_some_and(|v| !v.is_finite())
            || measurement
                .short_term_max_lufs
                .is_some_and(|v| !v.is_finite())
            || measurement
                .dialogue_gated_lufs
                .is_some_and(|v| !v.is_finite());

        let has_non_finite = nf_lufs || nf_tp || nf_lra || nf_plr || nf_extra;
        let is_silence = effective_lufs <= SILENCE_LUFS_FLOOR + BOUNDARY_EPSILON;

        let mut issues = BTreeSet::new();
        let mut status = ComplianceStatus::Pass;

        if has_non_finite {
            issues.insert(ComplianceIssue::NonFiniteMeasurement);
            status = status.escalate(ComplianceStatus::NonCompliant);
        }

        let loudness_delta_lu = round_thousandths(effective_lufs - profile.target_lufs);
        let recommended_trim_db = if is_silence || has_non_finite {
            0.0
        } else {
            round_thousandths(profile.target_lufs - effective_lufs)
        };
        let penalty_db = if is_silence || has_non_finite {
            0.0
        } else {
            match profile.normalization_mode {
                NormalizationMode::Bidirectional => recommended_trim_db,
                NormalizationMode::AttenuateOnly => round_thousandths(recommended_trim_db.min(0.0)),
            }
        };

        let true_peak_headroom_db = round_thousandths(profile.max_true_peak_dbtp - true_peak_dbtp);
        let projected_true_peak_dbtp = round_thousandths(true_peak_dbtp + penalty_db);
        let dynamic_headroom_lu = round_thousandths(plr_lu - profile.recommended_plr_min_lu);

        if is_silence {
            issues.insert(ComplianceIssue::SignalBelowAbsoluteGate);
            status = status.escalate(ComplianceStatus::NonCompliant);
        } else {
            if loudness_delta_lu > profile.loudness_tolerance_lu + BOUNDARY_EPSILON {
                issues.insert(ComplianceIssue::LoudnessAboveTarget);
                if profile.standard.is_strict_delivery_target() {
                    status = status.escalate(ComplianceStatus::NonCompliant);
                } else {
                    status = status.escalate(ComplianceStatus::Warning);
                }
            } else if loudness_delta_lu < -(profile.loudness_tolerance_lu + BOUNDARY_EPSILON) {
                issues.insert(ComplianceIssue::LoudnessBelowTarget);
                if profile.standard.is_strict_delivery_target() {
                    status = status.escalate(ComplianceStatus::NonCompliant);
                } else {
                    status = status.escalate(ComplianceStatus::Warning);
                }
            }

            if lra_lu < profile.recommended_lra_min_lu - BOUNDARY_EPSILON {
                issues.insert(ComplianceIssue::LraBelowRecommended);
                status = status.escalate(ComplianceStatus::Warning);
            } else if lra_lu > profile.recommended_lra_max_lu + BOUNDARY_EPSILON {
                issues.insert(ComplianceIssue::LraAboveRecommended);
                status = status.escalate(ComplianceStatus::Warning);
            }

            if plr_lu < profile.recommended_plr_min_lu - BOUNDARY_EPSILON {
                issues.insert(ComplianceIssue::PlrBelowRecommended);
                status = status.escalate(ComplianceStatus::Warning);
            }
        }

        if true_peak_dbtp > profile.max_true_peak_dbtp + BOUNDARY_EPSILON {
            issues.insert(ComplianceIssue::TruePeakExceedsCeiling);
            status = status.escalate(ComplianceStatus::NonCompliant);
        } else if projected_true_peak_dbtp > profile.max_true_peak_dbtp + BOUNDARY_EPSILON {
            issues.insert(ComplianceIssue::PostNormalizationPeakExceedsCeiling);
            status = status.escalate(ComplianceStatus::Warning);
        }

        PlatformPenaltyEvaluation {
            standard: profile.standard,
            effective_lufs: round_thousandths(effective_lufs),
            target_lufs: round_thousandths(profile.target_lufs),
            loudness_delta_lu,
            penalty_db,
            recommended_trim_db,
            true_peak_dbtp: round_thousandths(true_peak_dbtp),
            max_true_peak_dbtp: round_thousandths(profile.max_true_peak_dbtp),
            true_peak_headroom_db,
            projected_true_peak_dbtp,
            lra_lu: round_thousandths(lra_lu),
            plr_lu: round_thousandths(plr_lu),
            dynamic_headroom_lu,
            status,
            issues,
        }
    }

    pub fn evaluate_all(measurement: &LoudnessMeasurement) -> LoudnessPenaltyMatrix {
        let mut evaluations = BTreeMap::new();
        for standard in LoudnessStandardId::all() {
            evaluations.insert(*standard, Self::evaluate(*standard, measurement));
        }
        LoudnessPenaltyMatrix {
            measurement: measurement.sanitized(),
            evaluations,
        }
    }
}

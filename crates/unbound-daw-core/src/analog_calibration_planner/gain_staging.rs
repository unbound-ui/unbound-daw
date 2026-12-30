use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::harmonic_sweep::CalibrationTapeFormula;
use super::{canonicalize_f64, round_deterministic, sanitize_clamped, sanitize_finite};

pub const DEFAULT_VU_REFERENCE_DBFS: f64 = -18.0;
pub const MAX_AUTO_COMPENSATION_ERROR_DB: f64 = 0.25;
pub const MIN_TRIM_DB: f64 = -24.0;
pub const MAX_TRIM_DB: f64 = 24.0;
pub const MIN_RMS_DBFS: f64 = -120.0;
pub const MAX_RMS_DBFS: f64 = 6.0;
pub const MIN_PEAK_DBFS: f64 = -120.0;
pub const MAX_PEAK_DBFS: f64 = 12.0;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum VuReferenceLevel {
    Minus20Dbfs,
    #[default]
    Minus18Dbfs,
    Minus14Dbfs,
}

impl VuReferenceLevel {
    pub fn reference_dbfs(self) -> f64 {
        match self {
            Self::Minus20Dbfs => -20.0,
            Self::Minus18Dbfs => -18.0,
            Self::Minus14Dbfs => -14.0,
        }
    }

    pub fn from_dbfs(dbfs: f64) -> Self {
        let clean = sanitize_finite(dbfs, DEFAULT_VU_REFERENCE_DBFS);
        let d20 = (clean - (-20.0)).abs();
        let d18 = (clean - (-18.0)).abs();
        let d14 = (clean - (-14.0)).abs();
        if d20 <= d18 && d20 <= d14 {
            Self::Minus20Dbfs
        } else if d14 < d18 {
            Self::Minus14Dbfs
        } else {
            Self::Minus18Dbfs
        }
    }

    pub fn sanitized(self) -> Self {
        self
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum OverloadRiskTier {
    Optimal,
    WarmDrive,
    HotSaturation,
    ClipWarning,
}

impl OverloadRiskTier {
    pub fn as_discriminant(self) -> u8 {
        match self {
            Self::Optimal => 0,
            Self::WarmDrive => 1,
            Self::HotSaturation => 2,
            Self::ClipWarning => 3,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Optimal => "Optimal",
            Self::WarmDrive => "WarmDrive",
            Self::HotSaturation => "HotSaturation",
            Self::ClipWarning => "ClipWarning",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TrackLevelStats {
    pub track_id: u32,
    pub label: String,
    pub rms_dbfs: f64,
    pub peak_dbfs: f64,
    pub target_vu: f64,
    pub drive_offset_db: f64,
    pub group_bus_id: Option<u8>,
}

impl TrackLevelStats {
    pub fn new_nominal(
        track_id: u32,
        label: impl Into<String>,
        rms_dbfs: f64,
        peak_dbfs: f64,
    ) -> Self {
        Self {
            track_id,
            label: label.into(),
            rms_dbfs,
            peak_dbfs,
            target_vu: 0.0,
            drive_offset_db: 0.0,
            group_bus_id: None,
        }
    }

    pub fn sanitized(&self) -> Self {
        let rms = sanitize_clamped(
            self.rms_dbfs,
            MIN_RMS_DBFS,
            MAX_RMS_DBFS,
            DEFAULT_VU_REFERENCE_DBFS,
        );
        let raw_peak = sanitize_clamped(self.peak_dbfs, MIN_PEAK_DBFS, MAX_PEAK_DBFS, rms + 3.0);
        let peak = if raw_peak < rms { rms } else { raw_peak };
        let target_vu = sanitize_clamped(self.target_vu, -12.0, 9.0, 0.0);
        let drive_offset_db = sanitize_clamped(self.drive_offset_db, -12.0, 12.0, 0.0);
        let group_bus_id = self.group_bus_id.map(|g| g.min(7));
        Self {
            track_id: self.track_id,
            label: self.label.clone(),
            rms_dbfs: rms,
            peak_dbfs: peak,
            target_vu,
            drive_offset_db,
            group_bus_id,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TrackGainStage {
    pub track_id: u32,
    pub label: String,
    pub calibrated_vu: f64,
    pub input_trim_db: f64,
    pub tape_drive_headroom_db: f64,
    pub output_makeup_db: f64,
    pub saturation_compression_db: f64,
    pub post_stage_perceived_db: f64,
    pub perceived_level_error_db: f64,
    pub overload_risk: OverloadRiskTier,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GainStagingSummary {
    pub reference_dbfs: f64,
    pub stages: Vec<TrackGainStage>,
    pub max_perceived_error_db: f64,
    pub risk_counts: BTreeMap<OverloadRiskTier, usize>,
    pub recommended_bus_trim_db: f64,
}

pub fn dbfs_to_vu(dbfs: f64, reference: VuReferenceLevel) -> f64 {
    let clean = sanitize_finite(dbfs, reference.reference_dbfs());
    canonicalize_f64(clean - reference.reference_dbfs())
}

pub fn vu_to_dbfs(vu: f64, reference: VuReferenceLevel) -> f64 {
    let clean = sanitize_finite(vu, 0.0);
    canonicalize_f64(clean + reference.reference_dbfs())
}

fn estimate_tape_saturation_compression_db(
    operating_vu: f64,
    formula: CalibrationTapeFormula,
) -> f64 {
    let knee_vu = formula.saturation_knee_vu();
    let softness = formula.saturation_softness();
    let excess = (operating_vu - (knee_vu - 3.0)).max(0.0);
    if excess <= 0.0 {
        return 0.0;
    }
    let compressed = softness * (1.0 + (excess / 4.0).powi(2)).ln();
    canonicalize_f64(-compressed.clamp(0.0, 6.0))
}

fn classify_overload_risk(
    operating_vu: f64,
    post_trim_peak_dbfs: f64,
    formula: CalibrationTapeFormula,
) -> OverloadRiskTier {
    let knee_vu = formula.saturation_knee_vu();
    if post_trim_peak_dbfs >= -0.5 || operating_vu >= knee_vu + 4.5 {
        OverloadRiskTier::ClipWarning
    } else if post_trim_peak_dbfs >= -3.0 || operating_vu >= knee_vu + 1.5 {
        OverloadRiskTier::HotSaturation
    } else if post_trim_peak_dbfs >= -6.0 || operating_vu > 0.5 {
        OverloadRiskTier::WarmDrive
    } else {
        OverloadRiskTier::Optimal
    }
}

pub fn plan_gain_staging(
    tracks: &[TrackLevelStats],
    reference: VuReferenceLevel,
    formula: CalibrationTapeFormula,
) -> GainStagingSummary {
    let ref_dbfs = reference.reference_dbfs();
    let mut sorted_tracks: Vec<TrackLevelStats> =
        tracks.iter().map(TrackLevelStats::sanitized).collect();
    sorted_tracks.sort_by_key(|t| t.track_id);

    let mut stages = Vec::with_capacity(sorted_tracks.len());
    let mut risk_counts: BTreeMap<OverloadRiskTier, usize> = BTreeMap::new();
    risk_counts.insert(OverloadRiskTier::Optimal, 0);
    risk_counts.insert(OverloadRiskTier::WarmDrive, 0);
    risk_counts.insert(OverloadRiskTier::HotSaturation, 0);
    risk_counts.insert(OverloadRiskTier::ClipWarning, 0);

    let mut max_perceived_error_db = 0.0_f64;
    let mut total_linear_power = 0.0_f64;

    for track in &sorted_tracks {
        let calibrated_vu = dbfs_to_vu(track.rms_dbfs, reference);
        let desired_input_dbfs = ref_dbfs + track.target_vu + track.drive_offset_db;
        let ideal_trim = desired_input_dbfs - track.rms_dbfs;
        let input_trim_db = sanitize_clamped(ideal_trim, MIN_TRIM_DB, MAX_TRIM_DB, 0.0);

        let driven_rms_dbfs = track.rms_dbfs + input_trim_db;
        let operating_vu = driven_rms_dbfs - ref_dbfs;
        let post_trim_peak_dbfs = track.peak_dbfs + input_trim_db;
        let tape_drive_headroom_db = canonicalize_f64(0.0 - post_trim_peak_dbfs);

        let saturation_compression_db =
            estimate_tape_saturation_compression_db(operating_vu, formula);
        let target_perceived_dbfs = track.rms_dbfs;
        let pre_makeup_perceived_dbfs = driven_rms_dbfs + saturation_compression_db;
        let ideal_makeup = target_perceived_dbfs - pre_makeup_perceived_dbfs;
        let output_makeup_db = sanitize_clamped(ideal_makeup, MIN_TRIM_DB, MAX_TRIM_DB, 0.0);

        let post_stage_perceived_db =
            canonicalize_f64(pre_makeup_perceived_dbfs + output_makeup_db);
        let perceived_level_error_db =
            round_deterministic(post_stage_perceived_db - target_perceived_dbfs, 1_000_000.0);

        let overload_risk = classify_overload_risk(operating_vu, post_trim_peak_dbfs, formula);
        if let Some(counter) = risk_counts.get_mut(&overload_risk) {
            *counter += 1;
        }

        if perceived_level_error_db.abs() > max_perceived_error_db {
            max_perceived_error_db = perceived_level_error_db.abs();
        }
        total_linear_power += 10.0_f64.powf(post_stage_perceived_db / 10.0);

        stages.push(TrackGainStage {
            track_id: track.track_id,
            label: track.label.clone(),
            calibrated_vu: round_deterministic(calibrated_vu, 1_000_000.0),
            input_trim_db: round_deterministic(input_trim_db, 1_000_000.0),
            tape_drive_headroom_db: round_deterministic(tape_drive_headroom_db, 1_000_000.0),
            output_makeup_db: round_deterministic(output_makeup_db, 1_000_000.0),
            saturation_compression_db: round_deterministic(saturation_compression_db, 1_000_000.0),
            post_stage_perceived_db: round_deterministic(post_stage_perceived_db, 1_000_000.0),
            perceived_level_error_db,
            overload_risk,
        });
    }

    let recommended_bus_trim_db = if total_linear_power > 1e-12 && stages.len() > 1 {
        let summed_dbfs = 10.0 * total_linear_power.log10();
        let trim = (ref_dbfs - summed_dbfs).clamp(-18.0, 6.0);
        round_deterministic(trim, 1_000_000.0)
    } else {
        0.0
    };

    GainStagingSummary {
        reference_dbfs: ref_dbfs,
        stages,
        max_perceived_error_db: round_deterministic(max_perceived_error_db, 1_000_000.0),
        risk_counts,
        recommended_bus_trim_db,
    }
}

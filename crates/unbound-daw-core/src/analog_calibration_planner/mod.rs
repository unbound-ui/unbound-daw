pub mod crosstalk_matrix;
pub mod gain_staging;
pub mod harmonic_sweep;
pub mod snapshot_diff;

#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};
use thiserror::Error;

pub use crosstalk_matrix::{
    ChannelPolarity, CrosstalkConfig, CrosstalkEdge, CrosstalkMatrix, CrosstalkRelation,
    CrosstalkSummary, DEFAULT_ADJACENT_CROSSTALK_DB, DEFAULT_MAX_ROW_SUM,
    DEFAULT_SECONDARY_ATTENUATION_DB, MAX_ADJACENT_CROSSTALK_DB, MIN_ADJACENT_CROSSTALK_DB,
    MIN_SECONDARY_ATTENUATION_DB, STRICT_ROW_SUM_CEILING, TrackSlotSpec, build_crosstalk_matrix,
    summarize_crosstalk_matrix, validate_crosstalk_matrix,
};
pub use gain_staging::{
    DEFAULT_VU_REFERENCE_DBFS, GainStagingSummary, MAX_AUTO_COMPENSATION_ERROR_DB,
    OverloadRiskTier, TrackGainStage, TrackLevelStats, VuReferenceLevel, dbfs_to_vu,
    plan_gain_staging, vu_to_dbfs,
};
pub use harmonic_sweep::{
    CalibrationConsoleTopology, CalibrationEqStandard, CalibrationTapeFormula,
    CalibrationTapeSpeed, FREQUENCY_GRID_POINTS, FrequencyResponsePoint, HarmonicFeatureSummary,
    HarmonicSpectrum, HarmonicSweepConfig, HarmonicSweepReport, MAX_SWEEP_FREQ_HZ,
    MIN_SWEEP_FREQ_HZ, run_harmonic_sweep, summarize_harmonic_sweep,
};
pub use snapshot_diff::{
    CalibrationSnapshot, CalibrationSnapshotDiff, TrackGainDelta, build_calibration_snapshot,
    diff_snapshots, export_diff_csv, export_diff_json, export_snapshot_csv, export_snapshot_json,
};

#[derive(Debug, Clone, PartialEq, Error)]
pub enum CalibrationError {
    #[error("crosstalk matrix invariant violated: {0}")]
    CrosstalkInvariantViolation(String),
    #[error("serialization failed: {0}")]
    SerializationFailed(String),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CalibrationProfile {
    pub vu_reference: VuReferenceLevel,
    pub crosstalk: CrosstalkConfig,
    pub sweep: HarmonicSweepConfig,
}

impl Default for CalibrationProfile {
    fn default() -> Self {
        Self {
            vu_reference: VuReferenceLevel::Minus18Dbfs,
            crosstalk: CrosstalkConfig::default(),
            sweep: HarmonicSweepConfig::default(),
        }
    }
}

impl CalibrationProfile {
    pub fn sanitized(&self) -> Self {
        let vu_reference = self.vu_reference.sanitized();
        let mut sweep = self.sweep.sanitized();
        sweep.reference_dbfs = vu_reference.reference_dbfs();
        Self {
            vu_reference,
            crosstalk: self.crosstalk.sanitized(),
            sweep,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AnalogCalibrationPlan {
    pub profile: CalibrationProfile,
    pub gain_staging: GainStagingSummary,
    pub crosstalk_matrix: CrosstalkMatrix,
    pub harmonic_sweep: HarmonicSweepReport,
    pub fingerprint_fnv1a_64: u64,
}

#[derive(Debug, Clone, Default)]
pub struct AnalogCalibrationPlanner;

impl AnalogCalibrationPlanner {
    pub fn new() -> Self {
        Self
    }

    pub fn build_plan(
        &self,
        profile: &CalibrationProfile,
        tracks: &[TrackLevelStats],
        slots: &[TrackSlotSpec],
    ) -> AnalogCalibrationPlan {
        let clean_profile = profile.sanitized();
        let gain_staging = plan_gain_staging(
            tracks,
            clean_profile.vu_reference,
            clean_profile.sweep.formula,
        );
        let crosstalk_matrix = build_crosstalk_matrix(slots, &clean_profile.crosstalk);
        let harmonic_sweep = run_harmonic_sweep(&clean_profile.sweep);
        let fingerprint_fnv1a_64 = compute_plan_fingerprint(
            &clean_profile,
            &gain_staging,
            &crosstalk_matrix,
            &harmonic_sweep,
        );
        AnalogCalibrationPlan {
            profile: clean_profile,
            gain_staging,
            crosstalk_matrix,
            harmonic_sweep,
            fingerprint_fnv1a_64,
        }
    }
}

pub fn sanitize_finite(value: f64, fallback: f64) -> f64 {
    if value.is_finite() {
        canonicalize_f64(value)
    } else if fallback.is_finite() {
        canonicalize_f64(fallback)
    } else {
        0.0
    }
}

pub fn sanitize_clamped(value: f64, min: f64, max: f64, fallback: f64) -> f64 {
    let finite = sanitize_finite(value, fallback);
    canonicalize_f64(finite.clamp(min, max))
}

pub fn canonicalize_f64(value: f64) -> f64 {
    if !value.is_finite() || value == 0.0 {
        0.0
    } else {
        value
    }
}

pub fn round_deterministic(value: f64, scale: f64) -> f64 {
    let v = sanitize_finite(value, 0.0);
    canonicalize_f64((v * scale).round() / scale)
}

pub fn db_to_linear(db: f64) -> f64 {
    let clean = sanitize_clamped(db, -160.0, 60.0, -160.0);
    canonicalize_f64(10.0_f64.powf(clean / 20.0))
}

pub fn linear_to_db(linear: f64) -> f64 {
    let clean = sanitize_finite(linear, 0.0).abs();
    if clean <= 1e-8 {
        -160.0
    } else {
        canonicalize_f64(20.0 * clean.log10())
    }
}

const FNV1A_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV1A_PRIME: u64 = 0x100000001b3;

#[derive(Debug, Clone, Copy)]
pub struct Fnv1aHasher {
    state: u64,
}

impl Default for Fnv1aHasher {
    fn default() -> Self {
        Self::new()
    }
}

impl Fnv1aHasher {
    pub fn new() -> Self {
        Self {
            state: FNV1A_OFFSET_BASIS,
        }
    }

    pub fn update_bytes(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.state ^= u64::from(byte);
            self.state = self.state.wrapping_mul(FNV1A_PRIME);
        }
    }

    pub fn update_u8(&mut self, value: u8) {
        self.update_bytes(&[value]);
    }

    pub fn update_u32(&mut self, value: u32) {
        self.update_bytes(&value.to_le_bytes());
    }

    pub fn update_u64(&mut self, value: u64) {
        self.update_bytes(&value.to_le_bytes());
    }

    pub fn update_f64(&mut self, value: f64) {
        let normalized = canonicalize_f64(value);
        self.update_bytes(&normalized.to_bits().to_le_bytes());
    }

    pub fn update_str(&mut self, value: &str) {
        self.update_u64(value.len() as u64);
        self.update_bytes(value.as_bytes());
    }

    pub fn finish(&self) -> u64 {
        self.state
    }
}

pub fn compute_plan_fingerprint(
    profile: &CalibrationProfile,
    gain_staging: &GainStagingSummary,
    crosstalk: &CrosstalkMatrix,
    sweep: &HarmonicSweepReport,
) -> u64 {
    let mut hasher = Fnv1aHasher::new();
    hasher.update_str("analog_calibration_plan_v1");
    hasher.update_f64(profile.vu_reference.reference_dbfs());
    hasher.update_f64(profile.crosstalk.adjacent_crosstalk_db);
    hasher.update_f64(profile.crosstalk.secondary_attenuation_db);
    hasher.update_f64(profile.crosstalk.stereo_pair_bonus_db);
    hasher.update_f64(profile.crosstalk.same_group_bonus_db);
    hasher.update_f64(profile.crosstalk.max_row_sum);
    hasher.update_u8(u8::from(profile.crosstalk.enabled));
    hasher.update_u8(profile.sweep.formula.as_discriminant());
    hasher.update_u8(profile.sweep.speed.as_discriminant());
    hasher.update_u8(profile.sweep.topology.as_discriminant());
    hasher.update_u8(profile.sweep.eq_standard.as_discriminant());
    hasher.update_f64(profile.sweep.drive_db);
    hasher.update_f64(profile.sweep.bias_trim_db);
    hasher.update_f64(profile.sweep.head_gap_um);
    hasher.update_u32(profile.sweep.sample_rate_hz);

    hasher.update_f64(gain_staging.reference_dbfs);
    hasher.update_f64(gain_staging.max_perceived_error_db);
    hasher.update_f64(gain_staging.recommended_bus_trim_db);
    hasher.update_u64(gain_staging.stages.len() as u64);
    for stage in &gain_staging.stages {
        hasher.update_u32(stage.track_id);
        hasher.update_str(&stage.label);
        hasher.update_f64(stage.calibrated_vu);
        hasher.update_f64(stage.input_trim_db);
        hasher.update_f64(stage.tape_drive_headroom_db);
        hasher.update_f64(stage.output_makeup_db);
        hasher.update_f64(stage.post_stage_perceived_db);
        hasher.update_f64(stage.perceived_level_error_db);
        hasher.update_u8(stage.overload_risk.as_discriminant());
    }

    hasher.update_f64(crosstalk.max_row_sum);
    hasher.update_f64(crosstalk.max_edge_db);
    hasher.update_u64(crosstalk.edges.len() as u64);
    for ((from_id, to_id), edge) in &crosstalk.edges {
        hasher.update_u32(*from_id);
        hasher.update_u32(*to_id);
        hasher.update_f64(edge.coupling_linear);
        hasher.update_f64(edge.coupling_db);
    }

    hasher.update_f64(sweep.harmonics.h2_db);
    hasher.update_f64(sweep.harmonics.h3_db);
    hasher.update_f64(sweep.harmonics.h4_db);
    hasher.update_f64(sweep.harmonics.h5_db);
    hasher.update_f64(sweep.harmonics.thd_percent);
    hasher.update_f64(sweep.head_bump_peak_hz);
    hasher.update_f64(sweep.head_bump_peak_db);
    hasher.update_f64(sweep.high_freq_minus_3db_hz);
    for pt in &sweep.frequency_response {
        hasher.update_f64(pt.freq_hz);
        hasher.update_f64(pt.magnitude_db);
    }

    hasher.finish()
}

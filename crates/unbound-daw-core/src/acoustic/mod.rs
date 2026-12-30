mod calibration;
mod policy;
mod summary;
mod types;

pub use calibration::{
    BASELINE_CLIP_RATIO_TOLERANCE, BASELINE_DC_OFFSET_TOLERANCE, BASELINE_LUFS_TOLERANCE,
    BASELINE_RMS_TOLERANCE_DBFS, BASELINE_TRUE_PEAK_TOLERANCE_DBTP, BaselineRelativeTolerance,
    CODE_PREEXISTING_BASELINE_EXCEEDANCE, CalibratedProfileThresholds, GateTier,
    SPARSE_ACTIVE_DUTY_CYCLE_THRESHOLD, SparseRegionContext, TIER0_DEAD_SILENCE_DBFS,
    TIER0_MAX_DC_OFFSET, TIER0_MAX_TRUE_PEAK_DBTP, active_envelope_window_rms_dbfs,
    calibrated_profile_thresholds, evaluate_with_baseline, evaluate_with_baseline_and_context,
    finding_tier, resolve_effective_rms_for_report,
};
pub use policy::AcousticGatePolicy;
pub use summary::{AcousticDelta, BandEnergyDeltas, ExportAcousticSummary, compute_acoustic_delta};
pub use types::{
    AcousticGateProfile, AcousticGateVerdict, AcousticPolicyError, AcousticReport, BandAssertion,
    BandAssertions, BandEnergies, CLEAN_MIX_MAX_LUFS, CLEAN_MIX_MAX_TRUE_PEAK_DBTP,
    CLEAN_MIX_MIN_LUFS, DEFAULT_MAX_DC_OFFSET, DEFAULT_MIN_RMS_DBFS, DetailedAcousticReport,
    EnvelopeProfile, ExtendedAcousticFeatures, GateFinding, GateFindingSeverity, GateVerdictStatus,
    PitchEstimate, SATURATED_MAX_CLIP_RATIO, SATURATED_MAX_LUFS, SATURATED_MAX_TRUE_PEAK_DBTP,
    SATURATED_MIN_LUFS, SILENCE_DBFS, SpectralBandProfile,
};

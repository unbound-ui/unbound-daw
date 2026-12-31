pub mod diagnosis;
pub mod patch;
pub mod reference;
#[cfg(test)]
mod tests;
pub mod types;

pub use diagnosis::{MixDoctorReport, diagnose_mix};
pub use patch::{
    MixFixSuggestion, MixParameterKind, MixParameterTarget, MixPatchOp, ReversibleMixPatch,
};
pub use reference::{
    BandDeviation, ReferenceCurveComparison, ReferenceTargetCurve, compare_to_reference_curve,
    reference_curve_for_profile,
};
pub use types::{
    CommercialGenreProfile, MIX_DOCTOR_BAND_CENTERS_HZ, MIX_DOCTOR_BAND_COUNT,
    MIX_DOCTOR_REPORT_SCHEMA_V1, MaskingCollisionInput, MixDiagnosticCategory, MixDoctorError,
    MixDoctorMetricsInput, MixDoctorSummary, MixIssueFinding, MixSeverity, TrackMixContext,
};

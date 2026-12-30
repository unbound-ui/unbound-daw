pub mod analyzer;
pub mod codec;
pub mod types;

#[cfg(test)]
mod tests;

pub use analyzer::{
    analyze_forensic_enf_authenticity, default_enf_detection_thresholds,
    export_enf_auth_report_csv, match_enf_against_grid_reference, nominal_frequency_hz,
    validate_enf_auth_plan,
};
pub use codec::{compute_enf_plan_checksum, deserialize_enf_auth_plan, serialize_enf_auth_plan};
pub use types::{
    EnfDetectionThresholds, EnfSamplePoint, FORENSIC_ENF_SCHEMA_KEY, FORENSIC_ENF_SCHEMA_VERSION,
    ForensicAuthVerdict, ForensicEnfAuthError, ForensicEnfAuthPlan, ForensicEnfAuthReport,
    GridTimeMatchResult, MAX_ENF_FRAMES, MAX_GRID_REF_FRAMES, PowerGridNominalStandard,
    TamperAnomalyFinding, TamperAnomalyKind,
};

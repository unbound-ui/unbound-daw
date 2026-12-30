pub mod copy;
pub mod engine;
pub mod error;
pub mod model;
pub mod persistence;
pub mod rules;

pub use copy::{UI_COPY_CATALOG, category_label, lookup_copy, severity_label};
pub use engine::evaluate_whitebox_mix_advisor;
pub use error::MixAdvisorError;
pub use model::{
    AcousticFeatureSnapshot, DiagnosticCategory, DiagnosticEvidence, DiagnosticFinding,
    DiagnosticSeverity, MAX_DIAGNOSTIC_FINDINGS, MAX_PROPOSED_PARAMS_PER_FINDING, MixAdvisorReport,
    MixAdvisorRuleThresholds, ProposedParameterDelta, WHITEBOX_MIX_ADVISOR_RULESET_VERSION,
    WHITEBOX_MIX_ADVISOR_SCHEMA_VERSION, WHITEBOX_MIX_ADVISOR_STORAGE_KEY, default_rule_thresholds,
    finite_or_default, sanitize_feature_snapshot,
};
pub use persistence::{decode_advisor_report_json, encode_advisor_report_json};
pub use rules::{
    RULE_DYNAMIC_RANGE, RULE_FREQUENCY_MASKING, RULE_HEADROOM_SAFETY, RULE_LOW_END_MONO,
    RULE_RESONANCE_PEAK, RULE_SIBILANCE_CONTROL, RULE_SPECTRAL_TILT_BRIGHT,
    RULE_SPECTRAL_TILT_DARK,
};

#[cfg(test)]
mod tests;

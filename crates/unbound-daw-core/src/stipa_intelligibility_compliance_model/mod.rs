pub mod codec;
pub mod stipa;
pub mod types;

#[cfg(test)]
mod tests;

pub use codec::{compute_stipa_plan_checksum, deserialize_stipa_plan, serialize_stipa_plan};
pub use stipa::{
    classify_sti_grade, compute_cis_from_sti, evaluate_facility_stipa_compliance,
    evaluate_zone_stipa, export_stipa_certification_csv, minimum_sti_for_standard,
};
pub use types::{
    AnsEnvelopePolicy, ComplianceStandardProfile, IntelligibilityGrade, OctaveBandTiBreakdown,
    STIPA_COMPLIANCE_SCHEMA_KEY, STIPA_COMPLIANCE_SCHEMA_VERSION, STIPA_MODULATION_FREQS_HZ,
    STIPA_MTF_POINT_COUNT, STIPA_OCTAVE_BAND_COUNT, STIPA_OCTAVE_CENTERS_HZ, StipaComplianceError,
    StipaCompliancePlan, StipaFacilityComplianceReport, StipaVoiceProfile, ZoneStipaEvaluation,
    ZoneStipaMeasurement,
};

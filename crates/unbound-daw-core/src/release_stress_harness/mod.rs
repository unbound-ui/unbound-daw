pub mod error;
pub mod evaluator;
pub mod fixture;
pub mod persistence;
pub mod report;
pub mod sla;

#[cfg(test)]
mod tests;

pub use error::ReleaseCertError;
pub use evaluator::evaluate_release_sla;
pub use fixture::{
    MAX_STRESS_TRACK_COUNT, StressAutomationLane, StressAutomationPoint, StressProjectFixture,
    StressTrackRole, StressTrackSpec, StudioActivationRecord,
    generate_deterministic_stress_fixture, generate_deterministic_stress_fixture_with_tracks,
};
pub use persistence::{
    PersistedReleaseCertEnvelope, decode_report_envelope, encode_report_envelope,
    load_report_from_extra_fields, load_report_from_project, remove_report_from_extra_fields,
    save_report_to_extra_fields, save_report_to_project,
};
pub use report::{CertGateVerdict, ReleaseCertReport};
pub use sla::{
    CERT_ACTIVE_STUDIOS_COUNT, CERT_MIN_AUTOMATION_POINTS, CERT_TARGET_TRACK_COUNT,
    DEFAULT_MAX_FRAME_PRIMITIVES, DEFAULT_MAX_NAN_INF_COUNT, DEFAULT_MAX_RECOVERY_RTO_MS,
    DEFAULT_MAX_RSS_MIB, DEFAULT_MAX_RT_CPU_PERCENT, DEFAULT_MAX_RT_OFFLINE_ABS_DIFF,
    DEFAULT_MAX_XRUN_COUNT, DEFAULT_MIN_UI_FPS, RELEASE_CERT_SCHEMA_V1,
    RELEASE_STRESS_CERT_EXT_KEY, ReleaseSlaThresholds, StressScenarioProfile,
    StressTelemetrySample,
};

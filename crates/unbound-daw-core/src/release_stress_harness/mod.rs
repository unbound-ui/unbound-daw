pub mod error;
pub mod evaluator;
pub mod fixture;
pub mod persistence;
pub mod report;
pub mod sla;

#[cfg(test)]
mod tests;

pub const RELEASE_STRESS_CERT_EXT_KEY: &str = "release_stress_cert_v1";
pub const RELEASE_CERT_SCHEMA_V1: u32 = 1;
pub const CERT_TARGET_TRACK_COUNT: usize = 128;
pub const CERT_MIN_AUTOMATION_POINTS: usize = 8192;
pub const CERT_ACTIVE_STUDIO_COUNT: usize = 12;

pub use error::ReleaseCertError;
pub use evaluator::evaluate_release_sla;
pub use fixture::{
    CERT_DEFAULT_SAMPLE_RATE_HZ, CERT_TICKS_PER_BAR, StressAutomationCurveKind,
    StressAutomationLaneSpec, StressAutomationPointSpec, StressProjectFixture,
    StressStudioActivation, StressTrackSpec, generate_deterministic_stress_fixture,
};
pub use persistence::{
    load_release_cert_from_extra_fields, load_release_cert_report, remove_release_cert_report,
    save_release_cert_report, save_release_cert_to_extra_fields,
};
pub use report::{CertGateVerdict, ReleaseCertReport};
pub use sla::{
    ALL_STRESS_SCENARIO_PROFILES, DEFAULT_MAX_FRAME_PRIMITIVES, DEFAULT_MAX_NAN_INF_COUNT,
    DEFAULT_MAX_RECOVERY_RTO_MS, DEFAULT_MAX_RSS_MIB, DEFAULT_MAX_RT_CPU_PERCENT,
    DEFAULT_MAX_RT_OFFLINE_ABS_DIFF, DEFAULT_MAX_XRUN_COUNT, DEFAULT_MIN_UI_FPS,
    ReleaseSlaThresholds, StressScenarioProfile, StressTelemetrySample,
};

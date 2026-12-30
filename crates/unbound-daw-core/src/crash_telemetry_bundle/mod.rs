pub mod breadcrumb;
pub mod bundle;
pub mod error;
pub mod integrity;
pub mod persistence;
pub mod redactor;

#[cfg(test)]
mod tests;

pub const CRASH_TELEMETRY_SCHEMA_KEY: &str = "crash_telemetry_bundle_v1";
pub const CRASH_TELEMETRY_SCHEMA_VERSION: u32 = 1;

pub use breadcrumb::{BreadcrumbEvent, BreadcrumbRing, MAX_BREADCRUMBS};
pub use bundle::{CrashTelemetryBundle, TelemetryConsentState, export_offline_diagnostic_bundle};
pub use error::TelemetryBundleError;
pub use integrity::{crc32c, crc32c_update, fnv1a_64, fnv1a_64_update, verify_bundle_integrity};
pub use persistence::{
    decode_bundle_json, encode_bundle_json, load_crash_telemetry_bundle,
    remove_crash_telemetry_bundle, save_crash_telemetry_bundle,
};
pub use redactor::{RedactionAuditReport, RedactionPolicy, scrub_map, scrub_text};

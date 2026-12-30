pub mod copy;
pub mod diagnostics;
pub mod state;
pub mod types;
pub mod view;

#[cfg(test)]
mod tests;

pub use diagnostics::{
    AudioDiagnosticsSummary, DiagnosticsBundle, DiagnosticsBundleInput, DiagnosticsError,
    DiagnosticsManifest, DiagnosticsPreviewEntry, ENV_WHITELIST, HardwarePrefsSnapshot,
    MAX_DIAGNOSTICS_BUNDLE_BYTES, MAX_RECENT_LOG_LINES, PrivacyRedactor, RecoveryAuditSnapshot,
    RedactionConfig, RedactionReport, build_diagnostics_bundle, build_diagnostics_preview,
    default_bundle_filename, fnv1a_64_hex8,
};
pub use state::{ReleaseHubState, apply_release_hub_action};
pub use types::{
    AudioLatencyPreset, HealthCheckItem, HealthLevel, ReleaseChannel, ReleaseHubAction,
    ReleaseHubEvent, ReleaseHubTab, ReleaseHubViewportMetrics, UpdateStage, UpdateTransitionError,
};
pub use view::{
    build_bundle_budget_bar_commands, build_health_overview_bar_commands, build_release_hub_view,
};

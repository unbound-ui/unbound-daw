pub mod copy;
pub mod layout;
pub mod render;
pub mod state;
pub mod theme_bridge;

#[cfg(test)]
mod tests;

pub use copy::UI_COPY_CATALOG;
pub use layout::{HudHitTarget, HudLayout, hit_test_hud};
pub use render::{
    KEY_LOUDNESS_COMPLIANCE_CANVAS, KEY_LOUDNESS_COMPLIANCE_ROOT,
    build_loudness_compliance_hud_commands, build_loudness_compliance_hud_commands_with_stats,
    build_loudness_compliance_hud_view,
};
pub use state::{
    ComplianceFilter, ComplianceVerdict, HudDensityMode, HudRenderStats, LoudnessComplianceAction,
    LoudnessComplianceHudState, LoudnessPreflightMetrics, PLATFORM_COUNT, PRIMITIVE_BUDGET_CAP,
    PlatformEvaluation, PlatformTargetSpec, StreamingPlatformTarget,
    apply_loudness_compliance_action, evaluate_all_platforms, evaluate_platform,
};
pub use theme_bridge::LoudnessComplianceColors;

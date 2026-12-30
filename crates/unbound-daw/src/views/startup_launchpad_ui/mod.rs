pub mod copy;
pub mod launchpad_cards;
pub mod render;
pub mod state;
pub mod theme_bridge;

#[cfg(test)]
mod tests;

pub use copy::UI_COPY_CATALOG;
pub use launchpad_cards::{LaunchpadHitRegion, LaunchpadHitTarget};
pub use render::{
    KEY_LAUNCHPAD_CANVAS, KEY_LAUNCHPAD_ROOT, LaunchpadLayoutMetrics, LaunchpadRenderStats,
    StartupLaunchpadView, build_startup_launchpad_commands, build_startup_launchpad_view,
    hit_test_launchpad,
};
pub use state::{
    DEMO_WAVEFORM_BAR_COUNT, DemoBootstrapProgressState, DemoBootstrapStage, DemoProjectCardVm,
    DemoTrackPreviewVm, LaunchpadNavSection, MAX_DETAIL_TRACK_PREVIEW_ROWS,
    MAX_VISIBLE_GALLERY_CARDS, OnboardingTrackPreviewVm, RecentProjectCardVm,
    STARTUP_LAUNCHPAD_MAX_PRIMITIVES, StartupLaunchpadAction, StartupLaunchpadCommand,
    StartupLaunchpadState, TemplateBusPreviewVm, TemplateCardVm, TemplateCategoryFilter,
    TemplateTrackPreviewVm,
};
pub use theme_bridge::LaunchpadThemeColors;

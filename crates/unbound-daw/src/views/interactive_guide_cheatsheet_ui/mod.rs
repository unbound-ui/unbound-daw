pub mod cheatsheet_modal;
pub mod copy;
pub mod guide_overlay;
pub mod render;
pub mod state;
pub mod theme_bridge;

#[cfg(test)]
mod tests;

pub use cheatsheet_modal::{
    CATEGORY_TAB_COUNT, CheatsheetModalLayout, compute_cheatsheet_modal_layout,
    hit_test_cheatsheet_modal, render_cheatsheet_modal,
};
pub use copy::{
    UI_COPY_CATALOG, category_label_zh, format_match_count_zh, format_page_indicator_zh,
    format_step_counter_zh, platform_label_zh, track_label_zh,
};
pub use guide_overlay::{
    GuideOverlayLayout, compute_guide_overlay_layout, hit_test_guide_overlay, render_guide_overlay,
};
pub use render::{
    GuideCheatsheetRenderStats, build_interactive_guide_cheatsheet_commands,
    build_interactive_guide_cheatsheet_commands_with_stats, hit_test_interactive_guide_cheatsheet,
};
pub use state::{
    CHEATSHEET_COLUMNS, CHEATSHEET_MAX_VISIBLE_CARDS, CheatsheetTriggerKey,
    GUIDE_CHEATSHEET_MAX_PRIMITIVES, GuideCheatsheetAction, GuideCheatsheetEvent, GuideStepItem,
    GuideStepStatus, GuideTrackKind, InteractiveGuideCheatsheetState, KeyPlatform,
    LAUNCHPAD_BUDGET_REFERENCE_PRIMITIVES, ONBOARD_COMBINED_BUDGET_LIMIT, ShortcutCategory,
    ShortcutEntry, ShortcutMatchResult, WORKSPACE_COMBINED_HARD_CEILING, build_factory_guide_steps,
    build_factory_shortcuts,
};
pub use theme_bridge::GuideCheatsheetColors;

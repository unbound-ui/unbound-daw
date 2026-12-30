pub mod canvas_palette;
pub mod layout_tokens;
pub mod micro_interactions;
pub mod showcase;
pub mod typography;

#[cfg(test)]
mod tests;

pub use canvas_palette::{
    CanvasContrastCheck, CanvasContrastReport, CanvasSemanticPalette, EQ_SEMANTIC_CHANNEL_COUNT,
    MIN_GRID_CONTRAST_RATIO, MIN_TEXT_CONTRAST_RATIO_HIGH_CONTRAST,
    MIN_TEXT_CONTRAST_RATIO_STANDARD,
};
pub use layout_tokens::{
    CONTROL_HEIGHT_COMPACT_PX, CONTROL_HEIGHT_STANDARD_PX, ElevationCard, GRID_BASE_UNIT_PX,
    NARROW_BREAKPOINT_COMPACT_PX, NARROW_BREAKPOINT_STACK_PX, RadiusScale, SpacingScale,
    SurfaceElevation, TOOLBAR_HEIGHT_PX, TOP_CHROME_HEIGHT_PX,
};
pub use micro_interactions::{
    COPY_DEFAULT_GESTURE_HINT, DOUBLE_CLICK_RESET_WINDOW_MS, FineDragAnchor,
    HoverTooltipController, HoverTooltipDesc, PEAK_DECAY_RATE_DB_PER_SEC, PEAK_FLOOR_DB,
    PEAK_HOLD_DURATION_MS, PeakHoldBallistics, SHIFT_FINE_SCALE, TOOLTIP_SHOW_DELAY_MS,
    apply_shift_fine_delta, build_tooltip_overlay,
};
pub use showcase::{
    DESIGN_SYSTEM_UI_COPY_CATALOG, DesignSystemShowcaseState, KEY_DS_BALLISTICS_CANVAS,
    KEY_DS_ELEVATION_CARD, KEY_DS_PALETTE_CANVAS, KEY_DS_SHOWCASE_ROOT, KEY_DS_TOOLTIP_OVERLAY,
    KEY_DS_TYPOGRAPHY_CARD, build_ballistics_preview_commands, build_design_system_showcase,
    build_palette_preview_commands,
};
pub use typography::{
    TypographyRole, format_db_tabular, format_hz_tabular, format_lufs_tabular, tabular_text_style,
    text_style, truncate_with_ellipsis,
};

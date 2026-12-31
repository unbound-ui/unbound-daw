pub mod copy;
pub mod render;
pub mod state;

#[cfg(test)]
mod tests;

pub use copy::{RippleToolbarCopyCatalog, UI_COPY_CATALOG};
pub use render::{
    CURVE_SAMPLE_SEGMENTS, MAX_RIPPLE_TOOLBAR_PRIMITIVES, RippleToolbarThemeColors,
    SLOT_CURVE_PREVIEW, SLOT_FADE_EQUAL_POWER, SLOT_FADE_EXPONENTIAL, SLOT_FADE_LINEAR,
    SLOT_FADE_LOGARITHMIC, SLOT_FADE_SCURVE, SLOT_PROTECT_TOGGLE, SLOT_SCOPE_ALL,
    SLOT_SCOPE_GROUP, SLOT_SCOPE_OFF, SLOT_SCOPE_SINGLE, SLOT_TENSION_SLIDER, SLOT_UNDO_BUTTON,
    build_ripple_toolbar_draw2d, build_ripple_toolbar_layout, fade_label,
    handle_ripple_toolbar_click, resolve_theme_id, sample_fade_curve, scope_label,
};
pub use state::{
    RippleToolbarAction, RippleToolbarRect, RippleToolbarRenderStats, RippleToolbarViewState,
    ToolbarFadeShape, ToolbarScopeMode,
};

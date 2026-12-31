pub mod clean_markers;
pub mod copy;
pub mod model;
pub mod palette;
pub mod render;
pub mod swipe_lanes;

#[cfg(test)]
mod tests;

pub use copy::{
    COPY_AUDITION_BYPASS, COPY_AUDITION_COMP, COPY_AUDITION_GUIDE, COPY_AUDITION_RAW,
    COPY_AUDITION_TAKE, COPY_BREATH_LABEL, COPY_BTN_REDO, COPY_BTN_UNDO, COPY_COMP_TRACK_LABEL,
    COPY_CROSSFADE_TAG, COPY_EMPTY_LANES, COPY_EMPTY_MARKERS, COPY_FOOTER_HINT,
    COPY_PANEL_SUBTITLE, COPY_PANEL_TITLE, COPY_SIBILANCE_LABEL, COPY_SWIPE_LANES_TITLE,
    UI_COPY_CATALOG, audition_mode_label, format_fade_ms, format_gain_db, format_lane_label,
    format_linked_tracks_badge,
};
pub use model::{
    AUDITION_MODE_COUNT, BOUNDARY_HIT_TOLERANCE_PX, Draw2dList, MAX_CLEAN_GAIN_DB,
    MAX_VISIBLE_CLEAN_MARKERS, MAX_VISIBLE_CROSSFADES, MAX_VISIBLE_TAKE_LANES, MIN_CLEAN_GAIN_DB,
    VOCAL_COMPING_MAX_PRIMITIVES, VocalCleanMarkerVm, VocalCompingCanvasInput, VocalCompingLayout,
    VocalCompingRenderStats, VocalCompingUiAction, VocalSwipeRegionVm, VocalTakeLaneVm,
    demo_full_load_input, sanitize_gain_db, sanitize_ratio,
};
pub use palette::VocalCompingPalette;
pub use render::VocalCompingCanvas;

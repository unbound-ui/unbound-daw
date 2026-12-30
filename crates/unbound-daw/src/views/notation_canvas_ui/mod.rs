pub mod canvas_render;
pub mod copy;
pub mod glyph_draw2d;
pub mod interaction;
pub mod state;
pub mod theme_map;
pub mod viewport;

#[cfg(test)]
mod tests;

pub use canvas_render::{NotationCanvasFrame, build_notation_canvas_frame};
pub use glyph_draw2d::RenderLod;
pub use interaction::{
    CanvasLayoutMetrics, HEADER_HEIGHT_PX, begin_pitch_drag, cancel_pitch_drag, commit_pitch_drag,
    handle_pointer_click, hit_test_event, set_playhead_and_follow, update_pitch_drag,
};
pub use state::{
    AccidentalKind, ClefKind, DEFAULT_CLEF_GUTTER_SP, DEFAULT_MEASURE_WIDTH_SP,
    DEFAULT_STAFF_SPACE_PX, DragTransposeSession, MAX_CANVAS_ZOOM, MAX_FRAME_PRIMITIVES,
    MIN_CANVAS_ZOOM, MeasureItem, NotationCanvasScene, NotationCanvasState, NotationEditIntent,
    NotationEventItem, NotationViewMode, NoteDurationKind, diatonic_step_to_midi,
    midi_to_diatonic_step, pc_to_jianpu_and_accidental,
};
pub use theme_map::NotationCanvasPalette;
pub use viewport::{
    PLAYHEAD_ALERT_RIGHT_RATIO, PLAYHEAD_PAGE_TARGET_RATIO, ViewportWindow,
    compute_follow_scroll_x_px,
};

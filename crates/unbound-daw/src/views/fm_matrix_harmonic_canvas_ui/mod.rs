pub mod copy;
pub mod harmonic_canvas;
pub mod lissajous_scope;
pub mod matrix_grid;
pub mod state;
pub mod theme_binding;

#[cfg(test)]
mod tests;

pub use harmonic_canvas::{
    FORMANT_SHIFT_MAX_SEMITONES, FORMANT_SHIFT_MIN_SEMITONES, HarmonicCanvasStats,
};
pub use lissajous_scope::LissajousScopeStats;
pub use matrix_grid::MatrixGridStats;
pub use state::{
    CanvasModMode, FM_CANVAS_HARMONIC_COUNT, FM_CANVAS_LISSAJOUS_POINTS, FM_CANVAS_MAX_PRIMITIVES,
    FM_CANVAS_OPERATOR_COUNT, FmCanvasIntent, FmCanvasLayout, FmCanvasRenderStats,
    FmMatrixHarmonicCanvasHarnessApp, FmMatrixHarmonicCanvasState, KEY_FM_CANVAS_DRAW,
    KEY_FM_CANVAS_ROOT, apply_fm_canvas_intent, build_fm_matrix_harmonic_canvas_view,
    hit_test_fm_canvas, render_fm_matrix_harmonic_canvas,
    render_fm_matrix_harmonic_canvas_with_stats,
};
pub use theme_binding::FmCanvasColors;

pub mod copy;
pub mod heatmap_bar;
pub mod model;
pub mod palette;
pub mod render;
pub mod state;
pub mod waveform_overlay;

#[cfg(test)]
mod tests;

pub use copy::UI_COPY_CATALOG;
pub use model::{
    TransientAnchor, VocalAlignActionEffect, VocalAlignCommitPayload, VocalAlignCompareMode,
    VocalAlignDubStripVm, VocalAlignOverlayInput, VocalAlignStateError, VocalAlignUndoPayload,
    WarpCurvePoint,
};
pub use palette::VocalAlignPalette;
pub use render::{
    KEY_VOCAL_ALIGN_CANVAS, KEY_VOCAL_ALIGN_ROOT, VocalAlignCanvas, VocalAlignHarnessApp,
    build_vocal_align_view, render_vocal_align_canvas, render_vocal_align_with_stats,
};
pub use state::{
    FORMANT_PRESERVE_MAX, FORMANT_PRESERVE_MIN, MAX_OFFSET_MS_MAX, MAX_OFFSET_MS_MIN,
    MIN_VISIBLE_FRAMES, PITCH_TIGHTNESS_MAX, PITCH_TIGHTNESS_MIN, TIME_TIGHTNESS_MAX,
    TIME_TIGHTNESS_MIN, VOCAL_ALIGN_MAX_PRIMITIVES, VocalAlignAction, VocalAlignLayout,
    VocalAlignRenderStats, VocalAlignUiState, apply_vocal_align_action, hit_test_vocal_align,
};

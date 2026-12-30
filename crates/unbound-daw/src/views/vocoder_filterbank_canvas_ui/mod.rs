pub mod band_matrix_canvas;
pub mod copy;
pub mod formant_lpc_canvas;
pub mod render;
pub mod state;
pub mod theme_bridge;

#[cfg(test)]
mod tests;

pub use render::{
    VocoderCanvasHarnessApp, VocoderCanvasLayout, VocoderCanvasRenderStats,
    build_vocoder_canvas_commands, build_vocoder_canvas_commands_with_stats,
    build_vocoder_filterbank_canvas_view, hit_test_vocoder_canvas,
};
pub use state::{
    KEY_VOCODER_CANVAS_DRAW, KEY_VOCODER_CANVAS_ROOT, VOCODER_CANVAS_LPC_BINS,
    VOCODER_CANVAS_MAX_BANDS, VOCODER_FORMANT_SHIFT_MAX_ST, VOCODER_FORMANT_SHIFT_MIN_ST,
    VOCODER_GAIN_MAX_DB, VOCODER_GAIN_MIN_DB, VocoderCanvasAction, VocoderCanvasBandState,
    VocoderCanvasViewState, W4_MAX_PRIMITIVES, apply_vocoder_canvas_action,
};
pub use theme_bridge::VocoderCanvasColors;

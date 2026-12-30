pub mod copy;
pub mod render;
pub mod state;
pub mod theme_bridge;

#[cfg(test)]
mod tests;

pub use copy::UI_COPY_CATALOG;
pub use render::{
    KEY_VOCAL_BLOB_CANVAS, KEY_VOCAL_BLOB_ROOT, VocalPitchBlobCanvasHarnessApp,
    build_vocal_pitch_blob_canvas_view, handle_vocal_pitch_blob_pointer,
    render_vocal_pitch_blob_canvas, render_vocal_pitch_blob_canvas_with_stats,
};
pub use state::{
    BlobCanvasItem, BlobEditTool, HarmonyOverlayBlob, PointerPhase,
    VOCAL_BLOB_CANVAS_MAX_PRIMITIVES, VOCAL_BLOB_CANVAS_VOICE_LAYERS, VocalPitchBlobCanvasAction,
    VocalPitchBlobCanvasLayout, VocalPitchBlobCanvasState, VocalPitchBlobRenderStats,
    apply_vocal_pitch_blob_action, is_pitch_in_scale,
};
pub use theme_bridge::VocalPitchBlobCanvasColors;

pub mod copy;
pub mod render;
pub mod state;
pub mod theme_bridge;

#[cfg(test)]
mod tests;

pub use copy::UI_COPY_CATALOG;
pub use render::{
    KEY_SESSION_CLIP_MATRIX_CANVAS, KEY_SESSION_CLIP_MATRIX_ROOT,
    build_session_clip_matrix_commands, build_session_clip_matrix_commands_with_stats,
    build_session_clip_matrix_view, handle_pointer_event,
};
pub use state::{
    CLIP_MATRIX_COLS, CLIP_MATRIX_ROWS, ClipLaunchModeBadge, ClipPlaybackStatus, ClipSlotState,
    LOGICAL_MAX_SCENES, LOGICAL_MAX_TRACKS, MatrixQuantizeLabel, PointerPhase,
    SESSION_CLIP_MATRIX_MAX_PRIMITIVES, SceneRowState, SessionClipMatrixAction,
    SessionClipMatrixLayout, SessionClipMatrixRenderStats, SessionClipMatrixState,
    TrackHeaderState, apply_matrix_action,
};
pub use theme_bridge::{SessionMatrixColors, TrackSwatchColors};

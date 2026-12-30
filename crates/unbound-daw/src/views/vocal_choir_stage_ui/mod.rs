pub mod copy;
pub mod formant_canvas;
pub mod render;
pub mod stage_canvas;
pub mod state;
pub mod theme_bridge;

#[cfg(test)]
mod tests;

pub use copy::UI_COPY_CATALOG;
pub use render::{
    KEY_VOCAL_CHOIR_STAGE_CANVAS, KEY_VOCAL_CHOIR_STAGE_ROOT, build_vocal_choir_stage_commands,
    build_vocal_choir_stage_commands_with_stats, build_vocal_choir_stage_view,
    handle_pointer_event,
};
pub use state::{
    BreathProtectionStatusVm, ChoirVoiceNodeVm, FORMANT_CURVE_MAX_PRIMITIVES,
    FORMANT_ENVELOPE_BINS, MAX_CHOIR_VOICES, PROTECTION_PANEL_MAX_PRIMITIVES,
    STAGE_DISC_MAX_PRIMITIVES, VOCAL_CHOIR_STAGE_MAX_PRIMITIVES, VocalChoirStageAction,
    VocalChoirStageLayout, VocalChoirStageRenderStats, VocalChoirStageUiState, apply_stage_action,
};
pub use theme_bridge::VocalChoirStageColors;

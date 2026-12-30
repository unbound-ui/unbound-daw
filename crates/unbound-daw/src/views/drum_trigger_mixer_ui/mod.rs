pub mod copy;
pub mod master_phase_bar;
pub mod render;
pub mod slot_mixer_strips;
pub mod state;
pub mod theme_bridge;
pub mod velocity_rr_matrix;

#[cfg(test)]
mod tests;

pub use copy::UI_COPY_CATALOG;
pub use render::{
    DrumTriggerMixerView, KEY_DRUM_TRIGGER_MIXER_CANVAS, KEY_DRUM_TRIGGER_MIXER_ROOT,
    build_drum_trigger_mixer_commands, build_drum_trigger_mixer_view,
};
pub use state::{
    DRUM_TRIGGER_COMBINED_MAX_PRIMITIVES, DRUM_TRIGGER_MIXER_MAX_PRIMITIVES, Draw2dContext,
    Draw2dRect, DrumPieceKind, DrumTriggerMixerAction, DrumTriggerMixerLayoutMetrics,
    DrumTriggerMixerRenderStats, DrumTriggerMixerState, DrumTriggerSlotVm,
    MASTER_BAR_MAX_PRIMITIVES, MAX_MIXER_SLOTS, MAX_RR_COLUMNS_VISIBLE,
    MAX_VELOCITY_LAYERS_VISIBLE, PhaseAlignMode, RoundRobinMode, SLOT_STRIPS_MAX_PRIMITIVES,
    VELOCITY_RR_MATRIX_MAX_PRIMITIVES, VelocityLayerVm, apply_drum_trigger_mixer_action,
};
pub use theme_bridge::DrumTriggerMixerColors;

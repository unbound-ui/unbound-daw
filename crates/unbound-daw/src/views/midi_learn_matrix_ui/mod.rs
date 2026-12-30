pub mod copy;
pub mod render;
pub mod state;
pub mod theme_bridge;

#[cfg(test)]
mod tests;

pub use copy::UI_COPY_CATALOG;
pub use render::{
    KEY_MIDI_LEARN_MATRIX_CANVAS, KEY_MIDI_LEARN_MATRIX_ROOT, build_midi_learn_matrix_commands,
    build_midi_learn_matrix_commands_with_stats, build_midi_learn_matrix_view,
    handle_pointer_event,
};
pub use state::{
    ConflictResolution, MIDI_LEARN_MATRIX_MAX_PRIMITIVES, MappingEntry, MidiLearnMatrixAction,
    MidiLearnMatrixLayout, MidiLearnMatrixRenderStats, MidiLearnMatrixState, MidiLearnPhase,
    OscDirection, OscFilterMode, OscMessageEntry, PointerPhase, ResponseCurveKind, SourceProtocol,
    TakeoverMode, apply_matrix_action, evaluate_response_curve,
};
pub use theme_bridge::MidiLearnMatrixColors;

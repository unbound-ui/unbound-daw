mod copy;
mod render;
mod state;

#[cfg(test)]
mod tests;

pub use copy::UI_COPY_CATALOG;
pub use render::render_midi_groove_chord_view;
pub use state::{
    AUTHORITATIVE_PPQ, COMPILED_MPE_POINTS, ChordTrackSegmentVm, CompiledMpeLanePreview,
    FollowConstraintMode, GrooveChordRenderStats, GrooveChordUiError, GrooveChordViewport,
    GrooveGridDisplayMode, GrooveNoteVm, GroovePresetKind, MAIN_ROLL_MAX_DRAW_COMMANDS,
    MIDI_GROOVE_CHORD_MAX_DRAW_COMMANDS, MPE_LANES_MAX_DRAW_COMMANDS, MidiGrooveChordViewState,
    MpeCurveMode, MpeLaneKind, QuantizeGridKind, deterministic_splitmix64, groove_offset_for_step,
    lookup_active_segment, normalize_legacy_tick, pitch_class_allowed,
};

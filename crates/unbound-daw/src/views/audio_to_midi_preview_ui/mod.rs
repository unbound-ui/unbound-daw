pub mod copy;
pub mod midi_preview_panel;
pub mod preview_state;
pub mod transient_overlay;
pub mod workbench;

#[cfg(test)]
mod tests;

pub use crate::views::audio_to_midi_preview_ui::copy::UI_COPY_CATALOG;
pub use crate::views::audio_to_midi_preview_ui::midi_preview_panel::{
    build_midi_preview_panel, count_preview_overlay_primitives,
};
pub use crate::views::audio_to_midi_preview_ui::preview_state::{
    AnalysisStatus, AudioToMidiPreviewAction, AudioToMidiPreviewState, AudioToMidiViewportMetrics,
    ChordHarmonicRole, ConversionMode, DetectedTransientDto, DrumHitKind, MAX_CHORD_SEGMENTS,
    MAX_POLYPHONY_CEIL, MAX_POLYPHONY_FLOOR, MAX_PREVIEW_NOTES, MAX_WAVEFORM_COLUMNS,
    MIN_NOTE_DURATION_TICKS_CEIL, MIN_NOTE_DURATION_TICKS_FLOOR, PREVIEW_OVERLAY_MAX_PRIMITIVES,
    PreviewColorRoles, PreviewMidiNoteDto, PreviewParamState, QuantizeGridOption,
    RecognizedChordSegmentDto, WORKBENCH_CHORD_PAD_COUNT, WORKBENCH_TOTAL_MAX_PRIMITIVES,
    WaveformEnvelopeColumn, WorkbenchChordPadSummary, WorkbenchPadPlayBadge, theme_id_from_kind,
};
pub use crate::views::audio_to_midi_preview_ui::transient_overlay::{
    PreviewCanvasRegions, build_transient_and_note_overlay_commands,
    compute_preview_canvas_regions, hit_test_chord_segment, hit_test_preview_note,
};
pub use crate::views::audio_to_midi_preview_ui::workbench::{
    AudioToMidiWorkbenchHarnessApp, build_audio_to_midi_workbench_view,
    build_harmony_dock_canvas_commands, count_workbench_total_primitives,
};

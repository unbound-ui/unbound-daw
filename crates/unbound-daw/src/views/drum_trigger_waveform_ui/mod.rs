pub mod bleed_phase_meters;
pub mod copy;
pub mod render;
pub mod state;
pub mod theme_bridge;
pub mod threshold_overlay;
pub mod waveform_canvas;

#[cfg(test)]
mod tests;

pub use copy::UI_COPY_CATALOG;
pub use render::{
    KEY_DRUM_TRIGGER_WAVEFORM_CANVAS, KEY_DRUM_TRIGGER_WAVEFORM_ROOT,
    build_drum_trigger_waveform_commands, build_drum_trigger_waveform_commands_with_stats,
    build_drum_trigger_waveform_view, handle_pointer_event,
};
pub use state::{
    BLEED_PHASE_METERS_MAX_PRIMITIVES, BleedBandMeterVm, BleedSpectrumTelemetryVm,
    DRUM_TRIGGER_WAVEFORM_MAX_PRIMITIVES, DragTarget, DrumPieceLabelKind, DrumTriggerHitMarkerVm,
    DrumTriggerWaveformAction, DrumTriggerWaveformLayout, DrumTriggerWaveformRenderStats,
    DrumTriggerWaveformUiState, MAX_VISIBLE_GHOST_MARKERS, MAX_VISIBLE_TRIGGER_MARKERS,
    MAX_WAVEFORM_BUCKETS, PhaseAlignModeVm, PhaseCorrelationTelemetryVm, PhaseLockStateVm,
    PointerPhase, SuppressedBleedMarkerVm, THRESHOLD_OVERLAY_MAX_PRIMITIVES,
    WAVEFORM_CANVAS_MAX_PRIMITIVES, WaveformBucketVm, apply_waveform_action,
};
pub use theme_bridge::DrumTriggerWaveformColors;

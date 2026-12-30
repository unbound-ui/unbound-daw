pub mod copy;
pub mod layout;
pub mod render;
pub mod state;
pub mod theme_bridge;

#[cfg(test)]
mod tests;

pub use copy::UI_COPY_CATALOG;
pub use layout::{DrumPadSlicerLayout, rect_contains};
pub use render::{
    KEY_DRUM_PAD_SLICER_CANVAS, KEY_DRUM_PAD_SLICER_ROOT, build_drum_pad_slicer_commands,
    build_drum_pad_slicer_commands_with_stats, build_drum_pad_slicer_view,
    handle_pad_slicer_pointer_event,
};
pub use state::{
    BANK_COUNT, CHROME_MAX_PRIMITIVES, DRUM_PAD_SLICER_MAX_PRIMITIVES, DrumPadBankId,
    DrumPadSlicerAction, DrumPadSlicerDragTarget, DrumPadSlicerPointerPhase,
    DrumPadSlicerRenderStats, DrumPadSlicerState, DrumPadTileVm, DrumSliceMarkerVm,
    DrumWaveformBucketVm, MAX_SLICE_MARKERS, MAX_WAVEFORM_BUCKETS, PADS_MAX_PRIMITIVES,
    PADS_PER_BANK, PARAMS_MAX_PRIMITIVES, RoundRobinModeVm, SLICER_MAX_PRIMITIVES, TOTAL_PAD_COUNT,
    apply_pad_slicer_action,
};
pub use theme_bridge::{DrumPadSlicerColors, wcag_contrast_ratio};

pub mod automation_decimator;
pub mod piano_roll_lod;
pub mod spatial;
pub mod timeline_lod;
pub mod waterfall_lod;

#[cfg(test)]
mod tests;

pub use automation_decimator::{
    AutomationDecimationConfig, AutomationDecimationResult, AutomationDecimator,
    AutomationPointInput,
};
pub use piano_roll_lod::{
    PIANO_ROLL_DEFAULT_PRIMITIVE_BUDGET, PIANO_ROLL_VELOCITY_LANE_RATIO, PianoRollLodCluster,
    PianoRollLodColumn, PianoRollLodMetrics, PianoRollLodOutput, PianoRollNoteInput,
    PianoRollProtectedOverlays,
};
pub use spatial::{
    DEFAULT_RENDER_FRAME_SOFT_BUDGET, MIN_VALID_PIXELS_PER_TICK, RENDER_FRAME_ALERT_THRESHOLD,
    SpatialSpan, SpatialTickIndex, ViewportBounds,
};
pub use timeline_lod::{
    GridStepPlan, MidiClipDensityCluster, TIMELINE_DEFAULT_PRIMITIVE_BUDGET,
    TIMELINE_RULER_BAND_PX, TimelineClipInput, TimelineClipKind, TimelineClipNoteSummary,
    TimelineLodMetrics, TimelineLodOutput, TimelineLodPlan, TimelineLodTier,
    TimelineProtectedOverlays, TimelineTrackInput, WaveformLodBar, aggregate_midi_clip_density,
    compute_adaptive_grid_step, merge_waveform_peaks_lod,
};
pub use waterfall_lod::{
    WATERFALL_DEFAULT_PRIMITIVE_BUDGET, WaterfallBandCell, WaterfallBandLod, WaterfallHoverReadout,
    WaterfallLodConfig, WaterfallLodMetrics, WaterfallLodOutput,
};

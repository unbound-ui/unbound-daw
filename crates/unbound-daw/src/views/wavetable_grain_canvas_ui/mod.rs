pub mod copy;
pub mod render;
pub mod state;
pub mod theme_bridge;

#[cfg(test)]
mod tests;

pub use copy::UI_COPY_CATALOG;
pub use render::{
    KEY_WAVETABLE_GRAIN_CANVAS, KEY_WAVETABLE_GRAIN_ROOT, WavetableGrainCanvasHarnessApp,
    build_wavetable_grain_canvas_commands, build_wavetable_grain_canvas_commands_with_stats,
    build_wavetable_grain_canvas_view, handle_wavetable_grain_pointer,
};
pub use state::{
    CanvasDragTarget, CanvasViewMode, FORMANT_SHIFT_MAX_ST, FORMANT_SHIFT_MIN_ST,
    GrainPlayheadTelemetry, GrainWindowKindMirror, MAX_ACTIVE_GRAINS, PointerPhase,
    SPECTRUM_BAND_COUNT, TERRAIN_SEGMENTS_PER_SLICE, TERRAIN_SLICE_COUNT,
    WAVETABLE_GRAIN_CANVAS_MAX_PRIMITIVES, WAVETABLE_TOTAL_FRAMES, WavetableGrainCanvasAction,
    WavetableGrainCanvasLayout, WavetableGrainCanvasState, WavetableGrainRenderStats,
    apply_canvas_action,
};
pub use theme_bridge::WavetableGrainCanvasColors;

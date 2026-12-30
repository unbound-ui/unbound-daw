pub mod copy;
pub mod header_and_meters;
pub mod render;
pub mod state;
pub mod theme_bridge;
pub mod waterfall_renderer;
pub mod waveform_envelope_renderer;

#[cfg(test)]
mod tests;

pub use copy::UI_COPY_CATALOG;
pub use render::{
    IrEnvelopeWaterfallView, KEY_IR_WATERFALL_CANVAS, KEY_IR_WATERFALL_ROOT,
    build_ir_envelope_waterfall_view,
};
pub use state::{
    DEFAULT_IR_TIMELINE_MS, Draw2dContext, Draw2dRect, IR_ENVELOPE_WATERFALL_MAX_PRIMITIVES,
    IrCanvasDemoBundle, IrCanvasEvent, IrCanvasLayoutMetrics, IrCanvasRenderStats,
    IrCanvasViewMode, IrEnvelopeWaterfallViewState, MAX_ENVELOPE_NODES,
    MAX_HEADER_AND_METERS_PRIMITIVES, MAX_WATERFALL_PRIMITIVES, MAX_WAVEFORM_ENVELOPE_PRIMITIVES,
    ReverbTelemetrySnapshot, apply_canvas_event, extract_ir_preview_peaks,
};
pub use theme_bridge::{IrCanvasColors, blend_rgba8};

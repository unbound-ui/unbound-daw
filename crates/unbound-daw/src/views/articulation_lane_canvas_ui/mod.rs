pub mod copy;
pub mod render;
pub mod state;
pub mod theme;

#[cfg(test)]
mod tests;

pub use render::{
    ArticulationLaneCanvasView, KEY_ARTICULATION_LANE_CANVAS, KEY_ARTICULATION_LANE_ROOT,
    build_articulation_lane_canvas_view,
};
pub use state::{
    ARTICULATION_LANE_MAX_PRIMITIVES, ArticulationKind, ArticulationLaneCanvasState,
    ArticulationLaneEvent, ArticulationLaneLayoutMetrics, ArticulationLaneMode,
    ArticulationLaneRenderStats, ArticulationSpanVm, DEFAULT_BEATS_PER_BAR, DEFAULT_TICKS_PER_BAR,
    DEFAULT_TICKS_PER_BEAT, DragTarget, Draw2dContext, Draw2dRect, DynamicCurveLayer,
    DynamicCurvePointVm, MAX_DYNAMIC_CURVE_PRIMITIVES, MAX_MUTUAL_EXCLUSION_GROUPS,
    MAX_SWIMLANES_PRIMITIVES, MAX_TOOLBAR_PRIMITIVES, SwimlaneGroupVm,
    apply_articulation_lane_event, sample_dynamic_points,
};
pub use theme::ArticulationLaneColors;

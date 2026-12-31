pub mod copy;
pub mod geometry;
pub mod render;
pub mod state;
pub mod theme_bridge;

#[cfg(test)]
mod tests;

pub use geometry::{
    DrumStepSequencerGeometry, EuclideanPanelGeometry, MatrixGeometry, SubLaneGeometry,
    ToolbarGeometry, compute_drum_step_sequencer_geometry, hit_test_drum_step_sequencer,
};
pub use render::render_drum_step_sequencer;
pub use state::{
    Draw2dCommandList, Draw2dRect, DrumStepSequencerAction, DrumStepSequencerHitTarget,
    DrumStepSequencerLayoutMetrics, DrumStepSequencerViewState, EuclideanParamKind,
    EuclideanVisualMode, HitRegion, MAX_MICRO_TIMING_MS, MAX_PRIMITIVES_PER_FRAME, MAX_STEP_COUNT,
    MAX_SWING_BP, MAX_VISIBLE_ROWS, MIN_MICRO_TIMING_MS, MIN_SWING_BP, STEPS_PER_PAGE,
    StepCellViewModel, StepLaneRowViewModel, StepSubLaneMode, compute_euclidean_pattern,
    map_sub_lane_pointer_y_to_value, map_swing_pointer_x_to_bp, normalize_step_count,
};
pub use theme_bridge::{DrumStepSequencerTheme, blend_rgba8};

pub mod copy;
pub mod eq_gr_viewport;
pub mod layered_knob;
pub mod state;
pub mod strip_panel;
pub mod theme_bridge;

#[cfg(test)]
mod tests;

use unbound_app::prelude::{
    AppContext, AppEvent, Application, DirtyFlags, EventOutcome, ViewBuilder,
};

pub use crate::views::console_strip_ui::copy::UI_COPY_CATALOG;
pub use crate::views::console_strip_ui::eq_gr_viewport::{
    EQ_CURVE_SAMPLE_POINTS, EQ_GAIN_RANGE_DB, EQ_MAX_FREQ_HZ, EQ_MIN_FREQ_HZ, EqGrViewportRegions,
    build_eq_gr_viewport_commands, compute_eq_gr_regions, effective_band_q,
    evaluate_band_magnitude_db, evaluate_comp_transfer_db, evaluate_composite_eq_db,
    evaluate_hpf_magnitude_db, evaluate_lpf_magnitude_db, freq_to_x, gain_to_y, hit_test_eq_handle,
    sample_composite_curve_db, x_to_freq, y_to_gain,
};
pub use crate::views::console_strip_ui::layered_knob::{
    FINE_DRAG_MULTIPLIER, KnobHitZone, LayeredKnobKind, LayeredKnobSpec, WHEEL_COARSE_STEP,
    apply_vertical_drag, apply_wheel_step, draw_layered_knob, hit_test_layered_knob,
    snap_stepped_detent,
};
pub use crate::views::console_strip_ui::state::{
    CONSOLE_STRIP_MAX_FRAME_PRIMITIVES, CalibrationRef, CompareSlot, ConsoleCompMode,
    ConsoleEqTopology, ConsoleKnobId, ConsoleSignalOrder, ConsoleStripAction, ConsoleStripSnapshot,
    ConsoleStripTelemetry, ConsoleStripViewState, ConsoleStripViewportMetrics, ConsoleTopologyKind,
    DynamicsState, EqBandIndex, EqBandShape, EqBandState, FetRatioStep, GR_HISTORY_LEN,
    InlineNumericEditState, PreampFilterState, UndoTransactionRecord, console_strip_key,
    indexed_console_key,
};
pub use crate::views::console_strip_ui::strip_panel::{
    build_console_strip_canvas_commands, build_console_strip_panel, build_strip_knob_specs,
};
pub use crate::views::console_strip_ui::theme_bridge::{ConsoleStripPalette, lerp_rgba8};

#[must_use]
pub fn count_full_frame_primitives(
    state: &ConsoleStripViewState,
    metrics: ConsoleStripViewportMetrics,
) -> usize {
    let eq_gr_cmds =
        build_eq_gr_viewport_commands(state, metrics.eq_gr_canvas_size, metrics.compact);
    let strip_cmds =
        build_console_strip_canvas_commands(state, metrics.strip_canvas_size, metrics.compact);
    eq_gr_cmds.len() + strip_cmds.len()
}

pub fn build_console_strip_view(
    state: &ConsoleStripViewState,
    metrics: ConsoleStripViewportMetrics,
    view: &mut ViewBuilder<'_>,
) {
    build_console_strip_panel(state, metrics, view);
}

pub struct ConsoleStripHarnessApp {
    pub initial_state: ConsoleStripViewState,
    pub metrics: ConsoleStripViewportMetrics,
}

impl ConsoleStripHarnessApp {
    #[must_use]
    pub fn new(state: ConsoleStripViewState, width: f32, height: f32, scale_factor: f32) -> Self {
        Self {
            initial_state: state,
            metrics: ConsoleStripViewportMetrics::from_viewport(width, height, scale_factor),
        }
    }
}

impl Application for ConsoleStripHarnessApp {
    type State = ConsoleStripViewState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.initial_state.clone()
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if let Some(action) = event.action::<ConsoleStripAction>(ctx) {
            let _ = state.apply_action(action);
            return EventOutcome::new(DirtyFlags::ALL);
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, builder: &mut ViewBuilder<'_>) {
        build_console_strip_view(state, self.metrics, builder);
    }
}

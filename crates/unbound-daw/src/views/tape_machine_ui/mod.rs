pub mod controls_panel;
pub mod copy;
pub mod reel_transport;
pub mod state;
pub mod theme_bridge;
pub mod vu_meter;

#[cfg(test)]
mod tests;

use unbound_app::Edges;
use unbound_app::prelude::{
    AppContext, AppEvent, Application, Dim, DirtyFlags, EventOutcome, RawNodeDesc, Role,
    ViewBuilder,
};
use unbound_ui::theme::Token;

pub use crate::views::tape_machine_ui::controls_panel::{
    TapeKnobLayout, build_controls_knob_canvas_commands, build_controls_panel, build_top_toolbar,
    compute_knob_layouts, hit_test_knob,
};
pub use crate::views::tape_machine_ui::copy::UI_COPY_CATALOG;
pub use crate::views::tape_machine_ui::reel_transport::{
    BASE_REEL_OMEGA_15_IPS, ReelTransportPhysics, build_reel_transport_canvas_commands,
    build_reel_transport_panel,
};
pub use crate::views::tape_machine_ui::state::{
    KEY_TAPE_ROOT, KEY_TAPE_UPPER_ROW, TAPE_FACTORY_PRESETS, TAPE_FINE_TUNE_MULTIPLIER,
    TAPE_MACHINE_MAX_FRAME_PRIMITIVES, TAPE_PRESET_COUNT, TapeAbSlot, TapeCalibrationLevel,
    TapeEqStandard, TapeFactoryPreset, TapeFormulaKind, TapeKnobKind, TapeMachineAction,
    TapeMachineUiState, TapeMachineViewportMetrics, TapeMeterTelemetry, TapeParamSnapshot,
    TapeSpeedIps, TapeTransportMode, VuMonitorSource, indexed_tape_key, tape_ui_key,
};
pub use crate::views::tape_machine_ui::theme_bridge::{
    TapeThemeBridge, TapeThemeContrastAudit, audit_tape_theme_contrast, lerp_rgba8,
};
pub use crate::views::tape_machine_ui::vu_meter::{
    VU_DAMPING_RATIO, VU_MAX_DB, VU_MIN_DB, VU_NATURAL_FREQ_RAD, VU_SCALE_MARKS,
    VuNeedleBallistics, build_vu_meter_canvas_commands, build_vu_meter_panel, normalized_to_vu_db,
    vu_db_to_normalized,
};

#[must_use]
pub fn count_full_frame_primitives(
    state: &TapeMachineUiState,
    metrics: TapeMachineViewportMetrics,
) -> usize {
    let reel_cmds =
        build_reel_transport_canvas_commands(state, metrics.reel_canvas_size, metrics.compact);
    let vu_cmds = build_vu_meter_canvas_commands(state, metrics.vu_canvas_size, metrics.compact);
    let knob_cmds =
        build_controls_knob_canvas_commands(state, metrics.controls_canvas_size, metrics.compact);
    reel_cmds.len() + vu_cmds.len() + knob_cmds.len()
}

pub fn build_tape_machine_ui_view(
    state: &TapeMachineUiState,
    metrics: TapeMachineViewportMetrics,
    view: &mut ViewBuilder<'_>,
) {
    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(metrics.viewport_width))
        .height(Dim::px(metrics.viewport_height))
        .fill(Token::SURFACE.raw())
        .padding(Edges::ltrb(12.0, 8.0, 12.0, 8.0))
        .gap(8.0);

    view.container(KEY_TAPE_ROOT, root_desc, |root| {
        build_top_toolbar(state, metrics, root);

        let upper_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(10.0);
        root.container(KEY_TAPE_UPPER_ROW, upper_desc, |row| {
            build_reel_transport_panel(state, metrics, row);
            build_vu_meter_panel(state, metrics, row);
        });

        build_controls_panel(state, metrics, root);

        root.declare_semantic(
            KEY_TAPE_ROOT,
            Role::Group,
            crate::views::tape_machine_ui::copy::COPY_ACC_ROOT,
        );
    });
}

pub struct TapeMachineUiHarnessApp {
    pub initial_state: TapeMachineUiState,
    pub metrics: TapeMachineViewportMetrics,
}

impl TapeMachineUiHarnessApp {
    #[must_use]
    pub fn new(state: TapeMachineUiState, width: f32, height: f32, scale_factor: f32) -> Self {
        Self {
            initial_state: state,
            metrics: TapeMachineViewportMetrics::from_viewport(width, height, scale_factor),
        }
    }
}

impl Application for TapeMachineUiHarnessApp {
    type State = TapeMachineUiState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.initial_state.clone()
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if let Some(action) = event.action::<TapeMachineAction>(ctx) {
            let _ = state.apply_action(action);
            return EventOutcome::new(DirtyFlags::ALL);
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, builder: &mut ViewBuilder<'_>) {
        build_tape_machine_ui_view(state, self.metrics, builder);
    }
}

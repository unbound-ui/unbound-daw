pub mod amp_head_view;
pub mod dual_mic_canvas;
pub mod pedalboard_canvas;
pub mod state;

#[cfg(test)]
mod tests;

use unbound_app::Edges;
use unbound_app::prelude::{
    AppContext, AppEvent, Application, BadgeDesc, Dim, DirtyFlags, EventOutcome, RawNodeDesc, Role,
    TextStyle, ViewBuilder,
};
use unbound_ui::theme::Token;

pub use crate::views::amp_pedalboard_studio::amp_head_view::{
    build_amp_head_canvas_commands, build_amp_head_panel,
};
pub use crate::views::amp_pedalboard_studio::dual_mic_canvas::{
    DualMicCanvasRegions, build_dual_mic_canvas_commands, build_dual_mic_panel,
    compute_dual_mic_regions,
};
pub use crate::views::amp_pedalboard_studio::pedalboard_canvas::{
    PedalCardLayout, build_pedalboard_canvas_commands, build_pedalboard_panel,
    compute_drop_insert_index, compute_pedal_card_layouts, hit_test_pedal_slot,
};
pub use crate::views::amp_pedalboard_studio::state::{
    AMP_STUDIO_MAX_FRAME_PRIMITIVES, AmpKnobKind, AmpPedalboardStudioState, AmpStudioAction,
    AmpStudioViewportMetrics, AmpTopologyKind, COPY_ACC_STUDIO_ROOT, COPY_STUDIO_SUBTITLE,
    COPY_STUDIO_TITLE, CabinetModelKind, FREQ_RESPONSE_POINTS, KEY_AMP_STUDIO_ROOT,
    KEY_AMP_TOP_BAR, KEY_AMP_UPPER_ROW, MAX_PEDAL_SLOTS, MIC_ANGLE_MAX_DEG, MIC_ANGLE_MIN_DEG,
    MIC_DELAY_MAX_MS, MIC_DELAY_MIN_MS, MIC_DISTANCE_MAX_CM, MIC_DISTANCE_MIN_CM, MicChannel,
    MicModelKind, MicPlacementState, OversamplingMode, PedalDragState, PedalKind, PedalSlotState,
    PedalZone, UI_COPY_CATALOG, amp_studio_key, canvas_point_to_mic_placement,
    mic_placement_to_canvas_point, palette_for_theme,
};

pub fn count_full_frame_primitives(
    state: &AmpPedalboardStudioState,
    metrics: AmpStudioViewportMetrics,
) -> usize {
    let amp_cmds =
        build_amp_head_canvas_commands(state, metrics.amp_head_canvas_size, metrics.compact);
    let mic_cmds =
        build_dual_mic_canvas_commands(state, metrics.dual_mic_canvas_size, metrics.compact);
    let pedal_cmds =
        build_pedalboard_canvas_commands(state, metrics.pedalboard_canvas_size, metrics.compact);
    amp_cmds.len() + mic_cmds.len() + pedal_cmds.len()
}

pub fn build_amp_pedalboard_studio_view(
    state: &AmpPedalboardStudioState,
    metrics: AmpStudioViewportMetrics,
    view: &mut ViewBuilder<'_>,
) {
    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(metrics.viewport_width))
        .height(Dim::px(metrics.viewport_height))
        .fill(Token::SURFACE.raw())
        .padding(Edges::ltrb(12.0, 8.0, 12.0, 8.0))
        .gap(8.0);

    view.container(KEY_AMP_STUDIO_ROOT, root_desc, |root| {
        let top_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .fill(Token::SURFACE_RAISED.raw())
            .padding(Edges::ltrb(10.0, 6.0, 10.0, 6.0))
            .gap(10.0);
        root.container(KEY_AMP_TOP_BAR, top_desc, |bar| {
            bar.text(
                amp_studio_key("daw_amp_studio_title"),
                COPY_STUDIO_TITLE,
                TextStyle::sized(if metrics.compact { 14.0 } else { 16.0 }),
            );
            bar.badge(
                amp_studio_key("daw_amp_studio_subtitle"),
                BadgeDesc::label(COPY_STUDIO_SUBTITLE),
            );
            bar.badge(
                amp_studio_key("daw_amp_studio_status"),
                BadgeDesc::label(state.status_notice.clone()),
            );
        });

        let upper_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(10.0);
        root.container(KEY_AMP_UPPER_ROW, upper_desc, |row| {
            build_amp_head_panel(state, metrics, row);
            build_dual_mic_panel(state, metrics, row);
        });

        build_pedalboard_panel(state, metrics, root);

        root.declare_semantic(KEY_AMP_STUDIO_ROOT, Role::Group, COPY_ACC_STUDIO_ROOT);
    });
}

pub struct AmpPedalboardStudioHarnessApp {
    pub initial_state: AmpPedalboardStudioState,
    pub metrics: AmpStudioViewportMetrics,
}

impl AmpPedalboardStudioHarnessApp {
    pub fn new(
        state: AmpPedalboardStudioState,
        width: f32,
        height: f32,
        scale_factor: f32,
    ) -> Self {
        Self {
            initial_state: state,
            metrics: AmpStudioViewportMetrics::from_viewport(width, height, scale_factor),
        }
    }
}

impl Application for AmpPedalboardStudioHarnessApp {
    type State = AmpPedalboardStudioState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.initial_state.clone()
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if let Some(action) = event.action::<AmpStudioAction>(ctx) {
            let _ = state.apply_action(action);
            return EventOutcome::new(DirtyFlags::ALL);
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, builder: &mut ViewBuilder<'_>) {
        build_amp_pedalboard_studio_view(state, self.metrics, builder);
    }
}

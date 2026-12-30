pub mod copy;
pub mod state;
pub mod stress_bench_suite;
pub mod theme_bridge;
pub mod view;

#[cfg(test)]
mod tests;

use unbound_app::prelude::{
    AppContext, AppEvent, Application, DirtyFlags, EventOutcome, ViewBuilder,
};

pub use crate::views::render_perf_inspector::copy::UI_COPY_CATALOG;
pub use crate::views::render_perf_inspector::state::{
    KEY_PERF_CONTROLS_BAR, KEY_PERF_FOOTER_BAR, KEY_PERF_HEADER, KEY_PERF_MAIN_CANVAS,
    KEY_PERF_QUALITY_BTN_BASE, KEY_PERF_RESET_BTN, KEY_PERF_ROOT, KEY_PERF_SCALE_BTN_BASE,
    KEY_PERF_STRESS_BTN, KEY_PERF_TOGGLE_BTN, RENDER_PERF_INSPECTOR_MAX_FRAME_PRIMITIVES,
    RenderHealthLevel, RenderModeLabel, RenderPerfInspectorAction, RenderPerfInspectorState,
    RenderPerfInspectorViewportMetrics, RenderPerfMetricsSnapshot, RenderPerfSummary,
    RenderQualityPreference, indexed_perf_key, perf_ui_key,
};
pub use crate::views::render_perf_inspector::stress_bench_suite::{
    HiDpiScaleAuditResult, STRESS_AUTOMATION_POINT_COUNT, STRESS_CLIPS_PER_TRACK,
    STRESS_HIDPI_EPSILON_PX, STRESS_HIDPI_SCALES, STRESS_MAX_FRAME_PRIMITIVES,
    STRESS_MIN_CACHE_HIT_RATE_PERCENT, STRESS_MIN_CACHE_SPEEDUP_PERCENT, STRESS_NOTE_COUNT,
    STRESS_PLAYBACK_FRAMES, STRESS_TRACK_COUNT, SnappedPrimitive, StressAutomationPoint,
    StressBenchReport, StressClip, StressNote, StressSceneFixture, audit_hidpi_alignment_for_scale,
    edge_physical_error_px, hairline_physical_error_px, run_stress_bench_suite,
    snap_edge_to_physical, snap_hairline_center_to_physical, snap_rect_to_physical,
};
pub use crate::views::render_perf_inspector::theme_bridge::{
    RenderPerfThemeBridge, RenderPerfThemeContrastAudit, audit_render_perf_theme_contrast,
    blend_rgba8,
};
pub use crate::views::render_perf_inspector::view::{
    build_render_perf_canvas_commands, build_render_perf_inspector_view,
};

#[must_use]
pub fn count_inspector_frame_primitives(
    state: &RenderPerfInspectorState,
    metrics: RenderPerfInspectorViewportMetrics,
) -> usize {
    build_render_perf_canvas_commands(
        state,
        metrics.canvas_size,
        metrics.scale_factor,
        metrics.compact,
    )
    .len()
}

pub struct RenderPerfInspectorHarnessApp {
    pub initial_state: RenderPerfInspectorState,
    pub metrics: RenderPerfInspectorViewportMetrics,
}

impl RenderPerfInspectorHarnessApp {
    #[must_use]
    pub fn new(
        state: RenderPerfInspectorState,
        width: f32,
        height: f32,
        scale_factor: f32,
    ) -> Self {
        Self {
            initial_state: state,
            metrics: RenderPerfInspectorViewportMetrics::from_viewport(width, height, scale_factor),
        }
    }
}

impl Application for RenderPerfInspectorHarnessApp {
    type State = RenderPerfInspectorState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.initial_state.clone()
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if let Some(action) = event.action::<RenderPerfInspectorAction>(ctx) {
            let _ = state.apply_action(action);
            return EventOutcome::new(DirtyFlags::ALL);
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, builder: &mut ViewBuilder<'_>) {
        build_render_perf_inspector_view(state, self.metrics, builder);
    }
}

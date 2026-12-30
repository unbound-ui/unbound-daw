pub mod copy;
pub mod render;
pub mod sla_cards;
pub mod state;
pub mod telemetry_chart;
pub mod theme_bridge;

#[cfg(test)]
mod tests;

use unbound_app::prelude::{
    AppContext, AppEvent, Application, DirtyFlags, EventOutcome, ViewBuilder,
};

pub use crate::views::release_cert_dashboard_ui::copy::UI_COPY_CATALOG;
pub use crate::views::release_cert_dashboard_ui::render::{
    build_release_cert_canvas_commands, build_release_cert_dashboard_view,
    count_release_cert_frame_primitives,
};
pub use crate::views::release_cert_dashboard_ui::state::{
    CERT_SLA_AUDIO_CPU_P99_MAX_PERCENT, CERT_SLA_MEMORY_PEAK_MAX_MIB, CERT_SLA_PRIMITIVES_MAX,
    CERT_SLA_RECOVERY_RTO_MAX_MS, CERT_SLA_RT_OFFLINE_ERR_MAX, CERT_SLA_UI_FPS_P01_MIN,
    CertScenarioProfile, KEY_CERT_COMPACT_BTN, KEY_CERT_CONTROLS_BAR, KEY_CERT_FILTER_BTN_BASE,
    KEY_CERT_FOOTER_BAR, KEY_CERT_HEADER, KEY_CERT_MAIN_CANVAS, KEY_CERT_RESET_BTN, KEY_CERT_ROOT,
    KEY_CERT_RUN_BTN, KEY_CERT_SCENARIO_BTN_BASE, KEY_CERT_SERIES_BTN_BASE,
    RELEASE_CERT_DASHBOARD_MAX_PRIMITIVES, RELEASE_CERT_SCENARIO_COUNT,
    RELEASE_CERT_SLA_CARD_COUNT, RELEASE_CERT_TREND_POINT_CAP, ReleaseCertDashboardAction,
    ReleaseCertDashboardState, ReleaseCertSnapshot, ReleaseCertViewportMetrics, ReleaseGateVerdict,
    ScenarioCertRow, ScenarioFilterMode, SlaComplianceCard, SlaMetricId, TelemetrySamplePoint,
    TelemetrySeriesMode, cert_ui_key, indexed_cert_key,
};
pub use crate::views::release_cert_dashboard_ui::theme_bridge::{
    ReleaseCertThemeBridge, ReleaseCertThemeContrastAudit, audit_release_cert_theme_contrast,
    blend_rgba8,
};

pub struct ReleaseCertDashboardHarnessApp {
    pub initial_state: ReleaseCertDashboardState,
    pub metrics: ReleaseCertViewportMetrics,
}

impl ReleaseCertDashboardHarnessApp {
    #[must_use]
    pub fn new(
        state: ReleaseCertDashboardState,
        width: f32,
        height: f32,
        scale_factor: f32,
    ) -> Self {
        Self {
            initial_state: state,
            metrics: ReleaseCertViewportMetrics::from_viewport(width, height, scale_factor),
        }
    }
}

impl Application for ReleaseCertDashboardHarnessApp {
    type State = ReleaseCertDashboardState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.initial_state.clone()
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if let Some(action) = event.action::<ReleaseCertDashboardAction>(ctx) {
            let _ = state.apply_action(action);
            return EventOutcome::new(DirtyFlags::ALL);
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, builder: &mut ViewBuilder<'_>) {
        build_release_cert_dashboard_view(state, self.metrics, builder);
    }
}

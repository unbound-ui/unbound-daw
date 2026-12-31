pub mod copy;
pub mod fingerprint_bar;
pub mod history_chain_panel;
pub mod module_cards;
pub mod render;
pub mod state;
pub mod theme_bridge;

#[cfg(test)]
mod tests;

pub use copy::{
    UI_COPY_CATALOG, format_activity_count_zh, format_db_signed, format_norm_percent_zh,
    format_percent_zh, format_reduction_db,
};
pub use render::{
    KEY_RESTORATION_RACK_ROOT, KEY_RESTORATION_RACK_SURFACE,
    build_restoration_rack_commands_with_stats, build_restoration_rack_panel,
};
pub use state::{
    FingerprintCapturePhase, MAX_VISIBLE_HISTORY_ROWS, MAX_VISIBLE_PRESETS, ModuleCardLayout,
    NOISE_PROFILE_BARS, PointerPhase, RESTORATION_RACK_MAX_PRIMITIVES, RepairHistoryRowVm,
    RestorationModuleCardVm, RestorationRackAction, RestorationRackHitTarget,
    RestorationRackLayout, RestorationRackRenderStats, RestorationRackUiState,
    SPECTRAL_WORKBENCH_COMBINED_MAX_PRIMITIVES, apply_restoration_rack_action,
    handle_pointer_event, hit_test_restoration_rack,
};
pub use theme_bridge::RestorationRackTheme;

use unbound_app::prelude::{
    AppContext, AppEvent, Application, DirtyFlags, EventOutcome, ViewBuilder,
};

pub struct RestorationRackHarnessApp {
    pub state: RestorationRackUiState,
    pub width_px: f32,
    pub height_px: f32,
}

impl RestorationRackHarnessApp {
    pub fn new(state: RestorationRackUiState, width_px: f32, height_px: f32) -> Self {
        Self {
            state,
            width_px,
            height_px,
        }
    }

    pub fn showcase(
        theme_id: crate::views::studio_theme::ssot::DawThemeId,
        width_px: f32,
        height_px: f32,
    ) -> Self {
        Self {
            state: RestorationRackUiState::studio_showcase(theme_id),
            width_px,
            height_px,
        }
    }
}

impl Application for RestorationRackHarnessApp {
    type State = RestorationRackUiState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.state.clone()
    }

    fn reduce(
        &mut self,
        _state: &mut Self::State,
        _event: AppEvent,
        _ctx: &mut AppContext,
    ) -> EventOutcome {
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, builder: &mut ViewBuilder<'_>) {
        let _stats = build_restoration_rack_panel(state, self.width_px, self.height_px, builder);
    }
}

pub mod copy;
pub mod render;
pub mod selection_tools;
pub mod spectrogram_grid;
pub mod state;
pub mod theme_bridge;

#[cfg(test)]
mod tests;

pub use copy::{UI_COPY_CATALOG, format_db_signed, format_freq_hz_zh, format_time_secs_zh};
pub use render::{
    KEY_SPECTRAL_REPAIR_CANVAS_ROOT, KEY_SPECTRAL_REPAIR_CANVAS_SURFACE,
    build_spectral_repair_canvas, build_spectral_repair_canvas_commands_with_stats,
};
pub use state::{
    HEATMAP_BANDS, HEATMAP_MAX_COLS, MAX_HARMONIC_PARTIALS, MAX_LASSO_POINTS,
    MAX_VISIBLE_STACK_ROWS, PointerPhase, RepairStackRowVm, SPECTRAL_REPAIR_CANVAS_MAX_PRIMITIVES,
    SpectralCanvasHitTarget, SpectralCanvasLayout, SpectralCanvasRenderStats,
    SpectralRepairCanvasAction, SpectralRepairCanvasState, SpectralSelectionRect, SpectralToolKind,
    SpectrogramPreviewMode, apply_spectral_repair_canvas_action, freq_to_y, handle_pointer_event,
    hit_test_spectral_repair_canvas, y_to_freq,
};
pub use theme_bridge::SpectralRepairCanvasTheme;

use unbound_app::prelude::{
    AppContext, AppEvent, Application, DirtyFlags, EventOutcome, ViewBuilder,
};

pub struct SpectralRepairCanvasHarnessApp {
    pub state: SpectralRepairCanvasState,
    pub width_px: f32,
    pub height_px: f32,
}

impl SpectralRepairCanvasHarnessApp {
    pub fn new(state: SpectralRepairCanvasState, width_px: f32, height_px: f32) -> Self {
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
            state: SpectralRepairCanvasState::studio_showcase(theme_id),
            width_px,
            height_px,
        }
    }
}

impl Application for SpectralRepairCanvasHarnessApp {
    type State = SpectralRepairCanvasState;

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
        let _stats = build_spectral_repair_canvas(state, self.width_px, self.height_px, builder);
    }
}

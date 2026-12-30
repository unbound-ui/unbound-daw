pub mod copy;
pub mod eq_resonance_overlay;
pub mod render;
pub mod spectrum_canvas;
pub mod state;
pub mod theme_bridge;

#[cfg(test)]
mod tests;

use unbound_app::prelude::{
    AppContext, AppEvent, Application, DirtyFlags, EventOutcome, ViewBuilder,
};

pub use copy::UI_COPY_CATALOG;
pub use render::{
    KEY_SPECTRAL_EQ_RESONANCE_CANVAS, KEY_SPECTRAL_EQ_RESONANCE_ROOT,
    build_spectral_eq_resonance_commands_with_stats, build_spectral_eq_resonance_view,
};
pub use state::{
    COLLISION_BAND_COUNT, EqNodeDisplayVm, MAX_EQ_NODES, PointerPhase,
    RESONANCE_WEIGHT_ANCHOR_COUNT, ResonanceWeightAnchorVm, SPECTRAL_EQ_RESONANCE_MAX_PRIMITIVES,
    SPECTRUM_BIN_COUNT, SpectralEqHitTarget, SpectralEqResonanceLayout,
    SpectralEqResonanceRenderStats, SpectralEqResonanceUiState, SpectralEqUiAction,
    apply_spectral_eq_action, handle_pointer_event, hit_test_spectral_eq,
};
pub use theme_bridge::SpectralEqResonanceTheme;

pub struct SpectralEqResonanceHarnessApp {
    state: SpectralEqResonanceUiState,
    width_px: f32,
    height_px: f32,
}

impl SpectralEqResonanceHarnessApp {
    #[must_use]
    pub fn new(state: SpectralEqResonanceUiState, width_px: f32, height_px: f32) -> Self {
        Self {
            state,
            width_px,
            height_px,
        }
    }
}

impl Application for SpectralEqResonanceHarnessApp {
    type State = SpectralEqResonanceUiState;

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
        let _ = build_spectral_eq_resonance_view(state, self.width_px, self.height_px, builder);
    }
}

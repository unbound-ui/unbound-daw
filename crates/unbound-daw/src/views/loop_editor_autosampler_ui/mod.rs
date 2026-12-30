pub mod autosampler_wizard;
pub mod copy;
pub mod loop_seam_view;
pub mod macro_panel;
pub mod render;
pub mod state;
pub mod theme_bridge;

#[cfg(test)]
mod tests;

use unbound_app::prelude::{
    AppContext, AppEvent, Application, DirtyFlags, EventOutcome, ViewBuilder,
};

pub use crate::views::loop_editor_autosampler_ui::copy::UI_COPY_CATALOG;
pub use crate::views::loop_editor_autosampler_ui::render::{
    build_loop_editor_autosampler_draw_commands, build_loop_editor_autosampler_view,
    compute_canvas_layout, hit_test_loop_editor_autosampler,
};
pub use crate::views::loop_editor_autosampler_ui::state::{
    AutoSamplerWizardPhase, AutoSamplerWizardVm, INSTRUMENT_BUILDER_COMBINED_MAX_PRIMITIVES,
    KEY_AUTOSAMP_BEST_LOOP_BTN, KEY_AUTOSAMP_CANCEL_BTN, KEY_AUTOSAMP_CANVAS,
    KEY_AUTOSAMP_EXPORT_BTN, KEY_AUTOSAMP_FOOTER, KEY_AUTOSAMP_HEADER, KEY_AUTOSAMP_LEGATO_BTN,
    KEY_AUTOSAMP_ROOT, KEY_AUTOSAMP_START_BTN, KEY_AUTOSAMP_YIN_TUNE_BTN,
    KEYZONE_MAPPER_MAX_PRIMITIVES_BUDGET, LOOP_EDITOR_AUTOSAMPLER_MAX_PRIMITIVES,
    LoopAutoSamplerRenderStats, LoopEditorAutoSamplerAction, LoopEditorAutoSamplerUiState,
    LoopEditorCanvasLayout, LoopSeamEditorVm, SEAM_WAVE_POINTS, SynthMacroControlVm,
};
pub use crate::views::loop_editor_autosampler_ui::theme_bridge::{
    LoopEditorThemeBridge, LoopEditorThemeContrastAudit, audit_loop_editor_theme_contrast,
    blend_rgba8,
};

pub struct LoopEditorAutoSamplerHarnessApp {
    pub initial_state: LoopEditorAutoSamplerUiState,
    pub width_px: f32,
    pub height_px: f32,
}

impl LoopEditorAutoSamplerHarnessApp {
    #[must_use]
    pub fn new(state: LoopEditorAutoSamplerUiState, width_px: f32, height_px: f32) -> Self {
        Self {
            initial_state: state,
            width_px,
            height_px,
        }
    }
}

impl Application for LoopEditorAutoSamplerHarnessApp {
    type State = LoopEditorAutoSamplerUiState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.initial_state.clone()
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if let Some(action) = event.action::<LoopEditorAutoSamplerAction>(ctx) {
            let _ = state.apply_action(action);
            return EventOutcome::new(DirtyFlags::ALL);
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, builder: &mut ViewBuilder<'_>) {
        let _ = build_loop_editor_autosampler_view(state, self.width_px, self.height_px, builder);
    }
}

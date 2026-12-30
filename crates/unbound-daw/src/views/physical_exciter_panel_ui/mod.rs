pub mod copy;
pub mod render;
pub mod state;
pub mod theme;

#[cfg(test)]
mod tests;

use unbound_app::prelude::{
    AppContext, AppEvent, Application, DirtyFlags, EventOutcome, ViewBuilder,
};
use unbound_ui::math::Vec2;

pub use copy::UI_COPY_CATALOG;
pub use render::{
    KEY_PHYSICAL_EXCITER_PANEL_CANVAS, KEY_PHYSICAL_EXCITER_PANEL_ROOT, PhysicalExciterPanelView,
    build_physical_exciter_panel_commands, build_physical_exciter_panel_view,
};
pub use state::{
    AREA_BODY_MACRO_MAX_PRIMITIVES, AREA_EXCITER_MAX_PRIMITIVES,
    AREA_PRESET_BROWSER_MAX_PRIMITIVES, AcousticBodyKind, BodyResponseParams, Draw2dContext,
    ExciterKind, ExciterParams, FACTORY_PRESET_COUNT, MAX_COMBINED_PHYSICAL_STUDIO_PRIMITIVES,
    MAX_PHYSICAL_EXCITER_PRIMITIVES, MAX_PHYSICAL_RESONATOR_BUDGET_PRIMITIVES,
    PhysicalExciterPanelAction, PhysicalExciterPanelLayout, PhysicalExciterPanelRenderStats,
    PhysicalExciterPanelState, PhysicalModelPatch, PhysicalPresetCategoryFilter, ResonatorKind,
    apply_physical_exciter_panel_action, factory_physical_presets,
};
pub use theme::PhysicalExciterStyle;

pub struct PhysicalExciterPanelHarnessApp {
    state: PhysicalExciterPanelState,
    width: f32,
    height: f32,
}

impl PhysicalExciterPanelHarnessApp {
    #[must_use]
    pub fn new(state: PhysicalExciterPanelState, width: f32, height: f32) -> Self {
        Self {
            state,
            width,
            height,
        }
    }
}

impl Application for PhysicalExciterPanelHarnessApp {
    type State = PhysicalExciterPanelState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.state.clone()
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if let Some(action) = event.action::<PhysicalExciterPanelAction>(ctx) {
            apply_physical_exciter_panel_action(state, &action);
            return EventOutcome::new(DirtyFlags::ALL);
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, builder: &mut ViewBuilder<'_>) {
        let _ =
            build_physical_exciter_panel_view(state, Vec2::new(self.width, self.height), builder);
    }
}

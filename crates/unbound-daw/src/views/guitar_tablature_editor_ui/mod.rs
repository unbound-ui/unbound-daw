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
    KEY_GUITAR_TAB_CANVAS, KEY_GUITAR_TAB_ROOT, build_guitar_tablature_editor_commands,
    build_guitar_tablature_editor_commands_with_stats, build_guitar_tablature_view,
    handle_guitar_tablature_pointer_event,
};
pub use state::{
    ArticulationModulatorParams, BendPoint, FingeringStylePreset, FretPosition,
    GuitarTablatureEditorState, GuitarTablatureLayoutMetrics, GuitarTablatureRenderStats,
    GuitarTablatureUiAction, GuitarTechnique, GuitarTechniqueKind, HarmonicKind,
    MAX_COMBINED_GUITAR_STUDIO_PRIMITIVES, MAX_GUITAR_FRETBOARD_BUDGET_REF,
    MAX_GUITAR_TABLATURE_PRIMITIVES, MAX_TAB_FRET, MAX_TAB_STRINGS, MIN_TAB_STRINGS,
    MiniChordDiagram, PickDirection, SlideKind, StrumHumanizeParams, TICKS_PER_MEASURE_4_4,
    TabMeasureView, TabNoteDuration, TabNoteItem, TabStrumStroke, apply_guitar_tablature_action,
};
pub use theme::{GuitarTablatureStyle, blend_rgba8};

pub struct GuitarTablatureHarnessApp {
    initial_state: GuitarTablatureEditorState,
    viewport_size: Vec2,
}

impl GuitarTablatureHarnessApp {
    #[must_use]
    pub fn new(initial_state: GuitarTablatureEditorState, viewport_size: Vec2) -> Self {
        Self {
            initial_state,
            viewport_size,
        }
    }
}

impl Application for GuitarTablatureHarnessApp {
    type State = GuitarTablatureEditorState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.initial_state.clone()
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if let Some(action) = event.action::<GuitarTablatureUiAction>(ctx) {
            apply_guitar_tablature_action(state, &action);
            return EventOutcome::new(DirtyFlags::ALL);
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, builder: &mut ViewBuilder<'_>) {
        build_guitar_tablature_view(state, self.viewport_size, builder);
    }
}

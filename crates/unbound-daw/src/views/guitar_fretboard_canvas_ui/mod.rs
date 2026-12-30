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
    GuitarFretboardRenderStats, KEY_GUITAR_FRETBOARD_CANVAS, KEY_GUITAR_FRETBOARD_ROOT,
    build_guitar_fretboard_canvas_commands, build_guitar_fretboard_canvas_commands_with_stats,
    build_guitar_fretboard_view, handle_guitar_fretboard_pointer,
};
pub use state::{
    CONTROL_LABEL_MODES, CONTROL_TUNING_PRESETS, FRET_RANGE_PRESETS, FretLabelMode, FretPosition,
    GuitarFretboardCanvasState, GuitarFretboardLayoutMetrics, GuitarFretboardUiAction,
    GuitarTuningPreset, Handedness, InstrumentStringKind, MAX_CAPO_FRET,
    MAX_GUITAR_FRETBOARD_PRIMITIVES, MAX_GUITAR_FRETS, MAX_GUITAR_STRINGS, MIN_GUITAR_STRINGS,
    StringTuningProfile, apply_guitar_fretboard_action, fret_scale_position,
};
pub use theme::{GuitarFretboardStyle, blend_rgba8};

pub struct GuitarFretboardHarnessApp {
    initial_state: GuitarFretboardCanvasState,
    viewport_size: Vec2,
}

impl GuitarFretboardHarnessApp {
    #[must_use]
    pub fn new(initial_state: GuitarFretboardCanvasState, width: f32, height: f32) -> Self {
        Self {
            initial_state,
            viewport_size: Vec2::new(width, height),
        }
    }
}

impl Application for GuitarFretboardHarnessApp {
    type State = GuitarFretboardCanvasState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.initial_state.clone()
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if let Some(action) = event.action::<GuitarFretboardUiAction>(ctx) {
            apply_guitar_fretboard_action(state, &action);
            return EventOutcome::new(DirtyFlags::ALL);
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, builder: &mut ViewBuilder<'_>) {
        build_guitar_fretboard_view(state, self.viewport_size, builder);
    }
}

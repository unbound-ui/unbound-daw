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
    KEY_DJ_TURNTABLE_DECK_CANVAS, KEY_DJ_TURNTABLE_DECK_ROOT, build_dj_turntable_deck_commands,
    build_dj_turntable_deck_commands_with_stats, build_dj_turntable_deck_view,
    handle_pointer_event,
};
pub use state::{
    BeatgridLineState, DJ_TURNTABLE_DECK_MAX_PRIMITIVES, DeckCardLayout, DeckId, DeckViewMode,
    DjTurntableDeckLayout, DjTurntableDeckState, DjTurntableRenderStats, DjTurntableUiAction,
    HOT_CUE_COUNT, HotCueMarkerState, LoopRegionState, MAX_DECKS, OVERVIEW_BUCKET_COUNT,
    PointerPhase, TurntableDeckSnapshot, WAVEFORM_BUCKET_COUNT, WaveformTriBandBucket,
    apply_turntable_action,
};
pub use theme::{DeckAccentSwatch, DjTurntableStyle};

pub struct DjTurntableDeckHarnessApp {
    state: DjTurntableDeckState,
    width: f32,
    height: f32,
}

impl DjTurntableDeckHarnessApp {
    #[must_use]
    pub fn new(state: DjTurntableDeckState, width: f32, height: f32) -> Self {
        Self {
            state,
            width,
            height,
        }
    }
}

impl Application for DjTurntableDeckHarnessApp {
    type State = DjTurntableDeckState;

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
        build_dj_turntable_deck_view(state, Vec2::new(self.width, self.height), builder);
    }
}

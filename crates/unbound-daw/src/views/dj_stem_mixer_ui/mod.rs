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
    KEY_DJ_STEM_MIXER_CANVAS, KEY_DJ_STEM_MIXER_ROOT, build_dj_stem_mixer_commands,
    build_dj_stem_mixer_commands_with_stats, build_dj_stem_mixer_view, handle_pointer_event,
};
pub use state::{
    BeatFxBarVm, BeatFxKind, ChannelStripLayout, CrossfaderAssign, CrossfaderCurve, DJ_DECK_COUNT,
    DJ_FX_DIV_COUNT, DJ_FX_KIND_COUNT, DJ_PAD_COUNT, DJ_STEM_COUNT, DJ_STEM_MIXER_MAX_PRIMITIVES,
    DJ_STUDIO_COMBINED_MAX_PRIMITIVES, DJ_TURNTABLE_DECK_BUDGET_PRIMITIVES, DeckMixerChannelVm,
    DeckSlot, DjStemMixerLayout, DjStemMixerRenderStats, DjStemMixerState, DjStemMixerUiAction,
    EqBand, PadBankMode, PerformancePadVm, PointerPhase, StemChannelVm, StemKind, StemStripLayout,
    TransitionStyle, apply_dj_stem_mixer_action,
};
pub use theme::DjStemMixerStyle;

pub struct DjStemMixerHarnessApp {
    state: DjStemMixerState,
    width: f32,
    height: f32,
}

impl DjStemMixerHarnessApp {
    #[must_use]
    pub fn new(state: DjStemMixerState, width: f32, height: f32) -> Self {
        Self {
            state,
            width,
            height,
        }
    }
}

impl Application for DjStemMixerHarnessApp {
    type State = DjStemMixerState;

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
        build_dj_stem_mixer_view(state, Vec2::new(self.width, self.height), builder);
    }
}

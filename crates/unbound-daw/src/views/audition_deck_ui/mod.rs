pub mod copy;
pub mod state;
pub mod theme_bridge;
pub mod types;
pub mod view;
pub mod waveform;

#[cfg(test)]
mod tests;

use unbound_app::prelude::{
    AppContext, AppEvent, Application, DirtyFlags, EventOutcome, ViewBuilder,
};
use unbound_ui::math::Rect;

pub use crate::views::audition_deck_ui::copy::UI_COPY_CATALOG;
pub use crate::views::audition_deck_ui::state::{
    AuditionDeckState, KEY_AUDITION_AUTO_BTN, KEY_AUDITION_CANVAS, KEY_AUDITION_CONTROLS,
    KEY_AUDITION_FOOTER, KEY_AUDITION_HEADER, KEY_AUDITION_LOOP_BTN, KEY_AUDITION_LOUDNESS_BTN,
    KEY_AUDITION_PLAY_BTN, KEY_AUDITION_QUANTIZE_BASE, KEY_AUDITION_RESET_LOOP_BTN,
    KEY_AUDITION_ROOT, KEY_AUDITION_SEND_SAMPLER_BTN, KEY_AUDITION_SEND_TRACK_BTN,
    KEY_AUDITION_STOP_BTN, KEY_AUDITION_SYNC_BPM_BTN, KEY_AUDITION_SYNC_KEY_BTN,
    KEY_AUDITION_VOL_DOWN_BTN, KEY_AUDITION_VOL_UP_BTN, audition_ui_key, indexed_audition_key,
};
pub use crate::views::audition_deck_ui::theme_bridge::{
    AuditionDeckThemeBridge, AuditionDeckThemeContrastAudit, audit_audition_deck_theme_contrast,
    blend_rgba8,
};
pub use crate::views::audition_deck_ui::types::{
    AUDITION_DECK_MAX_FRAME_PRIMITIVES, AuditionDeckAction, AuditionDeckHitRegions,
    AuditionDeckViewportMetrics, AuditionQuantizeMode, AuditionSendTarget, AuditionWaveformHit,
    DAW_FRAME_PRIMITIVE_CEILING, DEFAULT_AUDITION_VOLUME_DB, DEFAULT_TARGET_LUFS,
    LIBRARY_BROWSER_MAX_FRAME_PRIMITIVES, LIBRARY_COMBINED_MAX_FRAME_PRIMITIVES, LoopHandleKind,
    LoopSliceRange, MAX_AUDITION_VOLUME_DB, MAX_BEAT_GRID_LINES, MAX_TRANSIENT_MARKERS,
    MAX_WAVEFORM_BAR_BINS, MIN_AUDITION_VOLUME_DB, MIN_LOOP_SLICE_SPAN_NORM, Rect2d, sanitize_unit,
    sanitize_volume_db,
};
pub use crate::views::audition_deck_ui::view::{
    build_audition_deck_panel, build_audition_deck_view,
};
pub use crate::views::audition_deck_ui::waveform::{
    append_waveform_canvas_commands, compute_waveform_hit_regions, decimate_normalized_positions,
    decimate_waveform_peaks, hit_test_waveform_canvas,
};
use crate::views::studio_theme::ssot::DawThemeId;

#[must_use]
pub fn count_audition_deck_frame_primitives(
    state: &AuditionDeckState,
    rect: Rect2d,
    theme: DawThemeId,
) -> usize {
    build_audition_deck_view(state, rect, theme).len()
}

pub struct AuditionDeckHarnessApp {
    pub initial_state: AuditionDeckState,
    pub metrics: AuditionDeckViewportMetrics,
    pub theme: DawThemeId,
}

impl AuditionDeckHarnessApp {
    #[must_use]
    pub fn new(
        state: AuditionDeckState,
        width: f32,
        height: f32,
        scale_factor: f32,
        theme: DawThemeId,
    ) -> Self {
        Self {
            initial_state: state,
            metrics: AuditionDeckViewportMetrics::from_viewport(width, height, scale_factor),
            theme,
        }
    }
}

impl Application for AuditionDeckHarnessApp {
    type State = AuditionDeckState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.initial_state.clone()
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if let Some(action) = event.action::<AuditionDeckAction>(ctx) {
            let _ = state.apply_action(action);
            return EventOutcome::new(DirtyFlags::ALL);
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, builder: &mut ViewBuilder<'_>) {
        let _ = Rect::ZERO;
        build_audition_deck_panel(state, self.metrics, self.theme, builder);
    }
}

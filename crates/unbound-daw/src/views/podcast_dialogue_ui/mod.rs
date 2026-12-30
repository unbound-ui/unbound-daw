pub mod copy;
pub mod hit_test;
pub mod render;
pub mod state;

use unbound_ui::math::Rect;
use unbound_ui::widgets::Draw2dCommand;

use crate::views::studio_theme::ssot::DawThemeId;

pub use copy::{
    UI_COPY_CATALOG, format_duration_ms_zh, format_gain_db_zh, format_ruler_time_ms,
    format_saved_summary_zh,
};
pub use hit_test::{PodcastDialogueLayout, hit_test_podcast_dialogue, rect_contains_point};
pub use render::render_podcast_dialogue;
pub use state::{
    DEFAULT_VIEWPORT_DURATION_MS, DuckingPointVm, MAX_DUCKING_DEPTH_DB,
    MAX_RENDERED_DUCKING_POINTS, MAX_RENDERED_SPEAKERS, MAX_RENDERED_TRIM_CANDIDATES,
    MAX_RENDERED_VAD_RIBBONS, MIN_DUCKING_DEPTH_DB, PODCAST_DIALOGUE_MAX_PRIMITIVES,
    PodcastDialogueAction, PodcastDialogueRenderReport, PodcastDialogueViewState, Point,
    SpeakerLaneVm, SpeakerRoleKind, TrimPreviewIntervalVm, VoiceActivityRibbonVm,
};

pub struct PodcastDialogueView;

impl PodcastDialogueView {
    #[must_use]
    pub fn render(
        state: &PodcastDialogueViewState,
        bounds: Rect,
        theme: DawThemeId,
        commands: &mut Vec<Draw2dCommand>,
    ) -> PodcastDialogueRenderReport {
        render_podcast_dialogue(state, bounds, theme, commands)
    }

    #[must_use]
    pub fn hit_test(
        state: &PodcastDialogueViewState,
        bounds: Rect,
        point: Point,
    ) -> Option<PodcastDialogueAction> {
        hit_test_podcast_dialogue(state, bounds, point)
    }
}

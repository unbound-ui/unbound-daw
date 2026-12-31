pub mod copy;
pub mod hit_test;
pub mod render;
pub mod state;
pub mod theme_bridge;

#[cfg(test)]
mod tests;

use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::podcast_chapter_publish_ui::copy::{COPY_ACC_CANVAS, COPY_ACC_ROOT};
use crate::views::podcast_chapter_publish_ui::hit_test::hit_test_podcast_publish;
use crate::views::podcast_chapter_publish_ui::render::render_podcast_chapter_publish;
pub use crate::views::podcast_chapter_publish_ui::state::{
    ChapterRowRects, ChapterRowVm, ComplianceStatus, MAX_COMPLIANCE_ITEMS,
    MAX_VISIBLE_CHAPTER_ROWS, PODCAST_CHAPTER_PUBLISH_MAX_PRIMITIVES,
    PODCAST_COMBINED_MAX_PRIMITIVES, PODCAST_DIALOGUE_MAX_PRIMITIVES, PODCAST_WORKBENCH_HARD_CAP,
    PUBLISH_PLATFORM_COUNT, PlatformComplianceRowVm, PodcastChapterPublishState,
    PodcastPublishAction, PodcastPublishLayout, PodcastPublishRenderReport, Point,
    PublishPlatformChoice, VOICE_MACRO_CHOICE_COUNT, VOICE_METER_CHANNEL_COUNT, VoiceMacroChoice,
    VoiceMacroMeterVm, apply_podcast_publish_action, default_compliance_items,
};
pub use crate::views::podcast_chapter_publish_ui::theme_bridge::PodcastPublishThemeColors;
use crate::views::studio_theme::ssot::DawThemeId;

const fn podcast_publish_key(name: &str) -> u64 {
    let bytes = name.as_bytes();
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut i = 0;
    while i < bytes.len() {
        hash ^= bytes[i] as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
        i += 1;
    }
    hash
}

pub const KEY_PODCAST_PUBLISH_ROOT: u64 = podcast_publish_key("daw_podcast_chapter_publish_root");
pub const KEY_PODCAST_PUBLISH_CANVAS: u64 =
    podcast_publish_key("daw_podcast_chapter_publish_canvas");

pub struct PodcastChapterPublishView;

impl PodcastChapterPublishView {
    #[must_use]
    pub fn render(
        state: &PodcastChapterPublishState,
        bounds: Rect,
        theme: DawThemeId,
        commands: &mut Vec<Draw2dCommand>,
    ) -> PodcastPublishRenderReport {
        render_podcast_chapter_publish(state, bounds, theme, commands)
    }

    #[must_use]
    pub fn hit_test(
        state: &PodcastChapterPublishState,
        bounds: Rect,
        point: Point,
    ) -> Option<PodcastPublishAction> {
        hit_test_podcast_publish(state, bounds, point)
    }
}

#[must_use]
pub fn build_podcast_chapter_publish_view(
    state: &PodcastChapterPublishState,
    bounds: Rect,
    theme: DawThemeId,
    view: &mut ViewBuilder<'_>,
) -> PodcastPublishRenderReport {
    let colors = PodcastPublishThemeColors::for_theme(theme);
    let mut commands = Vec::with_capacity(PODCAST_CHAPTER_PUBLISH_MAX_PRIMITIVES);
    let report = PodcastChapterPublishView::render(state, bounds, theme, &mut commands);
    let width = bounds.size.x.max(320.0);
    let height = bounds.size.y.max(480.0);

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(width))
        .height(Dim::px(height))
        .fill_rgba(colors.canvas_bg.to_rgba_array());

    view.container(KEY_PODCAST_PUBLISH_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_PODCAST_PUBLISH_CANVAS,
            Some(Vec2::new(width, height)),
            commands,
        );
        root.declare_semantic(KEY_PODCAST_PUBLISH_ROOT, Role::Group, COPY_ACC_ROOT);
        root.declare_semantic(KEY_PODCAST_PUBLISH_CANVAS, Role::Group, COPY_ACC_CANVAS);
    });

    report
}

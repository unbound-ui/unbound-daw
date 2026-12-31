use unbound_ui::math::Rect;

use crate::views::podcast_chapter_publish_ui::state::{
    PodcastChapterPublishState, PodcastPublishAction, PodcastPublishLayout, Point,
    PublishPlatformChoice, VoiceMacroChoice,
};

#[must_use]
pub fn rect_contains_point(rect: Rect, point: Point) -> bool {
    point.x >= rect.origin.x
        && point.x <= rect.origin.x + rect.size.x
        && point.y >= rect.origin.y
        && point.y <= rect.origin.y + rect.size.y
}

#[must_use]
pub fn hit_test_podcast_publish(
    state: &PodcastChapterPublishState,
    bounds: Rect,
    point: Point,
) -> Option<PodcastPublishAction> {
    if !point.x.is_finite() || !point.y.is_finite() {
        return None;
    }

    let layout =
        PodcastPublishLayout::compute(bounds, state.chapters.len(), state.compliance_items.len());

    if !rect_contains_point(layout.root_rect, point) {
        return None;
    }

    if rect_contains_point(layout.add_chapter_rect, point) {
        return Some(PodcastPublishAction::AddChapterAtPlayhead);
    }

    if rect_contains_point(layout.export_button_rect, point) {
        return Some(PodcastPublishAction::TriggerPublishPackageExport);
    }

    for (idx, preset) in VoiceMacroChoice::ALL.iter().enumerate() {
        if rect_contains_point(layout.macro_button_rects[idx], point) {
            return Some(PodcastPublishAction::ApplyVoiceMacro { preset: *preset });
        }
    }

    for (idx, platform) in PublishPlatformChoice::ALL.iter().enumerate() {
        if rect_contains_point(layout.platform_button_rects[idx], point) {
            return Some(PodcastPublishAction::SelectDeliveryPlatform {
                platform: *platform,
            });
        }
    }

    for (row_rects, chapter) in layout.chapter_rows.iter().zip(state.chapters.iter()) {
        if !rect_contains_point(row_rects.row_rect, point) {
            continue;
        }
        if rect_contains_point(row_rects.delete_rect, point) {
            return Some(PodcastPublishAction::DeleteChapter {
                chapter_id: chapter.id.clone(),
            });
        }
        if rect_contains_point(row_rects.move_up_rect, point) {
            return Some(PodcastPublishAction::MoveChapterOrder {
                chapter_id: chapter.id.clone(),
                delta: -1,
            });
        }
        if rect_contains_point(row_rects.move_down_rect, point) {
            return Some(PodcastPublishAction::MoveChapterOrder {
                chapter_id: chapter.id.clone(),
                delta: 1,
            });
        }
        return Some(PodcastPublishAction::SelectChapter {
            chapter_id: chapter.id.clone(),
        });
    }

    None
}

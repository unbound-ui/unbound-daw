use unbound_ui::math::Rect;

use crate::views::collab_review_timeline_ui::layout::compute_layout;
use crate::views::collab_review_timeline_ui::state::{
    CollabTimelineUiCommand, CollabTimelineUiSnapshot,
};

#[must_use]
fn contains_point(rect: Rect, x: f32, y: f32) -> bool {
    x >= rect.origin.x
        && x <= rect.origin.x + rect.size.width
        && y >= rect.origin.y
        && y <= rect.origin.y + rect.size.height
}

#[must_use]
pub fn hit_test_collab_timeline(
    state: &CollabTimelineUiSnapshot,
    width_px: f32,
    height_px: f32,
    x: f32,
    y: f32,
) -> Option<CollabTimelineUiCommand> {
    if !x.is_finite() || !y.is_finite() || x < 0.0 || y < 0.0 {
        return None;
    }
    let layout = compute_layout(state, width_px, height_px);
    if x > layout.width || y > layout.height {
        return None;
    }

    for tab_rect in &layout.filter_tabs {
        if contains_point(tab_rect.rect, x, y) {
            return Some(CollabTimelineUiCommand::SelectFilter(tab_rect.tab));
        }
    }

    if contains_point(layout.follow_toggle_rect, x, y) {
        return Some(CollabTimelineUiCommand::ToggleFollowMode(
            !state.follow_enabled,
        ));
    }

    for chip in &layout.peer_chips {
        if contains_point(chip.rect, x, y) {
            return Some(CollabTimelineUiCommand::FollowPeer(chip.peer_id.clone()));
        }
    }

    for pin in &layout.pin_rects {
        if contains_point(pin.rect, x, y) {
            return Some(CollabTimelineUiCommand::SelectThread(pin.thread_id.clone()));
        }
    }

    if let Some(selected_id) = state.selected_thread_id.as_deref() {
        if let Some(jump_rect) = layout.jump_button_rect {
            if contains_point(jump_rect, x, y) {
                return Some(CollabTimelineUiCommand::JumpToThreadTimecode(
                    selected_id.to_string(),
                ));
            }
        }
        for btn in &layout.status_buttons {
            if contains_point(btn.rect, x, y) {
                return Some(CollabTimelineUiCommand::SetThreadStatus {
                    thread_id: selected_id.to_string(),
                    status_code: btn.status_code,
                });
            }
        }
    }

    None
}

use unbound_ui::math::Vec2;

use crate::views::snapshot_sync_monitor_ui::layout::{SnapshotSyncLayout, rect_contains};
use crate::views::snapshot_sync_monitor_ui::state::{
    SnapshotSyncTab, SnapshotSyncUiCommand, SnapshotSyncUiSnapshot,
};

#[must_use]
pub fn hit_test_pointer_down(
    state: &SnapshotSyncUiSnapshot,
    viewport_size: Vec2,
    point: Vec2,
) -> Option<SnapshotSyncUiCommand> {
    if !point.x.is_finite() || !point.y.is_finite() {
        return None;
    }
    let layout = SnapshotSyncLayout::compute(viewport_size);
    if !rect_contains(layout.root_rect, point) {
        return None;
    }

    for (idx, tab) in SnapshotSyncTab::ALL.iter().enumerate() {
        if rect_contains(layout.tab_rects[idx], point) {
            return Some(SnapshotSyncUiCommand::SelectTab(*tab));
        }
    }

    if rect_contains(layout.swap_btn_rect, point) {
        return Some(SnapshotSyncUiCommand::SwapBaseAndTarget);
    }

    if rect_contains(layout.resync_btn_rect, point) {
        return Some(SnapshotSyncUiCommand::TriggerManualResync);
    }

    if rect_contains(layout.export_btn_rect, point) {
        return Some(SnapshotSyncUiCommand::ExportPatchBundle);
    }

    if rect_contains(layout.apply_btn_rect, point) {
        if state.can_apply_patch {
            return Some(SnapshotSyncUiCommand::ApplyVerifiedPatch);
        }
        return None;
    }

    None
}

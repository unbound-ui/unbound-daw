pub mod copy;
pub mod hit_test;
pub mod layout;
pub mod render;
pub mod state;

#[cfg(test)]
mod tests;

use unbound_ui::math::Vec2;

use crate::views::studio_theme::ssot::DawThemeId;

pub use copy::UI_COPY_CATALOG;
pub use hit_test::hit_test_pointer_down;
pub use layout::{SnapshotSyncLayout, rect_contains};
pub use render::render_snapshot_sync_frame;
pub use state::{
    DiffDomainRowSnapshot, Draw2dFrameOutput, MAX_OFFSET_HISTORY_POINTS, MAX_VISIBLE_DOMAIN_ROWS,
    SNAPSHOT_SYNC_STUDIO_MAX_PRIMITIVES, SnapshotSyncColors, SnapshotSyncTab,
    SnapshotSyncUiCommand, SnapshotSyncUiSnapshot, SyncMonitorSnapshot,
};

pub struct SnapshotSyncStudioView {
    pub state: SnapshotSyncUiSnapshot,
}

impl SnapshotSyncStudioView {
    #[must_use]
    pub fn new(state: SnapshotSyncUiSnapshot) -> Self {
        Self { state }
    }

    pub fn sync_snapshot(&mut self, snapshot: SnapshotSyncUiSnapshot) {
        self.state = snapshot;
    }

    #[must_use]
    pub fn render_draw2d(&self, viewport_size: Vec2, theme_id: DawThemeId) -> Draw2dFrameOutput {
        render_snapshot_sync_frame(&self.state, viewport_size, theme_id)
    }

    #[must_use]
    pub fn handle_pointer_down(
        &self,
        viewport_size: Vec2,
        point: Vec2,
    ) -> Option<SnapshotSyncUiCommand> {
        hit_test_pointer_down(&self.state, viewport_size, point)
    }
}

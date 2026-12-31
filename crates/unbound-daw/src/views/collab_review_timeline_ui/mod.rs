pub mod copy;
pub mod hit_test;
pub mod layout;
pub mod render;
pub mod state;

#[cfg(test)]
mod tests;

pub use copy::UI_COPY_CATALOG;
pub use hit_test::hit_test_collab_timeline;
pub use layout::{CollabTimelineLayout, compute_layout};
pub use render::{
    CollabTimelineColors, build_collab_timeline_commands, build_collab_timeline_view,
    count_collab_timeline_primitives,
};
pub use state::{
    COLLAB_REVIEW_TIMELINE_MAX_PRIMITIVES, CollabReviewTimelineView, CollabTimelineRenderStats,
    CollabTimelineUiCommand, CollabTimelineUiSnapshot, MAX_VISIBLE_PEERS, MAX_VISIBLE_PINS,
    PeerChipSnapshot, STATUS_APPROVED, STATUS_ARCHIVED, STATUS_CHANGES_REQUESTED, STATUS_OPEN,
    STATUS_RESOLVED, ThreadFilterTab, TimelineThreadPinSnapshot,
};

mod entity;
mod fields;
mod fields_entities;
mod fields_graph;
mod overlay;
mod types;

pub use entity::compute_project_diff;
pub use fields::compute_detailed_project_diff;
pub use overlay::build_diff_overlay_snapshot;
pub use types::{
    DetailedProjectDiff, DiffOverlaySnapshot, DiffSummary, EntityChange, FieldChange,
    GhostChangeKind, GhostClipOverlay, GhostNoteOverlay, GhostParamOverlay, ProjectDiff,
};

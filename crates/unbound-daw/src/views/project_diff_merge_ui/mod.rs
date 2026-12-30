pub mod branch_tree_panel;
pub mod copy;
pub mod render;
pub mod selective_merge_bar;
pub mod semantic_diff_table;
pub mod state;
pub mod theme_bridge;

#[cfg(test)]
mod tests;

pub use render::{build_project_diff_merge_view, count_project_diff_merge_primitives};
pub use state::{
    BranchNodeVm, DiffCategoryFilter, MAX_VISIBLE_BRANCHES, MAX_VISIBLE_DIFF_ROWS,
    MAX_VISIBLE_SELECTIVE_TRACKS, MergeStrategyChoice, PROJECT_DIFF_MERGE_MAX_PRIMITIVES,
    ProjectDiffMergeAction, ProjectDiffMergeRenderStats, ProjectDiffMergeUiState,
    SelectiveTrackRowVm, SemanticDiffRowVm,
};
pub use theme_bridge::ProjectDiffMergeColors;

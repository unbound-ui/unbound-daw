pub mod copy;
pub mod layout;
pub mod render;
pub mod state;

#[cfg(test)]
mod tests;

pub use copy::{
    OfflineReviewCopyCatalog, UI_COPY_CATALOG, all_catalog_entries, format_bundle_meta_zh,
    format_page_indicator_zh, format_summary_counts_zh,
};
pub use layout::{
    ColumnSpans, OfflineReviewLayout, compute_offline_review_layout, hit_test_offline_review,
    rect_contains_point,
};
pub use render::{
    Draw2dCommandList, OfflineReviewRenderStats, build_offline_review_bundle_commands,
    build_offline_review_bundle_commands_with_stats, build_offline_review_bundle_draw_list,
};
pub use state::{
    COMBINED_CLOUDSTEM_BUDGET_LIMIT, COMBINED_CLOUDSTEM_HARD_CEILING, FILTER_TAB_COUNT,
    MAX_DRAW2D_PRIMITIVES_W5, MAX_VISIBLE_ANNOTATION_ROWS, OfflineReviewAction,
    OfflineReviewBundleViewModel, OfflineReviewColors, ReviewAnnotationRowView, ReviewFilterStatus,
    W4_BUDGET_REFERENCE_PRIMITIVES,
};

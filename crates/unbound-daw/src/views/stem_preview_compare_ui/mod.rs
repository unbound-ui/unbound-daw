pub mod copy;
pub mod render;
pub mod state;

#[cfg(test)]
mod tests;

pub use copy::UI_COPY_CATALOG;
pub use render::{build_compare_commands, count_compare_primitives, render_stem_preview_compare};
pub use state::{
    CompareRenderStats, CompareSlotTab, MAX_PREVIEW_COMPARE_PRIMITIVES,
    MAX_VISIBLE_PREVIEW_REGIONS, MAX_VISIBLE_SNAPSHOT_ITEMS, PreviewRegionStrip,
    SnapshotIndicatorItem, StemPreviewCompareViewModel,
};

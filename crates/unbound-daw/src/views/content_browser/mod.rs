pub mod audition;
pub mod copy;
pub mod drag_drop;
pub mod filter;
pub mod state;
pub mod tree;
pub mod types;
pub mod view;

#[cfg(test)]
mod tests;

pub use audition::{
    AuditionController, AuditionStatus, DEFAULT_AUDITION_DURATION_MS, DEFAULT_AUDITION_VOLUME_DB,
    MAX_AUDITION_VOLUME_DB, MIN_AUDITION_VOLUME_DB,
};
pub use copy::UI_COPY_CATALOG;
pub use drag_drop::{
    ActiveDragSession, DropCompatibility, resolve_drop_action, resolve_quick_load_action,
    validate_drop_compatibility,
};
pub use filter::{BrowserFilterState, FavoritesStore, available_tags, filter_and_sort_items};
pub use state::{ContentBrowserViewState, apply_content_browser_action};
pub use tree::{BrowserTreeNode, VisibleTreeRow, build_category_tree, flatten_visible_tree};
pub use types::{
    BrowserDragPayload, BrowserDropTarget, BrowserItem, BrowserItemKind, BrowserItemSource,
    BrowserRootKind, BrowserSortOrder, ContentBrowserAction, ContentBrowserError, DemoSongMetadata,
    EmittedBrowserEvent, QuickLoadContext, TreeNavDirection, TreeNodeKey,
};
pub use view::{
    ContentBrowserViewportMetrics, build_audition_meter_commands, build_content_browser_view,
};

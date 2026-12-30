pub mod copy;
pub mod layout;
pub mod state;
pub mod types;
pub mod view;

#[cfg(test)]
mod tests;

pub use copy::{
    COPY_PANEL_TITLE, UI_COPY_CATALOG, facet_group_label, loop_kind_label, sort_order_label,
};
pub use layout::BrowserLayoutGeometry;
pub use state::SoundLibraryBrowserState;
pub use types::{
    BpmRangeFilter, BrowserAction, BrowserRowVm, DragPreviewState, FacetGroup, FacetOptionVm,
    FacetTreeGroupVm, LoopKindFilter, SmartCollectionVm, SortOrder, TagCapsuleVm,
};
pub use view::{MAX_BROWSER_FRAME_PRIMITIVES, build_sound_library_browser_view};

use unbound_ui::math::Rect;

use crate::views::studio_theme::ssot::DawThemeId;

pub fn count_sound_library_browser_primitives(
    state: &SoundLibraryBrowserState,
    rect: Rect,
    theme: DawThemeId,
) -> usize {
    build_sound_library_browser_view(state, rect, theme).len()
}

pub mod copy;
pub mod render;
pub mod state;

#[cfg(test)]
mod tests;

pub use copy::{UI_COPY_CATALOG, VersionLanesCopyCatalog, ui_copy_entries};
pub use render::{
    VersionLanesThemeColors, build_version_lanes_draw_commands, build_version_lanes_layout,
    handle_version_lanes_click,
};
pub use state::{
    MAX_VERSION_LANES_PRIMITIVES, MAX_VISIBLE_VERSION_ROWS, VersionLaneRow, VersionLanesAction,
    VersionLanesRect, VersionLanesRenderStats, VersionLanesViewState,
};

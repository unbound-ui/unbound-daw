pub mod copy;
pub mod draw;
pub mod layout;
pub mod state;
pub mod theme;

#[cfg(test)]
mod tests;

pub use copy::UI_COPY_CATALOG;
pub use draw::{
    KEY_LIVE_SETLIST_CANVAS, KEY_LIVE_SETLIST_ROOT, LiveSetlistConsoleMetrics,
    PRIMITIVE_BUDGET_CAP, build_live_setlist_console_view, render_live_setlist_console,
};
pub use layout::{
    CueChipGeometry, FilterTabGeometry, LiveSetlistConsoleLayout, SongRowGeometry, compute_layout,
    hit_test,
};
pub use state::{
    DEFAULT_CROSSFADE_MS, LiveSetlistConsoleAction, LiveSetlistConsoleState, MAX_VISIBLE_CUE_CHIPS,
    MAX_VISIBLE_SONG_ROWS, PreloadSlotState, SectionCueItem, SetlistFilter, SetlistSongItem,
    TransitionMode, sample_50_songs_state,
};
pub use theme::LiveSetlistConsolePalette;

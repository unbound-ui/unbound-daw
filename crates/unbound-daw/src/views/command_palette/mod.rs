pub mod cheatsheet_view;
pub mod copy;
pub mod fuzzy;
pub mod palette_view;
pub mod registry;
pub mod state;
pub mod types;

#[cfg(test)]
mod tests;

pub use cheatsheet_view::build_shortcuts_cheatsheet_overlay;
pub use copy::UI_COPY_CATALOG;
pub use fuzzy::{merge_spans, parse_prefix, score_entry, split_title_segments};
pub use palette_view::build_command_palette_overlay;
pub use registry::{
    CommandRegistry, build_cheatsheet_items, classify_shortcut_command, split_key_caps,
};
pub use state::CommandPaletteState;
pub use types::{
    CommandCategory, CommandEntry, CommandKeyInput, CommandMatch, CommandPaletteAction,
    CommandPaletteOutcome, CommandPaletteTarget, CommandPaletteViewportMetrics, HighlightSpan,
    KEY_CHEATSHEET_DIALOG, KEY_CHEATSHEET_OVERLAY, KEY_PALETTE_DIALOG, KEY_PALETTE_OVERLAY,
    KEY_PALETTE_RESULTS_LIST, KEY_PALETTE_RESULTS_SCROLL, KEY_PALETTE_SEARCH_INPUT, SearchPrefix,
    ShortcutCategory, ShortcutCheatsheetItem,
};

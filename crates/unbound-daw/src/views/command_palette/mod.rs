pub mod cheatsheet_view;
pub mod copy;
pub mod fuzzy;
pub mod palette_view;
pub mod registry;
pub mod state;
pub mod types;

#[cfg(test)]
mod tests;

use unbound_app::ViewBuilder;

pub use crate::views::command_palette::cheatsheet_view::{
    KEY_CHEATSHEET_CARD, KEY_CHEATSHEET_CLOSE_BTN, KEY_CHEATSHEET_LIST,
    KEY_CHEATSHEET_OVERLAY_ROOT, KEY_CHEATSHEET_SCROLL, build_shortcut_cheatsheet_overlay,
};
pub use crate::views::command_palette::copy::UI_COPY_CATALOG;
pub use crate::views::command_palette::fuzzy::{
    fuzzy_match_text, merge_spans, mru_bonus, parse_scoped_query, score_command,
    split_title_by_spans,
};
pub use crate::views::command_palette::palette_view::{
    KEY_PALETTE_CARD, KEY_PALETTE_CLOSE_BTN, KEY_PALETTE_FOOTER, KEY_PALETTE_OVERLAY_ROOT,
    KEY_PALETTE_RESULTS_LIST, KEY_PALETTE_RESULTS_SCROLL, build_command_palette_overlay,
};
pub use crate::views::command_palette::registry::{
    build_cheatsheet_entries, build_command_registry, build_default_command_registry,
    default_builtin_presets,
};
pub use crate::views::command_palette::state::{
    CommandPaletteState, KEY_CHEATSHEET_SEARCH_INPUT, KEY_PALETTE_SEARCH_INPUT,
    apply_command_palette_action, resolve_palette_text_input_field_kind,
};
pub use crate::views::command_palette::types::{
    CheatsheetCategory, CheatsheetEntry, CommandCategory, CommandEntry, CommandPaletteAction,
    CommandPaletteMode, CommandPaletteOutcome, CommandPaletteTarget, CommandPaletteViewportMetrics,
    CommandScopeFilter, FuzzyMatchResult, MatchSpan, PaletteFocusEffect, PaletteKeyInput,
    PaletteKeyModifiers, RankedCommand, SelectionMove,
};

pub fn build_command_palette_layer(
    state: &CommandPaletteState,
    metrics: CommandPaletteViewportMetrics,
    view: &mut ViewBuilder<'_>,
) {
    match state.mode {
        CommandPaletteMode::Closed => {}
        CommandPaletteMode::CommandSearch => {
            build_command_palette_overlay(state, metrics, view);
        }
        CommandPaletteMode::ShortcutCheatsheet => {
            build_shortcut_cheatsheet_overlay(state, metrics, view);
        }
    }
}

pub mod index;
pub mod matcher;
pub mod shortcuts;

#[cfg(test)]
mod tests;

pub use index::{
    CommandPaletteEntry, CommandPaletteQueryPort, CommercialCommandPaletteIndex,
    MAX_RECENT_HISTORY, PaletteActionTarget, PaletteHit, WorkspacePaneKind,
};
pub use matcher::score_palette_query;
pub use shortcuts::{ShortcutConflict, ShortcutConflictReport, audit_shortcut_table};

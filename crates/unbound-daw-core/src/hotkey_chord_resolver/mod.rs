pub mod conflict;
pub mod error;
pub mod model;
pub mod persistence;
pub mod resolver;

#[cfg(test)]
mod tests;

pub use conflict::detect_conflicts;
pub use error::HotkeyChordError;
pub use model::{
    BindingTarget, ChordConflict, ConflictKind, DEFAULT_CHORD_TIMEOUT_MS, GLOBAL_SCOPE,
    HOTKEY_CHORD_SCHEMA_VERSION, HOTKEY_CHORD_STORAGE_KEY, HotkeyBinding, KeyChord, KeyStroke,
    MAX_BINDINGS, MAX_CHORD_LEN, ModifierFlags, ResolveResult, normalize_key, normalize_scope,
};
pub use resolver::HotkeyChordResolver;

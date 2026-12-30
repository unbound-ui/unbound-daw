pub mod entity_index;
pub mod macros;
pub mod presets;
pub mod profile;
pub mod types;

pub use entity_index::{
    EntityKind, EntityLocation, EntitySearchHit, GlobalEntityIndex, IndexedEntity,
};
pub use macros::{
    ActionMacro, MAX_MACRO_CALL_DEPTH, MAX_MACRO_EXPANSION_STEPS, MAX_MACRO_STEPS, MIN_MACRO_STEPS,
    MacroExecutionPlan, MacroStep, default_sample_macros, expand_macro, validate_macro,
};
pub use presets::build_preset_bindings;
pub use profile::KeymapProfile;
pub use types::{
    BindingTarget, BuiltinCommandId, ConflictResolution, KEYMAP_SCHEMA_VERSION_V1, KeyBindingEntry,
    KeyChord, KeyCode, KeyConflict, KeyModifiers, KeyScope, KeymapError, KeymapPresetId, MacroId,
};

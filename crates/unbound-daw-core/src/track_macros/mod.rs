pub mod adapter;
pub mod eval;
pub mod ops;
pub mod types;
pub mod validate;

pub use adapter::{
    build_empty_track_macro_bank, convert_legacy_macro_bank, export_to_legacy_macro_bank,
    import_preset_macro_bank, resolve_target_node_for_param,
};
pub use eval::{
    apply_macro_curve, evaluate_track_macro_bank, evaluate_track_macro_binding_norm,
    evaluate_track_macro_binding_physical, evaluate_track_macro_slot,
};
pub use ops::{
    MacroHistory, apply_macro_command, compute_track_macros_diff, load_project_track_macros,
    redo_macro_record, store_project_track_macros, undo_macro_record,
};
pub use types::{
    EvaluatedTrackMacroTarget, MAX_BINDINGS_PER_MACRO, MAX_MACRO_NORM, MAX_MIDI_CC, MIN_MACRO_NORM,
    MacroCommand, MacroDiffAction, MacroDiffChange, MacroDiffSummary, MacroUndoRecord,
    PhysicalValueRange, ProjectTrackMacrosState, TRACK_MACRO_SLOT_COUNT,
    TRACK_MACROS_EXTENSION_KEY, TrackMacroBankSpec, TrackMacroBindingSpec, TrackMacroError,
    TrackMacroSlotSpec,
};
pub use validate::{
    validate_norm_value, validate_physical_range, validate_project_track_macros,
    validate_track_macro_bank, validate_track_macro_binding, validate_track_macro_slot,
};

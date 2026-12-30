pub mod catalog;
pub mod commands;
pub mod layout;
pub mod presets;
pub mod state;

#[cfg(test)]
mod tests;

pub use catalog::{
    InstrumentFamily, InstrumentRangeSpec, PitchZoneStatus, builtin_instrument_catalog,
    find_instrument_spec, instruments_by_family,
};
pub use commands::{
    OrchestralEnsembleCommand, OrchestralEnsembleHistory, OrchestralEnsembleUndoRecord,
    apply_ensemble_command,
};
pub use layout::{
    STAGE_X_MAX_METERS, STAGE_X_MIN_METERS, STAGE_Y_MAX_METERS, STAGE_Y_MIN_METERS,
    SeatingLayoutStyle, apply_seating_layout, clamp_stage_position, default_stage_position,
};
pub use presets::{OrchestralTemplatePreset, builtin_orchestral_presets, find_orchestral_preset};
pub use state::{
    ORCHESTRAL_CONDUCTOR_EXTENSION_KEY, OrchestralEnsembleError, OrchestralEnsembleState,
    SectionSlot, clear_ensemble_from_project, load_ensemble_from_project, save_ensemble_to_project,
};

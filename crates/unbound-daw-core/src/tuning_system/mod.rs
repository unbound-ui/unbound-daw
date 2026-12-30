pub mod error;
pub mod model;
pub mod presets;
pub mod table;

#[cfg(test)]
mod tests;

pub use error::TuningError;
pub use model::{
    DEFAULT_MIDDLE_MIDI_KEY, DEFAULT_REFERENCE_MIDI_KEY, MAX_CUSTOM_MILLI_HZ, MAX_MIDI_KEY_VALUE,
    MAX_REFERENCE_FREQ_HZ, MIN_CUSTOM_MILLI_HZ, MIN_REFERENCE_FREQ_HZ, PitchInterval,
    ReferencePitchPreset, TUNING_SYSTEM_EXTENSION_KEY, TUNING_SYSTEM_SCHEMA_VERSION,
    TuningCategory, TuningKeyboardMap, TuningScaleDefinition, TuningSystemState, load_from_project,
    save_to_project,
};
pub use presets::{BuiltinTuningPresetId, builtin_tuning_preset, builtin_tuning_presets};
pub use table::{TuningKeyEntry, TuningTable128};

pub mod material;
pub mod persistence;
pub mod presets;
pub mod topology;

#[cfg(test)]
mod tests;

pub use material::{MaterialMorphCoords, PhysicalMaterialPreset};
pub use persistence::{
    load_physical_modeling_state, save_physical_modeling_state, try_load_physical_modeling_state,
    try_save_physical_modeling_state,
};
pub use presets::{factory_physical_preset_by_id, factory_physical_presets};
pub use topology::{
    AcousticBodyKind, BodyResponseParams, ExciterKind, ExciterParams, FACTORY_PRESET_COUNT,
    MAX_ACTIVE_MODES, MAX_DECAY_SECONDS, MAX_EXCITATION_POSITION, MAX_LOW_CUT_HZ,
    MAX_MASTER_GAIN_DB, MAX_PICKUP_POSITION, MAX_PITCH_BEND_SEMITONES, MAX_POLYPHONY_LIMIT,
    MAX_RESONANCE_Q, MAX_TUNING_CENTS, MIN_ACTIVE_MODES, MIN_DECAY_SECONDS,
    MIN_EXCITATION_POSITION, MIN_LOW_CUT_HZ, MIN_MASTER_GAIN_DB, MIN_PICKUP_POSITION,
    MIN_POLYPHONY_LIMIT, MIN_RESONANCE_Q, MIN_TUNING_CENTS, PHYSICAL_MODELING_EXTRA_KEY,
    PHYSICAL_MODELING_SCHEMA_VERSION, PhysicalModelError, PhysicalModelPatch,
    PhysicalModelingProjectState, ResonatorKind, ResonatorParams,
};

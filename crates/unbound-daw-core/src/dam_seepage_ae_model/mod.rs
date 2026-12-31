pub mod analysis;
pub mod persistence;
pub mod types;

#[cfg(test)]
mod tests;

pub use analysis::{
    classify_dam_crack_mode, estimate_gutenberg_richter_b_value, estimate_seepage_flow_l_s,
    localize_microseismic_tdoa_3d,
};
pub use persistence::{
    fnv1a_64, load_from_extra_fields, save_to_extra_fields, seal_dam_model, validate_dam_model,
    verify_dam_model,
};
pub use types::{
    CrackModeKind, DAM_SEEPAGE_AE_EXTRA_KEY, DAM_SEEPAGE_AE_SCHEMA_VERSION,
    DEFAULT_CONCRETE_P_WAVE_MPS, DamAcousticSensor, DamMicroseismicEvent, DamSeepageAeModel,
    DamSeepageModelError, DamZoneKind, MAX_AE_EVENTS, MAX_DAM_SENSORS, SeepageAcousticReading,
};

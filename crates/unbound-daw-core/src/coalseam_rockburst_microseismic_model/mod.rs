mod codec;
mod model;
mod solver;

#[cfg(test)]
mod tests;

pub use codec::{
    fnv1a_64, load_from_extra_fields, save_to_extra_fields, seal_microseismic_model,
    verify_microseismic_model,
};
pub use model::{
    COALSEAM_MICROSEISMIC_EXTRA_KEY, COALSEAM_MODEL_SCHEMA_VERSION, CoalStrataZone,
    CoalseamModelError, CoalseamRockburstMicroseismicModel, FNV1A_64_OFFSET_BASIS, FNV1A_64_PRIME,
    GeophoneChannelSpec, MAX_MICROSEISMIC_EVENTS, MAX_WORKFACE_GEOPHONES, MicroseismicEventRecord,
    RockburstHazardGrade, RockburstPrecursorAssessment, StrataVelocityParams,
};
pub use solver::{
    assess_rockburst_hazard, estimate_gutenberg_richter_b_value, estimate_hypocentral_distance_m,
};

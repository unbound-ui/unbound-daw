mod codec;
mod spall_eval;
mod types;

#[cfg(test)]
mod tests;

pub use codec::{
    fnv1a_64, load_spall_model_from_extra_fields, save_spall_model_to_extra_fields,
    seal_spall_model, verify_spall_model,
};
pub use spall_eval::{classify_brick_spall_severity, compute_rotation_period_s};
pub use types::{
    BrickSpallAssessment, BrickSpallSeverity, FNV1A_64_OFFSET_BASIS, FNV1A_64_PRIME,
    KILN_BRICK_SPALL_EXTRA_KEY, KilnAcousticSensorNode, KilnGeometrySpec, KilnSpallModelError,
    KilnThermalZoneKind, MAX_KILN_SENSORS, MAX_KILN_ZONES, RotaryKilnBrickSpallModel,
};

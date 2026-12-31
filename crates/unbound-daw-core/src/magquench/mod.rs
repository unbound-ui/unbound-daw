pub mod codec;
pub mod quench_eval;
pub mod types;

#[cfg(test)]
mod tests;

pub use codec::{
    fnv1a_64, load_magquench_model_from_extra_fields, save_magquench_model_to_extra_fields,
    seal_magquench_model, verify_magquench_model,
};
pub use quench_eval::{classify_quench_risk, compute_felicity_ratio};
pub use types::{
    CryoAeSensorNode, FNV1A_64_OFFSET_BASIS, FNV1A_64_PRIME, MAGQUENCH_EXTRA_KEY, MAX_AE_SENSORS,
    MAX_COIL_SECTORS, MagnetCoilSpec, MagquenchAeModel, MagquenchModelError, QuenchRiskLevel,
    QuenchSectorAssessment, QuenchSourceKind,
};

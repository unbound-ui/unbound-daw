pub mod codec;
pub mod modal_solver;
pub mod rayleigh;
pub mod types;

#[cfg(test)]
mod tests;

pub use codec::fnv1a_64;
pub use modal_solver::{compute_hot_gas_sound_speed, solve_combustor_eigenmode};
pub use rayleigh::evaluate_rayleigh_stability;
pub use types::{
    AcousticEigenmodeSolution, AcousticModeFamily, COMBUSTOR_MODEL_EXTRA_KEY,
    COMBUSTOR_MODEL_SCHEMA_VERSION, CombustorArchitectureKind, CombustorGasGeometry,
    CombustorModelError, CombustorSensorChannel, CombustorThermoacousticModel, MAX_COMBUSTOR_MODES,
    MAX_COMBUSTOR_SENSORS, RayleighStabilityEvaluation, StabilityRegimeKind,
    ThermoacousticBandKind, TrackedCombustorModeSpec,
};

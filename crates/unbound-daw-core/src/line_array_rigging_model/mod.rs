mod coverage_sim;
mod persistence;
mod rigging_solver;
mod types;

#[cfg(test)]
mod tests;

pub use coverage_sim::{
    auto_optimize_splay_angles, iso9613_air_absorption_db_per_m, simulate_audience_coverage,
    speed_of_sound_mps,
};
pub use persistence::{decode_rigging_envelope, encode_rigging_envelope};
pub use rigging_solver::solve_rigging_mechanics;
pub use types::{
    AtmosphericCondition, AudiencePlaneSpec, CabinetFormatKind, CabinetSpec, CabinetWorldPose,
    CoverageProbeSample, CoverageSimulationReport, LINE_ARRAY_RIGGING_EXT_KEY,
    LINE_ARRAY_SCHEMA_VERSION, LineArrayRiggingDocument, LineArrayRiggingError, MAX_ARRAY_CABINETS,
    MAX_AUDIENCE_PLANES, MAX_COVERAGE_PROBES, PersistedRiggingEnvelope, RiggingMechanicalReport,
    RiggingSuspensionMode,
};

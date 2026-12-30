pub mod persistence;
pub mod polar_sim;
pub mod topology_solver;
pub mod types;

#[cfg(test)]
mod tests;

pub use persistence::{decode_sub_array_envelope, encode_sub_array_envelope};
pub use polar_sim::{compute_front_to_back_ratio_db, evaluate_polar_response};
pub use topology_solver::synthesize_sub_array_plan;
pub use types::{
    MAX_SUB_ELEMENTS, POLAR_ANGLE_BINS, PersistedSubArrayEnvelope, PolarBinResponse, PolaritySign,
    SUB_ARRAY_PLANNER_EXT_KEY, SUB_ARRAY_SCHEMA_VERSION, SubArrayPlanRequest, SubArrayPlannerError,
    SubArraySteeringPlan, SubArrayTopology, SubElementNode,
};

pub mod types;

#[cfg(test)]
mod tests;

pub use types::{
    CorrugationClass, FNV1A_64_OFFSET_BASIS, FNV1A_64_PRIME, MAX_CORRUGATION_BANDS,
    RAIL_WHEEL_FLAT_MODEL_EXTRA_KEY, RailCorrugationBand, RailWheelFlatCorrugationSnapshot,
    RailWheelModelError, WheelFlatImpactSample, WheelFlatSeverity, build_snapshot_with_checksum,
    classify_flat_severity, compute_wheel_rotation_interval_ms, fnv1a_64, verify_snapshot_checksum,
};

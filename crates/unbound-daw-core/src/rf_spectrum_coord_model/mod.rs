pub mod serialize;
pub mod solver;
pub mod types;

#[cfg(test)]
mod tests;

pub use serialize::{
    compute_plan_checksum, deserialize_rf_spectrum_plan, serialize_rf_spectrum_plan,
};
pub use solver::{
    compute_imd_products, default_region_bands, occupied_tv_channels, solve_spectrum_coordination,
    validate_plan_conflicts,
};
pub use types::{
    AssignedCarrier, CoordinationRequest, FrequencyBandKhz, ImdCollision, ImdOrder,
    RF_SPECTRUM_SCHEMA_KEY, RF_SPECTRUM_SCHEMA_VERSION, RF_STEP_KHZ, RegulatoryRegion,
    RfDeviceClass, RfSpectrumError, RfSpectrumPlan, SpectrumScanPoint, TvExclusionRange,
};

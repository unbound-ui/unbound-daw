pub mod codec;
pub mod convected_delay;
pub mod types;

#[cfg(test)]
mod tests;

pub use codec::fnv1a_64;
pub use convected_delay::{
    compute_convected_propagation_delay_s, ideal_air_sound_speed_m_s,
    solve_convected_steering_table,
};
pub use types::{
    AERO_ARRAY_MODEL_EXTRA_KEY, AERO_ARRAY_SCHEMA_VERSION, AcousticScanPoint, AeroArrayModelError,
    AeroMicElement, AeroWindtunnelArrayModel, ConvectedSteeringResult, MAX_AERO_MIC_CHANNELS,
    MAX_SCAN_GRID_POINTS, MicArrayTopology, TunnelSectionKind, WindTunnelFlowCondition,
};

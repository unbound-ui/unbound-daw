mod config;
mod convected_beamformer;
mod diagonal_removal;
mod processor;

#[cfg(test)]
mod tests;

pub use config::{
    AERO_DENORMAL_FLOOR, AeroBeamformDspConfig, AeroBeamformDspError, AeroBeamformTelemetry,
    MAX_AERO_DELAY_SAMPLES, MAX_AERO_RT_CHANNELS, REF_PRESSURE_PA,
};
pub use convected_beamformer::{
    convected_propagation_delay_samples, flush_output_sample, ring_read_index, sanitize_sample,
    sanitize_weight,
};
pub use diagonal_removal::{
    DiagonalRemovalStats, compute_diagonal_removal_stats, compute_tonal_prominence_db,
    pressure_rms_to_spl_db,
};
pub use processor::{AeroBeamformRtProcessor, process_offline_array};

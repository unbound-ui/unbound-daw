pub mod config;
pub mod filters;
pub mod processor;

#[cfg(test)]
mod tests;

pub use config::{
    MAGQUENCH_DENORMAL_FLOOR, MAGQUENCH_RT_MAX_FRAMES, MAGQUENCH_RT_SPECTRUM_BINS,
    MagquenchRtConfig, MagquenchRtDspError, MagquenchRtTelemetry,
};
pub use processor::MagquenchRtProcessor;

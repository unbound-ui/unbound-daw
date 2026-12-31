pub mod config;
pub mod filters;
pub mod processor;

#[cfg(test)]
mod tests;

pub use config::{
    KILN_DENORMAL_FLOOR, KILN_RT_MAX_FRAMES, KILN_RT_SPECTRUM_BINS, KilnRtDspConfig,
    KilnRtDspError, KilnRtTelemetry, validate_config,
};
pub use processor::KilnSpallBurnerRtProcessor;

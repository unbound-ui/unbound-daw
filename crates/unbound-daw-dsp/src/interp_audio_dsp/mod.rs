pub mod config;
pub mod crossfade;
pub mod feedback_notch;
pub mod processor;
pub mod shock_limiter;

#[cfg(test)]
mod tests;

pub use config::{
    DEFAULT_HPF_HZ, InterpDspConfig, InterpDspError, InterpDspMeterSnapshot, MAX_CROSSFADE_MS,
    MAX_NOTCH_BANDS, MonitorRouteTarget, NotchBandConfig,
};
pub use processor::InterpAudioProcessor;

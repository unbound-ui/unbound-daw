mod config;
mod filters;
mod processor;

pub use config::{
    InfrasoundDetectorConfig, MAX_ARRAY_CHANNELS, MAX_DELAY_BUFFER_LEN, MAX_RT_TRIGGER_CAPACITY,
    RtArrayTelemetry, RtInfrasoundTrigger, TriggerConfigError,
};
pub use processor::InfrasoundStaltaFkRt;

#[cfg(test)]
mod tests;

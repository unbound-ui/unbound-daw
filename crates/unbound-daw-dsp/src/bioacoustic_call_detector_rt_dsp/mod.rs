mod config;
mod detector;
mod filter;

pub use config::{
    CallDetectorConfig, CallEventClass, DetectorConfigError, MAX_CALL_BANDS, MAX_RT_EVENT_CAPACITY,
    RtCallEvent, RtSoundscapeTelemetry,
};
pub use detector::BioacousticCallDetectorRt;

#[cfg(test)]
mod tests;

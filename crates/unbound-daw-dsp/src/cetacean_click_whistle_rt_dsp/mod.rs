pub mod click_detector;
pub mod config;
pub mod moan_detector;
pub mod processor;

#[cfg(test)]
mod tests;

pub use config::{
    CetaceanPamDspConfig, CetaceanPamDspError, CetaceanPamTelemetry, PAM_BAND_COUNT,
    PAM_DENORMAL_FLOOR,
};
pub use processor::CetaceanClickWhistleRtProcessor;

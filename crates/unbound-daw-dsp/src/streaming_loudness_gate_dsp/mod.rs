pub mod analyzer;
pub mod isp_detector;
pub mod preflight;
pub mod targets;

#[cfg(test)]
mod tests;

pub use preflight::{
    DENORMAL_FLUSH_THRESHOLD, GateVerdict, MAX_PREFLIGHT_CHANNELS, MAX_SAMPLE_RATE_HZ,
    MIN_SAMPLE_RATE_HZ, PlatformGateStatus, PreflightDspError, PreflightMeasurementSnapshot,
    StreamingLoudnessPreflightKernel,
};
pub use targets::{
    ALL_STREAMING_PLATFORM_TARGETS, PlatformLoudnessSpec, PlatformNormalizationOutcome,
    StreamingPlatformTarget, evaluate_platform_outcome, platform_label_zh, platform_spec,
};

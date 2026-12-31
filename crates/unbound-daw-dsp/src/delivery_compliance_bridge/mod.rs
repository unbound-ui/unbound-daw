pub mod adapter;

#[cfg(test)]
mod tests;

pub use adapter::{
    ALL_TARGETS, BridgeError, BridgeMetricsSnapshot, BridgePlatformSpec, BridgePlatformTarget,
    BridgeReasonCode, BridgeVerdict, DC_WARNING_THRESHOLD, DENORMAL_FLUSH_THRESHOLD,
    DeliveryComplianceBridge, DeliveryComplianceReport, IspPeakLocator, LegacyCompliancePlatform,
    MAX_BRIDGE_CHANNELS, MAX_BRIDGE_SAMPLE_RATE_HZ, MAX_ISP_LOCATORS, MIN_BRIDGE_SAMPLE_RATE_HZ,
    PLATFORM_TARGET_COUNT, PlatformComplianceEntry, SILENCE_FLOOR_LINEAR,
};

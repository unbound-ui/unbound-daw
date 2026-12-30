pub mod crossover_lr4;
pub mod delay_line;
pub mod dual_limiter;
pub mod engine;
pub mod params;
pub mod peq_allpass;

pub use engine::FohSpeakerMgmtDsp;
pub use params::{
    FOH_DELAY_RING_CAPACITY, FOH_MAX_DELAY_MS, FOH_MAX_SAMPLE_RATE_HZ, FOH_PEQ_BANDS_PER_WAY,
    FOH_WAY_COUNT, FohDualLimiterConfig, FohPeqBandConfig, FohProcessorConfig,
    FohProcessorTelemetry, FohSpeakerDspError, FohWayConfig, FohWayRole, FohWayTelemetry,
    PeqFilterKind,
};

#[cfg(test)]
mod tests;

pub mod config;
pub mod filter;
pub mod processor;

pub use config::{
    ENVELOPE_RING_LEN, MAX_BLOCK_FRAMES, MAX_TRAIN_SPEED_MPS, MIN_FLAT_IMPACT_THRESHOLD,
    MIN_SAMPLE_RATE_HZ, MIN_TRACK_OFFSET_M, RailWaysideDopplerError, SPEED_OF_SOUND_MPS,
    SUBNORMAL_FLUSH_THRESHOLD, WaysideDopplerConfig, WaysideDopplerMetrics, sanitize_sample,
    validate_config,
};
pub use filter::BandpassEnvelopeFilter;
pub use processor::RailWaysideDopplerProcessor;

#[cfg(test)]
mod tests;

pub mod bridge;
pub mod filter;
pub mod phase_check;
pub mod ring_buffer;

#[cfg(test)]
mod tests;

pub use bridge::{
    DEFAULT_MAX_BLOCK_SIZE, DEFAULT_TELEMETRY_HOP_SAMPLES, SidechainBusConfig, SidechainBusError,
    SidechainBusProcessor, SidechainKeySourceBuffer, db_to_linear, linear_to_db,
};
pub use filter::{SidechainKeyFilter, evaluate_sidechain_filter_magnitude_db};
pub use phase_check::{
    ParallelBusMixer, ParallelPhaseReport, PhaseCoherenceStatus, check_parallel_phase_coherence,
};
pub use ring_buffer::{DuckingTelemetryFrame, DuckingTelemetryRing, TELEMETRY_RING_CAPACITY};

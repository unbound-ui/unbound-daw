pub mod config;
pub mod crossfade_switcher;
pub mod engine;
pub mod loudness_matcher;
pub mod phase_aligner;

#[cfg(test)]
mod tests;

pub use config::{
    AB_COMPARE_SLOT_COUNT, AbCompareDspError, AbMixCompareConfig, AbMixCompareTelemetry,
    DEFAULT_CROSSFADE_MS, MAX_LOUDNESS_TRIM_DB, MAX_PHASE_ALIGN_SAMPLES, MixAuditionMode,
    MixCompareSlot, PhaseAlignmentEstimate,
};
pub use engine::AbMixCompareEngine;
pub use phase_aligner::estimate_sample_delay_offset;

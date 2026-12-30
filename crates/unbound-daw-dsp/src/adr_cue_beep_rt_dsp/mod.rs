pub mod align_delay;
pub mod beep_gen;
pub mod gate_env;
pub mod types;

#[cfg(test)]
mod tests;

pub use align_delay::LipSyncAlignDelay;
pub use beep_gen::AdrCueBeepGenerator;
pub use gate_env::PreRollMuteEnvelope;
pub use types::{
    AdrBeepConfig, AdrDspError, CueBeepKind, DEFAULT_BEEP_DURATION_MS, DEFAULT_BEEP_FREQ_HZ,
    MAX_ALIGN_DELAY_SAMPLES, PreRollGateState,
};

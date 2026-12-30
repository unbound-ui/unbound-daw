pub mod config;
pub mod error;
pub mod lookahead;
pub mod multiband_ducker;
pub mod silence_vad;
pub mod telemetry;

pub use config::{
    AutoDuckingConfig, MAX_ATTACK_MS, MAX_BAND_WEIGHT, MAX_DUCK_DEPTH_DB, MAX_HOLD_MS,
    MAX_LOOKAHEAD_MS, MAX_RELEASE_MS, MAX_REOPEN_MARGIN_DB, MAX_SAMPLE_RATE_HZ,
    MAX_SILENCE_DURATION_MS, MAX_SILENCE_THRESHOLD_DBFS, MAX_THRESHOLD_DBFS, MIN_ATTACK_MS,
    MIN_BAND_WEIGHT, MIN_DUCK_DEPTH_DB, MIN_HOLD_MS, MIN_LOOKAHEAD_MS, MIN_RELEASE_MS,
    MIN_REOPEN_MARGIN_DB, MIN_SAMPLE_RATE_HZ, MIN_SILENCE_DURATION_MS, MIN_SILENCE_THRESHOLD_DBFS,
    MIN_THRESHOLD_DBFS, SilenceDetectorConfig, validate_sample_rate,
};
pub use error::AutoDuckingDspError;
pub use lookahead::LookaheadDelayLine;
pub use multiband_ducker::{CROSSOVER_LOW_MID_HZ, CROSSOVER_MID_HIGH_HZ, SmartSidechainDucker};
pub use silence_vad::{OfflineSilenceDetector, detect_silence_candidates_offline};
pub use telemetry::{AutoDuckingTelemetry, DuckingPhase, SilenceTrimCandidate};

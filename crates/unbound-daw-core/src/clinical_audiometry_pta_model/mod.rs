pub mod codec;
pub mod solver;
pub mod types;

#[cfg(test)]
mod tests;

pub use codec::fnv1a_64;
pub use solver::{compute_ear_pta_summary, convert_db_hl_to_db_spl};
pub use types::{
    ABG_CONDUCTIVE_THRESHOLD_DB, AUDIOMETRY_PTA_EXTRA_KEY, AUDIOMETRY_PTA_SCHEMA_VERSION,
    AudiometryPtaError, ClinicalAudiometryPtaModel, ConductionPath, EarAudiogram, EarPtaSummary,
    EarSide, HearingLossType, MAX_HEARING_LEVEL_DB_HL, MIN_HEARING_LEVEL_DB_HL, PTA4_FREQS_HZ,
    RetsplOffsetEntry, STANDARD_TEST_FREQS_HZ, ThresholdPoint, TransducerKind,
};

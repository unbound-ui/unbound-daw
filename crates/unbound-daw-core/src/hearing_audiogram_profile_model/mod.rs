pub mod codec;
pub mod error;
pub mod intelligibility;
pub mod prescription;
pub mod types;

#[cfg(test)]
mod tests;

pub use error::AudiogramModelError;
pub use intelligibility::evaluate_speech_intelligibility;
pub use prescription::solve_bilateral_wdrc_prescription;
pub use types::{
    AUDIOGRAM_BAND_COUNT, AUDIOGRAM_BAND_FREQS_HZ, AUDIOGRAM_EXTRA_FIELD_KEY,
    AUDIOGRAM_SCHEMA_VERSION, BandWdrcTarget, BilateralWdrcPrescription, EarAudiogramCurve,
    FittingFormula, HearingAudiogramProfile, HearingLossGrade, HearingProfileLibrary,
    ListeningPreviewMode, MAX_HEARING_PROFILES, MAX_HEARING_THRESHOLD_DB_HL,
    MIN_HEARING_THRESHOLD_DB_HL, SpeechIntelligibilityEvaluation, SpeechIntelligibilitySpec,
    TinnitusNotchSpec,
};

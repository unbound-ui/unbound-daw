pub mod codec;
pub mod error;
pub mod export;
pub mod types;
pub mod validator;

pub use error::AdCaptionModelError;
pub use export::{format_srt_timestamp, format_webvtt_timestamp};
pub use types::{
    AD_CAPTION_EXTRA_FIELD_KEY, AD_CAPTION_SCHEMA_VERSION, AudioDescriptionCaptionProject,
    CaptionCompliancePolicy, CaptionComplianceReport, CaptionCueEntry, CaptionExportFormat,
    CaptionTrackKind, CueComplianceIssue, CueComplianceIssueKind, CueSemanticTag, DEFAULT_MAX_CPS,
    DEFAULT_MAX_CUE_DURATION_MS, DEFAULT_MIN_CUE_DURATION_MS, DEFAULT_MIN_GAP_MS, MAX_CAPTION_CUES,
    MAX_SPEAKER_ROLES,
};
pub use validator::compute_cue_cps;

#[cfg(test)]
mod tests;

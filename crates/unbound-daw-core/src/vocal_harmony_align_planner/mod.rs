pub mod blob_segmenter;
pub mod error;
pub mod multitrack_align;
pub mod scale_harmony;
pub mod yin_mpm;

pub use blob_segmenter::{BlobSegmentConfig, PlannedPitchBlob, segment_pitch_blobs};
pub use error::PlannerError;
pub use multitrack_align::{
    MultitrackAlignPlan, MultitrackAlignRule, PlannedWarpAnchor, VocalTrackAnalysis,
    plan_multitrack_vocal_alignment,
};
pub use scale_harmony::{
    HarmonyArrangementPlan, HarmonyVoicePlanRule, PlannedHarmonyBlob, ScalePlanConfig,
    plan_scale_and_harmony,
};
pub use yin_mpm::{
    PitchAnalysisConfig, PitchContour, PitchContourFrame, extract_pitch_contour_yin_mpm,
};

#[cfg(test)]
mod tests;

use std::collections::BTreeSet;

pub const BREATH_TRIM_PLAN_SCHEMA_VERSION: u32 = 1;
pub const BREATH_TRIM_EXTRA_FIELD_KEY: &str = "podcast_breath_trim_planner_v1";
pub const MAX_TRIM_MARKERS: usize = 4096;
pub const MAX_PODCAST_TRACKS: usize = 16;
pub const MAX_CROSSFADE_MS: u32 = 500;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
pub enum TrimCandidateKind {
    Breath,
    MouthClick,
    LongSilence,
    RoomToneSpike,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum TrimAction {
    Attenuate,
    RippleTrim,
    Exempt,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct BreathTrimPolicy {
    pub detect_threshold_db: f32,
    pub attenuation_db: f32,
    pub min_gap_keep_ms: u32,
    pub max_silence_ms: u32,
    pub crossfade_ms: u32,
    pub preserve_speaker_overlap: bool,
    pub exempt_speaker_ids: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct TrimCandidateMarker {
    pub marker_id: u64,
    pub track_id: String,
    pub speaker_id: String,
    pub kind: TrimCandidateKind,
    pub start_ms: u64,
    pub end_ms: u64,
    pub peak_db: f32,
    pub confidence: f32,
    pub action: TrimAction,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct TrackLoudnessSnapshot {
    pub track_id: String,
    pub integrated_lufs: f32,
    pub true_peak_dbtp: f32,
    pub speech_ratio: f32,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct TrackGainRecommendation {
    pub track_id: String,
    pub recommended_gain_db: f32,
    pub predicted_lufs: f32,
    pub limiter_headroom_db: f32,
    pub compliant: bool,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct BreathTrimPlan {
    pub schema_version: u32,
    pub policy: BreathTrimPolicy,
    pub markers: Vec<TrimCandidateMarker>,
    pub total_saved_ms: u64,
}

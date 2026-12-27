use serde::{Deserialize, Serialize};

use crate::acoustic::{AcousticGateVerdict, DetailedAcousticReport, GateVerdictStatus};
use crate::diff::DiffOverlaySnapshot;
use crate::id::{PatchNodeId, PreviewSessionId, ProjectRevision, TrackId};
use crate::patch::ParamValue;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct AudioToPatchSessionId(u64);

impl AudioToPatchSessionId {
    pub const fn new(value: u64) -> Self {
        Self(value)
    }

    pub const fn get(self) -> u64 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReferenceWavSampleFormat {
    Pcm8,
    Pcm16,
    Pcm24,
    Pcm32,
    Float32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReferenceAudioMeta {
    pub file_name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_path: Option<String>,
    pub original_sample_rate_hz: u32,
    pub analysis_sample_rate_hz: u32,
    pub original_channels: u16,
    pub sample_format: ReferenceWavSampleFormat,
    pub bits_per_sample: u16,
    pub file_size_bytes: u64,
    pub frame_count: usize,
    pub duration_secs: f64,
    pub peak_dbfs: f64,
    pub rms_dbfs: f64,
    pub resampled: bool,
    pub downmixed_to_mono: bool,
    pub truncated: bool,
    pub detailed_report: DetailedAcousticReport,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AudioToPatchStage {
    #[default]
    Idle,
    AnalyzingReference,
    Optimizing,
    ReadyForReview,
    PreviewingCandidate,
    Applied,
    RolledBack,
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AudioToPatchPreviewMode {
    #[default]
    OriginalPatch,
    CandidatePatch,
    ReferenceAudio,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AudioToPatchParamDelta {
    pub node_id: PatchNodeId,
    pub param_key: String,
    pub before: ParamValue,
    pub after: ParamValue,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AudioToPatchCandidateView {
    pub candidate_index: usize,
    pub iteration: usize,
    pub distance: f64,
    pub baseline_distance: f64,
    pub improvement_ratio: f64,
    pub confidence: f64,
    pub gate_status: GateVerdictStatus,
    pub feasible: bool,
    pub param_changes: Vec<AudioToPatchParamDelta>,
    #[serde(default)]
    pub reference_band_levels: Vec<f32>,
    #[serde(default)]
    pub candidate_band_levels: Vec<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pitch_match_pct: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub brightness_match_pct: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub loudness_match_pct: Option<f32>,
    pub report: DetailedAcousticReport,
    pub verdict: AcousticGateVerdict,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct AudioToPatchProgress {
    pub completed_iterations: usize,
    pub max_iterations: usize,
    pub elapsed_render_secs: f64,
    pub max_total_render_secs: f64,
    pub current_distance: Option<f64>,
    pub best_distance: Option<f64>,
    pub best_confidence: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AudioToPatchSessionSnapshot {
    pub session_id: AudioToPatchSessionId,
    pub track_id: TrackId,
    pub base_revision: ProjectRevision,
    pub stage: AudioToPatchStage,
    pub preview_mode: AudioToPatchPreviewMode,
    pub preview_session_id: Option<PreviewSessionId>,
    pub reference: Option<ReferenceAudioMeta>,
    pub progress: AudioToPatchProgress,
    pub best_candidate: Option<AudioToPatchCandidateView>,
    pub candidates: Vec<AudioToPatchCandidateView>,
    pub diff_overlay: Option<DiffOverlaySnapshot>,
    pub stop_reason: Option<String>,
    pub error_code: Option<String>,
    pub error_message: Option<String>,
    pub applied_revision: Option<ProjectRevision>,
    pub rolled_back_to_revision: Option<ProjectRevision>,
}

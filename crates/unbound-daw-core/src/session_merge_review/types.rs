use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::id::TrackId;
use crate::timebase::Tick;

pub const SESSION_REVIEW_EXTENSION_KEY: &str = "session_review_v1";
pub const SESSION_REVIEW_SCHEMA_VERSION: u32 = 1;
pub const MAX_REVIEW_ANNOTATIONS: usize = 2048;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct AnnotationId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrackImportMask {
    pub midi_clips: bool,
    pub audio_clips: bool,
    pub automation_lanes: bool,
    pub mixer_gain_pan: bool,
    pub plugin_chain: bool,
    pub bus_sends: bool,
}

impl TrackImportMask {
    pub const fn all() -> Self {
        Self {
            midi_clips: true,
            audio_clips: true,
            automation_lanes: true,
            mixer_gain_pan: true,
            plugin_chain: true,
            bus_sends: true,
        }
    }

    pub const fn none() -> Self {
        Self {
            midi_clips: false,
            audio_clips: false,
            automation_lanes: false,
            mixer_gain_pan: false,
            plugin_chain: false,
            bus_sends: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct SelectiveImportReport {
    pub remapped_track_ids: BTreeMap<TrackId, TrackId>,
    pub imported_midi_clips: usize,
    pub imported_audio_clips: usize,
    pub imported_automation_lanes: usize,
    pub updated_existing_tracks: usize,
    pub created_new_tracks: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ConflictResolutionStrategy {
    KeepCurrent,
    TakeIncoming,
    CoexistNewTrack,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum MergeConflictDomain {
    TrackProperty,
    MidiClipNotes,
    AutomationLane,
    MixerGainPan,
    PluginChain,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SessionMergeConflict {
    pub conflict_id: String,
    pub track_id: TrackId,
    pub track_name: String,
    pub domain: MergeConflictDomain,
    pub field_path: String,
    pub base_summary: String,
    pub current_summary: String,
    pub incoming_summary: String,
    pub resolution: Option<ConflictResolutionStrategy>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ThreeWayMergePlan {
    pub auto_applied_tracks: Vec<TrackId>,
    pub conflicts: Vec<SessionMergeConflict>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct MergeExecutionReport {
    pub auto_applied_track_count: usize,
    pub resolved_keep_current: usize,
    pub resolved_take_incoming: usize,
    pub resolved_coexist_new_track: usize,
    pub created_coexist_track_ids: Vec<TrackId>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ReviewStatus {
    Open,
    InProgress,
    Resolved,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ReviewCategory {
    Arrangement,
    MixBalance,
    ToneEq,
    Vocal,
    Mastering,
    ClientNote,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NewReviewAnnotation {
    pub author_name: String,
    pub anchor_tick: Tick,
    pub end_tick: Option<Tick>,
    pub bar_beat_label: String,
    pub timecode_ms: u64,
    pub track_id: Option<TrackId>,
    pub alternative_label: Option<String>,
    pub category: ReviewCategory,
    pub body_text: String,
    pub tags: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReviewAnnotation {
    pub id: AnnotationId,
    pub author_name: String,
    pub anchor_tick: Tick,
    pub end_tick: Option<Tick>,
    pub bar_beat_label: String,
    pub timecode_ms: u64,
    pub track_id: Option<TrackId>,
    pub alternative_label: Option<String>,
    pub category: ReviewCategory,
    pub status: ReviewStatus,
    pub body_text: String,
    pub tags: BTreeSet<String>,
    pub revision_seq: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct ReviewFilterQuery {
    pub status: Option<ReviewStatus>,
    pub category: Option<ReviewCategory>,
    pub track_id: Option<TrackId>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct ReviewProgressSummary {
    pub total_count: usize,
    pub open_count: usize,
    pub in_progress_count: usize,
    pub resolved_count: usize,
    pub completion_percent_milli: u32,
    pub category_counts: BTreeMap<ReviewCategory, usize>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionReviewDocument {
    pub schema_version: u32,
    pub annotations: BTreeMap<AnnotationId, ReviewAnnotation>,
    pub next_annotation_id: u64,
    pub revision_counter: u64,
}

impl Default for SessionReviewDocument {
    fn default() -> Self {
        Self::new()
    }
}

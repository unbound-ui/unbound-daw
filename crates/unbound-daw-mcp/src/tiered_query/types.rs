use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use thiserror::Error;
use unbound_daw_core::id::{
    AudioClipId, AutomationLaneId, BusId, ClipId, NoteId, PatchNodeId, ProjectRevision, TrackId,
};
use unbound_daw_core::model::{BusKind, BusTarget};
use unbound_daw_core::sandbox::ProposalSlot;
use unbound_daw_core::timebase::TickRange;

#[derive(Debug, Error)]
pub enum TieredQueryError {
    #[error("response byte budget {actual} outside allowed range {min}..={max}")]
    BudgetOutOfRange {
        actual: usize,
        min: usize,
        max: usize,
    },
    #[error("invalid cursor '{0}'")]
    InvalidCursor(String),
    #[error("track slice limit {actual} exceeds maximum {max}")]
    TrackLimitExceeded { actual: usize, max: usize },
    #[error("clip window track_ids count {actual} outside allowed range 1..={max}")]
    ClipWindowTrackCountInvalid { actual: usize, max: usize },
    #[error("max_notes_per_clip {actual} exceeds maximum {max}")]
    NotesPerClipExceeded { actual: usize, max: usize },
    #[error("serialization failed: {0}")]
    Serialization(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BusOutlineNode {
    pub bus_id: BusId,
    pub name: String,
    pub kind: BusKind,
    pub output_target: BusTarget,
    pub mute: bool,
    pub solo: bool,
    pub routed_track_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SandboxSlotBadge {
    pub slot: ProposalSlot,
    pub title: String,
    pub step_count: usize,
    pub hunk_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProjectOutline {
    pub revision: ProjectRevision,
    pub state_hash: String,
    pub name: String,
    pub bpm_milli: u32,
    pub time_signature_numerator: u8,
    pub time_signature_denominator: u8,
    pub total_tracks: usize,
    pub frozen_tracks: usize,
    pub muted_tracks: usize,
    pub solo_tracks: usize,
    pub bus_count: usize,
    pub total_midi_clips: usize,
    pub total_audio_clips: usize,
    pub total_notes: usize,
    pub total_automation_lanes: usize,
    pub bus_topology: Vec<BusOutlineNode>,
    pub active_sandbox_slots: Vec<SandboxSlotBadge>,
    pub project_end_tick: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TrackProjectionMask {
    #[default]
    MixOnly,
    WithPatchKinds,
    WithClipHeaders,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TrackSliceFilter {
    #[serde(default)]
    pub bus_id: Option<BusId>,
    #[serde(default)]
    pub only_unfrozen: bool,
    #[serde(default)]
    pub mute_filter: Option<bool>,
    #[serde(default)]
    pub solo_filter: Option<bool>,
    #[serde(default)]
    pub name_contains: Option<String>,
    #[serde(default)]
    pub active_in_tick_range: Option<TickRange>,
    #[serde(default)]
    pub track_ids: Option<Vec<TrackId>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TrackSliceQuery {
    #[serde(default)]
    pub filter: TrackSliceFilter,
    #[serde(default)]
    pub projection: TrackProjectionMask,
    #[serde(default = "default_track_slice_limit")]
    pub limit: usize,
    #[serde(default)]
    pub cursor: Option<String>,
    #[serde(default)]
    pub max_bytes: Option<usize>,
}

const fn default_track_slice_limit() -> usize {
    16
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClipHeaderSummary {
    pub clip_id: u64,
    pub is_audio: bool,
    pub name: String,
    pub start_tick: u64,
    pub duration_ticks: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TrackSliceItem {
    pub track_id: TrackId,
    pub name: String,
    pub gain_db: f64,
    pub pan: f64,
    pub mute: bool,
    pub solo: bool,
    pub is_frozen: bool,
    pub output_target: BusTarget,
    pub midi_clip_count: usize,
    pub audio_clip_count: usize,
    pub note_count: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub patch_node_kinds: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clip_headers: Option<Vec<ClipHeaderSummary>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClipWindowQuery {
    pub track_ids: Vec<TrackId>,
    pub tick_range: TickRange,
    #[serde(default)]
    pub include_midi_notes: bool,
    #[serde(default = "default_max_notes_per_clip")]
    pub max_notes_per_clip: usize,
    #[serde(default = "default_true")]
    pub include_audio_clips: bool,
    #[serde(default)]
    pub include_automation_points: bool,
    #[serde(default)]
    pub include_patch_params: bool,
    #[serde(default)]
    pub cursor: Option<String>,
    #[serde(default)]
    pub max_bytes: Option<usize>,
}

const fn default_max_notes_per_clip() -> usize {
    128
}

const fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MidiNoteWindowItem {
    pub note_id: NoteId,
    pub start_offset: u64,
    pub duration_ticks: u64,
    pub pitch: u8,
    pub velocity: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MidiClipWindowItem {
    pub clip_id: ClipId,
    pub name: String,
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub total_notes: usize,
    pub notes_truncated: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<MidiNoteWindowItem>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AudioClipWindowItem {
    pub clip_id: AudioClipId,
    pub name: String,
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub gain_db: f64,
    pub muted: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AutomationPointWindowItem {
    pub lane_id: AutomationLaneId,
    pub tick: u64,
    pub value: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PatchParamSummary {
    pub node_id: PatchNodeId,
    pub kind: String,
    pub bypass: bool,
    pub params: BTreeMap<String, serde_json::Value>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClipWindowItem {
    pub track_id: TrackId,
    pub track_name: String,
    pub midi_clips: Vec<MidiClipWindowItem>,
    pub audio_clips: Vec<AudioClipWindowItem>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub automation_points: Vec<AutomationPointWindowItem>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub patch_params: Vec<PatchParamSummary>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RevisionDeltaQuery {
    pub since_revision: ProjectRevision,
    #[serde(default)]
    pub cursor: Option<String>,
    #[serde(default = "default_max_delta_events")]
    pub max_events: usize,
    #[serde(default)]
    pub max_bytes: Option<usize>,
}

const fn default_max_delta_events() -> usize {
    64
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeltaEntityKind {
    ProjectMeta,
    Track,
    MidiClip,
    AudioClip,
    Bus,
    AutomationLane,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeltaEntityRecord {
    pub kind: DeltaEntityKind,
    pub entity_id: String,
    pub change: String,
    pub summary: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RevisionDeltaPage {
    pub from_revision: ProjectRevision,
    pub to_revision: ProjectRevision,
    pub resync_required: bool,
    pub changed_entities: Vec<DeltaEntityRecord>,
    pub total_events: usize,
    pub truncated_by_budget: bool,
    pub budget_bytes: usize,
    pub actual_bytes: usize,
    pub has_more: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_cursor: Option<String>,
}

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::automation::AutomationTarget;
use crate::id::{AutomationLaneId, BusId, ClipId, NoteId, PatchNodeId, TrackId};

pub const PROJECT_ALTERNATIVES_EXTENSION_KEY: &str = "project_alternatives_v1";
pub const PROJECT_ALTERNATIVES_SCHEMA_VERSION: u32 = 1;
pub const MAX_ALTERNATIVE_BRANCHES: usize = 64;
pub const MAX_SNAPSHOTS_PER_BRANCH: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct AlternativeId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct SnapshotId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum AlternativeKind {
    Arrangement,
    RadioEdit,
    Instrumental,
    MixRevision,
    Custom,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SharedTrackBlob {
    pub content_sha256: String,
    pub track_id: TrackId,
    pub canonical_json: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectSnapshotNode {
    pub id: SnapshotId,
    pub parent_id: Option<SnapshotId>,
    pub branch_id: AlternativeId,
    pub label_zh: String,
    pub notes_zh: String,
    pub tags: BTreeSet<String>,
    pub created_seq: u64,
    pub header_sha256: String,
    pub track_hashes: BTreeMap<TrackId, String>,
    pub bus_hashes: BTreeMap<BusId, String>,
    pub tempo_map_sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AlternativeBranch {
    pub id: AlternativeId,
    pub name_zh: String,
    pub kind: AlternativeKind,
    pub base_snapshot_id: Option<SnapshotId>,
    pub head_snapshot_id: Option<SnapshotId>,
    pub description_zh: String,
    pub archived: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProjectAlternativesDocument {
    pub schema_version: u32,
    pub active_branch_id: AlternativeId,
    pub active_snapshot_id: Option<SnapshotId>,
    pub branches: BTreeMap<AlternativeId, AlternativeBranch>,
    pub snapshots: BTreeMap<SnapshotId, ProjectSnapshotNode>,
    pub track_blobs: BTreeMap<String, SharedTrackBlob>,
    pub header_blobs: BTreeMap<String, String>,
    pub bus_blobs: BTreeMap<String, String>,
    pub tempo_blobs: BTreeMap<String, String>,
    pub next_id_seq: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum TrackDiffKind {
    Added,
    Removed,
    Renamed,
    StateChanged,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrackDiffEntry {
    pub track_id: TrackId,
    pub kind: TrackDiffKind,
    pub from_name: Option<String>,
    pub to_name: Option<String>,
    pub detail_zh: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum MidiNoteDiffKind {
    Added,
    Removed,
    Modified,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MidiNoteDiffEntry {
    pub track_id: TrackId,
    pub clip_id: ClipId,
    pub note_id: NoteId,
    pub kind: MidiNoteDiffKind,
    pub delta_pitch: i16,
    pub delta_velocity: i16,
    pub delta_start_tick: i64,
    pub delta_duration_tick: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum AutomationDiffKind {
    LaneAdded,
    LaneRemoved,
    PointsChanged,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AutomationDiffEntry {
    pub lane_id: AutomationLaneId,
    pub target: AutomationTarget,
    pub kind: AutomationDiffKind,
    pub changed_point_count: usize,
    pub max_abs_value_delta: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum MixerChainDiffKind {
    TrackGainChanged,
    TrackPanChanged,
    SendChanged,
    PluginNodeAdded,
    PluginNodeRemoved,
    PluginParamChanged,
    PluginTopologyChanged,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MixerChainDiffEntry {
    pub track_id: TrackId,
    pub node_id: Option<PatchNodeId>,
    pub kind: MixerChainDiffKind,
    pub field_key: String,
    pub from_value: String,
    pub to_value: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct SemanticDiffSummary {
    pub track_change_count: usize,
    pub midi_note_change_count: usize,
    pub automation_change_count: usize,
    pub mixer_chain_change_count: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SemanticProjectDiff {
    pub from_snapshot: SnapshotId,
    pub to_snapshot: SnapshotId,
    pub track_changes: Vec<TrackDiffEntry>,
    pub midi_note_changes: Vec<MidiNoteDiffEntry>,
    pub automation_changes: Vec<AutomationDiffEntry>,
    pub mixer_chain_changes: Vec<MixerChainDiffEntry>,
    pub summary: SemanticDiffSummary,
}

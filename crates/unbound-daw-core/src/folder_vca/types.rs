use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::automation::AutomationCurve;
use crate::id::TrackId;
use crate::model::{GainDb, MAX_TRACK_COLOR_INDEX, MAX_TRACK_GAIN_DB, MIN_TRACK_GAIN_DB};
use crate::patch::NonEmptyString;
use crate::timebase::Tick;

pub const FOLDER_VCA_EXTENSION_KEY: &str = "folder_vca_v1";
pub const MAX_FOLDER_COLOR_INDEX: u8 = MAX_TRACK_COLOR_INDEX;
pub const MAX_VCA_COLOR_INDEX: u8 = MAX_TRACK_COLOR_INDEX;
pub const MIN_VCA_GAIN_DB: f64 = MIN_TRACK_GAIN_DB;
pub const MAX_VCA_GAIN_DB: f64 = MAX_TRACK_GAIN_DB;

fn default_true() -> bool {
    true
}

fn default_next_id() -> u64 {
    1
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct TrackFolderId(u64);

impl TrackFolderId {
    pub const fn new(value: u64) -> Self {
        Self(value)
    }

    pub const fn get(self) -> u64 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct VcaGroupId(u64);

impl VcaGroupId {
    pub const fn new(value: u64) -> Self {
        Self(value)
    }

    pub const fn get(self) -> u64 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", content = "id", rename_all = "snake_case")]
pub enum FolderMember {
    Track(TrackId),
    Folder(TrackFolderId),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrackFolder {
    pub id: TrackFolderId,
    pub name: NonEmptyString,
    #[serde(default)]
    pub color_index: u8,
    #[serde(default)]
    pub collapsed: bool,
    #[serde(default)]
    pub parent_folder_id: Option<TrackFolderId>,
    #[serde(default)]
    pub members: Vec<FolderMember>,
    #[serde(default, flatten)]
    pub extra_fields: BTreeMap<String, serde_json::Value>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VcaAutomationPoint {
    pub tick: Tick,
    pub gain_db: GainDb,
    #[serde(default)]
    pub curve: AutomationCurve,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VcaAutomationLane {
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub points: Vec<VcaAutomationPoint>,
    #[serde(default, flatten)]
    pub extra_fields: BTreeMap<String, serde_json::Value>,
}

impl Default for VcaAutomationLane {
    fn default() -> Self {
        Self {
            enabled: true,
            points: Vec::new(),
            extra_fields: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VcaGroup {
    pub id: VcaGroupId,
    pub name: NonEmptyString,
    #[serde(default)]
    pub color_index: u8,
    pub master_gain_db: GainDb,
    #[serde(default)]
    pub muted: bool,
    #[serde(default)]
    pub soloed: bool,
    #[serde(default)]
    pub member_track_ids: Vec<TrackId>,
    #[serde(default)]
    pub automation_lane: Option<VcaAutomationLane>,
    #[serde(default, flatten)]
    pub extra_fields: BTreeMap<String, serde_json::Value>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectFolderVcaState {
    #[serde(default)]
    pub folders: BTreeMap<TrackFolderId, TrackFolder>,
    #[serde(default)]
    pub vca_groups: BTreeMap<VcaGroupId, VcaGroup>,
    #[serde(default = "default_next_id")]
    pub next_folder_id: u64,
    #[serde(default = "default_next_id")]
    pub next_vca_id: u64,
    #[serde(default, flatten)]
    pub extra_fields: BTreeMap<String, serde_json::Value>,
}

impl Default for ProjectFolderVcaState {
    fn default() -> Self {
        Self {
            folders: BTreeMap::new(),
            vca_groups: BTreeMap::new(),
            next_folder_id: 1,
            next_vca_id: 1,
            extra_fields: BTreeMap::new(),
        }
    }
}

impl ProjectFolderVcaState {
    pub fn is_empty(&self) -> bool {
        self.folders.is_empty() && self.vca_groups.is_empty()
    }

    pub fn allocate_folder_id(&mut self) -> Result<TrackFolderId, FolderVcaError> {
        let mut candidate = self.next_folder_id.max(1);
        while self.folders.contains_key(&TrackFolderId::new(candidate)) {
            candidate = candidate.checked_add(1).ok_or(FolderVcaError::IdOverflow)?;
        }
        self.next_folder_id = candidate.checked_add(1).ok_or(FolderVcaError::IdOverflow)?;
        Ok(TrackFolderId::new(candidate))
    }

    pub fn allocate_vca_id(&mut self) -> Result<VcaGroupId, FolderVcaError> {
        let mut candidate = self.next_vca_id.max(1);
        while self.vca_groups.contains_key(&VcaGroupId::new(candidate)) {
            candidate = candidate.checked_add(1).ok_or(FolderVcaError::IdOverflow)?;
        }
        self.next_vca_id = candidate.checked_add(1).ok_or(FolderVcaError::IdOverflow)?;
        Ok(VcaGroupId::new(candidate))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FolderSummaryClipKind {
    Midi,
    Audio,
    Mixed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FolderSummarySegment {
    pub start_tick: Tick,
    pub end_tick: Tick,
    pub color_indices: Vec<u8>,
    pub track_ids: Vec<TrackId>,
    pub clip_count: usize,
    pub kind: FolderSummaryClipKind,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FolderSummaryOverview {
    pub folder_id: TrackFolderId,
    pub descendant_track_ids: Vec<TrackId>,
    pub total_clip_count: usize,
    pub segments: Vec<FolderSummarySegment>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EffectiveTrackVcaState {
    pub track_id: TrackId,
    pub tick: Tick,
    pub track_base_gain_db: f64,
    pub vca_offset_db: f64,
    pub effective_gain_db: f64,
    pub effective_linear_gain: f64,
    pub muted_by_self: bool,
    pub muted_by_vca: bool,
    pub soloed_by_self: bool,
    pub soloed_by_vca: bool,
    pub audible: bool,
    pub contributing_vca_ids: Vec<VcaGroupId>,
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum FolderVcaError {
    #[error("track folder {} not found", .0.get())]
    FolderNotFound(TrackFolderId),
    #[error("duplicate track folder id {}", .0.get())]
    DuplicateFolderId(TrackFolderId),
    #[error("track folder hierarchy cycle detected: {cycle_path:?}")]
    FolderCycleDetected { cycle_path: Vec<TrackFolderId> },
    #[error("duplicate member {member:?} in folder {}", folder_id.get())]
    DuplicateFolderMember {
        folder_id: TrackFolderId,
        member: FolderMember,
    },
    #[error("track {} already belongs to folder {}", track_id.get(), existing_folder_id.get())]
    TrackAlreadyInFolder {
        track_id: TrackId,
        existing_folder_id: TrackFolderId,
    },
    #[error("folder {} parent mismatch: expected {expected_parent:?}, found {actual_parent:?}", child_id.get())]
    FolderParentMismatch {
        child_id: TrackFolderId,
        expected_parent: Option<TrackFolderId>,
        actual_parent: Option<TrackFolderId>,
    },
    #[error("vca group {} not found", .0.get())]
    VcaGroupNotFound(VcaGroupId),
    #[error("duplicate vca group id {}", .0.get())]
    DuplicateVcaGroupId(VcaGroupId),
    #[error("duplicate member track {} in vca group {}", track_id.get(), vca_id.get())]
    DuplicateVcaMember {
        vca_id: VcaGroupId,
        track_id: TrackId,
    },
    #[error("track {} not found", .0.get())]
    TrackNotFound(TrackId),
    #[error("color_index {color_index} exceeds maximum {MAX_FOLDER_COLOR_INDEX}")]
    InvalidColorIndex { color_index: u8 },
    #[error("invalid automation point: {reason}")]
    InvalidAutomationPoint { reason: String },
    #[error("invalid folder_vca_v1 extension payload: {reason}")]
    InvalidExtensionPayload { reason: String },
    #[error("project revision overflow")]
    RevisionOverflow,
    #[error("identifier allocator overflow")]
    IdOverflow,
}

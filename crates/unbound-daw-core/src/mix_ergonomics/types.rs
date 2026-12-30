use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::id::{BusId, IdError, SendId, TrackId};
use crate::model::{
    BusTarget, GainDb, MAX_TRACK_GAIN_DB, MAX_TRACK_PAN, MIN_TRACK_GAIN_DB, MIN_TRACK_PAN,
    ModelError, Pan, Project, SendTap,
};
use crate::patch::{FiniteF64, NonEmptyString, ValueError};

pub const MIX_ERGONOMICS_EXTENSION_KEY: &str = "mix_ergonomics";
pub const TRACK_FX_BYPASS_EXTENSION_KEY: &str = "mix_fx_bypassed";
pub const MAX_LINK_GROUPS: usize = 16;
pub const MAX_MIX_SNAPSHOTS: usize = 16;
pub const DEFAULT_QUICK_SNAPSHOT_SLOTS: usize = 4;
pub const MAX_LOUDNESS_COMPENSATION_DB: f64 = 18.0;
pub const DEFAULT_SNAPSHOT_RAMP_MS: f64 = 15.0;
pub const MIN_SNAPSHOT_RAMP_MS: f64 = 2.0;
pub const MAX_SNAPSHOT_RAMP_MS: f64 = 200.0;
pub const LINK_GROUP_COLOR_COUNT: u8 = 12;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct LinkGroupId(pub u32);

impl LinkGroupId {
    pub const fn new(raw: u32) -> Self {
        Self(raw)
    }

    pub const fn get(self) -> u32 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PanLinkMode {
    #[default]
    SameDirection,
    Mirrored,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct LinkAttributes {
    pub gain: bool,
    pub pan: bool,
    pub pan_mode: PanLinkMode,
    pub mute: bool,
    pub solo: bool,
    pub record_arm: bool,
    pub sends: bool,
    pub edit_phase_lock: bool,
}

impl LinkAttributes {
    pub const fn all_mix() -> Self {
        Self {
            gain: true,
            pan: true,
            pan_mode: PanLinkMode::SameDirection,
            mute: true,
            solo: true,
            record_arm: false,
            sends: true,
            edit_phase_lock: false,
        }
    }

    pub const fn fader_only() -> Self {
        Self {
            gain: true,
            pan: false,
            pan_mode: PanLinkMode::SameDirection,
            mute: false,
            solo: false,
            record_arm: false,
            sends: false,
            edit_phase_lock: false,
        }
    }

    pub const fn mirrored_stereo_pair() -> Self {
        Self {
            gain: true,
            pan: true,
            pan_mode: PanLinkMode::Mirrored,
            mute: true,
            solo: true,
            record_arm: false,
            sends: true,
            edit_phase_lock: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MixLinkGroup {
    pub id: LinkGroupId,
    pub name: NonEmptyString,
    pub color_index: u8,
    pub enabled: bool,
    pub temporary: bool,
    pub attributes: LinkAttributes,
    pub members: BTreeSet<TrackId>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FaderDragAnchor {
    pub anchor_track_id: TrackId,
    pub initial_gains_db: BTreeMap<TrackId, f64>,
    pub cumulative_delta_db: f64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SendSnapshotState {
    pub target_bus: BusId,
    pub gain_db: GainDb,
    pub tap: SendTap,
    pub enabled: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrackMixSnapshot {
    pub gain_db: GainDb,
    pub pan: Pan,
    pub mute: bool,
    pub solo: bool,
    pub output_target: BusTarget,
    pub sends: BTreeMap<SendId, SendSnapshotState>,
    pub fx_bypassed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BusMixSnapshot {
    pub gain_db: GainDb,
    pub pan: Pan,
    pub mute: bool,
    pub solo: bool,
    pub output_target: BusTarget,
    pub fx_bypassed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MixSnapshot {
    pub slot: u8,
    pub label: NonEmptyString,
    pub tracks: BTreeMap<TrackId, TrackMixSnapshot>,
    pub buses: BTreeMap<BusId, BusMixSnapshot>,
    pub strip_order: Vec<TrackId>,
    pub reference_lufs: Option<FiniteF64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(tag = "kind", content = "tracks", rename_all = "snake_case")]
pub enum RecallScope {
    #[default]
    All,
    LevelsAndPan,
    SendsOnly,
    SelectedTracksOnly(BTreeSet<TrackId>),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TransitionRampSample {
    pub step_index: usize,
    pub progress: f64,
    pub gain_db: f64,
    pub pan: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TrackTransitionPlan {
    pub track_id: TrackId,
    pub from_gain_db: f64,
    pub to_gain_db: f64,
    pub from_pan: f64,
    pub to_pan: f64,
    pub ramp_ms: f64,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct SoloMuteClearMemory {
    pub saved_solo_tracks: BTreeSet<TrackId>,
    pub saved_solo_buses: BTreeSet<BusId>,
    pub saved_mute_tracks: BTreeSet<TrackId>,
    pub saved_mute_buses: BTreeSet<BusId>,
}

impl SoloMuteClearMemory {
    pub fn has_saved_solo(&self) -> bool {
        !self.saved_solo_tracks.is_empty() || !self.saved_solo_buses.is_empty()
    }

    pub fn has_saved_mute(&self) -> bool {
        !self.saved_mute_tracks.is_empty() || !self.saved_mute_buses.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProjectMixErgonomicsState {
    pub link_groups: BTreeMap<LinkGroupId, MixLinkGroup>,
    pub next_link_group_id: u32,
    pub clutch_active: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_drag_anchor: Option<FaderDragAnchor>,
    pub snapshots: BTreeMap<u8, MixSnapshot>,
    pub active_snapshot_slot: Option<u8>,
    pub previous_snapshot_slot: Option<u8>,
    pub loudness_match_enabled: bool,
    pub last_compensation_db: f64,
    pub recall_scope: RecallScope,
    pub ramp_ms: f64,
    pub strip_order: Vec<TrackId>,
    pub clear_memory: SoloMuteClearMemory,
}

impl Default for ProjectMixErgonomicsState {
    fn default() -> Self {
        Self {
            link_groups: BTreeMap::new(),
            next_link_group_id: 1,
            clutch_active: false,
            active_drag_anchor: None,
            snapshots: BTreeMap::new(),
            active_snapshot_slot: None,
            previous_snapshot_slot: None,
            loudness_match_enabled: true,
            last_compensation_db: 0.0,
            recall_scope: RecallScope::All,
            ramp_ms: DEFAULT_SNAPSHOT_RAMP_MS,
            strip_order: Vec::new(),
            clear_memory: SoloMuteClearMemory::default(),
        }
    }
}

impl ProjectMixErgonomicsState {
    pub fn new_for_project(project: &Project) -> Self {
        let mut state = Self::default();
        state.sync_strip_order(project);
        state
    }

    pub fn sync_strip_order(&mut self, project: &Project) {
        self.strip_order
            .retain(|id| project.tracks.contains_key(id));
        for track_id in project.tracks.keys() {
            if !self.strip_order.contains(track_id) {
                self.strip_order.push(*track_id);
            }
        }
    }

    pub fn active_groups_for_track(&self, track_id: TrackId) -> Vec<&MixLinkGroup> {
        self.link_groups
            .values()
            .filter(|group| group.enabled && group.members.contains(&track_id))
            .collect()
    }

    pub fn primary_group_for_track(&self, track_id: TrackId) -> Option<&MixLinkGroup> {
        self.link_groups
            .values()
            .find(|group| group.members.contains(&track_id))
    }

    pub fn linked_peers_for_track(&self, track_id: TrackId) -> BTreeSet<TrackId> {
        let mut peers = BTreeSet::new();
        for group in self.active_groups_for_track(track_id) {
            for member in &group.members {
                peers.insert(*member);
            }
        }
        peers
    }
}

#[derive(Debug, Error)]
pub enum MixErgonomicsError {
    #[error("link group limit reached (max {MAX_LINK_GROUPS})")]
    MaxLinkGroupsReached,
    #[error("link group not found: {0:?}")]
    LinkGroupNotFound(LinkGroupId),
    #[error("invalid color index {0}, must be < {LINK_GROUP_COLOR_COUNT}")]
    InvalidColorIndex(u8),
    #[error("invalid snapshot slot {0}, must be < {MAX_MIX_SNAPSHOTS}")]
    InvalidSlotIndex(u8),
    #[error("snapshot slot {0} is empty")]
    SnapshotSlotEmpty(u8),
    #[error("no comparison snapshot available for A/B toggle")]
    NoAbComparisonTarget,
    #[error("track not found: {0:?}")]
    TrackNotFound(TrackId),
    #[error("bus not found: {0:?}")]
    BusNotFound(BusId),
    #[error("bus routing cycle detected: {source_bus:?} -> {target_bus:?}")]
    BusCycleDetected {
        source_bus: BusId,
        target_bus: BusId,
    },
    #[error("empty selection for batch operation")]
    EmptySelection,
    #[error("non-finite or out-of-range gain delta: {0}")]
    InvalidGainDelta(f64),
    #[error("non-finite pan delta: {0}")]
    InvalidPanDelta(f64),
    #[error(
        "invalid ramp duration {0} ms (must be in {MIN_SNAPSHOT_RAMP_MS}..={MAX_SNAPSHOT_RAMP_MS})"
    )]
    InvalidRampMs(f64),
    #[error("invalid reorder target index {index} for length {len}")]
    InvalidReorderIndex { index: usize, len: usize },
    #[error("id allocation failed: {0}")]
    Id(#[from] IdError),
    #[error("model error: {0}")]
    Model(#[from] ModelError),
    #[error("value error: {0}")]
    Value(#[from] ValueError),
    #[error("serialization error: {0}")]
    Serialize(#[from] serde_json::Error),
}

#[derive(Debug, Clone, PartialEq)]
pub enum MixErgonomicsCommand {
    CreateLinkGroup {
        name: NonEmptyString,
        color_index: u8,
        temporary: bool,
        attributes: LinkAttributes,
        members: BTreeSet<TrackId>,
    },
    DeleteLinkGroup {
        group_id: LinkGroupId,
    },
    SetLinkGroupEnabled {
        group_id: LinkGroupId,
        enabled: bool,
    },
    SetLinkGroupAttributes {
        group_id: LinkGroupId,
        attributes: LinkAttributes,
    },
    SetLinkGroupMembers {
        group_id: LinkGroupId,
        members: BTreeSet<TrackId>,
    },
    SetClutchActive {
        active: bool,
    },
    BeginLinkedFaderDrag {
        anchor_track_id: TrackId,
    },
    ApplyLinkedFaderDelta {
        anchor_track_id: TrackId,
        delta_db: f64,
    },
    EndLinkedFaderDrag,
    ApplyLinkedPanDelta {
        anchor_track_id: TrackId,
        delta_pan: f64,
    },
    ApplyLinkedMute {
        anchor_track_id: TrackId,
        mute: bool,
    },
    ApplyLinkedSolo {
        anchor_track_id: TrackId,
        solo: bool,
    },
    ApplyLinkedRecordArm {
        anchor_track_id: TrackId,
        armed: bool,
    },
    ApplyLinkedSendDelta {
        anchor_track_id: TrackId,
        target_bus: BusId,
        delta_db: f64,
    },
    ReorderChannelStrip {
        track_id: TrackId,
        target_index: usize,
    },
    ReorderChannelStripsBatch {
        track_ids: Vec<TrackId>,
        target_index: usize,
    },
    CaptureSnapshot {
        slot: u8,
        label: NonEmptyString,
        reference_lufs: Option<FiniteF64>,
    },
    DeleteSnapshot {
        slot: u8,
    },
    RecallSnapshot {
        slot: u8,
        scope: RecallScope,
    },
    ToggleAbSnapshot,
    SetLoudnessMatchEnabled {
        enabled: bool,
    },
    SetSnapshotRampMs {
        ramp_ms: f64,
    },
    BatchAssignOutputBus {
        track_ids: Vec<TrackId>,
        bus_ids: Vec<BusId>,
        target: BusTarget,
    },
    CreateGroupBusAndRoute {
        name: NonEmptyString,
        track_ids: Vec<TrackId>,
    },
    BatchAddOrUpdateSend {
        track_ids: Vec<TrackId>,
        target_bus: BusId,
        gain_db: GainDb,
        tap: SendTap,
    },
    BatchRemoveSend {
        track_ids: Vec<TrackId>,
        target_bus: BusId,
    },
    ToggleClearAllSolo,
    ToggleClearAllMute,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct MixErgonomicsOutcome {
    pub affected_tracks: Vec<TrackId>,
    pub affected_buses: Vec<BusId>,
    pub created_bus: Option<BusId>,
    pub created_group: Option<LinkGroupId>,
    pub compensation_db: f64,
    pub transitions: Vec<TrackTransitionPlan>,
    pub restored_from_memory: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MixErgonomicsUndoRecord {
    pub label: String,
    pub before_project: Project,
    pub after_project: Project,
    pub before_state: ProjectMixErgonomicsState,
    pub after_state: ProjectMixErgonomicsState,
}

#[derive(Debug, Clone, Default)]
pub struct MixErgonomicsHistory {
    undo_stack: Vec<MixErgonomicsUndoRecord>,
    redo_stack: Vec<MixErgonomicsUndoRecord>,
}

impl MixErgonomicsHistory {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push(&mut self, record: MixErgonomicsUndoRecord) {
        self.undo_stack.push(record);
        self.redo_stack.clear();
    }

    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    pub fn undo_len(&self) -> usize {
        self.undo_stack.len()
    }

    pub fn redo_len(&self) -> usize {
        self.redo_stack.len()
    }

    pub fn pop_undo(&mut self) -> Option<MixErgonomicsUndoRecord> {
        let record = self.undo_stack.pop()?;
        self.redo_stack.push(record.clone());
        Some(record)
    }

    pub fn pop_redo(&mut self) -> Option<MixErgonomicsUndoRecord> {
        let record = self.redo_stack.pop()?;
        self.undo_stack.push(record.clone());
        Some(record)
    }
}

pub fn clamp_gain_db(value: f64) -> Result<GainDb, MixErgonomicsError> {
    let clamped = value.clamp(MIN_TRACK_GAIN_DB, MAX_TRACK_GAIN_DB);
    Ok(GainDb::new(clamped)?)
}

pub fn clamp_pan(value: f64) -> Result<Pan, MixErgonomicsError> {
    let clamped = value.clamp(MIN_TRACK_PAN, MAX_TRACK_PAN);
    Ok(Pan::new(clamped)?)
}

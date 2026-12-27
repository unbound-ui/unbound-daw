use serde::{Deserialize, Serialize};

use crate::id::{
    AutomationLaneId, BusId, ClipId, ModulationRouteId, ModulatorId, NoteId, PatchNodeId,
    PreviewSessionId, ProjectRevision, SendId, TrackId,
};
use crate::model::MidiNote;
use crate::preview::PreviewSlot;
use crate::timebase::{Tick, TickDuration};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum EntityChange {
    ProjectMetadataUpdated,
    TrackAdded {
        track_id: TrackId,
    },
    TrackRemoved {
        track_id: TrackId,
    },
    TrackUpdated {
        track_id: TrackId,
    },
    PatchUpdated {
        track_id: TrackId,
    },
    ClipAdded {
        track_id: TrackId,
        clip_id: ClipId,
    },
    ClipRemoved {
        track_id: TrackId,
        clip_id: ClipId,
    },
    ClipUpdated {
        track_id: TrackId,
        clip_id: ClipId,
    },
    NoteAdded {
        track_id: TrackId,
        clip_id: ClipId,
        note_id: NoteId,
    },
    NoteRemoved {
        track_id: TrackId,
        clip_id: ClipId,
        note_id: NoteId,
    },
    NoteUpdated {
        track_id: TrackId,
        clip_id: ClipId,
        note_id: NoteId,
    },
    BusAdded {
        bus_id: BusId,
    },
    BusRemoved {
        bus_id: BusId,
    },
    BusUpdated {
        bus_id: BusId,
    },
    BusFxUpdated {
        bus_id: BusId,
    },
    TrackSendAdded {
        track_id: TrackId,
        send_id: SendId,
    },
    TrackSendRemoved {
        track_id: TrackId,
        send_id: SendId,
    },
    TrackSendUpdated {
        track_id: TrackId,
        send_id: SendId,
    },
    MasterFxUpdated,
    AutomationLaneAdded {
        lane_id: AutomationLaneId,
    },
    AutomationLaneRemoved {
        lane_id: AutomationLaneId,
    },
    AutomationLaneUpdated {
        lane_id: AutomationLaneId,
    },
    ModulatorAdded {
        modulator_id: ModulatorId,
    },
    ModulatorRemoved {
        modulator_id: ModulatorId,
    },
    ModulatorUpdated {
        modulator_id: ModulatorId,
    },
    ModulationRouteAdded {
        route_id: ModulationRouteId,
    },
    ModulationRouteRemoved {
        route_id: ModulationRouteId,
    },
    ModulationRouteUpdated {
        route_id: ModulationRouteId,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectDiff {
    pub before_revision: ProjectRevision,
    pub after_revision: ProjectRevision,
    pub changes: Vec<EntityChange>,
}

impl ProjectDiff {
    pub fn is_empty(&self) -> bool {
        self.changes.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FieldChange {
    pub entity_kind: String,
    pub entity_id: String,
    pub path: String,
    pub before: Option<serde_json::Value>,
    pub after: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiffSummary {
    pub project_metadata_changed: bool,
    pub tracks_added: usize,
    pub tracks_removed: usize,
    pub tracks_updated: usize,
    pub clips_added: usize,
    pub clips_removed: usize,
    pub clips_updated: usize,
    pub notes_added: usize,
    pub notes_removed: usize,
    pub notes_updated: usize,
    pub patch_changes: usize,
    pub buses_added: usize,
    pub buses_removed: usize,
    pub buses_updated: usize,
    pub sends_added: usize,
    pub sends_removed: usize,
    pub sends_updated: usize,
    pub master_fx_changed: bool,
    #[serde(default)]
    pub automation_lanes_added: usize,
    #[serde(default)]
    pub automation_lanes_removed: usize,
    #[serde(default)]
    pub automation_lanes_updated: usize,
    #[serde(default)]
    pub modulators_added: usize,
    #[serde(default)]
    pub modulators_removed: usize,
    #[serde(default)]
    pub modulators_updated: usize,
    #[serde(default)]
    pub modulation_routes_added: usize,
    #[serde(default)]
    pub modulation_routes_removed: usize,
    #[serde(default)]
    pub modulation_routes_updated: usize,
    pub total_field_changes: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DetailedProjectDiff {
    pub before_revision: ProjectRevision,
    pub after_revision: ProjectRevision,
    pub summary: DiffSummary,
    pub entity_changes: Vec<EntityChange>,
    pub field_changes: Vec<FieldChange>,
}

impl DetailedProjectDiff {
    pub fn is_empty(&self) -> bool {
        self.entity_changes.is_empty() && self.field_changes.is_empty()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GhostChangeKind {
    Added,
    Removed,
    Modified,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GhostClipOverlay {
    pub track_id: TrackId,
    pub clip_id: ClipId,
    pub change: GhostChangeKind,
    pub before_start: Option<Tick>,
    pub before_duration: Option<TickDuration>,
    pub after_start: Option<Tick>,
    pub after_duration: Option<TickDuration>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GhostNoteOverlay {
    pub track_id: TrackId,
    pub clip_id: ClipId,
    pub note_id: NoteId,
    pub change: GhostChangeKind,
    pub before: Option<MidiNote>,
    pub after: Option<MidiNote>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GhostParamOverlay {
    pub scope: String,
    pub entity_id: String,
    pub node_id: Option<PatchNodeId>,
    pub path: String,
    pub change: GhostChangeKind,
    pub before: Option<serde_json::Value>,
    pub after: Option<serde_json::Value>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiffOverlaySnapshot {
    pub session_id: Option<PreviewSessionId>,
    pub before_revision: ProjectRevision,
    pub after_revision: ProjectRevision,
    pub active_slot: Option<PreviewSlot>,
    pub summary: DiffSummary,
    pub bpm_change: Option<(u32, u32)>,
    pub clip_overlays: Vec<GhostClipOverlay>,
    pub note_overlays: Vec<GhostNoteOverlay>,
    pub param_overlays: Vec<GhostParamOverlay>,
}

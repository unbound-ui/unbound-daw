use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::num::NonZeroUsize;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::audio_clip::{AudioAssetRef, AudioClip};
use crate::automation::{AutomationLane, AutomationPoint, ModulationRoute, Modulator};
use crate::diff::{ProjectDiff, compute_project_diff};
use crate::id::{
    AudioAssetId, AudioClipId, AutomationLaneId, AutomationPointId, BusId, ClipId, IdError,
    ModulationRouteId, ModulatorId, NoteId, PatchNodeId, ProjectRevision, SendId, TrackId,
    TransactionId,
};
use crate::midi_record::{
    MidiQuantizeGrid, MidiRecordMode, RecordedMidiNote, TrackRecordArm, apply_recorded_midi_take,
};
use crate::model::{
    BusKind, BusSend, BusTarget, GainDb, MidiClip, MidiNote, MixerBus, ModelError, Pan, Project,
    Track,
};
use crate::patch::{NodeRegistry, NonEmptyString, ParamKey, ParamValue, PatchGraph};
use crate::preview::PreviewSession;
use crate::timebase::{Tick, TickDuration, TickRange, Timebase};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Actor {
    Human,
    Agent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HistoryConfig {
    pub max_undo_depth: NonZeroUsize,
}

impl HistoryConfig {
    pub fn new(max_undo_depth: usize) -> Result<Self, BusError> {
        let max_undo_depth =
            NonZeroUsize::new(max_undo_depth).ok_or(BusError::ZeroHistoryCapacity)?;
        Ok(Self { max_undo_depth })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HistoryEntrySummary {
    pub revision: ProjectRevision,
    pub transaction_id: TransactionId,
    pub actor: Actor,
    pub label: NonEmptyString,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Command {
    RenameProject {
        name: NonEmptyString,
    },
    SetTimebase {
        timebase: Timebase,
    },
    SetLoopRegion {
        enabled: bool,
        range: Option<TickRange>,
    },
    AddTrack {
        track_id: TrackId,
        name: NonEmptyString,
        gain_db: GainDb,
        pan: Pan,
        patch: PatchGraph,
    },
    RemoveTrack {
        track_id: TrackId,
    },
    SetTrackParams {
        track_id: TrackId,
        name: Option<NonEmptyString>,
        mute: Option<bool>,
        solo: Option<bool>,
        gain_db: Option<GainDb>,
        pan: Option<Pan>,
    },
    SetTrackColor {
        track_id: TrackId,
        color_index: u8,
    },
    SetTrackOutput {
        track_id: TrackId,
        output_target: BusTarget,
    },
    UpsertTrackSend {
        track_id: TrackId,
        send: BusSend,
    },
    RemoveTrackSend {
        track_id: TrackId,
        send_id: SendId,
    },
    ReplaceTrackPatch {
        track_id: TrackId,
        patch: PatchGraph,
    },
    SetPatchNodeParam {
        track_id: TrackId,
        node_id: PatchNodeId,
        key: ParamKey,
        value: ParamValue,
    },
    SetPatchNodeBypass {
        track_id: TrackId,
        node_id: PatchNodeId,
        bypass: bool,
    },
    AddMidiClip {
        track_id: TrackId,
        clip_id: ClipId,
        name: NonEmptyString,
        start: Tick,
        duration: TickDuration,
    },
    RemoveMidiClip {
        track_id: TrackId,
        clip_id: ClipId,
    },
    MoveMidiClip {
        track_id: TrackId,
        clip_id: ClipId,
        start: Tick,
        duration: TickDuration,
    },
    RenameMidiClip {
        track_id: TrackId,
        clip_id: ClipId,
        name: NonEmptyString,
    },
    SplitMidiClip {
        track_id: TrackId,
        clip_id: ClipId,
        split_tick: Tick,
        right_clip_id: ClipId,
        #[serde(default)]
        split_note_ids: BTreeMap<NoteId, NoteId>,
    },
    DuplicateMidiClip {
        track_id: TrackId,
        source_clip_id: ClipId,
        new_clip_id: ClipId,
        target_start: Tick,
        #[serde(default)]
        note_id_map: BTreeMap<NoteId, NoteId>,
    },
    AddMidiNote {
        track_id: TrackId,
        clip_id: ClipId,
        note: MidiNote,
    },
    RemoveMidiNote {
        track_id: TrackId,
        clip_id: ClipId,
        note_id: NoteId,
    },
    UpdateMidiNote {
        track_id: TrackId,
        clip_id: ClipId,
        note: MidiNote,
    },
    AddBus {
        bus_id: BusId,
        name: NonEmptyString,
        kind: BusKind,
        gain_db: GainDb,
        pan: Pan,
        #[serde(default)]
        output_target: BusTarget,
        fx_chain: PatchGraph,
    },
    RemoveBus {
        bus_id: BusId,
    },
    SetBusParams {
        bus_id: BusId,
        name: Option<NonEmptyString>,
        mute: Option<bool>,
        solo: Option<bool>,
        gain_db: Option<GainDb>,
        pan: Option<Pan>,
        output_target: Option<BusTarget>,
    },
    ReplaceBusFx {
        bus_id: BusId,
        fx_chain: PatchGraph,
    },
    SetBusFxParam {
        bus_id: BusId,
        node_id: PatchNodeId,
        key: ParamKey,
        value: ParamValue,
    },
    SetBusFxBypass {
        bus_id: BusId,
        node_id: PatchNodeId,
        bypass: bool,
    },
    ReplaceMasterFx {
        master_fx: Option<PatchGraph>,
    },
    SetMasterFxParam {
        node_id: PatchNodeId,
        key: ParamKey,
        value: ParamValue,
    },
    SetMasterFxBypass {
        node_id: PatchNodeId,
        bypass: bool,
    },
    UpsertAutomationLane {
        lane: AutomationLane,
    },
    RemoveAutomationLane {
        lane_id: AutomationLaneId,
    },
    UpsertAutomationPoint {
        lane_id: AutomationLaneId,
        point: AutomationPoint,
    },
    RemoveAutomationPoint {
        lane_id: AutomationLaneId,
        point_id: AutomationPointId,
    },
    UpsertModulator {
        modulator: Modulator,
    },
    RemoveModulator {
        modulator_id: ModulatorId,
    },
    UpsertModulationRoute {
        route: ModulationRoute,
    },
    RemoveModulationRoute {
        route_id: ModulationRouteId,
    },
    SetTrackRecordArm {
        track_id: TrackId,
        record_arm: TrackRecordArm,
    },
    CommitRecordedMidiTake {
        track_id: TrackId,
        mode: MidiRecordMode,
        quantize: MidiQuantizeGrid,
        take_range: TickRange,
        notes: Vec<RecordedMidiNote>,
        new_clip_id: ClipId,
        clip_name: NonEmptyString,
        allocated_note_ids: Vec<NoteId>,
    },
    RegisterAudioAsset {
        asset: AudioAssetRef,
    },
    RemoveAudioAsset {
        asset_id: AudioAssetId,
    },
    AddAudioClip {
        track_id: TrackId,
        clip: AudioClip,
    },
    UpdateAudioClip {
        track_id: TrackId,
        clip: AudioClip,
    },
    RemoveAudioClip {
        track_id: TrackId,
        clip_id: AudioClipId,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct ConflictEntityRef {
    pub entity_kind: String,
    pub entity_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RevisionConflict {
    pub expected_revision: ProjectRevision,
    pub actual_revision: ProjectRevision,
    pub latest_actor: Option<Actor>,
    pub latest_label: Option<String>,
    pub affected_entities: Vec<ConflictEntityRef>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Transaction {
    pub id: TransactionId,
    pub actor: Actor,
    pub label: NonEmptyString,
    pub commands: Vec<Command>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommitOutcome {
    pub transaction_id: TransactionId,
    pub actor: Actor,
    pub label: NonEmptyString,
    pub revision: ProjectRevision,
    pub diff: ProjectDiff,
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum BusError {
    #[error("transaction must contain at least one command")]
    EmptyTransaction,
    #[error("history capacity must be greater than zero")]
    ZeroHistoryCapacity,
    #[error("track {} not found", .0.get())]
    TrackNotFound(TrackId),
    #[error("track {} already exists", .0.get())]
    DuplicateTrackId(TrackId),
    #[error("clip {} not found on track {}", clip_id.get(), track_id.get())]
    ClipNotFound { track_id: TrackId, clip_id: ClipId },
    #[error("clip {} already exists on track {}", clip_id.get(), track_id.get())]
    DuplicateClipId { track_id: TrackId, clip_id: ClipId },
    #[error("split tick {} is not strictly inside clip {} on track {}", split_tick.get(), clip_id.get(), track_id.get())]
    InvalidClipSplitPoint {
        track_id: TrackId,
        clip_id: ClipId,
        split_tick: Tick,
    },
    #[error("missing replacement note id for split note {} in clip {} on track {}", note_id.get(), clip_id.get(), track_id.get())]
    MissingSplitNoteId {
        track_id: TrackId,
        clip_id: ClipId,
        note_id: NoteId,
    },
    #[error("missing replacement note id for duplicated note {} in clip {} on track {}", note_id.get(), clip_id.get(), track_id.get())]
    MissingDuplicateNoteId {
        track_id: TrackId,
        clip_id: ClipId,
        note_id: NoteId,
    },
    #[error("note {} not found in clip {} on track {}", note_id.get(), clip_id.get(), track_id.get())]
    NoteNotFound {
        track_id: TrackId,
        clip_id: ClipId,
        note_id: NoteId,
    },
    #[error("note {} already exists in clip {} on track {}", note_id.get(), clip_id.get(), track_id.get())]
    DuplicateNoteId {
        track_id: TrackId,
        clip_id: ClipId,
        note_id: NoteId,
    },
    #[error("patch node {} not found on track {}", node_id.get(), track_id.get())]
    PatchNodeNotFound {
        track_id: TrackId,
        node_id: PatchNodeId,
    },
    #[error("bus {} not found", .0.get())]
    BusNotFound(BusId),
    #[error("bus {} already exists", .0.get())]
    DuplicateBusId(BusId),
    #[error("bus {} is still referenced by a track or another bus", .0.get())]
    BusInUse(BusId),
    #[error("send {} not found on track {}", send_id.get(), track_id.get())]
    SendNotFound { track_id: TrackId, send_id: SendId },
    #[error("patch node {} not found on bus {}", node_id.get(), bus_id.get())]
    BusPatchNodeNotFound { bus_id: BusId, node_id: PatchNodeId },
    #[error("master fx patch is not configured")]
    MasterFxNotSet,
    #[error("patch node {} not found in master fx", .0.get())]
    MasterFxNodeNotFound(PatchNodeId),
    #[error("undo history is empty")]
    NothingToUndo,
    #[error("redo history is empty")]
    NothingToRedo,
    #[error("revision {} not found in history", .0.get())]
    RevisionNotFound(ProjectRevision),
    #[error("automation lane {} not found", .0.get())]
    AutomationLaneNotFound(AutomationLaneId),
    #[error("automation point {} not found in lane {}", point_id.get(), lane_id.get())]
    AutomationPointNotFound {
        lane_id: AutomationLaneId,
        point_id: AutomationPointId,
    },
    #[error("modulator {} not found", .0.get())]
    ModulatorNotFound(ModulatorId),
    #[error("modulator {} is still referenced by a modulation route", .0.get())]
    ModulatorInUse(ModulatorId),
    #[error("modulation route {} not found", .0.get())]
    ModulationRouteNotFound(ModulationRouteId),
    #[error("audio asset {} not found", .0.get())]
    AudioAssetNotFound(AudioAssetId),
    #[error("audio asset {} already exists", .0.get())]
    DuplicateAudioAssetId(AudioAssetId),
    #[error("audio asset {} is still referenced by an audio clip", .0.get())]
    AudioAssetInUse(AudioAssetId),
    #[error("audio clip {} not found on track {}", clip_id.get(), track_id.get())]
    AudioClipNotFound {
        track_id: TrackId,
        clip_id: AudioClipId,
    },
    #[error("audio clip {} already exists on track {}", clip_id.get(), track_id.get())]
    DuplicateAudioClipId {
        track_id: TrackId,
        clip_id: AudioClipId,
    },
    #[error("insufficient allocated note ids: required {required}, provided {provided}")]
    InsufficientAllocatedNoteIds { required: usize, provided: usize },
    #[error("preview base revision {} conflicts with current revision {}", expected.get(), actual.get())]
    BaseRevisionConflict {
        expected: ProjectRevision,
        actual: ProjectRevision,
    },
    #[error("expected revision {} conflicts with current revision {}", .0.expected_revision.get(), .0.actual_revision.get())]
    RevisionConflict(RevisionConflict),
    #[error(transparent)]
    Id(#[from] IdError),
    #[error(transparent)]
    Model(#[from] ModelError),
}

#[derive(Debug, Clone)]
struct HistoryEntry {
    transaction_id: TransactionId,
    actor: Actor,
    label: NonEmptyString,
    snapshot: Arc<Project>,
}

#[derive(Debug, Clone)]
pub struct TransactionBus {
    current: Arc<Project>,
    undo_stack: VecDeque<HistoryEntry>,
    redo_stack: Vec<HistoryEntry>,
    history_config: HistoryConfig,
}

impl TransactionBus {
    pub fn new(
        initial: Project,
        history_config: HistoryConfig,
        registry: &dyn NodeRegistry,
    ) -> Result<Self, BusError> {
        initial.validate(registry)?;
        Ok(Self {
            current: Arc::new(initial),
            undo_stack: VecDeque::new(),
            redo_stack: Vec::new(),
            history_config,
        })
    }

    pub fn snapshot(&self) -> Arc<Project> {
        Arc::clone(&self.current)
    }

    pub fn revision(&self) -> ProjectRevision {
        self.current.revision
    }

    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    pub fn undo_depth(&self) -> usize {
        self.undo_stack.len()
    }

    pub fn redo_depth(&self) -> usize {
        self.redo_stack.len()
    }

    pub fn history_entries(&self) -> Vec<HistoryEntrySummary> {
        self.undo_stack
            .iter()
            .map(|entry| HistoryEntrySummary {
                revision: entry.snapshot.revision,
                transaction_id: entry.transaction_id,
                actor: entry.actor,
                label: entry.label.clone(),
            })
            .collect()
    }

    pub fn rollback_to_revision(
        &mut self,
        target_revision: ProjectRevision,
        actor: Actor,
        label: NonEmptyString,
    ) -> Result<CommitOutcome, BusError> {
        let entry = self
            .undo_stack
            .iter()
            .rev()
            .find(|entry| entry.snapshot.revision == target_revision)
            .cloned()
            .ok_or(BusError::RevisionNotFound(target_revision))?;

        let next_revision = self.current.revision.next()?;
        let mut restored = (*entry.snapshot).clone();
        restored.revision = next_revision;
        let diff = compute_project_diff(&self.current, &restored);

        self.push_undo(HistoryEntry {
            transaction_id: entry.transaction_id,
            actor,
            label: label.clone(),
            snapshot: Arc::clone(&self.current),
        });
        self.redo_stack.clear();
        self.current = Arc::new(restored);

        Ok(CommitOutcome {
            transaction_id: entry.transaction_id,
            actor,
            label,
            revision: next_revision,
            diff,
        })
    }

    pub fn build_revision_conflict(
        &self,
        expected: ProjectRevision,
        commands: &[Command],
    ) -> RevisionConflict {
        let latest = self.undo_stack.back();
        RevisionConflict {
            expected_revision: expected,
            actual_revision: self.current.revision,
            latest_actor: latest.map(|entry| entry.actor),
            latest_label: latest.map(|entry| entry.label.as_str().to_string()),
            affected_entities: collect_affected_entities(commands),
        }
    }

    pub fn dispatch_checked(
        &mut self,
        tx: Transaction,
        expected_revision: Option<ProjectRevision>,
        registry: &dyn NodeRegistry,
    ) -> Result<CommitOutcome, BusError> {
        if let Some(expected) = expected_revision
            && expected != self.current.revision
        {
            return Err(BusError::RevisionConflict(
                self.build_revision_conflict(expected, &tx.commands),
            ));
        }
        self.dispatch(tx, registry)
    }

    pub fn dispatch(
        &mut self,
        tx: Transaction,
        registry: &dyn NodeRegistry,
    ) -> Result<CommitOutcome, BusError> {
        let (mut working, _) = apply_transaction_to_snapshot(&self.current, &tx, registry)?;
        let next_revision = self.current.revision.next()?;
        working.revision = next_revision;
        let diff = compute_project_diff(&self.current, &working);

        let previous = Arc::clone(&self.current);
        self.push_undo(HistoryEntry {
            transaction_id: tx.id,
            actor: tx.actor,
            label: tx.label.clone(),
            snapshot: previous,
        });
        self.redo_stack.clear();
        self.current = Arc::new(working);

        Ok(CommitOutcome {
            transaction_id: tx.id,
            actor: tx.actor,
            label: tx.label,
            revision: next_revision,
            diff,
        })
    }

    pub fn undo(&mut self) -> Result<CommitOutcome, BusError> {
        let entry = self.undo_stack.pop_back().ok_or(BusError::NothingToUndo)?;
        let next_revision = self.current.revision.next()?;
        let mut restored = (*entry.snapshot).clone();
        restored.revision = next_revision;
        let diff = compute_project_diff(&self.current, &restored);

        self.redo_stack.push(HistoryEntry {
            transaction_id: entry.transaction_id,
            actor: entry.actor,
            label: entry.label.clone(),
            snapshot: Arc::clone(&self.current),
        });
        self.current = Arc::new(restored);

        Ok(CommitOutcome {
            transaction_id: entry.transaction_id,
            actor: entry.actor,
            label: entry.label,
            revision: next_revision,
            diff,
        })
    }

    pub fn redo(&mut self) -> Result<CommitOutcome, BusError> {
        let entry = self.redo_stack.pop().ok_or(BusError::NothingToRedo)?;
        let next_revision = self.current.revision.next()?;
        let mut restored = (*entry.snapshot).clone();
        restored.revision = next_revision;
        let diff = compute_project_diff(&self.current, &restored);

        self.push_undo(HistoryEntry {
            transaction_id: entry.transaction_id,
            actor: entry.actor,
            label: entry.label.clone(),
            snapshot: Arc::clone(&self.current),
        });
        self.current = Arc::new(restored);

        Ok(CommitOutcome {
            transaction_id: entry.transaction_id,
            actor: entry.actor,
            label: entry.label,
            revision: next_revision,
            diff,
        })
    }

    pub fn begin_preview(
        &self,
        tx: Transaction,
        registry: &dyn NodeRegistry,
    ) -> Result<PreviewSession, BusError> {
        PreviewSession::from_transaction(Arc::clone(&self.current), tx, registry)
    }

    pub fn commit_preview(
        &mut self,
        session: PreviewSession,
        registry: &dyn NodeRegistry,
    ) -> Result<CommitOutcome, BusError> {
        if self.current.revision != session.base_revision() {
            return Err(BusError::BaseRevisionConflict {
                expected: session.base_revision(),
                actual: self.current.revision,
            });
        }
        let (candidate, tx_id, actor, label) = session.into_commit_parts();
        candidate.validate(registry)?;

        let next_revision = self.current.revision.next()?;
        let mut committed = (*candidate).clone();
        committed.revision = next_revision;
        let diff = compute_project_diff(&self.current, &committed);

        self.push_undo(HistoryEntry {
            transaction_id: tx_id,
            actor,
            label: label.clone(),
            snapshot: Arc::clone(&self.current),
        });
        self.redo_stack.clear();
        self.current = Arc::new(committed);

        Ok(CommitOutcome {
            transaction_id: tx_id,
            actor,
            label,
            revision: next_revision,
            diff,
        })
    }

    pub fn discard_preview(&self, session: PreviewSession) {
        drop(session);
    }

    fn push_undo(&mut self, entry: HistoryEntry) {
        self.undo_stack.push_back(entry);
        while self.undo_stack.len() > self.history_config.max_undo_depth.get() {
            self.undo_stack.pop_front();
        }
    }
}

pub(crate) fn apply_transaction_to_snapshot(
    base: &Project,
    tx: &Transaction,
    registry: &dyn NodeRegistry,
) -> Result<(Project, ProjectDiff), BusError> {
    if tx.commands.is_empty() {
        return Err(BusError::EmptyTransaction);
    }

    let mut working = base.clone();
    working.id_allocator.ensure_above(tx.id.get())?;

    for command in &tx.commands {
        apply_command(&mut working, command)?;
    }

    working.validate(registry)?;
    let diff = compute_project_diff(base, &working);
    Ok((working, diff))
}

fn ensure_patch_ids(project: &mut Project, patch: &PatchGraph) -> Result<(), BusError> {
    for &node_id in patch.nodes.keys() {
        project.id_allocator.ensure_above(node_id.get())?;
    }
    for &edge_id in patch.edges.keys() {
        project.id_allocator.ensure_above(edge_id.get())?;
    }
    Ok(())
}

fn apply_command(project: &mut Project, command: &Command) -> Result<(), BusError> {
    match command {
        Command::RenameProject { name } => {
            project.name = name.clone();
        }
        Command::SetTimebase { timebase } => {
            project.timebase = *timebase;
        }
        Command::SetLoopRegion { enabled, range } => {
            project.loop_enabled = *enabled;
            project.loop_region = *range;
        }
        Command::AddTrack {
            track_id,
            name,
            gain_db,
            pan,
            patch,
        } => {
            if project.tracks.contains_key(track_id) {
                return Err(BusError::DuplicateTrackId(*track_id));
            }
            project.id_allocator.ensure_above(track_id.get())?;
            ensure_patch_ids(project, patch)?;
            project.tracks.insert(
                *track_id,
                Track {
                    id: *track_id,
                    name: name.clone(),
                    mute: false,
                    solo: false,
                    gain_db: *gain_db,
                    pan: *pan,
                    color_index: 0,
                    output_target: BusTarget::Master,
                    sends: BTreeMap::new(),
                    record_arm: TrackRecordArm::default(),
                    patch: patch.clone(),
                    clips: BTreeMap::new(),
                    audio_clips: BTreeMap::new(),
                    extra_fields: BTreeMap::new(),
                },
            );
        }
        Command::RemoveTrack { track_id } => {
            project
                .tracks
                .remove(track_id)
                .ok_or(BusError::TrackNotFound(*track_id))?;
        }
        Command::SetTrackParams {
            track_id,
            name,
            mute,
            solo,
            gain_db,
            pan,
        } => {
            let track = project
                .tracks
                .get_mut(track_id)
                .ok_or(BusError::TrackNotFound(*track_id))?;
            if let Some(name) = name {
                track.name = name.clone();
            }
            if let Some(mute) = mute {
                track.mute = *mute;
            }
            if let Some(solo) = solo {
                track.solo = *solo;
            }
            if let Some(gain_db) = gain_db {
                track.gain_db = *gain_db;
            }
            if let Some(pan) = pan {
                track.pan = *pan;
            }
        }
        Command::SetTrackColor {
            track_id,
            color_index,
        } => {
            let track = project
                .tracks
                .get_mut(track_id)
                .ok_or(BusError::TrackNotFound(*track_id))?;
            track.color_index = *color_index;
        }
        Command::SetTrackOutput {
            track_id,
            output_target,
        } => {
            let track = project
                .tracks
                .get_mut(track_id)
                .ok_or(BusError::TrackNotFound(*track_id))?;
            track.output_target = *output_target;
        }
        Command::UpsertTrackSend { track_id, send } => {
            project.id_allocator.ensure_above(send.id.get())?;
            let track = project
                .tracks
                .get_mut(track_id)
                .ok_or(BusError::TrackNotFound(*track_id))?;
            track.sends.insert(send.id, send.clone());
        }
        Command::RemoveTrackSend { track_id, send_id } => {
            let track = project
                .tracks
                .get_mut(track_id)
                .ok_or(BusError::TrackNotFound(*track_id))?;
            track.sends.remove(send_id).ok_or(BusError::SendNotFound {
                track_id: *track_id,
                send_id: *send_id,
            })?;
        }
        Command::ReplaceTrackPatch { track_id, patch } => {
            ensure_patch_ids(project, patch)?;
            let track = project
                .tracks
                .get_mut(track_id)
                .ok_or(BusError::TrackNotFound(*track_id))?;
            track.patch = patch.clone();
        }
        Command::SetPatchNodeParam {
            track_id,
            node_id,
            key,
            value,
        } => {
            let track = project
                .tracks
                .get_mut(track_id)
                .ok_or(BusError::TrackNotFound(*track_id))?;
            let node = track
                .patch
                .nodes
                .get_mut(node_id)
                .ok_or(BusError::PatchNodeNotFound {
                    track_id: *track_id,
                    node_id: *node_id,
                })?;
            node.params.insert(key.clone(), value.clone());
        }
        Command::SetPatchNodeBypass {
            track_id,
            node_id,
            bypass,
        } => {
            let track = project
                .tracks
                .get_mut(track_id)
                .ok_or(BusError::TrackNotFound(*track_id))?;
            let node = track
                .patch
                .nodes
                .get_mut(node_id)
                .ok_or(BusError::PatchNodeNotFound {
                    track_id: *track_id,
                    node_id: *node_id,
                })?;
            node.bypass = *bypass;
        }
        Command::AddMidiClip {
            track_id,
            clip_id,
            name,
            start,
            duration,
        } => {
            project.id_allocator.ensure_above(clip_id.get())?;
            let track = project
                .tracks
                .get_mut(track_id)
                .ok_or(BusError::TrackNotFound(*track_id))?;
            if track.clips.contains_key(clip_id) {
                return Err(BusError::DuplicateClipId {
                    track_id: *track_id,
                    clip_id: *clip_id,
                });
            }
            track.clips.insert(
                *clip_id,
                MidiClip {
                    id: *clip_id,
                    name: name.clone(),
                    start: *start,
                    duration: *duration,
                    notes: BTreeMap::new(),
                    extra_fields: BTreeMap::new(),
                },
            );
        }
        Command::RemoveMidiClip { track_id, clip_id } => {
            let track = project
                .tracks
                .get_mut(track_id)
                .ok_or(BusError::TrackNotFound(*track_id))?;
            track.clips.remove(clip_id).ok_or(BusError::ClipNotFound {
                track_id: *track_id,
                clip_id: *clip_id,
            })?;
        }
        Command::MoveMidiClip {
            track_id,
            clip_id,
            start,
            duration,
        } => {
            let track = project
                .tracks
                .get_mut(track_id)
                .ok_or(BusError::TrackNotFound(*track_id))?;
            let clip = track.clips.get_mut(clip_id).ok_or(BusError::ClipNotFound {
                track_id: *track_id,
                clip_id: *clip_id,
            })?;
            clip.start = *start;
            clip.duration = *duration;
        }
        Command::RenameMidiClip {
            track_id,
            clip_id,
            name,
        } => {
            let track = project
                .tracks
                .get_mut(track_id)
                .ok_or(BusError::TrackNotFound(*track_id))?;
            let clip = track.clips.get_mut(clip_id).ok_or(BusError::ClipNotFound {
                track_id: *track_id,
                clip_id: *clip_id,
            })?;
            clip.name = name.clone();
        }
        Command::SplitMidiClip {
            track_id,
            clip_id,
            split_tick,
            right_clip_id,
            split_note_ids,
        } => {
            apply_split_midi_clip(
                project,
                *track_id,
                *clip_id,
                *split_tick,
                *right_clip_id,
                split_note_ids,
            )?;
        }
        Command::DuplicateMidiClip {
            track_id,
            source_clip_id,
            new_clip_id,
            target_start,
            note_id_map,
        } => {
            apply_duplicate_midi_clip(
                project,
                *track_id,
                *source_clip_id,
                *new_clip_id,
                *target_start,
                note_id_map,
            )?;
        }
        Command::AddMidiNote {
            track_id,
            clip_id,
            note,
        } => {
            project.id_allocator.ensure_above(note.id.get())?;
            let track = project
                .tracks
                .get_mut(track_id)
                .ok_or(BusError::TrackNotFound(*track_id))?;
            let clip = track.clips.get_mut(clip_id).ok_or(BusError::ClipNotFound {
                track_id: *track_id,
                clip_id: *clip_id,
            })?;
            if clip.notes.contains_key(&note.id) {
                return Err(BusError::DuplicateNoteId {
                    track_id: *track_id,
                    clip_id: *clip_id,
                    note_id: note.id,
                });
            }
            clip.notes.insert(note.id, note.clone());
        }
        Command::RemoveMidiNote {
            track_id,
            clip_id,
            note_id,
        } => {
            let track = project
                .tracks
                .get_mut(track_id)
                .ok_or(BusError::TrackNotFound(*track_id))?;
            let clip = track.clips.get_mut(clip_id).ok_or(BusError::ClipNotFound {
                track_id: *track_id,
                clip_id: *clip_id,
            })?;
            clip.notes.remove(note_id).ok_or(BusError::NoteNotFound {
                track_id: *track_id,
                clip_id: *clip_id,
                note_id: *note_id,
            })?;
        }
        Command::UpdateMidiNote {
            track_id,
            clip_id,
            note,
        } => {
            let track = project
                .tracks
                .get_mut(track_id)
                .ok_or(BusError::TrackNotFound(*track_id))?;
            let clip = track.clips.get_mut(clip_id).ok_or(BusError::ClipNotFound {
                track_id: *track_id,
                clip_id: *clip_id,
            })?;
            if !clip.notes.contains_key(&note.id) {
                return Err(BusError::NoteNotFound {
                    track_id: *track_id,
                    clip_id: *clip_id,
                    note_id: note.id,
                });
            }
            clip.notes.insert(note.id, note.clone());
        }
        Command::AddBus {
            bus_id,
            name,
            kind,
            gain_db,
            pan,
            output_target,
            fx_chain,
        } => {
            if project.buses.contains_key(bus_id) {
                return Err(BusError::DuplicateBusId(*bus_id));
            }
            project.id_allocator.ensure_above(bus_id.get())?;
            ensure_patch_ids(project, fx_chain)?;
            project.buses.insert(
                *bus_id,
                MixerBus {
                    id: *bus_id,
                    name: name.clone(),
                    kind: *kind,
                    mute: false,
                    solo: false,
                    gain_db: *gain_db,
                    pan: *pan,
                    output_target: *output_target,
                    fx_chain: fx_chain.clone(),
                    extra_fields: BTreeMap::new(),
                },
            );
        }
        Command::RemoveBus { bus_id } => {
            if !project.buses.contains_key(bus_id) {
                return Err(BusError::BusNotFound(*bus_id));
            }
            let referenced_by_track = project.tracks.values().any(|track| {
                track.output_target == BusTarget::Bus(*bus_id)
                    || track.sends.values().any(|send| send.target_bus == *bus_id)
            });
            let referenced_by_bus = project.buses.iter().any(|(other_id, bus)| {
                other_id != bus_id && bus.output_target == BusTarget::Bus(*bus_id)
            });
            if referenced_by_track || referenced_by_bus {
                return Err(BusError::BusInUse(*bus_id));
            }
            project.buses.remove(bus_id);
        }
        Command::SetBusParams {
            bus_id,
            name,
            mute,
            solo,
            gain_db,
            pan,
            output_target,
        } => {
            let bus = project
                .buses
                .get_mut(bus_id)
                .ok_or(BusError::BusNotFound(*bus_id))?;
            if let Some(name) = name {
                bus.name = name.clone();
            }
            if let Some(mute) = mute {
                bus.mute = *mute;
            }
            if let Some(solo) = solo {
                bus.solo = *solo;
            }
            if let Some(gain_db) = gain_db {
                bus.gain_db = *gain_db;
            }
            if let Some(pan) = pan {
                bus.pan = *pan;
            }
            if let Some(output_target) = output_target {
                bus.output_target = *output_target;
            }
        }
        Command::ReplaceBusFx { bus_id, fx_chain } => {
            ensure_patch_ids(project, fx_chain)?;
            let bus = project
                .buses
                .get_mut(bus_id)
                .ok_or(BusError::BusNotFound(*bus_id))?;
            bus.fx_chain = fx_chain.clone();
        }
        Command::SetBusFxParam {
            bus_id,
            node_id,
            key,
            value,
        } => {
            let bus = project
                .buses
                .get_mut(bus_id)
                .ok_or(BusError::BusNotFound(*bus_id))?;
            let node =
                bus.fx_chain
                    .nodes
                    .get_mut(node_id)
                    .ok_or(BusError::BusPatchNodeNotFound {
                        bus_id: *bus_id,
                        node_id: *node_id,
                    })?;
            node.params.insert(key.clone(), value.clone());
        }
        Command::SetBusFxBypass {
            bus_id,
            node_id,
            bypass,
        } => {
            let bus = project
                .buses
                .get_mut(bus_id)
                .ok_or(BusError::BusNotFound(*bus_id))?;
            let node =
                bus.fx_chain
                    .nodes
                    .get_mut(node_id)
                    .ok_or(BusError::BusPatchNodeNotFound {
                        bus_id: *bus_id,
                        node_id: *node_id,
                    })?;
            node.bypass = *bypass;
        }
        Command::ReplaceMasterFx { master_fx } => {
            if let Some(graph) = master_fx {
                ensure_patch_ids(project, graph)?;
            }
            project.master_fx = master_fx.clone();
        }
        Command::SetMasterFxParam {
            node_id,
            key,
            value,
        } => {
            let master_fx = project.master_fx.as_mut().ok_or(BusError::MasterFxNotSet)?;
            let node = master_fx
                .nodes
                .get_mut(node_id)
                .ok_or(BusError::MasterFxNodeNotFound(*node_id))?;
            node.params.insert(key.clone(), value.clone());
        }
        Command::SetMasterFxBypass { node_id, bypass } => {
            let master_fx = project.master_fx.as_mut().ok_or(BusError::MasterFxNotSet)?;
            let node = master_fx
                .nodes
                .get_mut(node_id)
                .ok_or(BusError::MasterFxNodeNotFound(*node_id))?;
            node.bypass = *bypass;
        }
        Command::UpsertAutomationLane { lane } => {
            project.id_allocator.ensure_above(lane.id.get())?;
            for &point_id in lane.points.keys() {
                project.id_allocator.ensure_above(point_id.get())?;
            }
            project.automation_lanes.insert(lane.id, lane.clone());
        }
        Command::RemoveAutomationLane { lane_id } => {
            project
                .automation_lanes
                .remove(lane_id)
                .ok_or(BusError::AutomationLaneNotFound(*lane_id))?;
        }
        Command::UpsertAutomationPoint { lane_id, point } => {
            project.id_allocator.ensure_above(point.id.get())?;
            let lane = project
                .automation_lanes
                .get_mut(lane_id)
                .ok_or(BusError::AutomationLaneNotFound(*lane_id))?;
            lane.points.insert(point.id, point.clone());
        }
        Command::RemoveAutomationPoint { lane_id, point_id } => {
            let lane = project
                .automation_lanes
                .get_mut(lane_id)
                .ok_or(BusError::AutomationLaneNotFound(*lane_id))?;
            lane.points
                .remove(point_id)
                .ok_or(BusError::AutomationPointNotFound {
                    lane_id: *lane_id,
                    point_id: *point_id,
                })?;
        }
        Command::UpsertModulator { modulator } => {
            project.id_allocator.ensure_above(modulator.id.get())?;
            project.modulators.insert(modulator.id, modulator.clone());
        }
        Command::RemoveModulator { modulator_id } => {
            if !project.modulators.contains_key(modulator_id) {
                return Err(BusError::ModulatorNotFound(*modulator_id));
            }
            let in_use = project
                .modulation_routes
                .values()
                .any(|route| route.source_id == *modulator_id);
            if in_use {
                return Err(BusError::ModulatorInUse(*modulator_id));
            }
            project.modulators.remove(modulator_id);
        }
        Command::UpsertModulationRoute { route } => {
            project.id_allocator.ensure_above(route.id.get())?;
            project.modulation_routes.insert(route.id, route.clone());
        }
        Command::RemoveModulationRoute { route_id } => {
            project
                .modulation_routes
                .remove(route_id)
                .ok_or(BusError::ModulationRouteNotFound(*route_id))?;
        }
        Command::SetTrackRecordArm {
            track_id,
            record_arm,
        } => {
            let track = project
                .tracks
                .get_mut(track_id)
                .ok_or(BusError::TrackNotFound(*track_id))?;
            track.record_arm = record_arm.clone();
        }
        Command::CommitRecordedMidiTake {
            track_id,
            mode,
            quantize,
            take_range,
            notes,
            new_clip_id,
            clip_name,
            allocated_note_ids,
        } => {
            apply_recorded_midi_take(
                project,
                *track_id,
                *mode,
                *quantize,
                *take_range,
                notes,
                *new_clip_id,
                clip_name,
                allocated_note_ids,
            )?;
        }
        Command::RegisterAudioAsset { asset } => {
            if project.audio_assets.contains_key(&asset.id) {
                return Err(BusError::DuplicateAudioAssetId(asset.id));
            }
            project.id_allocator.ensure_above(asset.id.get())?;
            project.audio_assets.insert(asset.id, asset.clone());
        }
        Command::RemoveAudioAsset { asset_id } => {
            if !project.audio_assets.contains_key(asset_id) {
                return Err(BusError::AudioAssetNotFound(*asset_id));
            }
            let in_use = project.tracks.values().any(|track| {
                track
                    .audio_clips
                    .values()
                    .any(|clip| clip.asset_id == *asset_id)
            });
            if in_use {
                return Err(BusError::AudioAssetInUse(*asset_id));
            }
            project.audio_assets.remove(asset_id);
        }
        Command::AddAudioClip { track_id, clip } => {
            project.id_allocator.ensure_above(clip.id.get())?;
            let track = project
                .tracks
                .get_mut(track_id)
                .ok_or(BusError::TrackNotFound(*track_id))?;
            if track.audio_clips.contains_key(&clip.id) {
                return Err(BusError::DuplicateAudioClipId {
                    track_id: *track_id,
                    clip_id: clip.id,
                });
            }
            track.audio_clips.insert(clip.id, clip.clone());
        }
        Command::UpdateAudioClip { track_id, clip } => {
            let track = project
                .tracks
                .get_mut(track_id)
                .ok_or(BusError::TrackNotFound(*track_id))?;
            if !track.audio_clips.contains_key(&clip.id) {
                return Err(BusError::AudioClipNotFound {
                    track_id: *track_id,
                    clip_id: clip.id,
                });
            }
            track.audio_clips.insert(clip.id, clip.clone());
        }
        Command::RemoveAudioClip { track_id, clip_id } => {
            let track = project
                .tracks
                .get_mut(track_id)
                .ok_or(BusError::TrackNotFound(*track_id))?;
            track
                .audio_clips
                .remove(clip_id)
                .ok_or(BusError::AudioClipNotFound {
                    track_id: *track_id,
                    clip_id: *clip_id,
                })?;
        }
    }
    Ok(())
}

pub fn collect_affected_entities(commands: &[Command]) -> Vec<ConflictEntityRef> {
    let mut set = BTreeSet::new();
    for command in commands {
        match command {
            Command::RenameProject { .. } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "project".to_string(),
                    entity_id: "project".to_string(),
                    path: Some("name".to_string()),
                });
            }
            Command::SetTimebase { .. } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "project".to_string(),
                    entity_id: "project".to_string(),
                    path: Some("timebase".to_string()),
                });
            }
            Command::SetLoopRegion { .. } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "project".to_string(),
                    entity_id: "project".to_string(),
                    path: Some("loop_region".to_string()),
                });
            }
            Command::AddTrack { track_id, .. }
            | Command::RemoveTrack { track_id }
            | Command::SetTrackParams { track_id, .. }
            | Command::SetTrackColor { track_id, .. }
            | Command::SetTrackOutput { track_id, .. } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "track".to_string(),
                    entity_id: track_id.get().to_string(),
                    path: None,
                });
            }
            Command::UpsertTrackSend { track_id, send } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "send".to_string(),
                    entity_id: format!("{}:{}", track_id.get(), send.id.get()),
                    path: None,
                });
            }
            Command::RemoveTrackSend { track_id, send_id } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "send".to_string(),
                    entity_id: format!("{}:{}", track_id.get(), send_id.get()),
                    path: None,
                });
            }
            Command::ReplaceTrackPatch { track_id, .. } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "patch".to_string(),
                    entity_id: track_id.get().to_string(),
                    path: None,
                });
            }
            Command::SetPatchNodeParam {
                track_id,
                node_id,
                key,
                ..
            } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "patch".to_string(),
                    entity_id: track_id.get().to_string(),
                    path: Some(format!("nodes.{}.params.{}", node_id.get(), key.as_str())),
                });
            }
            Command::SetPatchNodeBypass {
                track_id, node_id, ..
            } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "patch".to_string(),
                    entity_id: track_id.get().to_string(),
                    path: Some(format!("nodes.{}.bypass", node_id.get())),
                });
            }
            Command::AddMidiClip {
                track_id, clip_id, ..
            }
            | Command::RemoveMidiClip { track_id, clip_id }
            | Command::MoveMidiClip {
                track_id, clip_id, ..
            }
            | Command::RenameMidiClip {
                track_id, clip_id, ..
            } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "clip".to_string(),
                    entity_id: format!("{}:{}", track_id.get(), clip_id.get()),
                    path: None,
                });
            }
            Command::SplitMidiClip {
                track_id,
                clip_id,
                right_clip_id,
                ..
            } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "clip".to_string(),
                    entity_id: format!("{}:{}", track_id.get(), clip_id.get()),
                    path: None,
                });
                set.insert(ConflictEntityRef {
                    entity_kind: "clip".to_string(),
                    entity_id: format!("{}:{}", track_id.get(), right_clip_id.get()),
                    path: None,
                });
            }
            Command::DuplicateMidiClip {
                track_id,
                source_clip_id,
                new_clip_id,
                ..
            } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "clip".to_string(),
                    entity_id: format!("{}:{}", track_id.get(), source_clip_id.get()),
                    path: None,
                });
                set.insert(ConflictEntityRef {
                    entity_kind: "clip".to_string(),
                    entity_id: format!("{}:{}", track_id.get(), new_clip_id.get()),
                    path: None,
                });
            }
            Command::AddMidiNote {
                track_id,
                clip_id,
                note,
            }
            | Command::UpdateMidiNote {
                track_id,
                clip_id,
                note,
            } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "note".to_string(),
                    entity_id: format!("{}:{}:{}", track_id.get(), clip_id.get(), note.id.get()),
                    path: None,
                });
            }
            Command::RemoveMidiNote {
                track_id,
                clip_id,
                note_id,
            } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "note".to_string(),
                    entity_id: format!("{}:{}:{}", track_id.get(), clip_id.get(), note_id.get()),
                    path: None,
                });
            }
            Command::AddBus { bus_id, .. }
            | Command::RemoveBus { bus_id }
            | Command::SetBusParams { bus_id, .. } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "bus".to_string(),
                    entity_id: bus_id.get().to_string(),
                    path: None,
                });
            }
            Command::ReplaceBusFx { bus_id, .. } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "bus_fx".to_string(),
                    entity_id: bus_id.get().to_string(),
                    path: None,
                });
            }
            Command::SetBusFxParam {
                bus_id,
                node_id,
                key,
                ..
            } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "bus_fx".to_string(),
                    entity_id: bus_id.get().to_string(),
                    path: Some(format!("nodes.{}.params.{}", node_id.get(), key.as_str())),
                });
            }
            Command::SetBusFxBypass {
                bus_id, node_id, ..
            } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "bus_fx".to_string(),
                    entity_id: bus_id.get().to_string(),
                    path: Some(format!("nodes.{}.bypass", node_id.get())),
                });
            }
            Command::ReplaceMasterFx { .. } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "master_fx".to_string(),
                    entity_id: "master".to_string(),
                    path: None,
                });
            }
            Command::SetMasterFxParam { node_id, key, .. } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "master_fx".to_string(),
                    entity_id: "master".to_string(),
                    path: Some(format!("nodes.{}.params.{}", node_id.get(), key.as_str())),
                });
            }
            Command::SetMasterFxBypass { node_id, .. } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "master_fx".to_string(),
                    entity_id: "master".to_string(),
                    path: Some(format!("nodes.{}.bypass", node_id.get())),
                });
            }
            Command::UpsertAutomationLane { lane } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "automation_lane".to_string(),
                    entity_id: lane.id.get().to_string(),
                    path: None,
                });
            }
            Command::RemoveAutomationLane { lane_id } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "automation_lane".to_string(),
                    entity_id: lane_id.get().to_string(),
                    path: None,
                });
            }
            Command::UpsertAutomationPoint { lane_id, point } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "automation_point".to_string(),
                    entity_id: format!("{}:{}", lane_id.get(), point.id.get()),
                    path: None,
                });
            }
            Command::RemoveAutomationPoint { lane_id, point_id } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "automation_point".to_string(),
                    entity_id: format!("{}:{}", lane_id.get(), point_id.get()),
                    path: None,
                });
            }
            Command::UpsertModulator { modulator } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "modulator".to_string(),
                    entity_id: modulator.id.get().to_string(),
                    path: None,
                });
            }
            Command::RemoveModulator { modulator_id } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "modulator".to_string(),
                    entity_id: modulator_id.get().to_string(),
                    path: None,
                });
            }
            Command::UpsertModulationRoute { route } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "modulation_route".to_string(),
                    entity_id: route.id.get().to_string(),
                    path: None,
                });
            }
            Command::RemoveModulationRoute { route_id } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "modulation_route".to_string(),
                    entity_id: route_id.get().to_string(),
                    path: None,
                });
            }
            Command::SetTrackRecordArm { track_id, .. } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "track".to_string(),
                    entity_id: track_id.get().to_string(),
                    path: Some("record_arm".to_string()),
                });
            }
            Command::CommitRecordedMidiTake {
                track_id,
                new_clip_id,
                ..
            } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "track".to_string(),
                    entity_id: track_id.get().to_string(),
                    path: None,
                });
                set.insert(ConflictEntityRef {
                    entity_kind: "clip".to_string(),
                    entity_id: format!("{}:{}", track_id.get(), new_clip_id.get()),
                    path: None,
                });
            }
            Command::RegisterAudioAsset { asset } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "audio_asset".to_string(),
                    entity_id: asset.id.get().to_string(),
                    path: None,
                });
            }
            Command::RemoveAudioAsset { asset_id } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "audio_asset".to_string(),
                    entity_id: asset_id.get().to_string(),
                    path: None,
                });
            }
            Command::AddAudioClip { track_id, clip }
            | Command::UpdateAudioClip { track_id, clip } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "audio_clip".to_string(),
                    entity_id: format!("{}:{}", track_id.get(), clip.id.get()),
                    path: None,
                });
            }
            Command::RemoveAudioClip { track_id, clip_id } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "audio_clip".to_string(),
                    entity_id: format!("{}:{}", track_id.get(), clip_id.get()),
                    path: None,
                });
            }
        }
    }
    set.into_iter().collect()
}

fn apply_split_midi_clip(
    project: &mut Project,
    track_id: TrackId,
    clip_id: ClipId,
    split_tick: Tick,
    right_clip_id: ClipId,
    split_note_ids: &BTreeMap<NoteId, NoteId>,
) -> Result<(), BusError> {
    project.id_allocator.ensure_above(right_clip_id.get())?;
    let track = project
        .tracks
        .get_mut(&track_id)
        .ok_or(BusError::TrackNotFound(track_id))?;
    if track.clips.contains_key(&right_clip_id) {
        return Err(BusError::DuplicateClipId {
            track_id,
            clip_id: right_clip_id,
        });
    }
    let source = track
        .clips
        .get(&clip_id)
        .ok_or(BusError::ClipNotFound { track_id, clip_id })?
        .clone();
    let clip_range = source.tick_range()?;
    if split_tick <= clip_range.start() || split_tick >= clip_range.end() {
        return Err(BusError::InvalidClipSplitPoint {
            track_id,
            clip_id,
            split_tick,
        });
    }

    let left_offset = split_tick.get() - clip_range.start().get();
    let left_duration = TickDuration::new(left_offset).map_err(ModelError::from)?;
    let right_duration =
        TickDuration::new(clip_range.end().get() - split_tick.get()).map_err(ModelError::from)?;

    let mut left_notes = BTreeMap::new();
    let mut right_notes = BTreeMap::new();
    let mut allocated_note_ids = Vec::new();

    for (&note_id, note) in &source.notes {
        let note_start = note.start_offset.get();
        let note_end = note.end_offset()?.get();
        if note_end <= left_offset {
            left_notes.insert(note_id, note.clone());
        } else if note_start >= left_offset {
            let mut moved = note.clone();
            moved.start_offset = Tick::new(note_start - left_offset);
            right_notes.insert(note_id, moved);
        } else {
            let new_note_id =
                *split_note_ids
                    .get(&note_id)
                    .ok_or(BusError::MissingSplitNoteId {
                        track_id,
                        clip_id,
                        note_id,
                    })?;
            allocated_note_ids.push(new_note_id);
            if right_notes.contains_key(&new_note_id) || left_notes.contains_key(&new_note_id) {
                return Err(BusError::DuplicateNoteId {
                    track_id,
                    clip_id: right_clip_id,
                    note_id: new_note_id,
                });
            }
            let mut left_part = note.clone();
            left_part.duration =
                TickDuration::new(left_offset - note_start).map_err(ModelError::from)?;
            left_notes.insert(note_id, left_part);

            let right_part = MidiNote {
                id: new_note_id,
                start_offset: Tick::ZERO,
                duration: TickDuration::new(note_end - left_offset).map_err(ModelError::from)?,
                pitch: note.pitch,
                velocity: note.velocity,
                extra_fields: note.extra_fields.clone(),
            };
            right_notes.insert(new_note_id, right_part);
        }
    }

    for new_note_id in allocated_note_ids {
        project.id_allocator.ensure_above(new_note_id.get())?;
    }

    let track = project
        .tracks
        .get_mut(&track_id)
        .ok_or(BusError::TrackNotFound(track_id))?;
    if let Some(left_clip) = track.clips.get_mut(&clip_id) {
        left_clip.duration = left_duration;
        left_clip.notes = left_notes;
    }
    track.clips.insert(
        right_clip_id,
        MidiClip {
            id: right_clip_id,
            name: source.name,
            start: split_tick,
            duration: right_duration,
            notes: right_notes,
            extra_fields: source.extra_fields,
        },
    );
    Ok(())
}

fn apply_duplicate_midi_clip(
    project: &mut Project,
    track_id: TrackId,
    source_clip_id: ClipId,
    new_clip_id: ClipId,
    target_start: Tick,
    note_id_map: &BTreeMap<NoteId, NoteId>,
) -> Result<(), BusError> {
    project.id_allocator.ensure_above(new_clip_id.get())?;
    let source = {
        let track = project
            .tracks
            .get(&track_id)
            .ok_or(BusError::TrackNotFound(track_id))?;
        if track.clips.contains_key(&new_clip_id) {
            return Err(BusError::DuplicateClipId {
                track_id,
                clip_id: new_clip_id,
            });
        }
        track
            .clips
            .get(&source_clip_id)
            .ok_or(BusError::ClipNotFound {
                track_id,
                clip_id: source_clip_id,
            })?
            .clone()
    };

    let mut duplicated_notes = BTreeMap::new();
    for (&old_note_id, note) in &source.notes {
        let new_note_id =
            *note_id_map
                .get(&old_note_id)
                .ok_or(BusError::MissingDuplicateNoteId {
                    track_id,
                    clip_id: source_clip_id,
                    note_id: old_note_id,
                })?;
        if duplicated_notes.contains_key(&new_note_id) {
            return Err(BusError::DuplicateNoteId {
                track_id,
                clip_id: new_clip_id,
                note_id: new_note_id,
            });
        }
        project.id_allocator.ensure_above(new_note_id.get())?;
        let mut cloned = note.clone();
        cloned.id = new_note_id;
        duplicated_notes.insert(new_note_id, cloned);
    }

    let track = project
        .tracks
        .get_mut(&track_id)
        .ok_or(BusError::TrackNotFound(track_id))?;
    track.clips.insert(
        new_clip_id,
        MidiClip {
            id: new_clip_id,
            name: source.name,
            start: target_start,
            duration: source.duration,
            notes: duplicated_notes,
            extra_fields: source.extra_fields,
        },
    );
    Ok(())
}

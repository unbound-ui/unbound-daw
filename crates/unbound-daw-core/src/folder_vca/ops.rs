use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::automation::{AutomationCurve, AutomationLane, AutomationPoint, AutomationTarget};
use crate::id::{AutomationLaneId, IdAllocator, ProjectRevision, TrackId};
use crate::model::{GainDb, MAX_TRACK_GAIN_DB, MIN_TRACK_GAIN_DB, Project};
use crate::patch::{FiniteF64, NonEmptyString};
use crate::timebase::Tick;

use super::eval::{evaluate_track_base_gain_db, evaluate_vca_automation_lane};
use super::types::{
    FOLDER_VCA_EXTENSION_KEY, FolderMember, FolderVcaError, ProjectFolderVcaState, TrackFolder,
    TrackFolderId, VcaAutomationLane, VcaGroup, VcaGroupId,
};
use super::validate::{validate_project_folder_vca, validate_vca_automation_lane};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum FolderVcaCommand {
    CreateFolder {
        name: NonEmptyString,
        color_index: u8,
        parent_folder_id: Option<TrackFolderId>,
        members: Vec<FolderMember>,
    },
    DeleteFolder {
        folder_id: TrackFolderId,
        promote_members_to_parent: bool,
    },
    SetFolderCollapsed {
        folder_id: TrackFolderId,
        collapsed: bool,
    },
    RenameFolder {
        folder_id: TrackFolderId,
        name: NonEmptyString,
    },
    SetFolderColor {
        folder_id: TrackFolderId,
        color_index: u8,
    },
    AddFolderMember {
        folder_id: TrackFolderId,
        member: FolderMember,
    },
    RemoveFolderMember {
        folder_id: TrackFolderId,
        member: FolderMember,
    },
    MoveFolder {
        folder_id: TrackFolderId,
        new_parent_id: Option<TrackFolderId>,
    },
    CreateVcaGroup {
        name: NonEmptyString,
        color_index: u8,
        master_gain_db: GainDb,
        member_track_ids: Vec<TrackId>,
    },
    DeleteVcaGroup {
        vca_id: VcaGroupId,
    },
    SetVcaMasterGain {
        vca_id: VcaGroupId,
        master_gain_db: GainDb,
    },
    SetVcaMute {
        vca_id: VcaGroupId,
        muted: bool,
    },
    SetVcaSolo {
        vca_id: VcaGroupId,
        soloed: bool,
    },
    SetVcaMembers {
        vca_id: VcaGroupId,
        member_track_ids: Vec<TrackId>,
    },
    SetVcaAutomationLane {
        vca_id: VcaGroupId,
        lane: Option<VcaAutomationLane>,
    },
    BakeVcaAutomationToMembers {
        vca_id: VcaGroupId,
        reset_vca_after_bake: bool,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FolderVcaUndoRecord {
    pub command: FolderVcaCommand,
    pub previous_revision: ProjectRevision,
    pub next_revision: ProjectRevision,
    pub before_state: ProjectFolderVcaState,
    pub after_state: ProjectFolderVcaState,
    pub before_track_gains: BTreeMap<TrackId, GainDb>,
    pub after_track_gains: BTreeMap<TrackId, GainDb>,
    pub before_automation_lanes: BTreeMap<AutomationLaneId, AutomationLane>,
    pub after_automation_lanes: BTreeMap<AutomationLaneId, AutomationLane>,
    pub before_id_allocator: IdAllocator,
    pub after_id_allocator: IdAllocator,
    pub created_folder_id: Option<TrackFolderId>,
    pub created_vca_id: Option<VcaGroupId>,
}

pub fn load_project_folder_vca(project: &Project) -> Result<ProjectFolderVcaState, FolderVcaError> {
    let Some(raw) = project.extra_fields.get(FOLDER_VCA_EXTENSION_KEY) else {
        return Ok(ProjectFolderVcaState::default());
    };
    let state: ProjectFolderVcaState = serde_json::from_value(raw.clone()).map_err(|err| {
        FolderVcaError::InvalidExtensionPayload {
            reason: err.to_string(),
        }
    })?;
    validate_project_folder_vca(project, &state)?;
    Ok(state)
}

pub fn store_project_folder_vca(
    project: &mut Project,
    state: &ProjectFolderVcaState,
) -> Result<(), FolderVcaError> {
    validate_project_folder_vca(project, state)?;
    if state.is_empty() {
        project.extra_fields.remove(FOLDER_VCA_EXTENSION_KEY);
    } else {
        let value =
            serde_json::to_value(state).map_err(|err| FolderVcaError::InvalidExtensionPayload {
                reason: err.to_string(),
            })?;
        project
            .extra_fields
            .insert(FOLDER_VCA_EXTENSION_KEY.to_string(), value);
    }
    Ok(())
}

pub fn apply_folder_vca_command(
    project: &mut Project,
    command: &FolderVcaCommand,
) -> Result<FolderVcaUndoRecord, FolderVcaError> {
    let before_state = load_project_folder_vca(project)?;
    let mut after_state = before_state.clone();
    let before_track_gains: BTreeMap<TrackId, GainDb> = project
        .tracks
        .iter()
        .map(|(&id, track)| (id, track.gain_db))
        .collect();
    let mut after_track_gains = before_track_gains.clone();
    let before_automation_lanes = project.automation_lanes.clone();
    let mut after_automation_lanes = before_automation_lanes.clone();
    let before_id_allocator = project.id_allocator.clone();
    let mut after_id_allocator = before_id_allocator.clone();
    let mut created_folder_id = None;
    let mut created_vca_id = None;

    match command {
        FolderVcaCommand::CreateFolder {
            name,
            color_index,
            parent_folder_id,
            members,
        } => {
            let folder_id = after_state.allocate_folder_id()?;
            if let Some(pid) = parent_folder_id {
                let parent = after_state
                    .folders
                    .get_mut(pid)
                    .ok_or(FolderVcaError::FolderNotFound(*pid))?;
                parent.members.push(FolderMember::Folder(folder_id));
            }
            for &member in members {
                if let FolderMember::Folder(child_id) = member {
                    let old_parent = after_state
                        .folders
                        .get(&child_id)
                        .ok_or(FolderVcaError::FolderNotFound(child_id))?
                        .parent_folder_id;
                    if let Some(old_pid) = old_parent
                        && let Some(old_parent_folder) = after_state.folders.get_mut(&old_pid)
                    {
                        old_parent_folder
                            .members
                            .retain(|m| *m != FolderMember::Folder(child_id));
                    }
                    if let Some(child_folder) = after_state.folders.get_mut(&child_id) {
                        child_folder.parent_folder_id = Some(folder_id);
                    }
                }
            }
            after_state.folders.insert(
                folder_id,
                TrackFolder {
                    id: folder_id,
                    name: name.clone(),
                    color_index: *color_index,
                    collapsed: false,
                    parent_folder_id: *parent_folder_id,
                    members: members.clone(),
                    extra_fields: BTreeMap::new(),
                },
            );
            created_folder_id = Some(folder_id);
        }
        FolderVcaCommand::DeleteFolder {
            folder_id,
            promote_members_to_parent,
        } => {
            let removed = after_state
                .folders
                .remove(folder_id)
                .ok_or(FolderVcaError::FolderNotFound(*folder_id))?;
            if let Some(parent_id) = removed.parent_folder_id
                && let Some(parent) = after_state.folders.get_mut(&parent_id)
            {
                parent
                    .members
                    .retain(|m| *m != FolderMember::Folder(*folder_id));
            }
            for member in removed.members {
                if *promote_members_to_parent {
                    if let Some(parent_id) = removed.parent_folder_id {
                        if let Some(parent) = after_state.folders.get_mut(&parent_id) {
                            parent.members.push(member);
                        }
                        if let FolderMember::Folder(child_id) = member
                            && let Some(child) = after_state.folders.get_mut(&child_id)
                        {
                            child.parent_folder_id = Some(parent_id);
                        }
                    } else if let FolderMember::Folder(child_id) = member
                        && let Some(child) = after_state.folders.get_mut(&child_id)
                    {
                        child.parent_folder_id = None;
                    }
                } else if let FolderMember::Folder(child_id) = member
                    && let Some(child) = after_state.folders.get_mut(&child_id)
                {
                    child.parent_folder_id = None;
                }
            }
        }
        FolderVcaCommand::SetFolderCollapsed {
            folder_id,
            collapsed,
        } => {
            let folder = after_state
                .folders
                .get_mut(folder_id)
                .ok_or(FolderVcaError::FolderNotFound(*folder_id))?;
            folder.collapsed = *collapsed;
        }
        FolderVcaCommand::RenameFolder { folder_id, name } => {
            let folder = after_state
                .folders
                .get_mut(folder_id)
                .ok_or(FolderVcaError::FolderNotFound(*folder_id))?;
            folder.name = name.clone();
        }
        FolderVcaCommand::SetFolderColor {
            folder_id,
            color_index,
        } => {
            let folder = after_state
                .folders
                .get_mut(folder_id)
                .ok_or(FolderVcaError::FolderNotFound(*folder_id))?;
            folder.color_index = *color_index;
        }
        FolderVcaCommand::AddFolderMember { folder_id, member } => {
            if !after_state.folders.contains_key(folder_id) {
                return Err(FolderVcaError::FolderNotFound(*folder_id));
            }
            if let FolderMember::Folder(child_id) = *member {
                let old_parent = after_state
                    .folders
                    .get(&child_id)
                    .ok_or(FolderVcaError::FolderNotFound(child_id))?
                    .parent_folder_id;
                if let Some(old_pid) = old_parent
                    && let Some(old_parent_folder) = after_state.folders.get_mut(&old_pid)
                {
                    old_parent_folder
                        .members
                        .retain(|m| *m != FolderMember::Folder(child_id));
                }
                if let Some(child_folder) = after_state.folders.get_mut(&child_id) {
                    child_folder.parent_folder_id = Some(*folder_id);
                }
            }
            let folder = after_state
                .folders
                .get_mut(folder_id)
                .ok_or(FolderVcaError::FolderNotFound(*folder_id))?;
            folder.members.push(*member);
        }
        FolderVcaCommand::RemoveFolderMember { folder_id, member } => {
            let folder = after_state
                .folders
                .get_mut(folder_id)
                .ok_or(FolderVcaError::FolderNotFound(*folder_id))?;
            folder.members.retain(|m| m != member);
            if let FolderMember::Folder(child_id) = *member
                && let Some(child) = after_state.folders.get_mut(&child_id)
                && child.parent_folder_id == Some(*folder_id)
            {
                child.parent_folder_id = None;
            }
        }
        FolderVcaCommand::MoveFolder {
            folder_id,
            new_parent_id,
        } => {
            let old_parent = after_state
                .folders
                .get(folder_id)
                .ok_or(FolderVcaError::FolderNotFound(*folder_id))?
                .parent_folder_id;
            if let Some(old_pid) = old_parent
                && let Some(old_parent_folder) = after_state.folders.get_mut(&old_pid)
            {
                old_parent_folder
                    .members
                    .retain(|m| *m != FolderMember::Folder(*folder_id));
            }
            if let Some(new_pid) = *new_parent_id {
                let new_parent = after_state
                    .folders
                    .get_mut(&new_pid)
                    .ok_or(FolderVcaError::FolderNotFound(new_pid))?;
                new_parent.members.push(FolderMember::Folder(*folder_id));
            }
            if let Some(folder) = after_state.folders.get_mut(folder_id) {
                folder.parent_folder_id = *new_parent_id;
            }
        }
        FolderVcaCommand::CreateVcaGroup {
            name,
            color_index,
            master_gain_db,
            member_track_ids,
        } => {
            let vca_id = after_state.allocate_vca_id()?;
            after_state.vca_groups.insert(
                vca_id,
                VcaGroup {
                    id: vca_id,
                    name: name.clone(),
                    color_index: *color_index,
                    master_gain_db: *master_gain_db,
                    muted: false,
                    soloed: false,
                    member_track_ids: member_track_ids.clone(),
                    automation_lane: None,
                    extra_fields: BTreeMap::new(),
                },
            );
            created_vca_id = Some(vca_id);
        }
        FolderVcaCommand::DeleteVcaGroup { vca_id } => {
            if after_state.vca_groups.remove(vca_id).is_none() {
                return Err(FolderVcaError::VcaGroupNotFound(*vca_id));
            }
        }
        FolderVcaCommand::SetVcaMasterGain {
            vca_id,
            master_gain_db,
        } => {
            let vca = after_state
                .vca_groups
                .get_mut(vca_id)
                .ok_or(FolderVcaError::VcaGroupNotFound(*vca_id))?;
            vca.master_gain_db = *master_gain_db;
        }
        FolderVcaCommand::SetVcaMute { vca_id, muted } => {
            let vca = after_state
                .vca_groups
                .get_mut(vca_id)
                .ok_or(FolderVcaError::VcaGroupNotFound(*vca_id))?;
            vca.muted = *muted;
        }
        FolderVcaCommand::SetVcaSolo { vca_id, soloed } => {
            let vca = after_state
                .vca_groups
                .get_mut(vca_id)
                .ok_or(FolderVcaError::VcaGroupNotFound(*vca_id))?;
            vca.soloed = *soloed;
        }
        FolderVcaCommand::SetVcaMembers {
            vca_id,
            member_track_ids,
        } => {
            let vca = after_state
                .vca_groups
                .get_mut(vca_id)
                .ok_or(FolderVcaError::VcaGroupNotFound(*vca_id))?;
            vca.member_track_ids = member_track_ids.clone();
        }
        FolderVcaCommand::SetVcaAutomationLane { vca_id, lane } => {
            if let Some(l) = lane {
                validate_vca_automation_lane(l)?;
            }
            let vca = after_state
                .vca_groups
                .get_mut(vca_id)
                .ok_or(FolderVcaError::VcaGroupNotFound(*vca_id))?;
            vca.automation_lane = lane.clone();
        }
        FolderVcaCommand::BakeVcaAutomationToMembers {
            vca_id,
            reset_vca_after_bake,
        } => {
            let vca = after_state
                .vca_groups
                .get(vca_id)
                .ok_or(FolderVcaError::VcaGroupNotFound(*vca_id))?
                .clone();

            let has_vca_curve = vca
                .automation_lane
                .as_ref()
                .is_some_and(|l| l.enabled && !l.points.is_empty());

            for &track_id in &vca.member_track_ids {
                if !project.tracks.contains_key(&track_id) {
                    return Err(FolderVcaError::TrackNotFound(track_id));
                }
                let target = AutomationTarget::TrackGainDb { track_id };
                let existing_lane_id = after_automation_lanes
                    .iter()
                    .find(|(_, lane)| lane.target == target)
                    .map(|(&id, _)| id);

                if !has_vca_curve {
                    let offset = vca.master_gain_db.get();
                    if let Some(base_gain) = after_track_gains.get(&track_id).copied() {
                        let baked =
                            (base_gain.get() + offset).clamp(MIN_TRACK_GAIN_DB, MAX_TRACK_GAIN_DB);
                        let new_gain = GainDb::new(baked).map_err(|err| {
                            FolderVcaError::InvalidAutomationPoint {
                                reason: err.to_string(),
                            }
                        })?;
                        after_track_gains.insert(track_id, new_gain);
                    }
                    if let Some(lane_id) = existing_lane_id
                        && let Some(lane) = after_automation_lanes.get_mut(&lane_id)
                    {
                        for pt in lane.points.values_mut() {
                            let baked = (pt.value.get() + offset)
                                .clamp(MIN_TRACK_GAIN_DB, MAX_TRACK_GAIN_DB);
                            pt.value = FiniteF64::new(baked).map_err(|err| {
                                FolderVcaError::InvalidAutomationPoint {
                                    reason: err.to_string(),
                                }
                            })?;
                        }
                    }
                } else {
                    let vca_lane = vca
                        .automation_lane
                        .as_ref()
                        .ok_or(FolderVcaError::VcaGroupNotFound(*vca_id))?;
                    let mut ticks: BTreeSet<u64> = BTreeSet::new();
                    for pt in &vca_lane.points {
                        ticks.insert(pt.tick.get());
                    }
                    if let Some(lane_id) = existing_lane_id
                        && let Some(lane) = after_automation_lanes.get(&lane_id)
                    {
                        for pt in lane.points.values() {
                            ticks.insert(pt.tick.get());
                        }
                    }

                    let lane_id = match existing_lane_id {
                        Some(id) => id,
                        None => after_id_allocator
                            .allocate_automation_lane()
                            .map_err(|_| FolderVcaError::IdOverflow)?,
                    };

                    let mut new_points = BTreeMap::new();
                    for raw_tick in ticks {
                        let tick = Tick::new(raw_tick);
                        let base_db = evaluate_track_base_gain_db(project, track_id, tick)?;
                        let vca_db =
                            evaluate_vca_automation_lane(vca_lane, vca.master_gain_db.get(), tick);
                        let combined =
                            (base_db + vca_db).clamp(MIN_TRACK_GAIN_DB, MAX_TRACK_GAIN_DB);
                        let point_id = after_id_allocator
                            .allocate_automation_point()
                            .map_err(|_| FolderVcaError::IdOverflow)?;
                        let curve = vca_lane
                            .points
                            .iter()
                            .find(|p| p.tick.get() == raw_tick)
                            .map(|p| p.curve)
                            .unwrap_or(AutomationCurve::Linear);
                        new_points.insert(
                            point_id,
                            AutomationPoint {
                                id: point_id,
                                tick,
                                value: FiniteF64::new(combined).map_err(|err| {
                                    FolderVcaError::InvalidAutomationPoint {
                                        reason: err.to_string(),
                                    }
                                })?,
                                curve,
                                extra_fields: BTreeMap::new(),
                            },
                        );
                    }

                    let extra_fields = existing_lane_id
                        .and_then(|id| after_automation_lanes.get(&id))
                        .map(|l| l.extra_fields.clone())
                        .unwrap_or_default();
                    after_automation_lanes.insert(
                        lane_id,
                        AutomationLane {
                            id: lane_id,
                            target,
                            enabled: true,
                            points: new_points,
                            extra_fields,
                        },
                    );
                }
            }

            if *reset_vca_after_bake
                && let Some(target_vca) = after_state.vca_groups.get_mut(vca_id)
            {
                let zero =
                    GainDb::new(0.0).map_err(|err| FolderVcaError::InvalidAutomationPoint {
                        reason: err.to_string(),
                    })?;
                target_vca.master_gain_db = zero;
                target_vca.automation_lane = None;
            }
        }
    }

    validate_project_folder_vca(project, &after_state)?;

    let previous_revision = project.revision;
    let next_revision = previous_revision
        .next()
        .map_err(|_| FolderVcaError::RevisionOverflow)?;

    for (&track_id, &gain) in &after_track_gains {
        if let Some(track) = project.tracks.get_mut(&track_id) {
            track.gain_db = gain;
        }
    }
    project.automation_lanes = after_automation_lanes.clone();
    project.id_allocator = after_id_allocator.clone();
    store_project_folder_vca(project, &after_state)?;
    project.revision = next_revision;

    Ok(FolderVcaUndoRecord {
        command: command.clone(),
        previous_revision,
        next_revision,
        before_state,
        after_state,
        before_track_gains,
        after_track_gains,
        before_automation_lanes,
        after_automation_lanes,
        before_id_allocator,
        after_id_allocator,
        created_folder_id,
        created_vca_id,
    })
}

pub fn undo_folder_vca_record(
    project: &mut Project,
    record: &FolderVcaUndoRecord,
) -> Result<(), FolderVcaError> {
    validate_project_folder_vca(project, &record.before_state)?;
    for (&track_id, &gain) in &record.before_track_gains {
        if let Some(track) = project.tracks.get_mut(&track_id) {
            track.gain_db = gain;
        }
    }
    project.automation_lanes = record.before_automation_lanes.clone();
    project.id_allocator = record.before_id_allocator.clone();
    store_project_folder_vca(project, &record.before_state)?;
    project.revision = record.previous_revision;
    Ok(())
}

pub fn redo_folder_vca_record(
    project: &mut Project,
    record: &FolderVcaUndoRecord,
) -> Result<(), FolderVcaError> {
    validate_project_folder_vca(project, &record.after_state)?;
    for (&track_id, &gain) in &record.after_track_gains {
        if let Some(track) = project.tracks.get_mut(&track_id) {
            track.gain_db = gain;
        }
    }
    project.automation_lanes = record.after_automation_lanes.clone();
    project.id_allocator = record.after_id_allocator.clone();
    store_project_folder_vca(project, &record.after_state)?;
    project.revision = record.next_revision;
    Ok(())
}

#[derive(Debug, Clone, Default)]
pub struct FolderVcaHistory {
    undo_stack: Vec<FolderVcaUndoRecord>,
    redo_stack: Vec<FolderVcaUndoRecord>,
}

impl FolderVcaHistory {
    pub const fn new() -> Self {
        Self {
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
        }
    }

    pub fn apply(
        &mut self,
        project: &mut Project,
        command: &FolderVcaCommand,
    ) -> Result<FolderVcaUndoRecord, FolderVcaError> {
        let record = apply_folder_vca_command(project, command)?;
        self.undo_stack.push(record.clone());
        self.redo_stack.clear();
        Ok(record)
    }

    pub fn undo(
        &mut self,
        project: &mut Project,
    ) -> Result<Option<FolderVcaUndoRecord>, FolderVcaError> {
        let Some(record) = self.undo_stack.last().cloned() else {
            return Ok(None);
        };
        undo_folder_vca_record(project, &record)?;
        self.undo_stack.pop();
        self.redo_stack.push(record.clone());
        Ok(Some(record))
    }

    pub fn redo(
        &mut self,
        project: &mut Project,
    ) -> Result<Option<FolderVcaUndoRecord>, FolderVcaError> {
        let Some(record) = self.redo_stack.last().cloned() else {
            return Ok(None);
        };
        redo_folder_vca_record(project, &record)?;
        self.redo_stack.pop();
        self.undo_stack.push(record.clone());
        Ok(Some(record))
    }

    pub fn undo_len(&self) -> usize {
        self.undo_stack.len()
    }

    pub fn redo_len(&self) -> usize {
        self.redo_stack.len()
    }

    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }
}

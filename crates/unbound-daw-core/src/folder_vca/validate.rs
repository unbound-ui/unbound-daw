use std::collections::{BTreeMap, BTreeSet};

use crate::automation::{AutomationCurve, MAX_AUTOMATION_TENSION, MIN_AUTOMATION_TENSION};
use crate::id::TrackId;
use crate::model::Project;

use super::types::{
    FolderMember, FolderVcaError, MAX_FOLDER_COLOR_INDEX, MAX_VCA_COLOR_INDEX,
    ProjectFolderVcaState, TrackFolder, TrackFolderId, VcaAutomationLane,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum VisitState {
    Visiting,
    Visited,
}

pub fn validate_folder_dag(
    folders: &BTreeMap<TrackFolderId, TrackFolder>,
) -> Result<(), FolderVcaError> {
    let mut track_owners: BTreeMap<TrackId, TrackFolderId> = BTreeMap::new();

    for (&map_id, folder) in folders {
        if folder.id != map_id {
            return Err(FolderVcaError::DuplicateFolderId(folder.id));
        }
        if folder.color_index > MAX_FOLDER_COLOR_INDEX {
            return Err(FolderVcaError::InvalidColorIndex {
                color_index: folder.color_index,
            });
        }
        if let Some(parent_id) = folder.parent_folder_id {
            if parent_id == map_id {
                return Err(FolderVcaError::FolderCycleDetected {
                    cycle_path: vec![map_id, map_id],
                });
            }
            let parent = folders
                .get(&parent_id)
                .ok_or(FolderVcaError::FolderNotFound(parent_id))?;
            if !parent.members.contains(&FolderMember::Folder(map_id)) {
                return Err(FolderVcaError::FolderParentMismatch {
                    child_id: map_id,
                    expected_parent: Some(parent_id),
                    actual_parent: None,
                });
            }
        }

        let mut seen_members: BTreeSet<FolderMember> = BTreeSet::new();
        for &member in &folder.members {
            if !seen_members.insert(member) {
                return Err(FolderVcaError::DuplicateFolderMember {
                    folder_id: map_id,
                    member,
                });
            }
            match member {
                FolderMember::Track(track_id) => {
                    if let Some(&existing_folder_id) = track_owners.get(&track_id) {
                        return Err(FolderVcaError::TrackAlreadyInFolder {
                            track_id,
                            existing_folder_id,
                        });
                    }
                    track_owners.insert(track_id, map_id);
                }
                FolderMember::Folder(child_id) => {
                    if child_id == map_id {
                        return Err(FolderVcaError::FolderCycleDetected {
                            cycle_path: vec![map_id, child_id],
                        });
                    }
                    let child = folders
                        .get(&child_id)
                        .ok_or(FolderVcaError::FolderNotFound(child_id))?;
                    if child.parent_folder_id != Some(map_id) {
                        return Err(FolderVcaError::FolderParentMismatch {
                            child_id,
                            expected_parent: Some(map_id),
                            actual_parent: child.parent_folder_id,
                        });
                    }
                }
            }
        }
    }

    let mut visit_state: BTreeMap<TrackFolderId, VisitState> = BTreeMap::new();
    let mut stack: Vec<TrackFolderId> = Vec::new();
    for &folder_id in folders.keys() {
        if !visit_state.contains_key(&folder_id) {
            dfs_check_cycles(folder_id, folders, &mut visit_state, &mut stack)?;
        }
    }

    Ok(())
}

fn dfs_check_cycles(
    current: TrackFolderId,
    folders: &BTreeMap<TrackFolderId, TrackFolder>,
    visit_state: &mut BTreeMap<TrackFolderId, VisitState>,
    stack: &mut Vec<TrackFolderId>,
) -> Result<(), FolderVcaError> {
    visit_state.insert(current, VisitState::Visiting);
    stack.push(current);

    if let Some(folder) = folders.get(&current) {
        for &member in &folder.members {
            if let FolderMember::Folder(child_id) = member {
                match visit_state.get(&child_id).copied() {
                    Some(VisitState::Visiting) => {
                        let start_idx = stack.iter().position(|&id| id == child_id).unwrap_or(0);
                        let mut cycle_path = stack[start_idx..].to_vec();
                        cycle_path.push(child_id);
                        return Err(FolderVcaError::FolderCycleDetected { cycle_path });
                    }
                    Some(VisitState::Visited) => {}
                    None => {
                        dfs_check_cycles(child_id, folders, visit_state, stack)?;
                    }
                }
            }
        }
    }

    stack.pop();
    visit_state.insert(current, VisitState::Visited);
    Ok(())
}

pub fn validate_vca_automation_lane(lane: &VcaAutomationLane) -> Result<(), FolderVcaError> {
    let mut last_tick: Option<u64> = None;
    for point in &lane.points {
        let tick = point.tick.get();
        if let Some(prev) = last_tick
            && tick <= prev
        {
            return Err(FolderVcaError::InvalidAutomationPoint {
                reason: format!(
                    "automation point tick {tick} must be strictly greater than previous tick {prev}"
                ),
            });
        }
        last_tick = Some(tick);
        if let AutomationCurve::Exponential { tension } = point.curve {
            let t = tension.get();
            if !(MIN_AUTOMATION_TENSION..=MAX_AUTOMATION_TENSION).contains(&t) {
                return Err(FolderVcaError::InvalidAutomationPoint {
                    reason: format!(
                        "exponential tension {t} out of range {MIN_AUTOMATION_TENSION}..={MAX_AUTOMATION_TENSION}"
                    ),
                });
            }
        }
    }
    Ok(())
}

pub fn validate_project_folder_vca(
    project: &Project,
    state: &ProjectFolderVcaState,
) -> Result<(), FolderVcaError> {
    validate_folder_dag(&state.folders)?;

    for folder in state.folders.values() {
        for &member in &folder.members {
            if let FolderMember::Track(track_id) = member
                && !project.tracks.contains_key(&track_id)
            {
                return Err(FolderVcaError::TrackNotFound(track_id));
            }
        }
    }

    for (&map_id, vca) in &state.vca_groups {
        if vca.id != map_id {
            return Err(FolderVcaError::DuplicateVcaGroupId(vca.id));
        }
        if vca.color_index > MAX_VCA_COLOR_INDEX {
            return Err(FolderVcaError::InvalidColorIndex {
                color_index: vca.color_index,
            });
        }
        let mut seen_tracks: BTreeSet<TrackId> = BTreeSet::new();
        for &track_id in &vca.member_track_ids {
            if !project.tracks.contains_key(&track_id) {
                return Err(FolderVcaError::TrackNotFound(track_id));
            }
            if !seen_tracks.insert(track_id) {
                return Err(FolderVcaError::DuplicateVcaMember {
                    vca_id: map_id,
                    track_id,
                });
            }
        }
        if let Some(lane) = &vca.automation_lane {
            validate_vca_automation_lane(lane)?;
        }
    }

    Ok(())
}

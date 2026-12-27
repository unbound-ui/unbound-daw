use std::collections::BTreeMap;

use unbound_daw_core::automation::{AutomationLane, AutomationPoint};
use unbound_daw_core::bus::{Actor, Command, Transaction};
use unbound_daw_core::id::IdAllocator;
use unbound_daw_core::model::Project;
use unbound_daw_core::patch::FiniteF64;
use unbound_daw_core::timebase::Tick;

use crate::views::viewmodel::actions::make_transaction;
use crate::views::viewmodel::{ViewModelError, WorkspaceAction, automation_target_range};

pub(super) fn compile_automation_action(
    project: &Project,
    alloc: &mut IdAllocator,
    action: &WorkspaceAction,
    actor: Actor,
) -> Option<Result<Option<Transaction>, ViewModelError>> {
    match action {
        WorkspaceAction::EnsureTrackAutomationLane { track_id, target } => {
            if !project.tracks.contains_key(track_id) {
                return Some(Err(ViewModelError::TrackNotFound));
            }
            if project
                .automation_lanes
                .values()
                .any(|lane| &lane.target == target)
            {
                return Some(Ok(None));
            }
            let lane_id = match alloc.allocate_automation_lane() {
                Ok(id) => id,
                Err(_) => return Some(Err(ViewModelError::IdOverflow)),
            };
            let lane = AutomationLane {
                id: lane_id,
                target: target.clone(),
                enabled: true,
                points: BTreeMap::new(),
                extra_fields: BTreeMap::new(),
            };
            let cmd = Command::UpsertAutomationLane { lane };
            Some(make_transaction(alloc, actor, "新建自动化轨", vec![cmd]).map(Some))
        }
        WorkspaceAction::RemoveAutomationLane { lane_id } => {
            if !project.automation_lanes.contains_key(lane_id) {
                return Some(Err(ViewModelError::AutomationLaneNotFound));
            }
            let cmd = Command::RemoveAutomationLane { lane_id: *lane_id };
            Some(make_transaction(alloc, actor, "删除自动化轨", vec![cmd]).map(Some))
        }
        WorkspaceAction::UpsertAutomationPoint {
            lane_id,
            point_id,
            tick,
            value,
            curve,
        } => {
            let Some(lane) = project.automation_lanes.get(lane_id) else {
                return Some(Err(ViewModelError::AutomationLaneNotFound));
            };
            if !value.is_finite() {
                return Some(Err(ViewModelError::InvalidAutomationValue));
            }
            let (min, max) = automation_target_range(&lane.target);
            let clamped = value.clamp(min, max);
            let Ok(finite_val) = FiniteF64::new(clamped) else {
                return Some(Err(ViewModelError::InvalidAutomationValue));
            };
            let resolved_id = match point_id {
                Some(existing) => *existing,
                None => match alloc.allocate_automation_point() {
                    Ok(id) => id,
                    Err(_) => return Some(Err(ViewModelError::IdOverflow)),
                },
            };
            let point = AutomationPoint {
                id: resolved_id,
                tick: Tick::new(*tick),
                value: finite_val,
                curve: *curve,
                extra_fields: BTreeMap::new(),
            };
            let cmd = Command::UpsertAutomationPoint {
                lane_id: *lane_id,
                point,
            };
            Some(make_transaction(alloc, actor, "编辑自动化关键帧", vec![cmd]).map(Some))
        }
        WorkspaceAction::RemoveAutomationPoint { lane_id, point_id } => {
            let Some(lane) = project.automation_lanes.get(lane_id) else {
                return Some(Err(ViewModelError::AutomationLaneNotFound));
            };
            if !lane.points.contains_key(point_id) {
                return Some(Err(ViewModelError::AutomationPointNotFound));
            }
            let cmd = Command::RemoveAutomationPoint {
                lane_id: *lane_id,
                point_id: *point_id,
            };
            Some(make_transaction(alloc, actor, "删除自动化关键帧", vec![cmd]).map(Some))
        }
        _ => None,
    }
}

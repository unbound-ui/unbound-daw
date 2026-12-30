use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::error::AdaptiveMusicError;
use super::segment::{MusicSegmentSpec, SegmentId};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct StateGroupId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct StateValueId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct SwitchGroupId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct SwitchValueId(pub u32);

pub type StateGroup = BTreeMap<StateValueId, String>;
pub type SwitchGroup = BTreeMap<SwitchValueId, String>;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StateSwitchRoute {
    pub state_conditions: BTreeMap<StateGroupId, StateValueId>,
    pub switch_conditions: BTreeMap<SwitchGroupId, SwitchValueId>,
    pub target_segment_id: SegmentId,
    pub priority: u16,
}

impl StateSwitchRoute {
    pub fn matches(
        &self,
        active_states: &BTreeMap<StateGroupId, StateValueId>,
        active_switches: &BTreeMap<SwitchGroupId, SwitchValueId>,
    ) -> bool {
        let states_match = self
            .state_conditions
            .iter()
            .all(|(group, expected)| active_states.get(group) == Some(expected));
        if !states_match {
            return false;
        }
        self.switch_conditions
            .iter()
            .all(|(group, expected)| active_switches.get(group) == Some(expected))
    }

    pub fn specificity(&self) -> usize {
        self.state_conditions.len() + self.switch_conditions.len()
    }
}

pub fn validate_state_and_switch_groups(
    state_groups: &BTreeMap<StateGroupId, StateGroup>,
    switch_groups: &BTreeMap<SwitchGroupId, SwitchGroup>,
) -> Result<(), AdaptiveMusicError> {
    for (&group_id, values) in state_groups {
        if values.is_empty() {
            return Err(AdaptiveMusicError::EmptyStateGroup { group_id });
        }
        for (&value_id, label) in values {
            if label.trim().is_empty() {
                return Err(AdaptiveMusicError::EmptyStateValueName { group_id, value_id });
            }
        }
    }
    for (&group_id, values) in switch_groups {
        if values.is_empty() {
            return Err(AdaptiveMusicError::EmptySwitchGroup { group_id });
        }
        for (&value_id, label) in values {
            if label.trim().is_empty() {
                return Err(AdaptiveMusicError::EmptySwitchValueName { group_id, value_id });
            }
        }
    }
    Ok(())
}

pub fn validate_routes(
    routes: &[StateSwitchRoute],
    state_groups: &BTreeMap<StateGroupId, StateGroup>,
    switch_groups: &BTreeMap<SwitchGroupId, SwitchGroup>,
    segments: &BTreeMap<SegmentId, MusicSegmentSpec>,
) -> Result<(), AdaptiveMusicError> {
    for (route_index, route) in routes.iter().enumerate() {
        for (&group_id, &value_id) in &route.state_conditions {
            let valid = state_groups
                .get(&group_id)
                .is_some_and(|values| values.contains_key(&value_id));
            if !valid {
                return Err(AdaptiveMusicError::UnknownRouteState {
                    route_index,
                    group_id,
                    value_id,
                });
            }
        }
        for (&group_id, &value_id) in &route.switch_conditions {
            let valid = switch_groups
                .get(&group_id)
                .is_some_and(|values| values.contains_key(&value_id));
            if !valid {
                return Err(AdaptiveMusicError::UnknownRouteSwitch {
                    route_index,
                    group_id,
                    value_id,
                });
            }
        }
        if !segments.contains_key(&route.target_segment_id) {
            return Err(AdaptiveMusicError::UnknownRouteTargetSegment {
                route_index,
                segment_id: route.target_segment_id,
            });
        }
    }
    Ok(())
}

pub fn resolve_route_target_segment(
    routes: &[StateSwitchRoute],
    active_states: &BTreeMap<StateGroupId, StateValueId>,
    active_switches: &BTreeMap<SwitchGroupId, SwitchValueId>,
) -> Option<SegmentId> {
    let mut best: Option<(u16, usize, SegmentId)> = None;
    for route in routes {
        if !route.matches(active_states, active_switches) {
            continue;
        }
        let candidate_key = (route.priority, route.specificity());
        let replace = match best {
            None => true,
            Some((best_priority, best_spec, _)) => candidate_key > (best_priority, best_spec),
        };
        if replace {
            best = Some((route.priority, route.specificity(), route.target_segment_id));
        }
    }
    best.map(|(_, _, segment_id)| segment_id)
}

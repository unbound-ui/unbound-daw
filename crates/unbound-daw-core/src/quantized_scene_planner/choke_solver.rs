use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::error::ScenePlannerError;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FollowLinkNode {
    pub scene_id: String,
    pub next_scene_id: Option<String>,
    pub after_cycles: u16,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChokeResolutionPlan {
    pub started_tracks: BTreeSet<String>,
    pub stopped_tracks: BTreeSet<String>,
    pub active_by_group: BTreeMap<String, String>,
}

pub fn resolve_choke_group_state(
    active_choke_owners: &mut BTreeMap<String, String>,
    group_id: &str,
    winner_track_id: &str,
) -> ChokeResolutionPlan {
    let mut started_tracks = BTreeSet::new();
    let mut stopped_tracks = BTreeSet::new();

    if let Some(previous_owner) = active_choke_owners.get(group_id)
        && previous_owner != winner_track_id
    {
        stopped_tracks.insert(previous_owner.clone());
    }

    active_choke_owners.insert(group_id.to_owned(), winner_track_id.to_owned());
    started_tracks.insert(winner_track_id.to_owned());

    ChokeResolutionPlan {
        started_tracks,
        stopped_tracks,
        active_by_group: active_choke_owners.clone(),
    }
}

pub fn validate_follow_chain_nodes(
    nodes: &[FollowLinkNode],
    start_scene_id: &str,
    max_depth: usize,
) -> Result<Vec<String>, ScenePlannerError> {
    let mut index: BTreeMap<&str, &FollowLinkNode> = BTreeMap::new();
    for node in nodes {
        index.insert(node.scene_id.as_str(), node);
    }

    if !index.contains_key(start_scene_id) {
        return Err(ScenePlannerError::UnknownTargetScene {
            scene_id: start_scene_id.to_owned(),
        });
    }

    let mut visited: BTreeSet<&str> = BTreeSet::new();
    let mut chain: Vec<String> = Vec::new();
    let mut current = start_scene_id;

    loop {
        if !visited.insert(current) {
            return Err(ScenePlannerError::FollowActionCycle {
                scene_id: current.to_owned(),
            });
        }

        let Some(node) = index.get(current) else {
            return Err(ScenePlannerError::UnknownTargetScene {
                scene_id: current.to_owned(),
            });
        };

        chain.push(node.scene_id.clone());
        if chain.len() > max_depth {
            return Err(ScenePlannerError::FollowChainTooDeep {
                depth: chain.len(),
                max: max_depth,
            });
        }

        match node.next_scene_id.as_deref() {
            Some(next_id) => {
                current = next_id;
            }
            None => return Ok(chain),
        }
    }
}

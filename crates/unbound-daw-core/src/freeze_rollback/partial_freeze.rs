use std::collections::{BTreeMap, BTreeSet, VecDeque};

use serde::{Deserialize, Serialize};

use crate::freeze::{FreezeAssetMeta, TrackFreezeState};
use crate::id::{PatchNodeId, TrackId};
use crate::model::{Project, Track};

use super::ProjectFreezeRollbackState;
use super::error::FreezeRollbackError;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FxSlotDescriptor {
    pub slot_index: usize,
    pub node_id: PatchNodeId,
    pub node_kind: String,
    pub bypassed: bool,
    pub is_instrument: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PartialFreezeState {
    pub track_id: TrackId,
    pub freeze_up_to_slot: usize,
    pub ordered_slots: Vec<FxSlotDescriptor>,
    pub frozen_asset: FreezeAssetMeta,
    pub allow_post_freeze_sends: bool,
    pub allow_post_freeze_fader: bool,
}

impl PartialFreezeState {
    pub fn is_slot_frozen(&self, slot_index: usize) -> bool {
        slot_index <= self.freeze_up_to_slot
    }

    pub fn slot_index_for_node(&self, node_id: PatchNodeId) -> Option<usize> {
        self.ordered_slots
            .iter()
            .find(|slot| slot.node_id == node_id)
            .map(|slot| slot.slot_index)
    }

    pub fn frozen_slot_count(&self) -> usize {
        self.ordered_slots
            .iter()
            .filter(|slot| slot.slot_index <= self.freeze_up_to_slot)
            .count()
    }

    pub fn live_slot_count(&self) -> usize {
        self.ordered_slots
            .len()
            .saturating_sub(self.frozen_slot_count())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TrackWriteTarget {
    MidiClips,
    FxSlot { slot_index: usize },
    PatchNode(PatchNodeId),
    SendRouting,
    TrackMixerControls,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PartialFreezeBlockReason {
    FullTrackFrozen,
    MidiLockedByPartialFreeze {
        frozen_up_to_slot: usize,
    },
    SlotWithinFrozenRange {
        slot_index: usize,
        frozen_up_to_slot: usize,
    },
    NodeWithinFrozenRange {
        node_id: PatchNodeId,
        slot_index: usize,
        frozen_up_to_slot: usize,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WriteGuardDecision {
    Allowed,
    Blocked { reason: PartialFreezeBlockReason },
}

impl WriteGuardDecision {
    pub const fn is_allowed(&self) -> bool {
        matches!(self, Self::Allowed)
    }
}

fn is_instrument_kind(kind: &str) -> bool {
    let lower = kind.to_ascii_lowercase();
    lower.contains("synth")
        || lower.contains("osc")
        || lower.contains("sampler")
        || lower.contains("drum")
        || lower.contains("instrument")
}

pub fn extract_ordered_fx_slots(track: &Track) -> Vec<FxSlotDescriptor> {
    let patch = &track.patch;
    let mut in_degree: BTreeMap<PatchNodeId, usize> =
        patch.nodes.keys().map(|&id| (id, 0)).collect();
    let mut adjacency: BTreeMap<PatchNodeId, Vec<PatchNodeId>> = BTreeMap::new();

    for edge in patch.edges.values() {
        if patch.nodes.contains_key(&edge.from.node_id)
            && patch.nodes.contains_key(&edge.to.node_id)
        {
            adjacency
                .entry(edge.from.node_id)
                .or_default()
                .push(edge.to.node_id);
            if let Some(deg) = in_degree.get_mut(&edge.to.node_id) {
                *deg = deg.saturating_add(1);
            }
        }
    }
    for neighbors in adjacency.values_mut() {
        neighbors.sort_unstable();
        neighbors.dedup();
    }

    let mut queue: VecDeque<PatchNodeId> = in_degree
        .iter()
        .filter(|(_, deg)| **deg == 0)
        .map(|(&id, _)| id)
        .collect();
    let mut visited = BTreeSet::new();
    let mut ordered_ids = Vec::with_capacity(patch.nodes.len());

    while let Some(node_id) = queue.pop_front() {
        if !visited.insert(node_id) {
            continue;
        }
        ordered_ids.push(node_id);
        if let Some(neighbors) = adjacency.get(&node_id) {
            for &next_id in neighbors {
                if let Some(deg) = in_degree.get_mut(&next_id) {
                    *deg = deg.saturating_sub(1);
                    if *deg == 0 {
                        queue.push_back(next_id);
                    }
                }
            }
        }
    }

    for &node_id in patch.nodes.keys() {
        if visited.insert(node_id) {
            ordered_ids.push(node_id);
        }
    }

    ordered_ids
        .into_iter()
        .enumerate()
        .filter_map(|(slot_index, node_id)| {
            let node = patch.nodes.get(&node_id)?;
            let kind_str = node.kind.as_str().to_owned();
            let is_instrument = slot_index == 0 || is_instrument_kind(&kind_str);
            Some(FxSlotDescriptor {
                slot_index,
                node_id,
                node_kind: kind_str,
                bypassed: node.bypass,
                is_instrument,
            })
        })
        .collect()
}

pub fn apply_partial_slot_freeze(
    project: &mut Project,
    state: &mut ProjectFreezeRollbackState,
    track_id: TrackId,
    freeze_up_to_slot: usize,
    frozen_asset: FreezeAssetMeta,
) -> Result<PartialFreezeState, FreezeRollbackError> {
    let asset = project.audio_assets.get(&frozen_asset.asset_id).ok_or(
        FreezeRollbackError::AudioAssetNotFound {
            track_id,
            asset_id: frozen_asset.asset_id,
        },
    )?;
    frozen_asset.validate_against_asset(asset).map_err(|err| {
        FreezeRollbackError::InvalidFreezeAsset {
            track_id,
            reason: err.to_string(),
        }
    })?;

    let track = project
        .tracks
        .get(&track_id)
        .ok_or(FreezeRollbackError::TrackNotFound(track_id))?;
    let ordered_slots = extract_ordered_fx_slots(track);
    if freeze_up_to_slot >= ordered_slots.len() {
        return Err(FreezeRollbackError::InvalidSlotIndex {
            track_id,
            slot_index: freeze_up_to_slot,
            slot_count: ordered_slots.len(),
        });
    }

    let partial = PartialFreezeState {
        track_id,
        freeze_up_to_slot,
        ordered_slots,
        frozen_asset: frozen_asset.clone(),
        allow_post_freeze_sends: true,
        allow_post_freeze_fader: true,
    };

    if let Some(track_mut) = project.tracks.get_mut(&track_id) {
        track_mut.freeze_state = TrackFreezeState::Unfrozen;
    }
    state.partial_freezes.insert(track_id, partial.clone());
    Ok(partial)
}

pub fn unfreeze_partial_slot(
    project: &mut Project,
    state: &mut ProjectFreezeRollbackState,
    track_id: TrackId,
) -> Result<bool, FreezeRollbackError> {
    let track = project
        .tracks
        .get_mut(&track_id)
        .ok_or(FreezeRollbackError::TrackNotFound(track_id))?;
    let was_full = track.freeze_state.is_frozen();
    track.freeze_state = TrackFreezeState::Unfrozen;
    let was_partial = state.partial_freezes.remove(&track_id).is_some();
    Ok(was_full || was_partial)
}

pub fn check_partial_freeze_write_guard(
    project: &Project,
    state: &ProjectFreezeRollbackState,
    track_id: TrackId,
    target: TrackWriteTarget,
) -> WriteGuardDecision {
    if let Some(partial) = state.partial_freezes.get(&track_id) {
        return match target {
            TrackWriteTarget::MidiClips => WriteGuardDecision::Blocked {
                reason: PartialFreezeBlockReason::MidiLockedByPartialFreeze {
                    frozen_up_to_slot: partial.freeze_up_to_slot,
                },
            },
            TrackWriteTarget::FxSlot { slot_index } => {
                if partial.is_slot_frozen(slot_index) {
                    WriteGuardDecision::Blocked {
                        reason: PartialFreezeBlockReason::SlotWithinFrozenRange {
                            slot_index,
                            frozen_up_to_slot: partial.freeze_up_to_slot,
                        },
                    }
                } else {
                    WriteGuardDecision::Allowed
                }
            }
            TrackWriteTarget::PatchNode(node_id) => {
                if let Some(slot_index) = partial.slot_index_for_node(node_id)
                    && partial.is_slot_frozen(slot_index)
                {
                    WriteGuardDecision::Blocked {
                        reason: PartialFreezeBlockReason::NodeWithinFrozenRange {
                            node_id,
                            slot_index,
                            frozen_up_to_slot: partial.freeze_up_to_slot,
                        },
                    }
                } else {
                    WriteGuardDecision::Allowed
                }
            }
            TrackWriteTarget::SendRouting => {
                if partial.allow_post_freeze_sends {
                    WriteGuardDecision::Allowed
                } else {
                    WriteGuardDecision::Blocked {
                        reason: PartialFreezeBlockReason::FullTrackFrozen,
                    }
                }
            }
            TrackWriteTarget::TrackMixerControls => {
                if partial.allow_post_freeze_fader {
                    WriteGuardDecision::Allowed
                } else {
                    WriteGuardDecision::Blocked {
                        reason: PartialFreezeBlockReason::FullTrackFrozen,
                    }
                }
            }
        };
    }

    if let Some(track) = project.tracks.get(&track_id)
        && track.freeze_state.is_frozen()
    {
        return match target {
            TrackWriteTarget::TrackMixerControls => WriteGuardDecision::Allowed,
            _ => WriteGuardDecision::Blocked {
                reason: PartialFreezeBlockReason::FullTrackFrozen,
            },
        };
    }

    WriteGuardDecision::Allowed
}

use std::collections::{BTreeMap, BTreeSet};

use crate::id::{BusId, TrackId};
use crate::model::Project;

use super::types::{
    FaderDragAnchor, LINK_GROUP_COLOR_COUNT, LinkAttributes, LinkGroupId, MAX_LINK_GROUPS,
    MixErgonomicsError, MixErgonomicsOutcome, MixLinkGroup, PanLinkMode, ProjectMixErgonomicsState,
    clamp_gain_db, clamp_pan,
};

pub fn create_link_group(
    project: &Project,
    state: &mut ProjectMixErgonomicsState,
    name: crate::patch::NonEmptyString,
    color_index: u8,
    temporary: bool,
    attributes: LinkAttributes,
    members: BTreeSet<TrackId>,
) -> Result<MixErgonomicsOutcome, MixErgonomicsError> {
    if state.link_groups.len() >= MAX_LINK_GROUPS {
        return Err(MixErgonomicsError::MaxLinkGroupsReached);
    }
    if color_index >= LINK_GROUP_COLOR_COUNT {
        return Err(MixErgonomicsError::InvalidColorIndex(color_index));
    }
    if members.is_empty() {
        return Err(MixErgonomicsError::EmptySelection);
    }
    for track_id in &members {
        if !project.tracks.contains_key(track_id) {
            return Err(MixErgonomicsError::TrackNotFound(*track_id));
        }
    }

    let id = LinkGroupId::new(state.next_link_group_id);
    state.next_link_group_id = state.next_link_group_id.saturating_add(1);
    let affected_tracks: Vec<TrackId> = members.iter().copied().collect();
    state.link_groups.insert(
        id,
        MixLinkGroup {
            id,
            name,
            color_index,
            enabled: true,
            temporary,
            attributes,
            members,
        },
    );

    Ok(MixErgonomicsOutcome {
        affected_tracks,
        created_group: Some(id),
        ..MixErgonomicsOutcome::default()
    })
}

pub fn delete_link_group(
    state: &mut ProjectMixErgonomicsState,
    group_id: LinkGroupId,
) -> Result<MixErgonomicsOutcome, MixErgonomicsError> {
    let removed = state
        .link_groups
        .remove(&group_id)
        .ok_or(MixErgonomicsError::LinkGroupNotFound(group_id))?;
    Ok(MixErgonomicsOutcome {
        affected_tracks: removed.members.into_iter().collect(),
        ..MixErgonomicsOutcome::default()
    })
}

pub fn set_link_group_enabled(
    state: &mut ProjectMixErgonomicsState,
    group_id: LinkGroupId,
    enabled: bool,
) -> Result<MixErgonomicsOutcome, MixErgonomicsError> {
    let group = state
        .link_groups
        .get_mut(&group_id)
        .ok_or(MixErgonomicsError::LinkGroupNotFound(group_id))?;
    group.enabled = enabled;
    Ok(MixErgonomicsOutcome {
        affected_tracks: group.members.iter().copied().collect(),
        ..MixErgonomicsOutcome::default()
    })
}

pub fn set_link_group_attributes(
    state: &mut ProjectMixErgonomicsState,
    group_id: LinkGroupId,
    attributes: LinkAttributes,
) -> Result<MixErgonomicsOutcome, MixErgonomicsError> {
    let group = state
        .link_groups
        .get_mut(&group_id)
        .ok_or(MixErgonomicsError::LinkGroupNotFound(group_id))?;
    group.attributes = attributes;
    Ok(MixErgonomicsOutcome {
        affected_tracks: group.members.iter().copied().collect(),
        ..MixErgonomicsOutcome::default()
    })
}

pub fn set_link_group_members(
    project: &Project,
    state: &mut ProjectMixErgonomicsState,
    group_id: LinkGroupId,
    members: BTreeSet<TrackId>,
) -> Result<MixErgonomicsOutcome, MixErgonomicsError> {
    if members.is_empty() {
        return Err(MixErgonomicsError::EmptySelection);
    }
    for track_id in &members {
        if !project.tracks.contains_key(track_id) {
            return Err(MixErgonomicsError::TrackNotFound(*track_id));
        }
    }
    let group = state
        .link_groups
        .get_mut(&group_id)
        .ok_or(MixErgonomicsError::LinkGroupNotFound(group_id))?;
    group.members = members;
    Ok(MixErgonomicsOutcome {
        affected_tracks: group.members.iter().copied().collect(),
        ..MixErgonomicsOutcome::default()
    })
}

fn collect_linked_targets(
    state: &ProjectMixErgonomicsState,
    anchor_track_id: TrackId,
    predicate: impl Fn(&LinkAttributes) -> bool,
) -> BTreeSet<TrackId> {
    let mut targets = BTreeSet::new();
    targets.insert(anchor_track_id);
    if state.clutch_active {
        return targets;
    }
    for group in state.active_groups_for_track(anchor_track_id) {
        if predicate(&group.attributes) {
            for member in &group.members {
                targets.insert(*member);
            }
        }
    }
    targets
}

pub fn begin_linked_fader_drag(
    project: &Project,
    state: &mut ProjectMixErgonomicsState,
    anchor_track_id: TrackId,
) -> Result<MixErgonomicsOutcome, MixErgonomicsError> {
    if !project.tracks.contains_key(&anchor_track_id) {
        return Err(MixErgonomicsError::TrackNotFound(anchor_track_id));
    }
    let targets = collect_linked_targets(state, anchor_track_id, |attrs| attrs.gain);
    let mut initial_gains_db = BTreeMap::new();
    for track_id in &targets {
        if let Some(track) = project.tracks.get(track_id) {
            initial_gains_db.insert(*track_id, track.gain_db.get());
        }
    }
    state.active_drag_anchor = Some(FaderDragAnchor {
        anchor_track_id,
        initial_gains_db,
        cumulative_delta_db: 0.0,
    });
    Ok(MixErgonomicsOutcome {
        affected_tracks: targets.into_iter().collect(),
        ..MixErgonomicsOutcome::default()
    })
}

pub fn apply_linked_fader_delta(
    project: &mut Project,
    state: &mut ProjectMixErgonomicsState,
    anchor_track_id: TrackId,
    delta_db: f64,
) -> Result<MixErgonomicsOutcome, MixErgonomicsError> {
    if !delta_db.is_finite() {
        return Err(MixErgonomicsError::InvalidGainDelta(delta_db));
    }
    if !project.tracks.contains_key(&anchor_track_id) {
        return Err(MixErgonomicsError::TrackNotFound(anchor_track_id));
    }

    let mut affected = Vec::new();
    if !state.clutch_active
        && let Some(anchor) = state.active_drag_anchor.as_mut()
        && anchor.anchor_track_id == anchor_track_id
    {
        anchor.cumulative_delta_db += delta_db;
        let cumulative = anchor.cumulative_delta_db;
        for (track_id, initial_gain) in &anchor.initial_gains_db {
            if let Some(track) = project.tracks.get_mut(track_id) {
                track.gain_db = clamp_gain_db(*initial_gain + cumulative)?;
                affected.push(*track_id);
            }
        }
        return Ok(MixErgonomicsOutcome {
            affected_tracks: affected,
            ..MixErgonomicsOutcome::default()
        });
    }

    let targets = collect_linked_targets(state, anchor_track_id, |attrs| attrs.gain);
    for track_id in targets {
        if let Some(track) = project.tracks.get_mut(&track_id) {
            let next_db = track.gain_db.get() + delta_db;
            track.gain_db = clamp_gain_db(next_db)?;
            affected.push(track_id);
        }
    }

    Ok(MixErgonomicsOutcome {
        affected_tracks: affected,
        ..MixErgonomicsOutcome::default()
    })
}

pub fn end_linked_fader_drag(state: &mut ProjectMixErgonomicsState) -> MixErgonomicsOutcome {
    let affected = state
        .active_drag_anchor
        .take()
        .map(|anchor| anchor.initial_gains_db.keys().copied().collect())
        .unwrap_or_default();
    MixErgonomicsOutcome {
        affected_tracks: affected,
        ..MixErgonomicsOutcome::default()
    }
}

pub fn apply_linked_pan_delta(
    project: &mut Project,
    state: &ProjectMixErgonomicsState,
    anchor_track_id: TrackId,
    delta_pan: f64,
) -> Result<MixErgonomicsOutcome, MixErgonomicsError> {
    if !delta_pan.is_finite() {
        return Err(MixErgonomicsError::InvalidPanDelta(delta_pan));
    }
    if !project.tracks.contains_key(&anchor_track_id) {
        return Err(MixErgonomicsError::TrackNotFound(anchor_track_id));
    }

    let mut target_signs: BTreeMap<TrackId, f64> = BTreeMap::new();
    target_signs.insert(anchor_track_id, 1.0);
    if !state.clutch_active {
        for group in state.active_groups_for_track(anchor_track_id) {
            if group.attributes.pan {
                let peer_sign = match group.attributes.pan_mode {
                    PanLinkMode::SameDirection => 1.0,
                    PanLinkMode::Mirrored => -1.0,
                };
                for member in &group.members {
                    if *member != anchor_track_id {
                        target_signs.entry(*member).or_insert(peer_sign);
                    }
                }
            }
        }
    }

    let mut affected = Vec::new();
    for (track_id, sign) in target_signs {
        if let Some(track) = project.tracks.get_mut(&track_id) {
            let next_pan = track.pan.get() + delta_pan * sign;
            track.pan = clamp_pan(next_pan)?;
            affected.push(track_id);
        }
    }

    Ok(MixErgonomicsOutcome {
        affected_tracks: affected,
        ..MixErgonomicsOutcome::default()
    })
}

pub fn apply_linked_mute(
    project: &mut Project,
    state: &ProjectMixErgonomicsState,
    anchor_track_id: TrackId,
    mute: bool,
) -> Result<MixErgonomicsOutcome, MixErgonomicsError> {
    if !project.tracks.contains_key(&anchor_track_id) {
        return Err(MixErgonomicsError::TrackNotFound(anchor_track_id));
    }
    let targets = collect_linked_targets(state, anchor_track_id, |attrs| attrs.mute);
    let mut affected = Vec::new();
    for track_id in targets {
        if let Some(track) = project.tracks.get_mut(&track_id) {
            track.mute = mute;
            affected.push(track_id);
        }
    }
    Ok(MixErgonomicsOutcome {
        affected_tracks: affected,
        ..MixErgonomicsOutcome::default()
    })
}

pub fn apply_linked_solo(
    project: &mut Project,
    state: &ProjectMixErgonomicsState,
    anchor_track_id: TrackId,
    solo: bool,
) -> Result<MixErgonomicsOutcome, MixErgonomicsError> {
    if !project.tracks.contains_key(&anchor_track_id) {
        return Err(MixErgonomicsError::TrackNotFound(anchor_track_id));
    }
    let targets = collect_linked_targets(state, anchor_track_id, |attrs| attrs.solo);
    let mut affected = Vec::new();
    for track_id in targets {
        if let Some(track) = project.tracks.get_mut(&track_id) {
            track.solo = solo;
            affected.push(track_id);
        }
    }
    Ok(MixErgonomicsOutcome {
        affected_tracks: affected,
        ..MixErgonomicsOutcome::default()
    })
}

pub fn apply_linked_record_arm(
    project: &mut Project,
    state: &ProjectMixErgonomicsState,
    anchor_track_id: TrackId,
    armed: bool,
) -> Result<MixErgonomicsOutcome, MixErgonomicsError> {
    if !project.tracks.contains_key(&anchor_track_id) {
        return Err(MixErgonomicsError::TrackNotFound(anchor_track_id));
    }
    let targets = collect_linked_targets(state, anchor_track_id, |attrs| attrs.record_arm);
    let mut affected = Vec::new();
    for track_id in targets {
        if let Some(track) = project.tracks.get_mut(&track_id) {
            track.record_arm.armed = armed;
            affected.push(track_id);
        }
    }
    Ok(MixErgonomicsOutcome {
        affected_tracks: affected,
        ..MixErgonomicsOutcome::default()
    })
}

pub fn apply_linked_send_delta(
    project: &mut Project,
    state: &ProjectMixErgonomicsState,
    anchor_track_id: TrackId,
    target_bus: BusId,
    delta_db: f64,
) -> Result<MixErgonomicsOutcome, MixErgonomicsError> {
    if !delta_db.is_finite() {
        return Err(MixErgonomicsError::InvalidGainDelta(delta_db));
    }
    if !project.tracks.contains_key(&anchor_track_id) {
        return Err(MixErgonomicsError::TrackNotFound(anchor_track_id));
    }
    if !project.buses.contains_key(&target_bus) {
        return Err(MixErgonomicsError::BusNotFound(target_bus));
    }

    let targets = collect_linked_targets(state, anchor_track_id, |attrs| attrs.sends);
    let mut affected = Vec::new();
    for track_id in targets {
        if let Some(track) = project.tracks.get_mut(&track_id) {
            let mut changed = false;
            for send in track.sends.values_mut() {
                if send.target_bus == target_bus {
                    send.gain_db = clamp_gain_db(send.gain_db.get() + delta_db)?;
                    changed = true;
                }
            }
            if changed {
                affected.push(track_id);
            }
        }
    }

    Ok(MixErgonomicsOutcome {
        affected_tracks: affected,
        ..MixErgonomicsOutcome::default()
    })
}

pub fn reorder_channel_strip(
    project: &Project,
    state: &mut ProjectMixErgonomicsState,
    track_id: TrackId,
    target_index: usize,
) -> Result<MixErgonomicsOutcome, MixErgonomicsError> {
    state.sync_strip_order(project);
    let current_index = state
        .strip_order
        .iter()
        .position(|id| *id == track_id)
        .ok_or(MixErgonomicsError::TrackNotFound(track_id))?;
    let len = state.strip_order.len();
    if target_index >= len {
        return Err(MixErgonomicsError::InvalidReorderIndex {
            index: target_index,
            len,
        });
    }
    let item = state.strip_order.remove(current_index);
    state.strip_order.insert(target_index, item);
    Ok(MixErgonomicsOutcome {
        affected_tracks: vec![track_id],
        ..MixErgonomicsOutcome::default()
    })
}

pub fn reorder_channel_strips_batch(
    project: &Project,
    state: &mut ProjectMixErgonomicsState,
    track_ids: &[TrackId],
    target_index: usize,
) -> Result<MixErgonomicsOutcome, MixErgonomicsError> {
    if track_ids.is_empty() {
        return Err(MixErgonomicsError::EmptySelection);
    }
    state.sync_strip_order(project);
    for track_id in track_ids {
        if !project.tracks.contains_key(track_id) {
            return Err(MixErgonomicsError::TrackNotFound(*track_id));
        }
    }
    let total_len = state.strip_order.len();
    if target_index > total_len {
        return Err(MixErgonomicsError::InvalidReorderIndex {
            index: target_index,
            len: total_len,
        });
    }

    let moving_set: BTreeSet<TrackId> = track_ids.iter().copied().collect();
    let ordered_moving: Vec<TrackId> = state
        .strip_order
        .iter()
        .copied()
        .filter(|id| moving_set.contains(id))
        .collect();
    let prefix_kept = state
        .strip_order
        .iter()
        .take(target_index)
        .filter(|id| !moving_set.contains(id))
        .count();
    let mut remaining: Vec<TrackId> = state
        .strip_order
        .iter()
        .copied()
        .filter(|id| !moving_set.contains(id))
        .collect();
    let insert_pos = prefix_kept.min(remaining.len());
    for (offset, track_id) in ordered_moving.iter().enumerate() {
        remaining.insert(insert_pos + offset, *track_id);
    }
    state.strip_order = remaining;

    Ok(MixErgonomicsOutcome {
        affected_tracks: ordered_moving,
        ..MixErgonomicsOutcome::default()
    })
}

use std::collections::{BTreeMap, BTreeSet};

use crate::group_bus::GroupBusMetadata;
use crate::id::{BusId, TrackId};
use crate::model::{BusKind, BusSend, BusTarget, GainDb, MixerBus, Pan, Project, SendTap};
use crate::patch::{NodeKindId, NonEmptyString, PatchGraph, PatchNode};

use super::types::{MixErgonomicsError, MixErgonomicsOutcome, ProjectMixErgonomicsState};

pub fn would_create_bus_cycle(project: &Project, source_bus: BusId, target: BusTarget) -> bool {
    let BusTarget::Bus(mut cursor) = target else {
        return false;
    };
    let mut visited = BTreeSet::new();
    loop {
        if cursor == source_bus {
            return true;
        }
        if !visited.insert(cursor) {
            return true;
        }
        let Some(bus) = project.buses.get(&cursor) else {
            return false;
        };
        match bus.output_target {
            BusTarget::Master => return false,
            BusTarget::Bus(next_bus) => cursor = next_bus,
        }
    }
}

pub fn batch_assign_output_bus(
    project: &mut Project,
    track_ids: &[TrackId],
    bus_ids: &[BusId],
    target: BusTarget,
) -> Result<MixErgonomicsOutcome, MixErgonomicsError> {
    if track_ids.is_empty() && bus_ids.is_empty() {
        return Err(MixErgonomicsError::EmptySelection);
    }
    if let BusTarget::Bus(target_bus) = target
        && !project.buses.contains_key(&target_bus)
    {
        return Err(MixErgonomicsError::BusNotFound(target_bus));
    }
    for track_id in track_ids {
        if !project.tracks.contains_key(track_id) {
            return Err(MixErgonomicsError::TrackNotFound(*track_id));
        }
    }
    for bus_id in bus_ids {
        if !project.buses.contains_key(bus_id) {
            return Err(MixErgonomicsError::BusNotFound(*bus_id));
        }
        if let BusTarget::Bus(target_bus) = target
            && would_create_bus_cycle(project, *bus_id, target)
        {
            return Err(MixErgonomicsError::BusCycleDetected {
                source_bus: *bus_id,
                target_bus,
            });
        }
    }

    let mut affected_tracks = Vec::new();
    for track_id in track_ids {
        if let Some(track) = project.tracks.get_mut(track_id) {
            track.output_target = target;
            affected_tracks.push(*track_id);
        }
    }

    let mut affected_buses = Vec::new();
    for bus_id in bus_ids {
        if let Some(bus) = project.buses.get_mut(bus_id) {
            bus.output_target = target;
            affected_buses.push(*bus_id);
        }
    }

    Ok(MixErgonomicsOutcome {
        affected_tracks,
        affected_buses,
        ..MixErgonomicsOutcome::default()
    })
}

pub fn create_group_bus_and_route(
    project: &mut Project,
    name: NonEmptyString,
    track_ids: &[TrackId],
) -> Result<MixErgonomicsOutcome, MixErgonomicsError> {
    if track_ids.is_empty() {
        return Err(MixErgonomicsError::EmptySelection);
    }
    for track_id in track_ids {
        if !project.tracks.contains_key(track_id) {
            return Err(MixErgonomicsError::TrackNotFound(*track_id));
        }
    }

    let bus_id = project.id_allocator.allocate_bus()?;
    let fx_node_id = project.id_allocator.allocate_patch_node()?;
    let fx_chain = PatchGraph::new(PatchNode {
        id: fx_node_id,
        kind: NodeKindId::new("audio.pass")?,
        bypass: false,
        params: BTreeMap::new(),
        extra_fields: BTreeMap::new(),
    });
    let gain_db = GainDb::new(0.0)?;
    let pan = Pan::new(0.0)?;
    let color_index = (project.buses.len() % 12) as u8;
    project.buses.insert(
        bus_id,
        MixerBus {
            id: bus_id,
            name,
            kind: BusKind::Group,
            mute: false,
            solo: false,
            gain_db,
            pan,
            output_target: BusTarget::Master,
            fx_chain,
            extra_fields: BTreeMap::new(),
        },
    );
    project.group_bus_meta.insert(
        bus_id,
        GroupBusMetadata {
            collapsed: false,
            color_index,
            extra_fields: BTreeMap::new(),
        },
    );

    let mut affected_tracks = Vec::new();
    for track_id in track_ids {
        if let Some(track) = project.tracks.get_mut(track_id) {
            track.output_target = BusTarget::Bus(bus_id);
            affected_tracks.push(*track_id);
        }
    }

    Ok(MixErgonomicsOutcome {
        affected_tracks,
        affected_buses: vec![bus_id],
        created_bus: Some(bus_id),
        ..MixErgonomicsOutcome::default()
    })
}

pub fn batch_add_or_update_send(
    project: &mut Project,
    track_ids: &[TrackId],
    target_bus: BusId,
    gain_db: GainDb,
    tap: SendTap,
) -> Result<MixErgonomicsOutcome, MixErgonomicsError> {
    if track_ids.is_empty() {
        return Err(MixErgonomicsError::EmptySelection);
    }
    if !project.buses.contains_key(&target_bus) {
        return Err(MixErgonomicsError::BusNotFound(target_bus));
    }
    for track_id in track_ids {
        if !project.tracks.contains_key(track_id) {
            return Err(MixErgonomicsError::TrackNotFound(*track_id));
        }
    }

    let mut affected_tracks = Vec::new();
    for track_id in track_ids {
        let existing_send_id = project.tracks.get(track_id).and_then(|track| {
            track
                .sends
                .iter()
                .find(|(_, send)| send.target_bus == target_bus)
                .map(|(send_id, _)| *send_id)
        });

        if let Some(send_id) = existing_send_id {
            if let Some(track) = project.tracks.get_mut(track_id)
                && let Some(send) = track.sends.get_mut(&send_id)
            {
                send.gain_db = gain_db;
                send.tap = tap;
                send.enabled = true;
            }
        } else {
            let send_id = project.id_allocator.allocate_send()?;
            if let Some(track) = project.tracks.get_mut(track_id) {
                track.sends.insert(
                    send_id,
                    BusSend {
                        id: send_id,
                        target_bus,
                        gain_db,
                        tap,
                        enabled: true,
                        extra_fields: BTreeMap::new(),
                    },
                );
            }
        }
        affected_tracks.push(*track_id);
    }

    Ok(MixErgonomicsOutcome {
        affected_tracks,
        ..MixErgonomicsOutcome::default()
    })
}

pub fn batch_remove_send(
    project: &mut Project,
    track_ids: &[TrackId],
    target_bus: BusId,
) -> Result<MixErgonomicsOutcome, MixErgonomicsError> {
    if track_ids.is_empty() {
        return Err(MixErgonomicsError::EmptySelection);
    }
    for track_id in track_ids {
        if !project.tracks.contains_key(track_id) {
            return Err(MixErgonomicsError::TrackNotFound(*track_id));
        }
    }

    let mut affected_tracks = Vec::new();
    for track_id in track_ids {
        if let Some(track) = project.tracks.get_mut(track_id) {
            let before_len = track.sends.len();
            track.sends.retain(|_, send| send.target_bus != target_bus);
            if track.sends.len() != before_len {
                affected_tracks.push(*track_id);
            }
        }
    }

    Ok(MixErgonomicsOutcome {
        affected_tracks,
        ..MixErgonomicsOutcome::default()
    })
}

pub fn toggle_clear_all_solo(
    project: &mut Project,
    state: &mut ProjectMixErgonomicsState,
) -> MixErgonomicsOutcome {
    let active_tracks: BTreeSet<TrackId> = project
        .tracks
        .iter()
        .filter(|(_, track)| track.solo)
        .map(|(id, _)| *id)
        .collect();
    let active_buses: BTreeSet<BusId> = project
        .buses
        .iter()
        .filter(|(_, bus)| bus.solo)
        .map(|(id, _)| *id)
        .collect();

    if !active_tracks.is_empty() || !active_buses.is_empty() {
        for track_id in &active_tracks {
            if let Some(track) = project.tracks.get_mut(track_id) {
                track.solo = false;
            }
        }
        for bus_id in &active_buses {
            if let Some(bus) = project.buses.get_mut(bus_id) {
                bus.solo = false;
            }
        }
        state.clear_memory.saved_solo_tracks = active_tracks.clone();
        state.clear_memory.saved_solo_buses = active_buses.clone();
        return MixErgonomicsOutcome {
            affected_tracks: active_tracks.into_iter().collect(),
            affected_buses: active_buses.into_iter().collect(),
            restored_from_memory: false,
            ..MixErgonomicsOutcome::default()
        };
    }

    let mut restored_tracks = Vec::new();
    let mut restored_buses = Vec::new();
    let saved_tracks = std::mem::take(&mut state.clear_memory.saved_solo_tracks);
    let saved_buses = std::mem::take(&mut state.clear_memory.saved_solo_buses);
    for track_id in saved_tracks {
        if let Some(track) = project.tracks.get_mut(&track_id) {
            track.solo = true;
            restored_tracks.push(track_id);
        }
    }
    for bus_id in saved_buses {
        if let Some(bus) = project.buses.get_mut(&bus_id) {
            bus.solo = true;
            restored_buses.push(bus_id);
        }
    }

    MixErgonomicsOutcome {
        restored_from_memory: !restored_tracks.is_empty() || !restored_buses.is_empty(),
        affected_tracks: restored_tracks,
        affected_buses: restored_buses,
        ..MixErgonomicsOutcome::default()
    }
}

pub fn toggle_clear_all_mute(
    project: &mut Project,
    state: &mut ProjectMixErgonomicsState,
) -> MixErgonomicsOutcome {
    let active_tracks: BTreeSet<TrackId> = project
        .tracks
        .iter()
        .filter(|(_, track)| track.mute)
        .map(|(id, _)| *id)
        .collect();
    let active_buses: BTreeSet<BusId> = project
        .buses
        .iter()
        .filter(|(_, bus)| bus.mute)
        .map(|(id, _)| *id)
        .collect();

    if !active_tracks.is_empty() || !active_buses.is_empty() {
        for track_id in &active_tracks {
            if let Some(track) = project.tracks.get_mut(track_id) {
                track.mute = false;
            }
        }
        for bus_id in &active_buses {
            if let Some(bus) = project.buses.get_mut(bus_id) {
                bus.mute = false;
            }
        }
        state.clear_memory.saved_mute_tracks = active_tracks.clone();
        state.clear_memory.saved_mute_buses = active_buses.clone();
        return MixErgonomicsOutcome {
            affected_tracks: active_tracks.into_iter().collect(),
            affected_buses: active_buses.into_iter().collect(),
            restored_from_memory: false,
            ..MixErgonomicsOutcome::default()
        };
    }

    let mut restored_tracks = Vec::new();
    let mut restored_buses = Vec::new();
    let saved_tracks = std::mem::take(&mut state.clear_memory.saved_mute_tracks);
    let saved_buses = std::mem::take(&mut state.clear_memory.saved_mute_buses);
    for track_id in saved_tracks {
        if let Some(track) = project.tracks.get_mut(&track_id) {
            track.mute = true;
            restored_tracks.push(track_id);
        }
    }
    for bus_id in saved_buses {
        if let Some(bus) = project.buses.get_mut(&bus_id) {
            bus.mute = true;
            restored_buses.push(bus_id);
        }
    }

    MixErgonomicsOutcome {
        restored_from_memory: !restored_tracks.is_empty() || !restored_buses.is_empty(),
        affected_tracks: restored_tracks,
        affected_buses: restored_buses,
        ..MixErgonomicsOutcome::default()
    }
}

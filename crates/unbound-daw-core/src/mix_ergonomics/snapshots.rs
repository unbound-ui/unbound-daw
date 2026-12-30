use std::collections::BTreeMap;
use std::f64::consts::PI;

use crate::model::{BusSend, Project};
use crate::patch::{FiniteF64, NonEmptyString};

use super::types::{
    BusMixSnapshot, MAX_LOUDNESS_COMPENSATION_DB, MAX_MIX_SNAPSHOTS, MAX_SNAPSHOT_RAMP_MS,
    MIN_SNAPSHOT_RAMP_MS, MixErgonomicsError, MixErgonomicsOutcome, MixSnapshot,
    ProjectMixErgonomicsState, RecallScope, SendSnapshotState, TRACK_FX_BYPASS_EXTENSION_KEY,
    TrackMixSnapshot, TrackTransitionPlan, TransitionRampSample, clamp_gain_db,
};

fn read_fx_bypassed(extra_fields: &BTreeMap<String, serde_json::Value>) -> bool {
    extra_fields
        .get(TRACK_FX_BYPASS_EXTENSION_KEY)
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(false)
}

fn write_fx_bypassed(extra_fields: &mut BTreeMap<String, serde_json::Value>, bypassed: bool) {
    if bypassed {
        extra_fields.insert(
            TRACK_FX_BYPASS_EXTENSION_KEY.to_string(),
            serde_json::Value::Bool(true),
        );
    } else {
        extra_fields.remove(TRACK_FX_BYPASS_EXTENSION_KEY);
    }
}

pub fn compute_loudness_compensation_db(
    previous_lufs: Option<FiniteF64>,
    target_lufs: Option<FiniteF64>,
    enabled: bool,
) -> f64 {
    if !enabled {
        return 0.0;
    }
    match (previous_lufs, target_lufs) {
        (Some(prev), Some(target)) => (prev.get() - target.get())
            .clamp(-MAX_LOUDNESS_COMPENSATION_DB, MAX_LOUDNESS_COMPENSATION_DB),
        _ => 0.0,
    }
}

pub fn compute_click_free_ramp(
    plan: &TrackTransitionPlan,
    sample_rate_hz: u32,
) -> Vec<TransitionRampSample> {
    let total_steps = ((plan.ramp_ms / 1000.0) * f64::from(sample_rate_hz.max(1)))
        .round()
        .max(2.0) as usize;
    let denom = (total_steps - 1) as f64;
    let mut samples = Vec::with_capacity(total_steps);
    for idx in 0..total_steps {
        let linear_t = (idx as f64) / denom;
        let smooth_t = 0.5 * (1.0 - (PI * linear_t).cos());
        let gain_db = plan.from_gain_db + (plan.to_gain_db - plan.from_gain_db) * smooth_t;
        let pan = plan.from_pan + (plan.to_pan - plan.from_pan) * smooth_t;
        samples.push(TransitionRampSample {
            step_index: idx,
            progress: smooth_t,
            gain_db,
            pan,
        });
    }
    samples
}

pub fn capture_snapshot(
    project: &Project,
    state: &mut ProjectMixErgonomicsState,
    slot: u8,
    label: NonEmptyString,
    reference_lufs: Option<FiniteF64>,
) -> Result<MixErgonomicsOutcome, MixErgonomicsError> {
    if usize::from(slot) >= MAX_MIX_SNAPSHOTS {
        return Err(MixErgonomicsError::InvalidSlotIndex(slot));
    }
    state.sync_strip_order(project);

    let mut tracks = BTreeMap::new();
    for (track_id, track) in &project.tracks {
        let sends = track
            .sends
            .iter()
            .map(|(send_id, send)| {
                (
                    *send_id,
                    SendSnapshotState {
                        target_bus: send.target_bus,
                        gain_db: send.gain_db,
                        tap: send.tap,
                        enabled: send.enabled,
                    },
                )
            })
            .collect();
        tracks.insert(
            *track_id,
            TrackMixSnapshot {
                gain_db: track.gain_db,
                pan: track.pan,
                mute: track.mute,
                solo: track.solo,
                output_target: track.output_target,
                sends,
                fx_bypassed: read_fx_bypassed(&track.extra_fields),
            },
        );
    }

    let mut buses = BTreeMap::new();
    for (bus_id, bus) in &project.buses {
        buses.insert(
            *bus_id,
            BusMixSnapshot {
                gain_db: bus.gain_db,
                pan: bus.pan,
                mute: bus.mute,
                solo: bus.solo,
                output_target: bus.output_target,
                fx_bypassed: read_fx_bypassed(&bus.extra_fields),
            },
        );
    }

    let affected_tracks = tracks.keys().copied().collect();
    let affected_buses = buses.keys().copied().collect();

    state.snapshots.insert(
        slot,
        MixSnapshot {
            slot,
            label,
            tracks,
            buses,
            strip_order: state.strip_order.clone(),
            reference_lufs,
        },
    );
    if state.active_snapshot_slot != Some(slot) {
        state.previous_snapshot_slot = state.active_snapshot_slot;
        state.active_snapshot_slot = Some(slot);
    }

    Ok(MixErgonomicsOutcome {
        affected_tracks,
        affected_buses,
        ..MixErgonomicsOutcome::default()
    })
}

pub fn delete_snapshot(
    state: &mut ProjectMixErgonomicsState,
    slot: u8,
) -> Result<MixErgonomicsOutcome, MixErgonomicsError> {
    if usize::from(slot) >= MAX_MIX_SNAPSHOTS {
        return Err(MixErgonomicsError::InvalidSlotIndex(slot));
    }
    state
        .snapshots
        .remove(&slot)
        .ok_or(MixErgonomicsError::SnapshotSlotEmpty(slot))?;
    if state.active_snapshot_slot == Some(slot) {
        state.active_snapshot_slot = None;
    }
    if state.previous_snapshot_slot == Some(slot) {
        state.previous_snapshot_slot = None;
    }
    Ok(MixErgonomicsOutcome::default())
}

pub fn recall_snapshot(
    project: &mut Project,
    state: &mut ProjectMixErgonomicsState,
    slot: u8,
    scope: RecallScope,
) -> Result<MixErgonomicsOutcome, MixErgonomicsError> {
    if usize::from(slot) >= MAX_MIX_SNAPSHOTS {
        return Err(MixErgonomicsError::InvalidSlotIndex(slot));
    }
    let snapshot = state
        .snapshots
        .get(&slot)
        .cloned()
        .ok_or(MixErgonomicsError::SnapshotSlotEmpty(slot))?;

    let prev_lufs = state
        .active_snapshot_slot
        .and_then(|prev_slot| state.snapshots.get(&prev_slot))
        .and_then(|snap| snap.reference_lufs);
    let compensation_db = compute_loudness_compensation_db(
        prev_lufs,
        snapshot.reference_lufs,
        state.loudness_match_enabled,
    );

    let mut affected_tracks = Vec::new();
    let mut affected_buses = Vec::new();
    let mut transitions = Vec::new();
    let ramp_ms = state.ramp_ms;

    for (track_id, track_snap) in &snapshot.tracks {
        if let RecallScope::SelectedTracksOnly(ref selected) = scope
            && !selected.contains(track_id)
        {
            continue;
        }
        let Some(track) = project.tracks.get_mut(track_id) else {
            continue;
        };
        let from_gain_db = track.gain_db.get();
        let from_pan = track.pan.get();

        match scope {
            RecallScope::All | RecallScope::SelectedTracksOnly(_) => {
                track.gain_db = track_snap.gain_db;
                track.pan = track_snap.pan;
                track.mute = track_snap.mute;
                track.solo = track_snap.solo;
                track.output_target = track_snap.output_target;
                track.sends = track_snap
                    .sends
                    .iter()
                    .map(|(send_id, send_snap)| {
                        (
                            *send_id,
                            BusSend {
                                id: *send_id,
                                target_bus: send_snap.target_bus,
                                gain_db: send_snap.gain_db,
                                tap: send_snap.tap,
                                enabled: send_snap.enabled,
                                extra_fields: BTreeMap::new(),
                            },
                        )
                    })
                    .collect();
                write_fx_bypassed(&mut track.extra_fields, track_snap.fx_bypassed);
            }
            RecallScope::LevelsAndPan => {
                track.gain_db = track_snap.gain_db;
                track.pan = track_snap.pan;
            }
            RecallScope::SendsOnly => {
                track.sends = track_snap
                    .sends
                    .iter()
                    .map(|(send_id, send_snap)| {
                        (
                            *send_id,
                            BusSend {
                                id: *send_id,
                                target_bus: send_snap.target_bus,
                                gain_db: send_snap.gain_db,
                                tap: send_snap.tap,
                                enabled: send_snap.enabled,
                                extra_fields: BTreeMap::new(),
                            },
                        )
                    })
                    .collect();
            }
        }

        let to_gain_db = clamp_gain_db(track.gain_db.get() + compensation_db)?.get();
        let to_pan = track.pan.get();
        if (from_gain_db - to_gain_db).abs() > f64::EPSILON
            || (from_pan - to_pan).abs() > f64::EPSILON
        {
            transitions.push(TrackTransitionPlan {
                track_id: *track_id,
                from_gain_db,
                to_gain_db,
                from_pan,
                to_pan,
                ramp_ms,
            });
        }
        affected_tracks.push(*track_id);
    }

    if matches!(scope, RecallScope::All | RecallScope::LevelsAndPan) {
        for (bus_id, bus_snap) in &snapshot.buses {
            let Some(bus) = project.buses.get_mut(bus_id) else {
                continue;
            };
            match scope {
                RecallScope::All => {
                    bus.gain_db = bus_snap.gain_db;
                    bus.pan = bus_snap.pan;
                    bus.mute = bus_snap.mute;
                    bus.solo = bus_snap.solo;
                    bus.output_target = bus_snap.output_target;
                    write_fx_bypassed(&mut bus.extra_fields, bus_snap.fx_bypassed);
                }
                RecallScope::LevelsAndPan => {
                    bus.gain_db = bus_snap.gain_db;
                    bus.pan = bus_snap.pan;
                }
                _ => {}
            }
            affected_buses.push(*bus_id);
        }
    }

    if matches!(scope, RecallScope::All) && !snapshot.strip_order.is_empty() {
        state.strip_order = snapshot.strip_order;
        state.sync_strip_order(project);
    }

    if state.active_snapshot_slot != Some(slot) {
        state.previous_snapshot_slot = state.active_snapshot_slot;
        state.active_snapshot_slot = Some(slot);
    }
    state.recall_scope = scope;
    state.last_compensation_db = compensation_db;

    Ok(MixErgonomicsOutcome {
        affected_tracks,
        affected_buses,
        compensation_db,
        transitions,
        ..MixErgonomicsOutcome::default()
    })
}

pub fn toggle_ab_snapshot(
    project: &mut Project,
    state: &mut ProjectMixErgonomicsState,
) -> Result<MixErgonomicsOutcome, MixErgonomicsError> {
    let target_slot = if let Some(prev) = state.previous_snapshot_slot
        && state.snapshots.contains_key(&prev)
        && Some(prev) != state.active_snapshot_slot
    {
        prev
    } else {
        state
            .snapshots
            .keys()
            .copied()
            .find(|slot| Some(*slot) != state.active_snapshot_slot)
            .ok_or(MixErgonomicsError::NoAbComparisonTarget)?
    };
    let scope = state.recall_scope.clone();
    recall_snapshot(project, state, target_slot, scope)
}

pub fn set_snapshot_ramp_ms(
    state: &mut ProjectMixErgonomicsState,
    ramp_ms: f64,
) -> Result<MixErgonomicsOutcome, MixErgonomicsError> {
    if !ramp_ms.is_finite() || !(MIN_SNAPSHOT_RAMP_MS..=MAX_SNAPSHOT_RAMP_MS).contains(&ramp_ms) {
        return Err(MixErgonomicsError::InvalidRampMs(ramp_ms));
    }
    state.ramp_ms = ramp_ms;
    Ok(MixErgonomicsOutcome::default())
}
